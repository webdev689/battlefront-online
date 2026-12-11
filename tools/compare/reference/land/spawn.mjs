// Spawning in the land world, by the reference's own `LandWorld` (`land.js`'s `spawn`): random databases of units
// and companies whose tags give a unit its speed, health, shields, range, kind, footprint, hovering, crushing, aim,
// turret ranks, wear, turning and riders, with names dealt from lists (`loadUnitNames`); random grounds, some cells
// closed, movement classes in the tables or none, and difficulty multiplying health and shields. Each world is asked
// for companies and units at places on and off the ground, facing any way, for any side, some restored from a saved
// battle's members. Every member's model is served empty, which the reference builds with a box of -1 to 1; a type
// naming no model, or one not served, makes no member. What each spawn gave back, and every unit and squad made, are
// compared. Some types have combat bonuses, which members take and carry; none has weapons, hardpoints, other abilities
// or garrisons, which come with their slices.
import { register } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, encodeAll, options, useLibm, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
useLibm(given.libm);
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
process.env.THREE_URL = url('../vendor/three/build/three.module.js');
register(new URL('./three.mjs', import.meta.url).href);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const { loadGameData } = await import(url('gamedata.js'));
const { seedSim } = await import(url('game/simrandom.js'));
const { loadUnitNames } = await import(url('game/unitnames.js'));
const land = await import(url('game/land.js'));

const UNITS = ['U0', 'U1', 'U2', 'U3', 'U4', 'U5'];
const COMPANIES = ['C0', 'C1', 'C2'];
const KINDS = [1, 1, 1, 1, 2, 4, 64, 128, 129, 3];
const maybe = (tag, values, chance = 0.4) => (random.chance(chance) ? `<${tag}>${random.pick(values)}</${tag}>` : '');
const NUMBER = ['0', '1', '2.5', '-3', '12', '40', 'x', '1e1', ''];

const unitTags = () =>
  maybe('Land_Model_Name', ['m.alo', 'm.alo', 'm.alo', 'gone.alo', ''], 0.95) +
  maybe('MovementClass', ['Infantry', 'Tracked', 'Hover', 'Flying', 'Wheeled', 'infantry_heavy', ''], 0.8) +
  maybe('CategoryMask', ['Infantry', 'Vehicle', 'Air', 'Structure', 'LandHero', 'Infantry | Air', 'air']) +
  maybe('LandBehavior', ['LOCOMOTOR', 'LAND_TEAM_INFANTRY_LOCOMOTOR, SELECTABLE', 'SQUASH', 'UNSELECTABLE', 'SELECTABLE_X', '']) +
  maybe('Behavior', ['LOCOMOTOR', 'SELECTABLE', 'selectable', '']) +
  maybe('Property_Flags', ['Crusher', 'big | crusher', 'none']) +
  maybe('Lua_Script', ['Story', '']) +
  maybe('Unique_Ground_Unit', [...UNITS, ' U1 ', 'Missing', ''], 0.15) +
  maybe('Max_Speed', NUMBER) + maybe('Max_Rate_Of_Turn', NUMBER) + maybe('Stopped_Rate_Of_Turn', NUMBER) +
  maybe('Is_Valid_Target', ['No', 'yes', 'false', '']) + maybe('Tactical_Health', NUMBER) + maybe('Shield_Points', NUMBER) +
  maybe('Armor_Type', ['Armor_Infantry', '']) + maybe('Ranged_Target_Z_Adjust', NUMBER) +
  maybe('Targeting_Max_Attack_Distance', NUMBER) + maybe('Targeting_Min_Attack_Distance', NUMBER) +
  maybe('Custom_Soft_Footprint_Radius', NUMBER) + maybe('Select_Box_Scale', NUMBER) +
  maybe('Influences_Capture_Point', ['No', 'Yes', 'maybe', '']) + maybe('Hover_Offset', NUMBER) + maybe('Hover_Height', NUMBER) +
  maybe('Is_Supercrusher', ['Yes', 'no']) + maybe('Is_Squashable', ['Yes', '1']) + maybe('Is_Squashable_By_Supercrusher', ['true']) +
  maybe('Targeting_Fire_Inaccuracy', ['Infantry, 5', 'vehicle, 2.5', 'Air', 'Air, x', 'Infantry, 3, Air, 1']) +
  maybe('Turret_Targets_Ground_Vehicles', NUMBER, 0.2) + maybe('Turret_Targets_Anything_Else', NUMBER, 0.2) +
  maybe('Turret_Targets_Ground_Infantry', NUMBER, 0.2) + maybe('Turret_Targets_Air_Vehicles', NUMBER, 0.2) +
  maybe('Land_Damage_Thresholds', ['0.5, 0.25', '0.5', '0x10, x, 3', ''], 0.2) + maybe('Land_Damage_SFX', ['A, B', 'A', ''], 0.3) +
  maybe('Has_Pre_Turn_Anim', ['Yes', 'No']) + maybe('Walk_Transition', ['Yes', 'No']) +
  maybe('Scale_Factor', ['1', '2', '0', '12', '0.5', '10']) + maybe('Custom_Hard_XExtent', NUMBER) + maybe('Custom_Hard_YExtent', NUMBER) +
  maybe('FormationSpacing', ['0', '0.5', '1', 'x']) + maybe('Max_Squad_Size', ['0', '1', '2', '3', '2.5', '-1'], 0.3) +
  maybe('Apply_Special_Ability_To_Self_On_Creation', ['yes', 'no']) +
  (random.chance(0.3) ? '<Abilities><Combat_Bonus_Ability>' + maybe('Health_Bonus_Percentage', ['0.5', '-0.5', '1']) +
    maybe('Shield_Bonus_Percentage', ['0.5', '-1']) + maybe('Fire_Range_Bonus_Percentage', ['0.25', '-0.5']) +
    maybe('Applicable_Unit_Categories', ['Infantry', 'Vehicle, Air', 'Structure | Infantry'], 0.8) +
    maybe('Applicable_Unit_Types', ['U0', 'u1, U2'], 0.3) + '</Combat_Bonus_Ability></Abilities>' : '');

const listOf = () => Array.from({ length: random.whole(0, 6) }, () => random.pick([...UNITS, 'Missing'])).join(random.pick([', ', ' ', ' | ']));
const unitsFile = () =>
  '<Units>' +
  UNITS.map(name => `<GroundInfantry Name="${name}">${unitTags()}</GroundInfantry>`).join('') +
  COMPANIES.map(name => `<GroundCompany Name="${name}"><Company_Units>${listOf()}</Company_Units>` +
    maybe('Max_Squad_Size', ['0', '1', '2', '3', '2.5', '-1', '9'], 0.6) + '</GroundCompany>').join('') +
  '</Units>';
// Each case's name files are its own: the reference's file layer keeps a file once read.
const constantsFile = made =>
  '<GameConstants>' +
  maybe('Object_Max_Health_Multiplier_Land', ['1', '2', '0.5', 'x']) +
  maybe('Object_Max_Speed_Multiplier_Land', ['1', '1.5', '0']) +
  maybe('ShipNameTextFiles', [`U0, Data\\ShipNames\\A${made}.txt, U1, Data\\ShipNames\\A${made}.txt, U2, Data\\ShipNames\\B${made}.txt`,
    'U3, Data\\ShipNames\\Gone.txt'], 0.6) +
  '</GameConstants>';
const namesFile = () => Array.from({ length: random.whole(0, 4) }, (_, at) => `Name ${at}`).join('\r\n');

function terrainOf() {
  const size = random.whole(0, 10);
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

const place = size => (random.chance(0.1) ? random.pick([-200, 1e6, NaN, 0, 20]) : random.number(-40, size * 20 + 40));
const savedOf = () =>
  Array.from({ length: random.whole(0, 4) }, () => {
    const member = { type: random.pick([...UNITS, 'Missing']), x: random.number(-20, 200), y: random.number(-20, 200), h: random.number(-4, 4) };
    if (random.chance(0.3)) member.rider = random.pick([...UNITS, 'Missing', '']);
    if (random.chance(0.6)) member.hp = random.pick([0, -5, 30, 1000, NaN, 7.5]);
    if (random.chance(0.6)) member.sh = random.pick([0, -2, 10, 500, NaN]);
    if (random.chance(0.4)) member.o = [random.number(-30, 30), random.number(-30, 30)];
    return member;
  });

const cases = [];
const tally = { worlds: 0, spawns: 0, units: 0, squads: 0, named: 0, restored: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': constantsFile(made),
    'Data/XML/Factions.xml': '<Factions><Faction Name="Empire"/><Faction Name="Rebel"/></Factions>',
    'Data/XML/Units.xml': unitsFile(),
    [`Data/ShipNames/A${made}.txt`]: namesFile(),
    [`Data/ShipNames/B${made}.txt`]: namesFile()
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  files.set(keyOf('Data/Art/Models/m.alo'), new ArrayBuffer(0));
  await loadGameData();
  await loadUnitNames();
  land.resetLandIds();
  const seed = random.whole(1, 2 ** 31);
  seedSim(seed);
  const terrain = terrainOf();
  const world = new land.LandWorld({ terrain }, { add() {}, remove() {} }, { factions: ['Empire', 'Rebel'] });
  world.fixed = true;
  const closed = [];
  for (let cell = 0; cell < world.n * world.n; cell++)
    if (random.chance(0.2)) {
      world.open[cell] = 0;
      closed.push(cell);
    }
  const moves = random.chance(0.5) ? [['INFANTRY', random.pick([1, 193, 65])], ['TRACKED', random.pick([1, 65, 3])], ['HOVER', random.pick([5, 65, 1])]] : null;
  if (moves) world.tables = { moves: new Map(moves) };
  const mods = world.mods.map(mod => {
    if (random.chance(0.4)) mod.health = random.pick([1, 2, 0.5, 0]);
    if (random.chance(0.4)) mod.shield = random.pick([1, 3, 0.25]);
    return [mod.health, mod.shield];
  });
  const spawns = [];
  for (let count = random.whole(1, 4); count > 0; count--) {
    const asked = { type: random.pick([...UNITS, ...COMPANIES, ...COMPANIES, 'Missing']), x: place(world.n), y: place(world.n),
      heading: random.pick([0, random.number(-4, 4)]), side: random.whole(0, 2), saved: random.chance(0.15) ? savedOf() : null };
    const squad = await world.spawn(asked.type, asked.x, asked.y, asked.heading, asked.side, asked.saved);
    spawns.push({ ...asked, x: encode(asked.x), y: encode(asked.y), saved: asked.saved && asked.saved.map(member => ({ ...member,
      x: encode(member.x), y: encode(member.y), h: encode(member.h), hp: member.hp === undefined ? null : encode(member.hp),
      sh: member.sh === undefined ? null : encode(member.sh) })), squad: squad ? squad.id : null, members: squad ? squad.members.length : 0 });
  }
  const idOf = unit => world.units.indexOf(unit) + 1;
  const units = world.units.map(unit => ({
    type: unit.type.name, rider: unit.rider ? unit.rider.name : null, squad: unit.squad.id, unitName: unit.unitName,
    place: encodeAll([unit.x, unit.y, unit.z, unit.heading, unit.off.x, unit.off.y]),
    numbers: encodeAll([unit.speed, unit.turn, unit.stopTurn, unit.maxHealth, unit.health, unit.maxShield, unit.shield, unit.aimZ,
      unit.baseRange, unit.minRange, unit.hitRadius, unit.lift, unit.hoverH, unit.body, unit.need, unit.range,
      unit.cmods ? unit.cmods.size : 0]),
    flags: [!!unit.untargetable, !!unit.captures, !!unit.flies, !!unit.crusher, !!unit.supercrusher, !!unit.squashable,
      !!unit.squashableBig, !!unit.restoring, !!unit.foot, !!unit.preTurns, !!unit.walkTrans],
    armor: unit.armor, kind: unit.kind, inaccuracy: unit.inaccuracy.map(([category, value]) => [category, encode(value)]),
    ranks: unit.ranks ? encodeAll([unit.ranks.VEHICLE, unit.ranks.INFANTRY, unit.ranks.AIR, unit.ranks.ELSE]) : null,
    wear: unit.wear ? { at: encodeAll(unit.wear.at), sfx: unit.wear.sfx } : null
  }));
  const squads = world.squads.map(squad => ({
    id: squad.id, type: squad.type.name, side: squad.side, company: squad.company, expected: squad.expected,
    forming: !!squad.forming, full: encode(squad.full), mates: squad.mates.map(mate => mate.id), members: squad.members.map(idOf),
    roster: squad.roster.map(entry => [entry.type, entry.rider ?? null, ...encodeAll(entry.o)])
  }));
  tally.worlds++;
  tally.spawns += spawns.length;
  tally.units += units.length;
  tally.squads += squads.length;
  tally.named += units.filter(unit => unit.unitName).length;
  tally.restored += units.filter(unit => unit.flags[7]).length;
  cases.push({ files: texts, seed, terrain: { size: terrain.size, passability: terrain.passability }, closed, moves, mods, spawns,
    units, squads, masks: world.masks.map(encode) });
}

write(given, cases, tally);
