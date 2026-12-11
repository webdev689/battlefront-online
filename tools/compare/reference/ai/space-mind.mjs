// What the space AI perceives through the reference's own `spacebrain.js` (`SpaceMind`, `target`), on random databases
// read by its `loadGameData` and random space worlds of units, players, teams, fields and retreats written as the
// reference's world holds them: every perception the mind knows with categories, types, attenuators, factions,
// difficulties and hardpoint kinds as parameters, over units, places and regions and none; then equations naming
// perceptions worked out, random ranges drawn from the seeded stream.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, loadChanged, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const { db, loadGameData } = await import(url('gamedata.js'));
const absolute = file => [`from '${file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file.slice(2))}'`];
const [brain] = await loadChanged(given, 'ai-space-mind-brain', [['public/js/game/landbrain.js', [
  ...['../gamedata.js', '../vfs.js', '../xml.js', './simrandom.js'].map(absolute), ['function parse(src)', 'export function parse(src)']]]]);
const [space] = await loadChanged(given, 'ai-space-mind', [['public/js/game/spacebrain.js', [
  absolute('../gamedata.js'), [`from './landbrain.js'`, `from '${pathToFileURL(join(given.work, 'ai-space-mind-brain', 'landbrain.js')).href}'`]]]]);
const { seedSim } = await import(url('game/simrandom.js'));

const CATS = ['Fighter', 'Bomber', 'Corvette', 'Capital', 'SpaceHero', 'Hero', 'Structure'];
const TYPES = 6;
const pick = list => random.pick(list);
const unitsFile = () => `<Units>${Array.from({ length: TYPES }, (_, at) => `<SpaceUnit Name="S${at}">` +
  (random.chance(0.8) ? `<CategoryMask>${CATS.filter(() => random.chance(0.3)).join(' | ')}</CategoryMask>` : '') +
  (random.chance(0.85) ? `<AI_Combat_Power>${pick(['0', '10', '25.5', '-4', '100', 'x', '1e3'])}</AI_Combat_Power>` : '') +
  (random.chance(0.3) ? `<Base_Level>${pick(['1', '2', '3', 'x'])}</Base_Level>` : '') +
  (random.chance(0.2) ? `<Squadron_Units>S${random.whole(0, TYPES - 1)}, S${random.whole(0, TYPES - 1)}, Missing</Squadron_Units>` : '') +
  '</SpaceUnit>').join('')}</Units>`;
const constantsFile = () => `<GameConstants>${['DesiredSpaceFOWCellSize', 'AI_FogCellsPerThreatCell', 'AI_SpaceAreaThreatScaleFactor']
  .filter(() => random.chance(0.4)).map(k => `<${k}>${pick(['10', '100', '2', '0', '0.5', 'x'])}</${k}>`).join('')}</GameConstants>`;

const NAMES = ['Game.ForceVisibility', 'Game.IsCampaignGame', 'Game.Age', 'Game.ForceUnnormalized', 'Game.Other',
  'Script_GetDistanceToNearestSpaceField', 'script_getdistancetonearestspacefieldX', 'Script_Other',
  ...['FriendlyForceUnnormalized', 'ForceUnnormalized', 'FriendlyForce', 'Force', 'EnemyForceUnnormalized', 'EnemyForce',
    'ForceNBTD', 'ReinforcementsUnnormalized', 'BaseLevel', 'TechLevel', 'UnitSpaceAvailable', 'CreditsUnnormalized',
    'IsFaction', 'IsDifficulty', 'HasUnit', 'TacticalBuiltStructureCount', 'OpenBuildPadCount', 'IsDefender', 'CanRetreat',
    'IsRetreating', 'Location.Force', 'Nonsense'].flatMap(v => ['Variable_Self.' + v, 'Variable_Enemy.' + v]),
  ...['Type.IsType', 'IsContestable', 'HasBuiltObject', 'EnemyForceUnnormalized', 'FriendlyForceUnnormalized', 'EnemyForce',
    'FriendlyForce', 'EnemyForceNBTD', 'FriendlyForceNBTD', 'EnemyUnitConcentrationUnnormalized',
    'FriendlyUnitConcentrationUnnormalized', 'EnemyUnitConcentration', 'FriendlyUnitConcentration',
    'EnemyUnitConcentrationNBTD', 'FriendlyUnitConcentrationNBTD', 'ForceUnnormalized', 'Force', 'ForceNBTD', 'IsBuildPad',
    'DistanceToNearestFriendly', 'DistanceToNearestEnemy', 'Health', 'Shield', 'ContainsHero', 'HardPointHealth',
    'AreEnginesOnline', 'TimeLastSeenUnnormalized', 'TimeLastSeen', 'IsEnemyStartLocation', 'IsFriendlyStartLocation',
    'location.health'].map(v => 'Variable_Target.' + v), 'Variable_Other.Force', 'Plain'];
function parameters() {
  const out = [];
  for (let n = random.whole(0, 3); n > 0; n--)
    out.push(pick([
      () => ['Parameter_Category', pick(['Fighter', '"[Bomber | capital]"', 'Hero', 'Nothing', '"[ ]"'])],
      () => ['Parameter_Type', pick(['S0', 's1', 'S2', 'Missing'])],
      () => [pick(['Attenuator', 'parameter_attenuator']), pick(['0.5', '1', '0', 'x', '2'])],
      () => [pick(['Parameter_Faction', 'faction']), pick(['Empire', 'rebel', 'Pirates'])],
      () => ['Parameter_Difficulty', pick(['[Easy]', '"[hard] x"', '[Normal]', 'none'])],
      () => ['Script_String', pick(['Asteroid', 'nebula', 'other'])],
      () => ['Hard_Point_Type', pick(['"[Engine]"', '"[ weapon_laser ]"', 'none'])]
    ])());
  return out;
}

const cases = [];
const tally = { perceptions: 0, functions: 0, nonzero: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': '<Factions/>', 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();

  const teams = [{}, {}];
  const players = Array.from({ length: random.whole(2, 4) }, (_, i) => ({ id: i === 0 || random.chance(0.85) ? i : -1, team: teams[i % 2],
    bit: 1 << i, reinforcements: Array.from({ length: random.whole(0, 2) }, () => db.type(`S${random.whole(0, TYPES - 1)}`)),
    techLevel: random.whole(0, 5), popCap: random.whole(0, 30), pop: random.whole(0, 30), credits: random.whole(0, 9000),
    factionName: pick(['Empire', 'Rebel', 'Pirates']), difficulty: pick(['easy', 'medium', 'hard', 'Easy', 'other']), station: null }));
  const min = { x: random.pick([-2000, -500, 0]), y: random.pick([-2000, -800, 0]) };
  const max = { x: min.x + random.pick([100, 1500, 4000, 9000]), y: min.y + random.pick([100, 1500, 4000]) };
  const units = Array.from({ length: random.whole(1, 10) }, (_, id) => {
    const u = { id, type: db.type(`S${random.whole(0, TYPES - 1)}`), player: pick(players), dead: random.chance(0.1), isPad: random.chance(0.1),
      hyper: random.chance(0.08), x: min.x + random.next() * (max.x - min.x) * 1.1, y: min.y + random.next() * (max.y - min.y) * 1.1,
      hitRadius: pick([0, 10, 50]), maxRange: pick([0, 0, 300, 1200]), seenBy: random.whole(0, 15), shield: random.whole(0, 100),
      maxShield: pick([0, 100, 50]), hardpoints: Array.from({ length: random.whole(0, 3) }, () => ({ kind: pick(['HARD_POINT_ENGINE', 'HARD_POINT_WEAPON_LASER']), alive: random.chance(0.6) })),
      isStructure: random.chance(0.2), padChild: random.chance(0.2), capture: random.chance(0.2) ? {} : null, isMobile: random.chance(0.7) };
    if (random.chance(0.5)) u.weapon = { range: pick([0, 400, 800]) };
    if (random.chance(0.8)) u.healthFrac = pick([1, 0.5, 0, 1.3, -0.2]);
    if (random.chance(0.15)) u.construction = { result: db.type(`S${random.whole(0, TYPES - 1)}`) };
    if (u.isPad && random.chance(0.7)) u.padOwner = pick(players);
    const engine = random.chance(0.7);
    u.engineAlive = () => engine;
    return u;
  });
  for (const t of teams) {
    if (random.chance(0.5)) t.firstStation = pick(units);
    if (random.chance(0.5)) t.station = random.chance(0.3) && t.firstStation ? t.firstStation : pick(units);
  }
  for (const p of players) if (random.chance(0.5)) p.station = pick(units);
  const fields = Array.from({ length: random.whole(0, 3) }, () => ({ x: random.whole(min.x, max.x), y: random.whole(min.y, max.y), r: pick([50, 300]),
    asteroid: random.chance(0.5), nebula: random.chance(0.5) }));
  const defender = random.chance(0.6) ? random.whole(0, 1) : undefined;
  const can = players.map(() => random.whole(0, 2));
  const active = random.chance(0.3) ? { player: pick(players) } : null;
  const retreat = random.chance(0.6) ? { canRetreat: p => can[players.indexOf(p)], active } : null;
  const world = { units, teams, players, fog: random.chance(0.6), campaign: random.chance(0.3), time: pick([0, 30, 300.5]), fields,
    defenderTeam: defender, retreat, min, max };
  const me = random.whole(0, players.length - 1);
  const seenAt = random.chance(0.5) ? random.number(0, 200) : null;
  const enemyStart = random.chance(0.5) ? { x: random.whole(min.x, max.x), y: random.whole(min.y, max.y) } : null;
  const seed = random.whole(0, 2 ** 32 - 1);
  seedSim(seed);
  const eq = new Map([['A', brain.parse('Variable_Self.Force + Variable_Target.EnemyForce * 2 # 3')],
    ['B', brain.parse('Function_A.Evaluate + Game.Age {Parameter_Category = Fighter}')]]);
  const mind = new space.SpaceMind({ eq, fnOf: new Map() }, world, players[me], { seen: seenAt === null ? null : t => seenAt + t.x / 1000, enemyStart });

  const targets = [];
  const targetsHeld = [];
  for (let n = random.whole(1, 4); n > 0; n--) {
    const roll = random.whole(0, 2);
    if (roll === 0) { const at = random.whole(0, units.length - 1); targets.push(space.target.unit(units[at])); targetsHeld.push({ unit: at }); }
    else if (roll === 1) { const x = random.number(min.x, max.x), y = random.number(min.y, max.y), r = pick([10, 500]); targets.push(space.target.place(x, y, r)); targetsHeld.push({ place: [x, y, r] }); }
    else { const i = random.whole(0, 9), x0 = random.number(min.x, max.x), y0 = random.number(min.y, max.y), w = pick([100, 900]), h = pick([100, 900]), size = pick([100, 900]);
      targets.push(space.target.region(i, x0, y0, w, h, size)); targetsHeld.push({ region: [i, x0, y0, w, h, size] }); }
  }
  const steps = [];
  for (let n = random.whole(1, 25); n > 0; n--) {
    const t = random.chance(0.15) ? null : random.whole(0, targets.length - 1);
    if (random.chance(0.85)) {
      const name = pick(NAMES), params = parameters();
      const answer = mind.perceive(name, params, t === null ? null : targets[t]);
      steps.push({ name, params, target: t, answer: encode(answer) });
      tally.perceptions++;
      if (answer) tally.nonzero++;
    } else {
      const name = pick(['A', 'B']);
      steps.push({ fn: name, target: t, answer: encode(mind.fn(name, t === null ? null : targets[t])) });
      tally.functions++;
    }
  }
  const index = u => (u ? units.indexOf(u) : null);
  cases.push({ texts, seed, me, seenAt: seenAt === null ? null : encode(seenAt), enemyStart: enemyStart && [enemyStart.x, enemyStart.y],
    world: { fog: world.fog, campaign: world.campaign, time: encode(world.time), min: [min.x, min.y], max: [max.x, max.y], defender: defender ?? null,
      retreat: retreat && { can, active: active ? teams.indexOf(active.player.team) : null }, fields,
      teams: teams.map(t => [index(t.firstStation), index(t.station)]),
      players: players.map(p => ({ id: p.id, team: teams.indexOf(p.team), bit: p.bit, reinforcements: p.reinforcements.map(t => t.name), tech: p.techLevel,
        popCap: p.popCap, pop: p.pop, credits: p.credits, faction: p.factionName, difficulty: p.difficulty, station: index(p.station) })),
      units: units.map(u => ({ id: u.id, type: u.type.name, player: players.indexOf(u.player), dead: u.dead, pad: u.isPad, hyper: u.hyper,
        x: encode(u.x), y: encode(u.y), hitRadius: u.hitRadius, maxRange: u.maxRange, weapon: u.weapon ? u.weapon.range : null,
        health: u.healthFrac ?? null, shield: u.shield, maxShield: u.maxShield, hardpoints: u.hardpoints.map(h => [h.kind, h.alive]),
        structure: u.isStructure, building: u.construction ? u.construction.result.name : null, padChild: u.padChild,
        padOwner: u.padOwner ? players.indexOf(u.padOwner) : null, capture: !!u.capture, mobile: u.isMobile, engine: u.engineAlive(), seenBy: u.seenBy })) },
    targets: targetsHeld, steps });
}

write(given, cases, tally);
