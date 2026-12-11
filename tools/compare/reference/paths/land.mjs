// The land map's paths through the reference's own `LandPaths` (`landpath.js`): random grids of two to 48 cells a side,
// their cells of every kind of ground and blocks of them, some shut, with a play area or none; then random asks as the
// world makes them, with the masks units walk by: routes with and without room asked and danger kept from, whether a
// route reaches, goals brought into a unit's zone, the nearest cell a unit may stand on, straight lines, ways
// requested as the world places units, rectangles and zones. Between asks the ground changes, now and then without its
// count changing, so the grid filed before is kept. Places are inside the grid, on its cells' edges, off it, far off
// and not numbers.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, loadChanged, options, useLibm, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
useLibm(given.libm);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const three = ["from 'three'", `from '${url('../vendor/three/build/three.module.js')}'`];
const absolute = file => [`from '${file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file.slice(2))}'`];
const [, { LandPaths }] = await loadChanged(given, 'paths-land', [
  ['public/js/game/terrain.js', [three, ...['../model.js', '../dds.js', '../gfx.js', '../d3d9/material.js'].map(absolute)]],
  ['public/js/game/landpath.js', [absolute('./landtables.js')]]]);

const KINDS = [1, 1, 1, 1, 1, 1, 2, 4, 8, 16, 32, 33, 64, 65, 128, 129, 256, 0, 3];
const MASKS = [65, 193, 195, 97, 33, 1, 3, 255, 511, 0];
const point = (x, y) => ({ x, y });
const written = way => way && way.map(p => [encode(p.x), encode(p.y)]);

function groundOf(size) {
  const kind = Uint16Array.from({ length: size * size }, () => (random.chance(0.8) ? 1 : random.pick(KINDS)));
  for (let blocks = random.whole(0, 4); blocks > 0; blocks--) {
    const value = random.pick(KINDS), x0 = random.whole(0, size - 1), y0 = random.whole(0, size - 1);
    const w = random.whole(1, Math.ceil(size / 2)), h = random.whole(1, Math.ceil(size / 2));
    for (let y = y0; y < Math.min(size, y0 + h); y++) for (let x = x0; x < Math.min(size, x0 + w); x++) kind[y * size + x] = value;
  }
  const open = Uint8Array.from({ length: size * size }, () => (random.chance(0.93) ? 1 : 0));
  const side = (size - 1) * 20;
  // A play area whose corners cross throws in the reference (a grid of fewer than no cells), so none is made.
  const play = {
    playMin: [random.pick([0, 20, 35, 60, -20]), random.pick([0, 20, 41, -40])],
    playMax: [side - random.pick([0, 20, 35, 60]), side - random.pick([0, 20, 47, 80])]
  };
  const crossed = play.playMax[0] - play.playMin[0] + 5 < 0 || play.playMax[1] - play.playMin[1] + 5 < 0;
  const map = random.chance(0.6) || crossed ? {} : play;
  return { n: size, kind, open, map, groundVer: 0 };
}

function placeOf(side) {
  return random.pick([
    () => random.number(-10, side + 10),
    () => random.number(-10, side + 10),
    () => Math.round(random.number(0, side / 20)) * 20,
    () => Math.round(random.number(0, side / 10)) * 10,
    () => random.pick([-60, side + 60, 1e9, -1e9, NaN, Infinity])
  ])();
}

// Danger as a few round sources, each a level within its reach.
function dangerOf(side) {
  const sources = Array.from({ length: random.whole(1, 3) }, () =>
    [random.number(0, side), random.number(0, side), random.number(10, 120), random.pick([1, 3, 8, 20])]);
  const at = (x, y) => sources.reduce((sum, [cx, cy, reach, level]) =>
    sum + ((x - cx) * (x - cx) + (y - cy) * (y - cy) < reach * reach ? level : 0), 0);
  return { danger: { at, threshold: random.pick([0, 1, 3, 5]), weight: random.pick([1, 0.5, 0.2]) }, sources };
}

const cases = [];
const tally = { grids: 0, asks: 0, routes: 0, found: 0, longest: 0, reaches: 0, reached: 0, goals: 0, lines: 0, open: 0,
  requests: 0, changes: 0, stale: 0, roomy: 0, wary: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const world = groundOf(random.chance(0.5) ? random.whole(2, 16) : random.whole(16, 48));
  const side = (world.n - 1) * 20;
  const paths = new LandPaths(world);
  const start = { n: world.n, kind: [...world.kind], open: [...world.open], map: world.map };
  const asks = [];
  for (let count = random.whole(1, 14); count > 0; count--) {
    const mask = random.pick(MASKS);
    const a = point(placeOf(side), placeOf(side));
    // Now and then the second place near the first, so that lines and short routes are open.
    const b = random.chance(0.3) && Number.isFinite(a.x) && Number.isFinite(a.y)
      ? point(a.x + random.number(-80, 80), a.y + random.number(-80, 80)) : point(placeOf(side), placeOf(side));
    const ask = { mask, a: [encode(a.x), encode(a.y)], b: [encode(b.x), encode(b.y)] };
    const kind = random.pick(['route', 'route', 'route', 'reaches', 'goal', 'nearest', 'line', 'request', 'zones', 'change']);
    ask.kind = kind;
    tally.asks++;
    if (kind === 'route') {
      const clearance = random.pick([0, 0, 0, 10, 25, 40, 60]);
      const danger = random.chance(0.25) ? dangerOf(side) : null;
      const way = paths.route(a.x, a.y, b.x, b.y, mask, clearance, danger && { danger: danger.danger });
      Object.assign(ask, { clearance, sources: danger && danger.sources, threshold: danger?.danger.threshold,
        weight: danger?.danger.weight, way: written(way) });
      tally.routes++;
      if (way) tally.found++;
      tally.longest = Math.max(tally.longest, way ? way.length : 0);
      if (way && clearance > 20) tally.roomy++;
      if (way && danger) tally.wary++;
    } else if (kind === 'reaches') {
      const danger = random.chance(0.25) ? dangerOf(side) : null;
      const reached = paths.reaches(a.x, a.y, b.x, b.y, mask, danger && { danger: danger.danger });
      Object.assign(ask, { sources: danger && danger.sources, threshold: danger?.danger.threshold,
        weight: danger?.danger.weight, reached });
      tally.reaches++;
      if (reached) tally.reached++;
    } else if (kind === 'goal') {
      const goal = paths.zoneGoal(a.x, a.y, b.x, b.y, mask);
      ask.goal = goal && [encode(goal.x), encode(goal.y)];
      tally.goals++;
    } else if (kind === 'nearest') {
      paths.sync();
      paths.mask = mask;
      const near = paths.nearestCell(a.x, a.y);
      ask.near = near && [encode(near.x), encode(near.y)];
    } else if (kind === 'line') {
      paths.sync();
      paths.mask = mask;
      ask.open = paths.line(a, b);
      tally.lines++;
      if (ask.open) tally.open++;
    } else if (kind === 'request') {
      paths.sync();
      paths.mask = mask;
      ask.smooth = random.chance();
      ask.placed = paths.rectOf(a.x, a.y) >= 0 && paths.rectOf(b.x, b.y) >= 0;
      if (ask.placed) ask.way = written(paths.request(a, b, 0, ask.smooth));
      tally.requests++;
    } else if (kind === 'zones') {
      paths.sync();
      ask.zones = [...paths.zones(mask)];
      ask.rect = paths.rectOf(a.x, a.y);
      paths.mask = mask;
      const cell = v => Math.trunc((v + 10) / 20);
      ask.zone = paths.zoneAt(cell(a.x), cell(a.y), mask);
    } else {
      const cells = [];
      for (let changes = random.whole(1, 6); changes > 0; changes--) {
        const cell = random.whole(0, world.n * world.n - 1), value = random.pick(KINDS), open = random.chance(0.8) ? 1 : 0;
        world.kind[cell] = value;
        world.open[cell] = open;
        cells.push([cell, value, open]);
      }
      ask.cells = cells;
      ask.counted = random.chance(0.8);
      if (ask.counted) world.groundVer++;
      else tally.stale++;
      tally.changes++;
    }
    asks.push(ask);
  }
  tally.grids++;
  cases.push({ ground: start, asks });
}

write(given, cases, tally);
