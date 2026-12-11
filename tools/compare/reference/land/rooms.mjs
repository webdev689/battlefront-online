// The room units have on the land world's ground, by the reference's own `LandWorld` (`land.js`): random terrains of
// every kind of ground, some cells closed, with movement classes in the tables or none; then needs found for classes
// (`needOf`, the world keeping each new mask), and for each need its mask (`maskOf`), its rooms (`rooms`), whether
// places are open (`isOpen`) and the nearest open cell to places, some cells taken (`nearestOpen`); now and then on a
// wide ground almost all closed.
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

const KINDS = [1, 1, 1, 1, 2, 4, 8, 64, 65, 128, 129, 192, 256, 3, 0, 65537];
const MASKS = [1, 65, 193, 3, 7, 1 | 64 | 128 | 256, 0, 2 ** 31 + 1];
const CLASSES = ['Infantry', 'TRACKED', 'Wheeled', 'Hover', 'Flying', 'Building', 'Nothing', ''];
const NEEDS = [1, 2, 3, 0, 5, 6, 9, 10, 13];

function terrainOf(wide) {
  const size = wide ? random.whole(40, 90) : random.whole(0, 12);
  const cells = size * size;
  return {
    size,
    heights: new Float32Array(cells),
    layerIndex: new Uint8Array(cells),
    layers: [{ texture: 'grass.dds', kind: 0 }],
    water: null,
    passability: Array.from({ length: cells }, () => random.pick(KINDS))
  };
}

const place = size => random.chance(0.1) ? random.pick([NaN, -1e20, 1e20, -10.5, 10, 30]) : random.number(-60, size * 20 + 60);
const cases = [];
const tally = { worlds: 0, needs: 0, open: 0, found: 0 };
for (let made = 0; made < Number(given.count); made++) {
  // now and then a wide ground almost all closed, whose nearest open cell may be far
  const wide = random.chance(0.02);
  const terrain = terrainOf(wide);
  const world = new land.LandWorld({ terrain }, null, { factions: ['Empire', 'Rebel'] });
  const closed = [];
  for (let cell = 0; cell < world.n * world.n; cell++)
    if (random.chance(wide ? 0.9995 : 0.15)) {
      world.open[cell] = 0;
      closed.push(cell);
    }
  const moves = random.chance(0.7) ? CLASSES.filter(() => random.chance(0.6)).map(name => [name.toUpperCase(), random.pick(MASKS)]).filter(([, mask]) => mask) : null;
  if (moves) world.tables = { moves: new Map(moves) };
  const asks = Array.from({ length: random.whole(0, 6) }, () => {
    const moveClass = random.pick(CLASSES), room = random.whole(1, 2);
    return { moveClass, room, need: world.needOf(moveClass, room) };
  });
  const needs = [...new Set([...NEEDS.filter(() => random.chance(0.4)), ...asks.map(ask => ask.need)])];
  const checks = needs.map(need => {
    const places = Array.from({ length: random.whole(1, 8) }, () => {
      const x = place(world.n), y = place(world.n);
      const open = world.isOpen(x, y, need);
      tally.open += open;
      return { x: encode(x), y: encode(y), open };
    });
    const nearest = Array.from({ length: random.whole(1, 4) }, () => {
      const x = place(world.n), y = place(world.n);
      const taken = random.chance(0.5) ? Array.from({ length: random.whole(0, 6) }, () => random.whole(0, Math.max(0, world.n * world.n - 1))) : null;
      const found = world.nearestOpen(x, y, need, taken && new Set(taken));
      tally.found += !!found;
      return { x: encode(x), y: encode(y), taken, found: found && encodeAll([found.x, found.y]) };
    });
    return { need, mask: encode(world.maskOf(need)), rooms: [...world.rooms(need)], places, nearest };
  });
  tally.worlds++;
  tally.needs += needs.length;
  cases.push({ size: terrain.size, passability: terrain.passability, closed, moves, asks, masks: world.masks.map(encode), checks });
}

write(given, cases, tally);
