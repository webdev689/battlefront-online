// What each team and the local player see, by the reference's own `LandWorld` (`land.js`): random databases of reveal
// ranges and behaviours the fog hides or not, random fog cells and regrow times, sides on teams, hilly ground with a
// play area or none, and units of every side placed on and off it, some dead, flying, cloaked or structures, with
// points held or not, pings and script reveals. Then, in turn, time passes, units move and fire on each other
// (`firedOn`), the teams look about (`teamSight`), every side's sight of every unit is asked (`sightOf`), and one
// side's view is worked out (`updateSight`, `markViewCells`, `viewFogged`). After each, what each unit holds of sight,
// the view and the fog's cells are compared.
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

const TYPES = ['T0', 'T1', 'T2', 'T3', 'T4'];
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? `<${tag}>${random.pick(values)}</${tag}>` : '');
const unitsFile = () =>
  '<Units>' +
  TYPES.map(name => `<GroundInfantry Name="${name}">` +
    maybe('Land_FOW_Reveal_Range', ['150', '60', '300', '0', 'x', '1500', '-20', '90.5']) +
    maybe('LandBehavior', ['HIDE_WHEN_FOGGED', 'Team', 'STEAM', 'hide_when_fogged, Selectable', 'TEAMS', 'X_TEAM', '']) +
    maybe('Behavior', ['TEAM', 'SELECTABLE', 'Hide_When_Fogged_2', '']) + '</GroundInfantry>').join('') +
  '</Units>';
const constantsFile = () =>
  '<GameConstants>' + maybe('DesiredLandFOWCellSize', ['15', '10', '32.5', 'x', '7']) +
  maybe('LandFOWRegrowTime', ['6', '2', '0.5', 'x', '0', '12']) + '</GameConstants>';
const FACTIONS = ['Empire', 'Rebel', 'Underworld', 'Pirates'];
const TEAMS = [null, [0, 1], [0, 0, 1], [0, 1, 1, 0], [1, 0, 2], [0, 0]];

const cases = [];
const tally = { worlds: 0, steps: 0, seen: 0, sighted: 0, fogged: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': '<Factions><Faction Name="Empire"/><Faction Name="Rebel"/></Factions>',
    'Data/XML/Units.xml': unitsFile()
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  await loadGameData();

  const teams = random.pick(TEAMS);
  const factions = FACTIONS.slice(0, teams ? Math.max(2, teams.length - random.whole(0, 1)) : random.whole(2, 4));
  const size = random.whole(0, 12);
  const hill = random.pick([0, 20, 80, 300]);
  const heights = Float32Array.from({ length: size * size }, () => (random.chance(0.1) ? hill * 3 : random.number(0, hill)));
  const terrain = { size, heights, layerIndex: new Uint8Array(size * size), layers: [{ texture: 'grass.dds', kind: 0 }],
    water: null, passability: null };
  const span = size * 20;
  // a play area whose least corner is past its most leaves the reference no grid of fog cells to make
  const least = [random.pick([0, 20, -15]), random.pick([0, 20, 7])];
  const area = random.chance(0.85)
    ? { playMin: least, playMax: [Math.max(least[0], span - random.pick([0, 20])), Math.max(least[1], span + random.pick([0, 33]))] }
    : null;
  const world = new land.LandWorld({ terrain, ...(area || {}) }, null, { factions, teams });
  world.fowOn = random.chance(0.85);
  const sides = factions.length;
  const place = () => (random.chance(0.05) ? random.pick([-300, span + 300, NaN]) : random.number(-40, span + 40));
  const units = Array.from({ length: random.whole(0, 10) }, () => {
    const fields = { x: place(), y: place(), z: random.chance(0.02) ? 2e5 : random.number(0, 60), aimZ: random.pick([0, 6, 12, 30]),
      side: random.pick([...Array.from({ length: sides }, (_, side) => side), -1, sides]), dead: random.chance(0.1),
      flies: random.chance(0.15), structure: random.chance(0.15), cloaked: random.chance(0.1), hitRadius: 4 };
    const unit = land.landUnit({ type: db.type(random.pick(TYPES)), unitName: '', ...fields });
    const box = random.chance(0.5) ? [[-random.number(0, 20), -random.number(0, 30), 0], [random.number(0, 20), random.number(0, 30), 5]] : null;
    const scale = random.pick([1, 2, 0.5]);
    if (box) {
      unit.inst = { radius: Math.max(box[1][0] - box[0][0], box[1][1] - box[0][1]) / 2 };
      unit.holder = { scale: { x: scale } };
    }
    world.units.push(unit);
    return { type: unit.type.name, ...fields, x: encode(fields.x), y: encode(fields.y), box, scale };
  });
  const points = [];
  for (let count = random.pick([0, 0, 1, 3]); count > 0; count--) {
    const side = random.pick([-1, ...Array.from({ length: sides }, (_, at) => at)]);
    const point = { type: random.pick(TYPES), pos: [place(), place(), random.number(0, 60)], side };
    await world.addPoint({ type: db.type(point.type), pos: point.pos }, point.side);
    points.push({ ...point, pos: encodeAll(point.pos) });
  }
  const pings = Array.from({ length: random.pick([0, 0, 1, 2]) }, () => ({ x: place(), y: place(),
    r: random.pick([50, 200, 600]), side: random.whole(-1, sides), until: random.number(0, 10) }));
  world.pings = pings.map(ping => ({ ...ping }));
  for (const ping of pings) Object.assign(ping, { x: encode(ping.x), y: encode(ping.y) });
  const reveals = Array.from({ length: random.pick([0, 0, 1, 2]) }, () => {
    const by = random.chance(0.5) ? { state: random.pick(['run', 'over']), env: random.pick(['E1', 'E2']) } : null;
    return { team: random.whole(0, 2), x: place(), y: place(), r: random.pick([100, 400, 1e6, 2e6]),
      until: random.pick([Infinity, random.number(0, 10)]), by, env: 'E1' };
  });
  world.reveals = reveals.map(reveal => ({ ...reveal, team: { id: reveal.team } }));
  for (const reveal of reveals)
    Object.assign(reveal, { x: encode(reveal.x), y: encode(reveal.y), until: encode(reveal.until),
      lapsed: !!(reveal.by && (reveal.by.state === 'over' || reveal.by.env !== reveal.env)) });
  const revealUntil = world.revealUntil.map(() => (random.chance(0.1) ? random.pick([Infinity, random.number(0, 5)]) : 0));
  world.revealUntil = revealUntil.slice();
  const viewer = random.whole(0, sides - 1);

  const steps = [];
  for (let count = random.whole(1, 8); count > 0; count--) {
    const step = { dt: random.pick([0, 0.1, 0.25, 0.3, 1, 3, 7]), moves: [], fires: [] };
    world.time += step.dt;
    for (const [at, unit] of world.units.entries())
      if (random.chance(0.3)) {
        unit.x += random.pick([0, 5, -16, 40]);
        unit.y += random.pick([0, 5, -16, 40]);
        step.moves.push([at, encode(unit.x), encode(unit.y)]);
      }
    for (let fire = random.pick([0, 0, 1, 3]); fire > 0 && world.units.length; fire--) {
      const shooter = random.whole(0, world.units.length - 1), target = random.whole(0, world.units.length - 1);
      world.firedOn(world.units[shooter], world.units[target]);
      step.fires.push([shooter, target]);
    }
    world.teamSight();
    step.sightOf = Array.from({ length: sides + 2 }, (_, at) => world.units.map(unit => world.sightOf(at - 1, unit)));
    step.view = !!area;
    if (area) {
      world.updateSight(viewer);
      const g = world.viewCells;
      const runs = [];
      for (const value of g.at) {
        const last = runs[runs.length - 1];
        if (last && Object.is(last[0], value)) last[1]++;
        else runs.push([value, 1]);
      }
      step.cells = { origin: encodeAll([g.x0, g.y0, g.w, g.h]), all: g.all, runs: runs.map(([value, n]) => [encode(value), n]) };
      step.eyes = world.eyes && world.eyes.map(encodeAll);
      step.seen = world.units.map(unit => unit.seen);
      step.asked = Array.from({ length: 10 }, () => [place(), place()]);
      step.fogged = step.asked.map(([x, y]) => world.viewFogged(x, y));
      step.asked = step.asked.map(encodeAll);
      tally.seen += step.seen.filter(Boolean).length;
      tally.fogged += step.fogged.filter(Boolean).length;
    }
    step.units = world.units.map(unit => ({
      vis: [...(unit.vis || new Map())].sort((a, b) => a[0] - b[0]).map(([team, v]) => [team, encode(v.at), encode(v.cell)]),
      spotted: (unit.spotted || []).map(s => [s.side, ...encodeAll([s.cx, s.cy, s.n, s.until])])
    }));
    step.sightAt = encode(world.sightAt || 0);
    step.reveals = world.reveals.length;
    tally.sighted += step.units.reduce((sum, unit) => sum + unit.vis.length, 0);
    tally.steps++;
    steps.push(step);
  }
  tally.worlds++;
  cases.push({ files: texts, factions, teams, size, heights: [...heights], area, fog: world.fowOn, units, points, pings, reveals,
    revealUntil: revealUntil.map(encode), viewer, steps });
}

write(given, cases, tally);
