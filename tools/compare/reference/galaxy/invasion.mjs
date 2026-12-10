// Invasion through the reference's own `invasion.js`, `galacticbounty.js`, `raid.js`, `fleetmanagement.js` and
// `galacticcorruption.js`'s `ownerChanged`, on random databases read by its `loadGameData`: companies with transports
// given every way, members with ships and heroes, planets restricting them and closed to invasion, raids' constants;
// random galaxies of planets held, corrupted, siphoned and with stations, garrisons, structures and battles' structures;
// fleets of transports, companies and ships, pathfinders and raiders; then random steps: types asked, companies
// embarked, raised, landed and sent to invade, land battles' results applied, raids, bounties, owners changed,
// corruption started, pathfinders chosen and marked, planets reached and units moved between fleets; and the galaxy
// after each.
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
const invasion = await import(url('game/invasion.js'));
const { galacticBounty } = await import(url('game/galacticbounty.js'));
const raid = await import(url('game/raid.js'));
const manage = await import(url('game/fleetmanagement.js'));
const corruption = await import(url('game/galacticcorruption.js'));
const { onOrbit } = await import(url('game/galaxy.js'));
const { setDiplomacy } = await import(url('game/galacticrelation.js'));
const { overrideState } = await import(url('game/abilityoverride.js'));

const FACTIONS = ['Empire', 'Rebel', 'Hutts', 'Neutral'];
const YES = ['yes', 'no', 'TRUE', ''];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const PLANETS = 5;
const COMPANIES = ['Troopers', 'Tanks', 'HeroCo', 'Mixed'];
const OTHERS = ['Transport', 'Shuttle', 'Cruiser', 'Base'];
const PLANET_TYPES = ['NalHutta', 'Moon', 'nalhutta_story'];

const company = name => `<GroundCompany Name="${name}">${element('Behavior', random.pick(['DUMMY_GROUND_COMPANY', 'dummy_ground_company', 'DUMMY_GROUND_COMPANY, SELECTABLE', 'DUMMY_GROUND_COMPANY', 'NOTHING']))}` +
  `${maybe('Company_Transport_Unit', ['Transport', 'Transport', 'Shuttle, Transport', 'Missing', ''], 0.92)}` +
  `${name === 'HeroCo' ? element('Company_Units', random.pick(['HeroMan', 'HeroMan, Man'])) : element('Company_Units', random.pick(['Man', 'Man, Man2', 'Missing, Man2']))}` +
  `${name === 'HeroCo' ? '' : maybe('CategoryMask', ['Infantry', 'Vehicle', 'Infantry | Vehicle', 'hero'], 0.8)}` +
  `${maybe('Override_Bounty_SP', ['10', '-1', '7.5', '0', '12'], 0.8)}${maybe('Override_Bounty_MP', ['20', '2.5'], 0.4)}${maybe('Is_Generic_Hero', ['yes'], 0.1)}</GroundCompany>`;
const unitsFile = () => `<Units>${COMPANIES.map(company).join('')}` +
  `<GroundInfantry Name="Man">${maybe('Unique_Space_Unit', ['Fighter', 'Missing', ''], 0.6)}${maybe('CategoryMask', ['Infantry', 'Vehicle'], 0.7)}</GroundInfantry>` +
  `<GroundInfantry Name="Man2">${maybe('Unique_Space_Unit', ['Cruiser'], 0.4)}</GroundInfantry>` +
  `<GroundInfantry Name="HeroMan">${maybe('Is_Named_Hero', ['yes', 'no'], 0.9)}${maybe('CategoryMask', ['Hero', 'Infantry'], 0.8)}${maybe('Unique_Space_Unit', ['Fighter'], 0.3)}</GroundInfantry>` +
  `${OTHERS.map(name => `<SpaceUnit Name="${name}">${name === 'Base' ? element('Behavior', 'DUMMY_GROUND_STRUCTURE') : ''}` +
    `${maybe('Override_Bounty_SP', ['15', '3'], 0.5)}${maybe('CategoryMask', ['Capital', 'Infantry'], 0.3)}${maybe('Is_Named_Hero', ['yes'], 0.1)}` +
    `${name === 'Cruiser' && random.chance(0.5) ? '<Abilities><Galactic_Stealth_Ability/></Abilities>' : ''}</SpaceUnit>`).join('')}` +
  `<SpaceUnit Name="Fighter"/>` +
  `${PLANET_TYPES.map(name => `<Planet Name="${name}">${maybe('Planet_Restricted_Unit_Types', ['Tanks', 'troopers, HeroCo'], 0.25)}` +
    `${maybe('Planet_Restricted_Unit_Categories', ['Vehicle', 'infantry'], 0.25)}${maybe('Planet_Surface_Accessible', YES, 0.3)}` +
    `${maybe('Planet_Capture_Bonus_Reward', ['100', '0'], 0.4)}</Planet>`).join('')}</Units>`;
const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">${maybe('Benefits_From_Corruption', YES, name === 'Hutts' ? 0.9 : 0.2)}` +
  `${maybe('Is_Playable', ['yes', 'no'], 0.8)}` +
  `${maybe('Allies', FACTIONS, 0.3)}${maybe('Enemies', ['Empire, Rebel, Hutts', 'rebel', 'EMPIRE', 'Hutts'], 0.8)}${name === 'Neutral' ? maybe('Is_Neutral', ['yes'], 0.9) : ''}</Faction>`).join('')}</Factions>`;
const constantsFile = () => `<GameConstants>${maybe('Max_Ground_Forces_On_Planet', ['10', '3', '1', '0'], 0.7)}` +
  `${maybe('Raid_Force_Required_Faction', ['Rebel', ' rebel ', 'Empire', ''], 0.3)}` +
  `${maybe('Raid_Force_Limited_Object_Category_Mask', ['Infantry', 'Infantry | Vehicle', 'vehicle,infantry'], 0.8)}` +
  `${maybe('Raid_Force_Free_Object_Category_Mask', ['Hero', 'Vehicle', 'hero capital'], 0.7)}${maybe('Raid_Force_Max_Limited_Objects', ['1', '2', '3'], 0.8)}` +
  `${maybe('Raid_Force_Max_Heros', ['0', '1'], 0.7)}${maybe('Pathfinder_Slot_Index', ['-1', '999', '-1.5', '3'], 0.6)}` +
  `${maybe('Preferred_Pathfinder_Types', ['Troopers, Tanks', 'tanks', 'HeroCo, Transport', 'Cruiser'], 0.8)}` +
  `${maybe('Default_Bounty_By_Category_SP', ['Infantry, 5, Vehicle, 12', 'Capital, 30'], 0.5)}${maybe('Default_Bounty_By_Category_MP', ['Infantry, 50'], 0.3)}` +
  `<Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet></GameConstants>`;

const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire', null]);
const side = () => random.pick(FACTIONS);
const unitOf = (space) => {
  const pick = random.next();
  if (space && pick < 0.5) return { type: random.pick(['Transport', 'Shuttle']), carries: random.pick(COMPANIES), owner: random.chance(0.3) ? owner() : null };
  if (pick < 0.8) return { type: random.pick(COMPANIES), carries: null, owner: random.chance(0.6) ? side() : owner() };
  return { type: random.pick(OTHERS), carries: null, owner: random.chance(0.5) ? side() : owner() };
};
const decorate = u => ({ ...u, dead: random.chance(0.08), pathfinder: random.chance(0.1), raiding: random.chance(0.1),
  unitName: random.pick([null, null, null, 'Rex', '']) });
function galaxyOf() {
  const planets = Array.from({ length: PLANETS }, (_, index) => ({ index, type: random.pick(PLANET_TYPES), pos: [index * 20, 0, 0],
    owner: random.chance(0.85) ? side() : owner(), station: random.chance(0.4), stationOwner: random.chance(0.6) ? null : owner(),
    spaceLevel: random.pick([0, 1, 2]), background: random.chance(0.05), destroyed: random.chance(0.05), invasionEnabled: random.pick([null, null, true, false]),
    corruption: random.pick([null, -1, 3, 3, 4]), work: random.pick([null, null, 'corrupt', 'remove']), siphon: random.chance(0.8) ? null : side(),
    politicalOwner: random.chance(0.8) ? null : owner(),
    garrison: Array.from({ length: random.whole(0, 4) }, () => decorate(unitOf(false))), held: random.chance(0.7),
    ground: Array.from({ length: random.whole(0, 2) }, () => decorate({ type: 'Base', carries: null, owner: owner() })),
    orbital: Array.from({ length: random.whole(0, 1) }, () => decorate({ type: 'Base', carries: null, owner: owner() })),
    tactical: Array.from({ length: random.whole(0, 2) }, () => ({ type: 'Base', owner: owner(), position: [random.whole(0, 9), random.whole(0, 9)] })) }));
  const links = Array.from({ length: PLANETS }, () => []);
  for (let a = 0; a < PLANETS; a++) for (let b = a + 1; b < PLANETS; b++) if (random.chance(0.5)) {
    links[a].push({ to: b, route: null, cost: 20 });
    links[b].push({ to: a, route: null, cost: 20 });
  }
  // Garrisons mostly of their planet's owner, and fleets mostly at their own planets, so companies embark and land.
  for (const p of planets) if (p.held) for (const u of p.garrison) if (random.chance(0.8)) u.owner = p.owner;
  for (const p of planets) delete p.held;
  const fleets = Array.from({ length: random.whole(1, 6) }, () => ({ owner: random.chance(0.9) ? side() : owner(), planet: random.whole(0, PLANETS - 1),
    slot: random.pick([null, 0, 1, 2]), leg: random.chance(0.1), units: Array.from({ length: random.whole(1, 4) }, () => decorate(unitOf(true))) }));
  for (const f of fleets) if (random.chance(0.5)) {
    const own = planets.filter(p => p.owner === f.owner);
    if (own.length) f.planet = random.pick(own).index;
    if (random.chance(0.5)) f.units = f.units.map(u => ({ ...u, type: random.pick(['Transport', 'Shuttle']), carries: random.pick(COMPANIES) }));
  }
  const players = FACTIONS.filter(() => random.chance(0.9)).map(faction => ({ faction, credits: random.pick([0, 100, 5000]), bounty: random.pick([0, 0, 7]) }));
  return { planets, links, fleets, players, humans: random.chance(0.4) ? FACTIONS.filter(() => random.chance(0.5)).map(f => f.toUpperCase()) : null,
    active: random.pick(['Empire', 'Rebel']), aiPathfinders: random.chance(0.7), time: random.pick([0, 12.5, 100]) };
}

const liveUnit = u => ({ type: db.type(u.type), ...(u.carries ? { carries: db.type(u.carries) } : {}), owner: u.owner, dead: u.dead,
  ...(u.pathfinder ? { pathfinder: true } : {}), ...(u.raiding ? { raiding: true } : {}), ...(u.unitName === null ? {} : { unitName: u.unitName }) });
function live(held) {
  const g = {
    planets: held.planets.map(p => {
      const planet = { index: p.index, type: db.type(p.type), pos: p.pos.slice(), owner: p.owner, station: p.station ? db.type('Cruiser') : null,
        stationOwner: p.stationOwner, spaceLevel: p.spaceLevel, background: p.background, destroyed: p.destroyed,
        garrison: p.garrison.map(liveUnit), groundStructures: p.ground.map(liveUnit), orbitalStructures: p.orbital.map(liveUnit),
        tacticalStructures: p.tactical.map(u => ({ type: db.type(u.type), owner: u.owner, position: u.position.slice() })) };
      if (p.invasionEnabled !== null) planet.invasionEnabled = p.invasionEnabled;
      if (p.corruption !== null) planet.currentCorruption = p.corruption;
      if (p.work) Object.assign(planet, { corruptionKind: p.work, corruptionPending: p.work === 'corrupt' ? 2 : -1, corruptionStart: 1, corruptionEnd: 11 });
      if (p.siphon) Object.assign(planet, { creditSiphonOwner: p.siphon, creditSiphonPct: 0.3, creditSiphonEnd: 50, creditSiphonAmount: 4, creditSiphonType: 'X' });
      if (p.politicalOwner !== null) planet.politicalOwner = p.politicalOwner;
      return planet;
    }),
    links: held.links.map(list => list.map(l => ({ ...l }))), routes: [],
    fleets: held.fleets.map(f => ({ owner: f.owner, planet: f.leg ? -1 : f.planet, pos: null, path: [], dest: -1,
      leg: f.leg ? { a: f.planet, b: (f.planet + 1) % PLANETS, from: [0, 0, 0], to: [1, 0, 0], dir: [1, 0, 0], speed: 1, t: 0 } : null,
      ...(f.slot === null ? {} : { slot: f.slot }), units: f.units.map(liveUnit) })),
    players: held.players.map(p => ({ ...p })), active: held.active, aiPathfinders: held.aiPathfinders, time: held.time
  };
  if (held.humans) g.humans = held.humans.slice();
  g.storyEntry = (fleet, planet) => planet.index % 2 === 0;
  return g;
}

const name = t => t?.name ?? null;
const unitDump = u => [name(u.type), name(u.carries), u.owner ?? null, !!u.dead, !!u.pathfinder, !!u.raiding];
const dump = g => JSON.parse(JSON.stringify({
  fleets: g.fleets.map(f => [f.owner ?? null, f.planet, f.slot ?? null, f.leg ? [f.leg.a, f.leg.b] : null, f.path, f.dest, !!f.humanOrder,
    f.units.map(unitDump)]),
  planets: g.planets.map(p => [p.owner ?? null, name(p.station), p.stationOwner ?? null, p.spaceLevel, p.garrison.map(unitDump),
    p.groundStructures.map(unitDump), p.orbitalStructures.map(unitDump), (p.tacticalStructures || []).map(u => [name(u.type), u.owner ?? null, u.position]),
    p.currentCorruption ?? null, p.corruptionKind ?? null, p.corruptionPending ?? null, encode(p.corruptionStart ?? 0), encode(p.corruptionEnd ?? 0),
    p.creditSiphonOwner === -1 ? null : p.creditSiphonOwner ?? null, encode(p.creditSiphonPct ?? null), p.politicalOwner ?? null]),
  players: g.players.map(p => [encode(p.credits), encode(p.bounty ?? 0)])
}));

let events = [];
const some = (list, chance = 0.5) => (random.chance(0.4) ? null : list.map((_, i) => i).filter(() => random.chance(chance)));
function step(g) {
  const pick = random.next(), p = random.whole(0, PLANETS - 1), f = random.whole(0, g.fleets.length - 1), fleet = g.fleets[f];
  events = [];
  const done = (op, extra, answer) => ({ op, ...extra, answer, events, after: dump(g) });
  if (pick < 0.08) {
    const units = g.fleets.flatMap(x => x.units).concat(g.planets.flatMap(x => x.garrison));
    if (!units.length) return { op: 'none' };
    const at = random.whole(0, units.length - 1), u = units[at];
    return { op: 'types', at, answer: [name(invasion.carriedCompany(u)), name(invasion.companyTransport(invasion.carriedCompany(u))),
      name(invasion.tacticalTransportType(u)), name(invasion.companySpaceForm(invasion.carriedCompany(u))), name(invasion.spaceBattleType(u))] };
  }
  if (pick < 0.2) {
    const who = random.chance(0.7) ? g.planets[p].owner : owner(), records = some(g.planets[p].garrison);
    const into = random.chance(0.3) && fleet ? f : null, slot = random.pick([undefined, undefined, 0, 1, 2, 1.5, 3]), fresh = random.chance(0.2);
    const out = invasion.embarkGround(g, p, who, { records: records && records.map(i => g.planets[p].garrison[i]), fleet: into === null ? null : fleet,
      ...(slot === undefined ? {} : { slot }), fresh });
    return done('embark', { p, owner: who ?? null, records, fleet: into, slot: slot ?? null, fresh }, out ? g.fleets.indexOf(out) : null);
  }
  if (pick < 0.27) {
    const who = random.chance(0.7) ? g.planets[p].garrison[0]?.owner ?? owner() : owner();
    const out = invasion.raiseGround(g, g.planets[p], who);
    return done('raise', { p, owner: who ?? null }, out ? g.fleets.indexOf(out) : null);
  }
  if (!fleet) return { op: 'none' };
  const q = random.chance(0.7) ? Math.max(0, fleet.planet) : p;
  if (pick < 0.33) {
    const raiding = random.chance(0.3);
    return { op: 'canLand', f, p: q, raid: raiding, answer: invasion.canLand(g, fleet, q, { raid: raiding }) };
  }
  if (pick < 0.43) {
    const raiding = random.chance(0.3), records = some(fleet.units);
    const out = invasion.landFriendly(g, fleet, q, { records: records && records.map(i => fleet.units[i]), raid: raiding });
    return done('land', { f, p: q, records, raid: raiding }, out);
  }
  if (pick < 0.48) {
    const who = random.chance(0.8) ? fleet.owner : owner();
    return { op: 'forces', p: q, owner: who ?? null, answer: invasion.invasionForces(g, q, who) };
  }
  if (pick < 0.6) {
    const attacker = fleet.owner ?? side(), defender = random.chance(0.8) ? g.planets[q].owner : owner();
    const forces = invasion.invasionForces(g, q, attacker).map(x => x.gid);
    const ids = [...forces, ...g.planets[q].garrison.map((_, i) => 'g:' + i), ...g.planets[q].groundStructures.map((_, i) => 's:' + i), '9:9'];
    const participants = random.chance(0.1) ? null : forces.filter(() => random.chance(0.85)).concat(random.chance(0.1) ? ['9:9'] : []);
    const r = { planet: q, sides: random.chance(0.05) ? null : [attacker, defender], winner: random.pick(['attacker', 'defender', 'attacker']),
      participants, alive: ids.filter(() => random.chance(0.6)),
      ...(random.chance(0.5) ? { tacticalStructures: Array.from({ length: random.whole(0, 2) }, () => ({ type: random.pick(['Base', 'Missing']),
        owner: random.pick([attacker, defender]), position: [random.whole(0, 9), random.whole(0, 9), 0] })) } : {}) };
    invasion.applyInvasionResult(g, r);
    return done('apply', { result: JSON.parse(JSON.stringify(r)) }, null);
  }
  if (pick < 0.68) return { op: 'raid', f, p, answer: [raid.isRaidForce(fleet), raid.raidCapable(g, fleet, p)] };
  if (pick < 0.74) {
    const u = random.pick(fleet.units), at = random.chance(0.9) ? p : null, killer = random.chance(0.5) ? 'Hutts' : random.chance(0.8) ? side() : owner(), who = random.chance(0.8) ? side() : owner();
    const bountyOn = random.chance(0.9), net = random.chance(0.3);
    const paid = galacticBounty({ galaxy: g, story: bountyOn ? {} : { bountyOn: false }, setup: { net } }, u, at === null ? null : g.planets[at], who, killer);
    return done('bounty', { f, unit: fleet.units.indexOf(u), at, owner: who ?? null, killer: killer ?? null, bountyOn, net }, encode(paid));
  }
  if (pick < 0.78) {
    const old = random.chance(0.7) ? g.planets[p].owner : owner(), next = owner();
    corruption.ownerChanged({ galaxy: g }, g.planets[p], old, next);
    return done('owner', { p, old: old ?? null, next: next ?? null }, null);
  }
  if (pick < 0.82) {
    const kind = random.pick([-1, 0, 3, 7, 8]), seconds = random.pick([0, -1, 5]), removal = random.chance(0.4);
    const answer = removal ? corruption.startRemoval({ galaxy: g }, g.planets[p], seconds) : corruption.startCorruption({ galaxy: g }, g.planets[p], kind, seconds);
    return done('start', { p, kind, seconds, removal }, answer);
  }
  if (pick < 0.87) {
    const who = random.chance(0.8) ? fleet.owner : owner();
    const chosen = manage.aiPathfinder(g, who, fleet.units);
    const mark = random.chance(0.5) ? (chosen ? fleet.units.indexOf(chosen) : random.whole(0, fleet.units.length)) : null;
    manage.markPathfinder(fleet, mark === null ? null : fleet.units[mark] ?? { type: null });
    return done('pathfinder', { f, owner: who ?? null, mark }, [chosen ? fleet.units.indexOf(chosen) : null, manage.pathfinderAuto()]);
  }
  if (pick < 0.9) return { op: 'reach', p, answer: [...manage.reachableFleetPlanets(g, p)] };
  if (pick < 0.93) {
    const who = random.chance(0.8) ? fleet.owner : owner(), slot = random.pick([undefined, 0, 1, 2]);
    const out = slot === undefined ? manage.orbitalFleet(g, p, who) : manage.orbitalFleet(g, p, who, slot);
    return { op: 'orbital', p, owner: who ?? null, slot: slot ?? null, answer: out ? g.fleets.indexOf(out) : null };
  }
  const who = random.chance(0.85) ? fleet.owner : owner(), slot = random.pick([0, 1, 2, 3, 1.5, -1]), records = some(fleet.units, 0.6);
  const target = random.chance(0.3) ? random.whole(0, g.fleets.length - 1) : null;
  const out = manage.transferFleetUnits(g, fleet, who, slot, records && records.map(i => fleet.units[i]), target === null ? null : g.fleets[target]);
  return done('transfer', { f, owner: who ?? null, slot, records, target }, out ? g.fleets.indexOf(out) : null);
}

const cases = [];
const tally = { steps: 0, embarked: 0, landed: 0, applied: 0, captured: 0, raids: 0, paid: 0, moved: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  setDiplomacy(null);
  overrideState.any = false;
  const held = galaxyOf(), g = live(held);
  const off = [onOrbit((pl, who, units) => events.push(['orbit', pl.index, who ?? null, units.map(u => name(u.type))])),
    invasion.onLanded((_, pl, u) => events.push(['landed', pl.index, pl.garrison.indexOf(u)]))];
  const steps = Array.from({ length: random.whole(1, 10) }, () => step(g)).filter(s => s.op !== 'none');
  off.forEach(f => f());
  tally.steps += steps.length;
  tally.embarked += steps.filter(s => s.op === 'embark' && s.answer !== null).length;
  tally.landed += steps.filter(s => s.op === 'land' && s.answer).length;
  tally.applied += steps.filter(s => s.op === 'apply').length;
  tally.captured += steps.filter(s => s.op === 'apply' && s.result.winner === 'attacker' && s.result.sides && s.result.participants).length;
  tally.raids += steps.filter(s => s.op === 'raid' && s.answer[1]).length;
  tally.paid += steps.filter(s => s.op === 'bounty' && s.answer > 0).length;
  tally.moved += steps.filter(s => s.op === 'transfer' && s.answer !== null).length;
  cases.push({ texts, galaxy: JSON.parse(JSON.stringify(held, (k, v) => (typeof v === 'number' ? encode(v) : v))), steps });
}

write(given, cases, tally);
