// The galaxy's battles fought out through the reference's own `galacticbattles.js` (`GalacticBattles` on a stand-in game
// recording what it tells the story, the AI and victory), on random databases read by its `loadGameData`: ships,
// squadrons, transports carrying companies with transports or not, stations that fall back level by level, orbital
// and ground structures, superweapons and their killers; factions enemies, playable or not, gaining from corruption or
// not; galaxies of linked planets with stations, structures, garrisons, structures left from battles, corruption and a
// NalHutta, fleets in orbit and in jumps, units of their own owners, raiding or dead; humans, a story or none, bounties
// on or off, in multiplayer or not; then random steps: rosters, space and land battles fought out, overruns, battles
// waiting auto-resolved, and space battles tested for the AI; with the calls made and the galaxy after each.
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
const { GalacticBattles } = await import(url('game/galacticbattles.js'));
const auto = await import(url('game/galacticautoresolve.js'));
const { setDiplomacy } = await import(url('game/galacticrelation.js'));
const { overrideState } = await import(url('game/abilityoverride.js'));
const { onOrbit } = await import(url('game/galaxy.js'));
const invasion = await import(url('game/invasion.js'));
const { seedSim, simRandomState } = await import(url('game/simrandom.js'));

const FACTIONS = ['Empire', 'Rebel', 'Hutts'];
const PLANETS = 3;
const SHIPS = ['Cruiser', 'Fighter', 'Transport', 'Death_Star', 'Ghost'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const power = values => element('AI_Combat_Power', random.pick(values));
const unitsFile = () => '<Units>' +
  `<SpaceUnit Name="Cruiser">${power(['50', '120', '400'])}${element('CategoryMask', 'Capital')}${element('Behavior', 'DUMMY_STARSHIP')}${maybe('Is_Super_Weapon_Killer', ['yes'], 0.1)}` +
  `${maybe('Starting_Spawned_Units_Tech_1', ['Fighter, 2', 'Wing, 1'], 0.4)}${maybe('Squadron_Units', ['Bomber_Pilot'], 0.2)}</SpaceUnit>` +
  `<Squadron Name="Wing">${element('Squadron_Units', 'Bomber_Pilot, Bomber_Pilot')}${element('Behavior', 'DUMMY_SPACE_FIGHTER_SQUADRON')}</Squadron>` +
  `<SpaceUnit Name="Bomber_Pilot">${power(['8'])}${element('CategoryMask', 'Fighter')}${maybe('Land_Bomber_Type', ['Bomber_Pilot', 'Cruiser'], 0.8)}</SpaceUnit>` +
  `<SpaceUnit Name="Ghost">${power(['30'])}${element('CategoryMask', 'Corvette')}${element('Behavior', 'DUMMY_STARSHIP')}<Abilities><Galactic_Stealth_Ability/></Abilities></SpaceUnit>` +
  `<SpaceUnit Name="Fighter">${power(['5', '20'])}${element('CategoryMask', 'Fighter')}${element('Behavior', 'DUMMY_SPACE_FIGHTER_SQUADRON')}</SpaceUnit>` +
  `<SpaceUnit Name="Transport">${power(['2', '10'])}${element('CategoryMask', 'Corvette')}${element('Behavior', 'DUMMY_STARSHIP')}</SpaceUnit>` +
  `<SpaceUnit Name="Death_Star">${power(['900'])}${element('CategoryMask', 'Super')}${element('Behavior', 'DUMMY_STARSHIP')}</SpaceUnit>` +
  ['3', '2', '1'].map(n => `<SpaceUnit Name="Station_${n}">${power(['30', '150', '600'])}${element('CategoryMask', 'Structure')}${element('Base_Level', n)}${element('Behavior', 'DUMMY_STAR_BASE')}${maybe('Override_Bounty_SP', ['250', '0'], 0.7)}${maybe('Override_Bounty_MP', ['400'], 0.7)}</SpaceUnit>`).join('') +
  `<SpaceUnit Name="Guard">${power(['15'])}${element('Behavior', 'DUMMY_ORBITAL_STRUCTURE')}</SpaceUnit>` +
  `<GroundCompany Name="Troopers">${power(['10', '40', '90'])}${element('CategoryMask', 'Infantry')}${element('Behavior', 'DUMMY_GROUND_COMPANY')}${maybe('Company_Transport_Unit', ['Transport'], 0.8)}</GroundCompany>` +
  `<GroundCompany Name="Tanks">${power(['60', '200'])}${element('CategoryMask', 'Vehicle')}${element('Behavior', 'DUMMY_GROUND_COMPANY')}${maybe('Company_Transport_Unit', ['Transport'], 0.5)}</GroundCompany>` +
  `<GroundStructure Name="Turret">${power(['25', '80'])}${element('CategoryMask', 'Structure')}${element('Behavior', 'DUMMY_GROUND_STRUCTURE')}</GroundStructure>` +
  `<Planet Name="Moon">${maybe('AI_Combat_Power', ['30', '0'], 0.5)}</Planet><Planet Name="NalHutta"/></Units>`;
const enumFile = '<GameObjectCategoryType><Fighter>1</Fighter><Corvette>2</Corvette><Capital>4</Capital><Super>8</Super>' +
  '<Structure>16</Structure><Infantry>32</Infantry><Vehicle>64</Vehicle></GameObjectCategoryType>';
const constantsFile = () => `<GameConstants>${maybe('Overrun_Auto_Resolve_Multiple', ['0', '3', '6'], 0.6)}${maybe('Max_Ground_Forces_On_Planet', ['2', '10'], 0.5)}` +
  `${maybe('AutoResolveLoserAttrition', ['0', '0.1'], 0.5)}${maybe('AutoResolveAttritionAllowanceFactor', ['0.01', '0.1'], 0.5)}</GameConstants>`;
const factionsFile = () => `<Factions><Faction Name="Empire">${element('Enemies', 'Rebel, Hutts')}${maybe('Is_Playable', ['yes', 'no'], 0.8)}</Faction>` +
  `<Faction Name="Rebel">${element('Enemies', 'Empire, Hutts')}${maybe('Is_Playable', ['yes', 'no'], 0.8)}</Faction>` +
  `<Faction Name="Hutts">${element('Enemies', 'Empire, Rebel')}${maybe('Benefits_From_Corruption', ['yes'], 0.5)}</Faction></Factions>`;
const contrastOf = () => ['CAPITAL', 'FIGHTER', 'INFANTRY', 'STRUCTURE', 'VEHICLE'].filter(() => random.chance(0.8)).map(name => [name,
  { types: [], kinds: ['Capital', 'Fighter', 'Corvette', 'Infantry', 'Vehicle', 'Structure', 'Super'].filter(() => random.chance(0.5)).map(k => [k, random.pick([1, 0.5, 2, 1.5])]) }]);

const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire']);
const unitOf = () => {
  const type = random.pick([...SHIPS, 'Transport', 'Cruiser', 'Fighter']);
  return { type, carries: type === 'Transport' && random.chance(0.75) ? random.pick(['Troopers', 'Tanks']) : null, owner: random.chance(0.1) ? owner() : null,
    raiding: random.chance(0.1), dead: random.chance(0.05) };
};
function galaxyOf() {
  const planets = Array.from({ length: PLANETS }, (_, index) => ({ index, type: index === 2 && random.chance(0.3) ? 'NalHutta' : 'Moon', owner: owner(),
    station: random.chance(0.6) ? random.pick(['Station_3', 'Station_2', 'Station_1']) : null, stationOwner: random.pick([null, null, ...FACTIONS]),
    orbital: Array.from({ length: random.whole(0, 2) }, () => owner()), corruption: random.pick([null, 3, 1]),
    garrison: Array.from({ length: random.whole(0, 3) }, () => ({ type: random.pick(['Troopers', 'Tanks']), owner: random.chance(0.85) ? 'own' : owner(), dead: random.chance(0.05) })),
    ground: Array.from({ length: random.whole(0, 2) }, () => ({ owner: random.chance(0.85) ? 'own' : owner() })),
    tactical: Array.from({ length: random.whole(0, 2) }, () => owner()) }));
  const fleets = Array.from({ length: random.whole(1, 5) }, () => ({ owner: owner(), planet: random.whole(0, PLANETS - 1), leg: random.chance(0.1), leaving: random.chance(0.2),
    units: Array.from({ length: random.whole(1, 4) }, unitOf) }));
  const players = FACTIONS.map(faction => ({ faction, credits: 1000, tech: random.pick([0, 1, 3]) }));
  return { planets, fleets, players, contrast: contrastOf(), humans: FACTIONS.filter(() => random.chance(0.25)), story: random.chance(0.7),
    bountyOn: random.pick([true, false, null]), net: random.chance(0.3), seed: random.whole(0, 2 ** 31) };
}
function live(held) {
  const own = (o, p) => (o === 'own' ? p.owner : o);
  return {
    planets: held.planets.map(p => ({ index: p.index, type: db.type(p.type), pos: [p.index * 20, 0, 0], owner: p.owner,
      station: p.station ? db.type(p.station) : null, stationOwner: p.stationOwner, spaceLevel: p.station ? db.type(p.station).num('Base_Level', 0) : 0,
      orbitalStructures: p.orbital.map(o => ({ type: db.type('Guard'), owner: o })), currentCorruption: p.corruption ?? undefined,
      garrison: p.garrison.map(u => ({ type: db.type(u.type), owner: own(u.owner, p), dead: u.dead })),
      groundStructures: p.ground.map(u => ({ type: db.type('Turret'), owner: own(u.owner, p) })),
      tacticalStructures: p.tactical.map(o => ({ type: db.type('Turret'), owner: o, pos: [0, 0] })) })),
    links: [[{ to: 1, route: null, cost: 20 }], [{ to: 0, route: null, cost: 20 }, { to: 2, route: null, cost: 20 }], [{ to: 1, route: null, cost: 20 }]],
    routes: [],
    fleets: held.fleets.map(f => ({ owner: f.owner, planet: f.leg ? -1 : f.planet, pos: null, path: f.leaving ? [(f.planet + 1) % PLANETS] : [], dest: f.leaving ? (f.planet + 1) % PLANETS : -1,
      leg: f.leg ? { a: f.planet, b: (f.planet + 1) % PLANETS, from: [0, 0, 0], to: [1, 0, 0], dir: [1, 0, 0], speed: 1, t: 0 } : null,
      units: f.units.map(u => ({ type: db.type(u.type), ...(u.carries ? { carries: db.type(u.carries) } : {}), ...(u.owner ? { owner: u.owner } : {}),
        ...(u.raiding ? { raiding: true } : {}), dead: u.dead })) })),
    players: held.players.map(p => ({ ...p })), time: 7
  };
}
const name = t => t?.name ?? null;
const unit = u => [name(u.type), name(u.carries), u.owner ?? null, !!u.dead, !!u.raiding];
const dump = (g, battles) => JSON.parse(JSON.stringify({
  planets: g.planets.map(p => [p.owner ?? null, name(p.station), p.stationOwner ?? null, encode(p.spaceLevel ?? 0), p.orbitalStructures.map(unit),
    p.garrison.map(unit), p.groundStructures.map(unit), p.lastSpaceConflict ?? null, p.lastGroundConflict ?? null]),
  fleets: g.fleets.map(f => [f.planet, f.owner ?? null, f.leg ? [f.leg.a, f.leg.b] : null, f.dest, f.path.slice(), f.units.map(unit)]),
  players: g.players.map(p => [encode(p.credits), p.lastSpaceDefense ?? null, p.lastGroundDefense ?? null, p.lastSpaceAttack ?? null, p.lastGroundAttack ?? null]),
  history: battles.history.map(r => [r.planet, r.attacker ?? null, r.defender ?? null, r.mode, r.winner, r.before, r.after]),
  dirty: [...battles.dirty],
  random: simRandomState()
}));
const combatant = u => [name(u.type), name(u.original), u.owner ?? null, u.station, u.transport, !!u.groundBase, u.parts.map(name), encode(u.power)];
const gidOf = (g, u) => {
  const fi = g.fleets.findIndex(f => f.units.includes(u));
  if (fi >= 0) return 'f:' + fi + ':' + g.fleets[fi].units.indexOf(u);
  for (const p of g.planets) {
    if (p.garrison.includes(u)) return 'g:' + p.index + ':' + p.garrison.indexOf(u);
    if (p.groundStructures.includes(u)) return 's:' + p.index + ':' + p.groundStructures.indexOf(u);
  }
  return null;
};

let calls = [];
function step(g, battles) {
  calls = [];
  const pick = random.next(), p = random.whole(0, PLANETS - 1);
  const here = g.fleets.filter(f => f.planet === p && f.units.length);
  const attacker = here.length && random.chance(0.8) ? random.pick(here).owner : random.pick([...FACTIONS, 'empire', 'EMPIRE', 'rebel']);
  const defender = random.chance(0.6) ? g.planets[p].owner : owner();
  const done = (op, extra, answer = null) => ({ op, ...extra, answer, calls, after: dump(g, battles) });
  const fleetUnits = () => g.fleets.flatMap(f => (f.planet === p && String(f.owner).toUpperCase() === String(attacker).toUpperCase() ? f.units : [])).filter(() => random.chance(0.8));
  if (pick < 0.15) {
    const space = random.chance(), records = !space && random.chance() ? fleetUnits() : null;
    return { op: 'roster', p, owner: attacker, space, records: records && records.map(u => gidOf(g, u)),
      answer: battles.roster(p, attacker, space, records).map(combatant) };
  }
  if (pick < 0.4) {
    const row = battles.space(p, attacker, defender);
    return done('space', { p, attacker, defender }, [row.winner, row.before, row.after]);
  }
  if (pick < 0.65) {
    const records = fleetUnits(), human = random.chance(0.5);
    const ids = records.map(u => gidOf(g, u));
    const row = battles.invade(p, attacker, defender, records, human);
    return done('invade', { p, attacker, defender, records: ids, human }, row ? [row.winner, row.before, row.after] : null);
  }
  if (pick < 0.75) {
    const space = random.chance(), records = fleetUnits();
    return { op: 'overrun', p, attacker, defender, space, records: records.map(u => gidOf(g, u)),
      answer: battles.overrun({ p, attacker, defender, mode: space ? 'space' : 'land', options: { records } }) };
  }
  if (pick < 0.88) {
    const space = random.chance(), given = random.chance(0.8), records = given ? fleetUnits() : [], ids = records.map(u => gidOf(g, u));
    const last = battles.resolveFor({ p, attacker, defender, mode: space ? 'space' : 'land', options: given ? { records } : {} });
    return done('resolveFor', { p, attacker, defender, space, records: ids }, last ? [last.row.winner, last.result.winner] : null);
  }
  const answer = battles.testSpace(p, attacker);
  return done('test', { p, owner: attacker }, answer === undefined ? null : answer.k);
}

const cases = [];
const tally = { steps: 0, space: 0, land: 0, deaths: 0, captured: 0, bounties: 0, escaped: 0 };
const off = [onOrbit((pl, who, units) => calls.push(['orbit', pl.index, who ?? null, units.map(u => name(u.type))])),
  invasion.onLanded((_, pl, u) => calls.push(['landed', pl.index, pl.garrison.indexOf(u)]))];
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile(), 'Data/XML/Enum/GameObjectCategoryType.xml': enumFile };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  setDiplomacy(null);
  overrideState.any = false;
  const held = galaxyOf(), g = live(held);
  seedSim(held.seed);
  const contrast = await auto.nativeAutoContrast(held.contrast.map(([n, l]) => [n, { types: new Map(), kinds: new Map(l.kinds) }]));
  const humans = new Set(held.humans.map(f => f.toUpperCase()));
  const story = held.story ? {
    ...(held.bountyOn === null ? {} : { bountyOn: held.bountyOn }), deaths: fn => fn(), scoringCall: n => calls.push(['scoring', n]), battleContext: () => null,
    stationChanged: (pl, old, nu, by) => calls.push(['station', pl.index, name(old), name(nu), by ?? null]),
    combatDeath: (rec, pl, who, killer, died) => calls.push(['death', name(rec.type), name(rec.carries), who ?? null, killer ?? null, died ?? null]),
    captureBaseCleanup: (pl, a) => calls.push(['cleanup', pl.index, a ?? null]), planetCaptured: (pl, old) => calls.push(['captured', pl.index, old ?? null]),
    battleFinished: (pl, sides, rosters, winner, space) => calls.push(['finished', pl.index, winner, space]) } : null;
  const game = { galaxy: g, isHuman: f => humans.has(String(f || '').toUpperCase()), story, setup: { net: held.net }, busy: false,
    ai: { plans: { autoContrast: contrast, conflict: (pl, sides, space, begin) => calls.push(['conflict', pl.index, sides[0] ?? null, sides[1] ?? null, space, begin]),
      block: o => o }, invalidate: () => calls.push(['invalidate']) },
    victory: { declareCondition: (c, w, n) => calls.push(['victory', c, w ?? null, n]) }, galacticBattleChanged: () => calls.push(['changed']),
    pendingBattle: { begin: r => (calls.push(['begin', r.p, r.attacker ?? null, r.defender ?? null, r.mode]), true) } };
  const battles = new GalacticBattles(game);
  battles.dirty.clear();
  const steps = Array.from({ length: random.whole(1, 6) }, () => step(g, battles));
  tally.steps += steps.length;
  tally.space += steps.filter(s => s.op === 'space').length;
  tally.land += steps.filter(s => s.op === 'invade' && s.answer).length;
  tally.deaths += steps.flatMap(s => s.calls || []).filter(c => c[0] === 'death').length;
  tally.captured += steps.flatMap(s => s.calls || []).filter(c => c[0] === 'captured').length;
  tally.bounties += steps.filter(s => s.after && s.after.players.some(pl => pl[0] !== 1000)).length && 1;
  tally.escaped += steps.filter(s => s.op === 'invade' && (s.calls || []).some(c => c[0] === 'orbit')).length;
  cases.push({ texts, contrast: [...contrast].map(([n, l]) => [n, [...l.kinds]]), galaxy: held, steps });
}
off.forEach(f => f());

write(given, cases, tally);
