// The ground's height through the reference's own `heightAt` (`terrain.js`) and its craters through `craterFor`,
// `digGrid` and `addCrater` (`terraindig.js`): random terrains of every size, none and one point among them, heights odd
// now and then; pad and rock tops on grids of their own, cells of none and odd ones; heights asked for inside, on the
// edges, off the grid, far enough off that a place wraps as a 32-bit whole number, and at places not numbers, first
// with no craters, then after random craters of every size and depth, odd ones among them. Each crater's touched box
// and the dig grid's changed points are written, and the craters' sizes `craterFor` gives for random blasts.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, encodeAll, loadChanged, options, useLibm, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
useLibm(given.libm);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const three = ["from 'three'", `from '${url('../vendor/three/build/three.module.js')}'`];
const absolute = file => [`from '${file}'`, `from '${url(file.slice(3))}'`];
const [{ heightAt }, { craterFor, digGrid, addCrater }] = await loadChanged(given, 'land-ground', [
  ['public/js/game/terrain.js', [three, ...['../model.js', '../dds.js', '../gfx.js', '../d3d9/material.js'].map(absolute)]],
  ['public/js/game/terraindig.js', [three]]]);

const ODD = [NaN, Infinity, -Infinity, -0, 1e30, -1e30];
const height = () => (random.chance(0.03) ? random.pick(ODD) : random.number(-60, 120));
function tops() {
  const cell = random.pick([10, 8, 3.5, 20, 0.5]);
  const width = random.pick([0, 1, 3, 12, 40]);
  const a = new Float32Array(width * width).fill(-Infinity);
  for (let index = 0; index < a.length; index++) if (random.chance(0.4)) a[index] = height();
  return { cell, w: width, a };
}
const written = layer => layer && { cell: encode(layer.cell), w: layer.w, a: encodeAll([...layer.a]) };

function place(side) {
  return random.pick([
    () => random.number(-30, side + 30),
    () => random.number(0, side),
    () => random.pick([0, -0, side, side - 0.001, side + 20, -20, 19.999, 20]),
    () => random.pick([NaN, Infinity, -Infinity, 1e12, -1e12, 4.3e10, 2 ** 31 * 20, 2 ** 32 * 20 + 7]),
    () => Math.round(random.number(0, side / 4)) * 4
  ])();
}

const cases = [];
const tally = { terrains: 0, pads: 0, rocks: 0, heights: 0, craters: 0, dug: 0, sizes: 0, notNumbers: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const size = random.pick([0, 1, 2, 3, 4, 5, 6, 6, 9, 9, 12, 12]);
  const heights = Float32Array.from({ length: size * size }, height);
  const terrain = { size, heights };
  if (random.chance(0.3)) terrain.padTop = tops();
  if (random.chance(0.3)) terrain.rockTop = tops();
  const side = Math.max(0, size - 1) * 20;
  const ask = () => Array.from({ length: random.whole(1, 12) }, () => {
    const x = place(side), y = place(side), found = heightAt(terrain, x, y);
    tally.heights++;
    if (Number.isNaN(found)) tally.notNumbers++;
    return encodeAll([x, y, found]);
  });
  const before = ask();
  const craters = [];
  if (size > 0 && random.chance(0.7)) {
    if (random.chance(0.2)) digGrid(terrain);
    for (let count = random.whole(0, 5); count > 0; count--) {
      const x = place(side), y = place(side);
      // Radii of 20 and 40 put grid points 1.4 radii off a crater on the grid: just past its rim's reach.
      const radius = random.chance(0.05) ? random.pick(ODD) : random.chance(0.2) ? random.pick([20, 40, 5])
        : random.pick([0, 1, 4, 5, 10, 18, 30]) * random.number(0.5, 1.5);
      const depth = random.chance(0.05) ? random.pick(ODD) : random.number(0, 14);
      craters.push(encodeAll([x, y, radius, depth, ...addCrater(terrain, x, y, radius, depth)]));
      tally.craters++;
    }
  }
  const dig = terrain.dig && {
    cell: encode(terrain.dig.cell), m: terrain.dig.m,
    changed: [...terrain.dig.a].flatMap((value, index) => (Object.is(value, 0) ? [] : [[index, encode(value)]]))
  };
  if (dig) tally.dug += dig.changed.length;
  const after = ask();
  const sizes = Array.from({ length: random.whole(0, 4) }, () => {
    // The blast whose laser crater is a depth of 1 exactly, the least kept.
    const blast = random.chance(0.1) ? random.pick([...ODD, 8 / 0.7 / 0.42]) : random.number(-5, 160);
    const kind = random.pick(['laser', 'blast']);
    tally.sizes++;
    const crater = craterFor(blast, kind);
    return [encode(blast), kind, crater && encodeAll(crater)];
  });
  tally.terrains++;
  if (terrain.padTop) tally.pads++;
  if (terrain.rockTop) tally.rocks++;
  cases.push({ size, heights: encodeAll([...heights]), pad: written(terrain.padTop), rock: written(terrain.rockTop), before,
    craters, dig, after, sizes });
}

write(given, cases, tally);
