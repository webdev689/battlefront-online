// Routes over the land world's ground, by the reference's own `LandWorld` (`land.js`): random grounds, some cells
// closed, movement classes in the tables or none, and units of random needs, sizes and ways placed on them. Then, in
// turn: routes, whether places reach each other, move goals, zones and move starts asked for (`route`, `reaches`,
// `moveGoal`, `sameZone`, `moveStart`); cells occupied and the units sent round them (`occupy`, `groundChanged`,
// `reroute` of those cells, or of the whole ground); and a few waiting units sent round each step (`repathSome`).
// After each change, every unit's place and way, and those waiting, are compared.
import { register } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, encodeAll, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
process.env.THREE_URL = url('../vendor/three/build/three.module.js');
register(new URL('./three.mjs', import.meta.url).href);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const { db, loadGameData } = await import(url('gamedata.js'));
const land = await import(url('game/land.js'));
const UNITS = `<Units>
<GroundInfantry Name="Small"/>
<GroundInfantry Name="Wide"><Custom_Hard_XExtent>30</Custom_Hard_XExtent><Custom_Hard_YExtent>12</Custom_Hard_YExtent></GroundInfantry>
<GroundInfantry Name="Scaled"><Custom_Hard_XExtent>8</Custom_Hard_XExtent><Scale_Factor>3</Scale_Factor></GroundInfantry>
</Units>`;
const texts = {
  'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
  'Data/XML/GameConstants.xml': '<GameConstants></GameConstants>',
  'Data/XML/Factions.xml': '<Factions><Faction Name="Empire"/><Faction Name="Rebel"/></Factions>',
  'Data/XML/Units.xml': UNITS
};
for (const [path, text] of Object.entries(texts))
  files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
await loadGameData();

const KINDS = [1, 1, 1, 1, 1, 1, 2, 64, 128, 3];
const way = points => (points ? points.map(point => encodeAll([point.x, point.y])) : null);

const cases = [];
const tally = { worlds: 0, routes: 0, found: 0, waiting: 0, rerouted: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const size = random.whole(0, 20);
  const terrain = { size, heights: new Float32Array(size * size), layerIndex: new Uint8Array(size * size),
    layers: [{ texture: 'grass.dds', kind: 0 }], water: null, passability: Array.from({ length: size * size }, () => random.pick(KINDS)) };
  const world = new land.LandWorld({ terrain }, null, { factions: ['Empire', 'Rebel'] });
  const closed = [];
  for (let cell = 0; cell < size * size; cell++)
    if (random.chance(0.15)) {
      world.open[cell] = 0;
      closed.push(cell);
    }
  const moves = random.chance(0.5) ? [['INFANTRY', random.pick([1, 193, 65])], ['TRACKED', random.pick([1, 65, 3])], ['HOVER', 5]] : null;
  if (moves) world.tables = { moves: new Map(moves) };
  const needs = [1, 2, world.needOf('Hover', 1), world.needOf('Hover', 2)];
  const place = () => (random.chance(0.05) ? random.pick([-60, size * 20 + 60, 0]) : random.number(-10, size * 20 + 10));
  const units = Array.from({ length: random.whole(0, 6) }, () => {
    const type = random.pick(['Small', 'Wide', 'Scaled']), foot = random.chance(0.5);
    const fields = { x: place(), y: place(), need: random.pick(needs), foot, body: random.pick([5.5, 12, 20]),
      flies: random.chance(0.1), dead: random.chance(0.1), hitRadius: 4,
      path: Array.from({ length: random.pick([0, 0, 1, 2, 3]) }, () => ({ x: place(), y: place() })) };
    world.units.push(land.landUnit({ type: db.type(type), unitName: '', side: 0, ...fields }));
    return { type, ...fields, x: encode(fields.x), y: encode(fields.y), path: way(fields.path) };
  });
  const state = () => ({ units: world.units.map(unit => [encode(unit.x), encode(unit.y), way(unit.path)]),
    waiting: [...(world.toRepath || [])].map(unit => world.units.indexOf(unit) + 1) });
  const steps = [];
  for (let count = random.whole(1, 8); count > 0; count--) {
    const kind = random.pick(['route', 'reaches', 'goal', 'zone', 'start', 'change', 'change', 'whole', 'some']);
    const need = random.pick(needs), from = [place(), place()], to = [place(), place()];
    const step = { kind, need, from: encodeAll(from), to: encodeAll(to) };
    if (kind === 'route') {
      step.clearance = random.pick([0, 0, 10, 25]);
      step.way = way(world.route(...from, ...to, need, { clearance: step.clearance }));
      tally.routes++;
      tally.found += !!step.way;
    } else if (kind === 'reaches') step.reaches = world.reaches(...from, ...to, need);
    else if (kind === 'goal') {
      const goal = world.moveGoal({ x: from[0], y: from[1] }, ...to, need);
      step.goal = goal && encodeAll([goal.x, goal.y]);
    } else if (kind === 'zone') step.same = world.sameZone(...from, ...to, need);
    else if (kind === 'start') {
      step.radius = random.pick([0, 10, 30]);
      const start = world.moveStart({ x: from[0], y: from[1] }, ...to, need, step.radius);
      step.start = encodeAll([start.x, start.y]);
    } else if (kind === 'change') {
      const centre = random.whole(0, Math.max(0, size * size - 1)), cells = [];
      for (let left = random.whole(0, 6); left > 0 && size; left--)
        cells.push(Math.min(size * size - 1, Math.max(0, centre + random.whole(-1, 1) + size * random.whole(-1, 1))));
      step.cells = cells;
      step.bits = random.pick([4, 2, 64]);
      world.occupy(cells, cells, step.bits);
      if (cells.length) world.groundChanged(cells);
      world.reroute(cells);
      tally.rerouted++;
    } else if (kind === 'whole') world.reroute(null);
    else world.repathSome();
    Object.assign(step, state());
    tally.waiting += step.waiting.length;
    steps.push(step);
  }
  tally.worlds++;
  cases.push({ size, passability: terrain.passability, closed, moves, units, steps });
}

write(given, cases, tally);
