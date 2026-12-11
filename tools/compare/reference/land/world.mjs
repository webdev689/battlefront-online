// The land world as the reference's own `LandWorld` constructor makes it (`land.js`), on random databases read by its
// `loadGameData` and random terrains: two to five factions named in any case, some not in the database, with unit-cap
// tables written every way (split at commas and at the letter s, as the reference splits them), teams given or not,
// credits and a cap; terrains whose layers have textures or not, with passability or not, of every kind of ground, and
// water drawn or not. Then each side's team takes types it owns, and `missingFor` is asked of every type for every
// side; and squads are made (`LandSquad`, numbered by the module's count, reset as a battle resets it) and given
// members (`landUnit`), whose totals are compared: health, most health, its share, shields, hit radius, range, place
// and hero type.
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

const FACTIONS = ['Empire', 'Rebel', 'Underworld', 'Hutts'];
const NAMES = ['U0', 'U1', 'U2', 'U3', 'U4', 'U5'];
const CAPS = ['2, 20, 4, 16', '1,10,2,20,8,40', '4 16', '2s30s6s12', ' 3 , 12 , 1 , 30 ', '2, x, 5, 9', '7, 5, 2, 15',
  '2,10', '', '1e1,4,0,8', '3,3,3,6'];
const KINDS = [1, 1, 1, 2, 4, 8, 16, 32, 33, 64, 128, 256, 3, 0, 65537, 2 ** 31 + 1];
const maybe = (tag, values, chance = 0.5) => (random.chance(chance) ? `<${tag}>${random.pick(values)}</${tag}>` : '');

const unitsFile = () => `<Units>${NAMES.map(name => `<GroundInfantry Name="${name}">` +
  maybe('Tactical_Build_Prerequisites', ['U0', 'U1, U2', 'Missing, U3', 'U4 U5 U0'], 0.5) + '</GroundInfantry>').join('')}</Units>`;
const factionsFile = () => `<Factions>${FACTIONS.filter(() => random.chance(0.85)).map(name => `<Faction Name="${name}">` +
  maybe('Land_Skirmish_Unit_Cap_By_Player_Count', CAPS, 0.7) + '</Faction>').join('')}</Factions>`;

function terrainOf() {
  const size = random.whole(0, 7);
  const layers = Array.from({ length: random.whole(0, 4) }, () => ({ texture: random.pick(['grass.dds', 'rock.tga', '']), kind: 0 }));
  const cells = size * size;
  return {
    size,
    heights: Float32Array.from({ length: cells }, () => random.number(-10, 30)),
    layerIndex: Uint8Array.from({ length: cells }, () => random.whole(0, layers.length)),
    layers,
    water: random.chance(0.5) ? { mode: random.pick([0, 1, 1, 2]), on: false, level: random.number(-10, 30) } : null,
    passability: random.chance(0.6) ? Array.from({ length: cells }, () => random.pick(KINDS)) : null
  };
}

const NUMBERS = [0, -0, 5, 12.5, 100, NaN, -3];
const cases = [];
const tally = { worlds: 0, sides: 0, capped: 0, wet: 0, missing: 0, squads: 0, members: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': '<GameConstants></GameConstants>',
    'Data/XML/Factions.xml': factionsFile(),
    'Data/XML/Units.xml': unitsFile()
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  land.resetLandIds();
  const terrain = terrainOf();
  if (terrain.water) terrain.water.on = terrain.water.mode === 1;
  const factions = Array.from({ length: random.whole(2, 5) }, () => random.pick([...FACTIONS, 'empire', 'Nobody']));
  const teams = random.chance(0.4) ? factions.map(() => random.whole(0, 2)) : null;
  const setup = { factions, teams, credits: random.pick([6000, 0, 1500.5]), popCap: random.pick([0, 20]) };
  const world = new land.LandWorld({ terrain }, null, setup);
  const owns = [];
  for (let count = random.whole(0, 4); count > 0; count--) {
    const side = random.whole(0, world.team.length - 1), name = random.pick(NAMES);
    world.owned[side].add(name);
    owns.push([side, name]);
  }
  const missing = factions.map((_, side) => NAMES.map(name => land.missingFor(world, side, db.type(name)).map(type => type.name)));
  const squads = Array.from({ length: random.whole(0, 4) }, () => {
    const type = db.type(random.pick(NAMES)), side = random.whole(0, factions.length);
    const squad = new land.LandSquad(world, type, side, random.chance(0.2) ? { full: random.pick(NUMBERS) } : {});
    if (random.chance(0.2)) squad.forming = true;
    if (random.chance(0.2)) squad.scriptPosition = { x: random.pick(NUMBERS), y: 4, z: random.pick(NUMBERS) };
    const members = Array.from({ length: random.whole(0, 4) }, () => {
      const unit = land.landUnit({ type: db.type(random.pick(NAMES)), unitName: '', side, squad,
        x: random.number(0, 100), y: random.number(0, 100), z: random.pick(NUMBERS),
        health: random.pick(NUMBERS), maxHealth: random.pick(NUMBERS), shield: random.pick(NUMBERS),
        maxShield: random.pick(NUMBERS), hitRadius: random.pick([...NUMBERS, undefined]),
        range: random.pick([...NUMBERS, undefined]) });
      squad.members.push(unit);
      return { type: unit.type.name, x: encode(unit.x), y: encode(unit.y), z: encode(unit.z), health: encode(unit.health),
        maxHealth: encode(unit.maxHealth), shield: encode(unit.shield), maxShield: encode(unit.maxShield),
        hitRadius: encode(unit.hitRadius), range: unit.baseRange === undefined ? null : encode(unit.baseRange) };
    });
    tally.squads++;
    tally.members += members.length;
    return { type: squad.type.name, side, id: squad.id, full: encode(squad.full), forming: !!squad.forming,
      scriptPosition: squad.scriptPosition ? encodeAll([squad.scriptPosition.x, squad.scriptPosition.y, squad.scriptPosition.z]) : null,
      members, dead: squad.dead, health: encode(squad.health), maxHealth: encode(squad.maxHealth),
      share: encode(squad.healthFrac), shield: encode(squad.shield), maxShield: encode(squad.maxShield),
      hitRadius: encode(squad.hitRadius), maxRange: encode(squad.maxRange), place: encodeAll([squad.x, squad.y, squad.z]),
      heroType: squad.heroType.name };
  });
  tally.worlds++;
  tally.sides += factions.length;
  tally.capped += world.popLimits.filter(limit => limit !== 10).length;
  tally.wet += world.wet.reduce((sum, wet) => sum + wet, 0);
  tally.missing += missing.flat().filter(list => list.length).length;
  cases.push({ files: texts, terrain: { size: terrain.size, heights: encodeAll([...terrain.heights]), layerIndex: [...terrain.layerIndex],
    textures: terrain.layers.map(layer => layer.texture), water: terrain.water && encodeAll([terrain.water.mode, terrain.water.level]),
    passability: terrain.passability }, setup, owns, world: {
    team: world.team, owned: world.team.map((_, side) => world.team.map((_, other) => world.owned[side] === world.owned[other])),
    credits: world.credits.map(encode), wild: world.wild, popLimits: world.popLimits.map(encode), kind: [...world.kind],
    open: [...world.open], wet: [...world.wet], baseKind: [...world.baseKind], popOverride: world.popOverride },
  missing, squads });
}

write(given, cases, tally);
