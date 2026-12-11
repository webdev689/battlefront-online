// The surface under a place through the reference's own `surfaceAt`, and what it does to a unit through
// `surfaceEffect` (`landsurface.js`): random terrains of every size, none among them, their layers of every kind, past
// the surfaces' names and past 31 bits, each point's layer one of them or past them, water of every mode or none at
// random levels; places inside, on the edges, off the grid and not numbers. Random surface tables of groups and kinds
// whose values are 0, -0 and not; a type's groups in any case, some not in the tables and some twice, on every surface
// number and some past them.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, encodeAll, loadChanged, options, useLibm, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
useLibm(given.libm);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const three = ["from 'three'", `from '${url('../vendor/three/build/three.module.js')}'`];
const absolute = file => [`from '${file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file.slice(2))}'`];
const [, { surfaceAt, surfaceEffect }] = await loadChanged(given, 'land-surfaces', [
  ['public/js/game/terrain.js', [three, ...['../model.js', '../dds.js', '../gfx.js', '../d3d9/material.js'].map(absolute)]],
  ['public/js/game/landsurface.js', ['../gamedata.js', './combatmods.js'].map(absolute)]]);

const KINDS = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 13, 14, 15, 16, 17, 30, 2 ** 31 + 5, 2 ** 32 - 1];
function place(side) {
  return random.pick([
    () => random.number(-30, side + 30),
    () => random.pick([0, 0, -0, side, side + 9.999, 10, 9.999, -10.5, -9.5, NaN, Infinity, -Infinity, 1e12])
  ])();
}

const NAMES = ['default', 'grass', 'dirt', 'snow', 'water', 'concrete', 'mud', 'ice', 'lava', '', 'good_ground',
  'high_ground', 'slow_ground', 'damage_ground', 'infantry_ground', 'rock'];
const GROUPS = ['TANK', 'INFANTRY', 'HOVER', 'É', 'SS', 'X'];
const value = () => random.pick([0, 0, -0, 1, -0.5, 0.25, 3, 7.5, -2]);
function surfaceTable() {
  return GROUPS.filter(() => random.chance(0.7)).map(group => [group, NAMES.filter(() => random.chance(0.6)).map(name =>
    [name, { speed: value(), defense: value(), dealt: value(), sight: value(), range: value(), damage: value(), delay: value(),
      icon: '' }])]);
}
const groupsOf = () => Array.from({ length: random.whole(0, 4) }, () =>
  random.pick([...GROUPS, 'tank', 'Infantry', 'é', 'ß', 'none']));

const cases = [];
const tally = { terrains: 0, watered: 0, places: 0, underWater: 0, effects: 0, mods: 0, burning: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const size = random.pick([0, 1, 2, 3, 5, 8]);
  const layers = Array.from({ length: random.whole(0, 5) }, () => ({ kind: random.pick(KINDS) }));
  const terrain = {
    size,
    heights: Float32Array.from({ length: size * size }, () => random.number(-20, 40)),
    layerIndex: Uint8Array.from({ length: size * size }, () => random.whole(0, layers.length + 1)),
    layers,
    water: random.chance(0.5) ? { mode: random.pick([0, 1, 2, 3, 4, 7]), level: random.number(-20, 40) } : null
  };
  // Water whose surface is half a unit above the first point of the grid, the ground there just not under it.
  if (terrain.water && size && random.chance(0.2)) terrain.water.level = terrain.heights[0] + 0.5;
  const side = Math.max(0, size - 1) * 20;
  const places = Array.from({ length: random.whole(1, 10) }, () => {
    const x = place(side), y = place(side), surface = surfaceAt(terrain, x, y);
    tally.places++;
    if (terrain.water && surface === [-1, 4, 8, 7][terrain.water.mode]) tally.underWater++;
    return [encode(x), encode(y), surface];
  });
  const table = surfaceTable();
  const tables = { surface: new Map(table.map(([group, kinds]) => [group, new Map(kinds)])) };
  const effects = Array.from({ length: random.whole(0, 6) }, () => {
    const groups = groupsOf();
    const surface = random.pick([-1, 0, 1, 4, 4, 8, 8, 9, 12, 12, 13, 13, 14, 14, 15, 15, 16, 17, 30]);
    const effect = surfaceEffect(tables, { list: () => groups }, surface);
    tally.effects++;
    tally.mods += effect.mods.length;
    if (effect.damage) tally.burning++;
    return { groups, surface, mods: effect.mods.map(([mod, source, amount]) => [mod, source, encode(amount)]),
      damage: encode(effect.damage), delay: encode(effect.delay) };
  });
  tally.terrains++;
  if (terrain.water) tally.watered++;
  cases.push({ size, heights: encodeAll([...terrain.heights]), layerIndex: [...terrain.layerIndex],
    kinds: layers.map(layer => layer.kind), water: terrain.water && encodeAll([terrain.water.mode, terrain.water.level]),
    places, table: table.map(([group, kinds]) => [group, kinds.map(([name, kind]) => [name,
      encodeAll([kind.speed, kind.defense, kind.dealt, kind.sight, kind.range, kind.damage, kind.delay])])]), effects });
}

write(given, cases, tally);
