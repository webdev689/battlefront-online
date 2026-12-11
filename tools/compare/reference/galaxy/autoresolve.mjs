// Auto-resolving galactic battles through the reference's own `galacticautoresolve.js`, on random databases read by
// its `loadGameData`: categories' bits, some shared, some past 32 bits, written in hex or not, or no enumeration at all;
// types of categories and powers, squadrons and companies of members (none looping), members naming unique units,
// spawning units at technology levels, named heroes, superweapons and their killers, bombers naming land bombers,
// abilities strengthening categories, stations falling back letter by letter; factions playable or not; constants for
// overruns, attrition and transports' losses; contrast tables of categories and types weighed every way; then random
// steps: the table ordered as the engine keeps it, a type's weight against a list, combatants, superweapons, named
// heroes, a fleet's bombers and bombing runs, overruns, and whole battles in space and on land, with bombers or not.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const { db, loadGameData } = await import(url('gamedata.js'));
const auto = await import(url('game/galacticautoresolve.js'));
const { seedSim, simRandomState } = await import(url('game/simrandom.js'));

const CATEGORIES = ['Fighter', 'Bomber', 'Corvette', 'Frigate', 'Capital', 'Super', 'Structure', 'Infantry', 'Vehicle', 'Hero', 'Transport', 'Shield'];
const SHIPS = ['Fighter_A', 'Bomber_A', 'Corvette_A', 'Frigate_A', 'Capital_A', 'Death_Star', 'Station_3', 'Station_2', 'Station_1'];
const GROUND = ['Trooper', 'Tank', 'Hero_Man', 'Turret'];
const GROUPS = ['Wing', 'Company', 'Hero_Co', 'Strike'];
const TYPES = [...SHIPS, ...GROUND, ...GROUPS];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const power = () => maybe('AI_Combat_Power', ['10', '25.5', '100', '400', '0', '-5', '1234.567'], 0.9);
const cats = () => maybe('CategoryMask', [...CATEGORIES, 'Fighter | Bomber', 'Capital, Super', 'Frigate Corvette', 'Unknown'], 0.85);
const strength = () => (random.chance(0.45) ? `<Abilities><Boost>${element('Unit_Strength_Category', random.pick(['Fighter', 'Bomber', 'Capital | Frigate', 'Super', 'Corvette', 'Infantry', 'Nothing']))}` +
  `${maybe('Unit_Strength_Factor', ['1.5', '2', '0.5', '1', '1.25', '3'], 0.8)}</Boost></Abilities>` : '');
const spawns = () => (random.chance(0.3) ? element(`Starting_Spawned_Units_Tech_${random.whole(0, 3)}`, random.pick(['Fighter_A, 2', 'Bomber_A, 3', 'Fighter_A, 1, Bomber_A, x', 'Wing, 1'])) : '');
const ship = name => `<SpaceUnit Name="${name}">${power()}${cats()}${strength()}${spawns()}${maybe('Is_Named_Hero', ['yes'], 0.1)}` +
  `${maybe('Is_Super_Weapon_Killer', ['yes'], 0.15)}${maybe('Ship_Class', ['Bomber', 'bomber', 'Fighter'], 0.5)}${maybe('Land_Bomber_Type', ['Bomber_A', ' Tank ', 'Missing'], 0.5)}` +
  `${element('Behavior', random.pick(['DUMMY_STARSHIP', 'DUMMY_STAR_BASE', 'DUMMY_SPACE_FIGHTER_SQUADRON']))}</SpaceUnit>`;
const ground = name => `<GroundInfantry Name="${name}">${power()}${cats()}${strength()}${maybe('Is_Named_Hero', ['yes'], 0.2)}` +
  `${maybe('Unique_Ground_Unit', ['Tank', 'Hero_Man'], 0.15)}${maybe('Unique_Space_Unit', ['Capital_A', 'Frigate_A'], 0.15)}` +
  `${element('Behavior', random.pick(['DUMMY_GROUND_COMPANY', 'DUMMY_GROUND_STRUCTURE']))}</GroundInfantry>`;
const group = (name, members) => `<GroundCompany Name="${name}">${power()}${cats()}${spawns()}${element(random.chance() ? 'Company_Units' : 'Squadron_Units', members)}` +
  `${element('Behavior', random.pick(['DUMMY_GROUND_COMPANY', 'DUMMY_SPACE_FIGHTER_SQUADRON']))}${maybe('Land_Bomber_Type', ['Bomber_A'], 0.2)}</GroundCompany>`;
const unitsFile = () => '<Units>' + SHIPS.map(ship).join('') + GROUND.map(ground).join('') +
  group('Wing', random.pick(['Fighter_A, Fighter_A', 'Bomber_A Fighter_A', 'Missing'])) + group('Company', random.pick(['Trooper Trooper Tank', 'Tank'])) +
  group('Hero_Co', random.pick(['Hero_Man, Trooper', 'Trooper'])) + group('Strike', random.pick(['Bomber_A', 'Wing, Corvette_A', 'Death_Star'])) +
  '<Planet Name="Moon"/></Units>';
const enumFile = () => {
  const spread = random.chance(0.5), places = Array.from({ length: 31 }, (_, i) => i).sort(() => random.next() - 0.5);
  const bits = CATEGORIES.map((name, i) => {
    const bit = 2 ** (spread ? places[i] : i);
    return [name, random.chance(0.1) ? '0x' + bit.toString(16) : String(random.chance(0.1) ? 2 ** 40 : bit)];
  });
  if (random.chance(0.2)) bits.push(['Alias', '2']);
  return `<GameObjectCategoryType>${bits.map(([n, v]) => element(n, v)).join('')}</GameObjectCategoryType>`;
};
const constantsFile = () => `<GameConstants>${maybe('Overrun_Auto_Resolve_Multiple', ['0', '2', '5', '1.5'], 0.7)}` +
  `${maybe('AutoResolveAttritionAllowanceFactor', ['0.2', '0.5', '1'], 0.4)}${maybe('AutoResolveTransportLosses', ['0.5', '0', '1'], 0.4)}` +
  `${maybe('AutoResolveWinnerAttrition', ['0.5', '0.9'], 0.3)}${maybe('RetreatAutoResolveLoserAttrition', ['0.3'], 0.3)}</GameConstants>`;
const factionsFile = () => `<Factions><Faction Name="Empire">${maybe('Is_Playable', ['yes', 'no'], 0.8)}</Faction>` +
  `<Faction Name="Rebel">${maybe('Is_Playable', ['yes', 'no'], 0.8)}</Faction><Faction Name="Pirates"/></Factions>`;
const subset = () => CATEGORIES.filter(() => random.chance(0.3)).join(random.pick([' | ', ',', ' ']));
const sizeOf = () => (random.chance(0.85) ? random.whole(0, 6) : random.chance(0.85) ? random.whole(9, 80) : random.whole(520, 700));
const contrastOf = () => Array.from({ length: sizeOf() }, (_, i) => [
  i >= 6 ? subset().toUpperCase() :
  random.pick([...CATEGORIES.map(c => c.toUpperCase()), 'FIGHTER | BOMBER', 'CAPITAL,FRIGATE', 'UNKNOWN', 'SUPER']),
  { types: random.chance(0.3) ? [[random.pick(TYPES), random.pick([0.5, 2, 0])]] : [],
    kinds: Array.from({ length: random.whole(0, 3) }, () => [random.pick([...CATEGORIES, 'Fighter|Bomber', 'Nothing']), random.pick([1, 0.5, 2, 3, 0])]) }
]).filter((e, i, all) => all.findIndex(o => o[0] === e[0]) === i);
const live = list => ({ types: new Map(list.types.flatMap(([n, v]) => (db.type(n) ? [[db.type(n), v]] : []))), kinds: new Map(list.kinds) });

const owner = () => random.pick(['Empire', 'Rebel', 'Pirates', 'empire']);
const optionsOf = () => ({ station: random.chance(0.15), transport: random.chance(0.2), space: random.chance(0.7), tech: random.pick([-1, 0, 1, 2, 3, 5]) });
const name = t => t?.name ?? null;
const combatantDump = u => [name(u.type), name(u.original), u.owner ?? null, u.station, u.transport, u.hero, u.parts.map(name), encode(u.power),
  u.spawns.map(s => [name(s.type), encode(s.count)]), encode(u.spawnPower), !!u.groundBase];
function rosterOf(side) {
  return Array.from({ length: random.whole(0, 5) }, () => {
    const held = { type: random.pick(TYPES), ...optionsOf() };
    if (random.chance(0.08)) return { ...held, base: true, tactical: Array.from({ length: random.whole(0, 2) }, () => random.pick(GROUND)) };
    return held;
  }).map(h => ({ ...h, owner: side }));
}
function build(h) {
  if (h.base) {
    const base = auto.autoCombatant(db.type('Moon'), h.owner, { space: false });
    base.groundBase = true;
    base.parts = h.tactical.map(n => db.type(n));
    base.power = 0;
    return base;
  }
  return auto.autoCombatant(db.type(h.type), h.owner, { station: h.station, transport: h.transport, space: h.space, tech: h.tech });
}
const buckets = rows => rows.map(r => [r.category ?? null, encode(r.power)]);

function step(g, contrast, raw) {
  const pick = random.next();
  if (pick < 0.12) {
    const type = random.pick(TYPES), list = random.whole(0, raw.length);
    return { op: 'weight', type, list, answer: encode(auto.contrastWeight(db.type(type), list < raw.length ? contrast.get(raw[list][0]) ?? null : null)) };
  }
  if (pick < 0.3) {
    const h = { type: random.pick(TYPES), owner: owner(), ...optionsOf() };
    const u = build(h);
    return { op: 'combatant', held: h, answer: [combatantDump(u), Object.values(auto.specialCombatant(u)), auto.namedHero(db.type(h.type))] };
  }
  if (pick < 0.4) {
    const p = random.whole(0, 1), who = owner();
    const run = auto.orbitBombingRun(g, p, who);
    return { op: 'bombers', p, owner: who, answer: [name(auto.landBomber(g, p, who)), run ? [run.owner, run.type, run.count] : null] };
  }
  const sides = [rosterOf('Empire'), rosterOf(random.pick(['Rebel', 'Pirates']))];
  const rosters = sides.map(s => s.map(build));
  if (pick < 0.5) return { op: 'overrun', sides, answer: auto.overrunSide(...rosters, contrast) };
  const space = random.chance(0.6), bombardment = random.chance(0.5) ? random.pick(['Bomber_A', 'Tank']) : null, seed = random.whole(0, 2 ** 31);
  seedSim(seed);
  const result = auto.resolveAutoBattle(...rosters, contrast, { space, bombardment: bombardment ? db.type(bombardment) : null });
  const answer = { winner: result.winner, initial: result.initial.map(buckets), remaining: result.remaining.map(buckets),
    sides: result.sides.map((s, i) => [[...s.alive].map(u => rosters[i].indexOf(u)), [...s.stations].map(([u, t]) => [rosters[i].indexOf(u), name(t)])]),
    retreat: result.retreat ?? null, destroyed: result.superweaponDestroyed ?? null, random: simRandomState() };
  return { op: 'resolve', sides, space, bombardment, seed, answer };
}

const cases = [];
const tally = { steps: 0, battles: 0, attackerWon: 0, retreats: 0, survivors: 0, runs: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile() };
  if (random.chance(0.85)) texts['Data/XML/Enum/GameObjectCategoryType.xml'] = enumFile();
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const raw = contrastOf();
  const contrast = await auto.nativeAutoContrast(raw.map(([n, list]) => [n, live(list)]));
  const held = { fleets: Array.from({ length: random.whole(0, 4) }, () => ({ planet: random.whole(0, 1), owner: owner(), leg: random.chance(0.1),
    units: Array.from({ length: random.whole(1, 3) }, () => ({ type: random.pick(TYPES), dead: random.chance(0.1) })) })),
    players: [{ faction: 'Empire', tech: random.pick([0, 1, 3, 5, 9]) }, { faction: 'Rebel', tech: random.pick([0, 2]) }] };
  const g = { fleets: held.fleets.map(f => ({ ...f, leg: f.leg ? {} : null, units: f.units.map(u => ({ type: db.type(u.type), dead: u.dead })) })), players: held.players };
  const steps = Array.from({ length: random.whole(1, 8) }, () => step(g, contrast, raw));
  tally.steps += steps.length;
  const battles = steps.filter(s => s.op === 'resolve');
  tally.battles += battles.length;
  tally.attackerWon += battles.filter(s => s.answer.winner === 0).length;
  tally.retreats += battles.filter(s => s.answer.retreat).length;
  tally.survivors += battles.reduce((n, s) => n + s.answer.sides[0][0].length + s.answer.sides[1][0].length, 0);
  tally.runs += steps.filter(s => s.op === 'bombers' && s.answer[1]).length;
  cases.push({ texts, contrast: raw, order: [...contrast.keys()], galaxy: held, steps });
}

write(given, cases, tally);
