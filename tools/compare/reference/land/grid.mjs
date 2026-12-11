// The land world's ground as it changes, by the reference's own `LandWorld` (`land.js`): random grounds with movement
// classes in the tables or none, then random changes in turn, each as the reference's own callers make them: cells
// occupied with kinds of ground and the ground changed (`occupy`, `groundChanged`), owners leaving (`vacate`), shields'
// domes put up and taken down (`shieldCover`), cells closed and opened again (as wrecks do); between them the rooms,
// openness and kinds kept, whether places are open and straight lines clear (`clear`), and the nearest open cells.
// What the reference keeps it mends round the cells that changed (`mendGround`); the port works it out again.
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
const { loadGameData } = await import(url('gamedata.js'));
const land = await import(url('game/land.js'));
const texts = {
  'Data/XML/GameObjectFiles.xml': '<Files></Files>',
  'Data/XML/GameConstants.xml': '<GameConstants></GameConstants>',
  'Data/XML/Factions.xml': '<Factions><Faction Name="Empire"/><Faction Name="Rebel"/></Factions>'
};
for (const [path, text] of Object.entries(texts))
  files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
await loadGameData();

const KINDS = [1, 1, 1, 1, 1, 2, 64, 128, 3];
const BITS = [2, 4, 8, 16, 64, 128, 256, 4 | 64];
const PASSES = ['Shield', 'Obstacle | Steep', 'infantryonly', 'Nothing', '', 'Rebel_Wall, Water'];
const NEEDS = [1, 2, 5, 6];

const cases = [];
const tally = { worlds: 0, changes: 0, clearLines: 0, open: 0, covered: 0 };
for (let made = 0; made < Number(given.count); made++) {
  // now and then a ground wide enough for openness to reach its cap
  const size = random.chance(0.05) ? random.whole(50, 60) : random.whole(0, 30);
  const terrain = { size, heights: new Float32Array(size * size), layerIndex: new Uint8Array(size * size),
    layers: [{ texture: 'grass.dds', kind: 0 }], water: null, passability: Array.from({ length: size * size }, () => random.pick(KINDS)) };
  const world = new land.LandWorld({ terrain }, null, { factions: ['Empire', 'Rebel'] });
  const moves = random.chance(0.5) ? [['INFANTRY', random.pick([1, 193, 65])], ['TRACKED', random.pick([1, 65, 3])], ['HOVER', 5]] : null;
  if (moves) world.tables = { moves: new Map(moves) };
  const needs = [...NEEDS, world.needOf('Hover', 1), world.needOf('Hover', 2)];
  const cellsNear = () => {
    const centre = random.whole(0, Math.max(0, size * size - 1)), cells = [];
    for (let count = random.whole(0, 8); count > 0; count--)
      cells.push(Math.min(size * size - 1, Math.max(0, centre + random.whole(-2, 2) + size * random.whole(-2, 2))));
    return size ? cells : [];
  };
  const owners = [], shields = [], closed = [];
  const place = () => (random.chance(0.05) ? random.pick([NaN, -50, size * 20 + 50]) : random.number(-20, size * 20 + 20));
  const changes = [];
  for (let step = random.whole(1, 12); step > 0; step--) {
    const what = random.whole(0, 4);
    let change;
    if (what === 0 || (what === 1 && !owners.length)) {
      const cells = cellsNear(), bits = random.pick(BITS), owner = { cells, id: changes.length + 1 };
      world.occupy(cells, cells, bits);
      if (cells.length) world.groundChanged(cells);
      owners.push(owner);
      change = { kind: 'occupy', owner: owner.id, cells, bits };
    } else if (what === 1) {
      const owner = owners.splice(random.whole(0, owners.length - 1), 1)[0];
      world.vacate(owner.cells);
      change = { kind: 'vacate', owner: owner.id, cells: owner.cells };
    } else if (what === 2) {
      let shield = shields.length && random.chance(0.6) ? random.pick(shields) : null;
      if (!shield) {
        const pass = random.pick(PASSES);
        // some domes centred on a cell's corner, whose edge falls on other corners
        const corner = random.chance(0.3), at = () => (corner ? 20 * random.whole(0, size) : place());
        shield = { id: changes.length + 1, pass, x: at(), y: at(), dome: { r: random.pick([0, 15, 20, 30, 40, 55.5, 100]) },
          type: { str: () => pass } };
        shields.push(shield);
      }
      const on = random.chance(0.6);
      world.shieldCover(shield, on);
      tally.covered += shield.dome.cover ? shield.dome.cover.length : 0;
      change = { kind: 'shield', shield: shield.id, pass: shield.pass, x: encode(shield.x), y: encode(shield.y), r: shield.dome.r, on };
    } else if (what === 3) {
      const cells = cellsNear().filter(cell => world.open[cell]);
      for (const cell of cells) world.open[cell] = 0;
      if (cells.length) world.groundChanged(cells);
      closed.push(cells);
      change = { kind: 'close', cells };
    } else {
      const cells = closed.length ? closed.splice(random.whole(0, closed.length - 1), 1)[0] : [];
      for (const cell of cells) world.open[cell] = 1;
      world.groundChanged(cells);
      change = { kind: 'open', cells };
    }
    const need = random.pick(needs), wide = random.whole(0, 3);
    const room = world.rooms(need);
    change.need = need;
    change.wide = wide;
    change.kinds = [...world.kind];
    change.rooms = [...room];
    change.openness = [...world.openness(room, wide)];
    change.lines = Array.from({ length: random.whole(0, 5) }, () => {
      const line = [place(), place(), place(), place()];
      const clear = world.clear(...line, need);
      tally.clearLines += clear;
      return { line: line.map(encode), clear };
    });
    change.places = Array.from({ length: random.whole(0, 4) }, () => {
      const x = place(), y = place();
      const open = world.isOpen(x, y, need), found = world.nearestOpen(x, y, need);
      tally.open += open;
      return { x: encode(x), y: encode(y), open, found: found && encodeAll([found.x, found.y]) };
    });
    changes.push(change);
  }
  tally.worlds++;
  tally.changes += changes.length;
  cases.push({ size, passability: terrain.passability, moves, changes });
}

write(given, cases, tally);
