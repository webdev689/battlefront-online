// Corruption through the reference's own `galacticcorruption.js` (its random stream seeded for each case; battles'
// retreats by its `GalacticBattles`; the story heard despawning), on random databases read by its `loadGameData`:
// planet types offering up to three kinds of corruption written every way, with costs, units, missions, planets,
// maps, modes, bonuses and unlocks; companies, heroes and units that are or are not spent; factions that gain from
// corruption, allied and neutral; abilities that remove and siphon; galaxies of planets controlled, corrupted, at work,
// barred, siphoned, with stations, garrisons and structures, fleets in orbit and in jumps, and players with missions
// done and types unlocked; then random steps: choices, kinds named, checks, requirements, the AI's picks, corruption
// activated and executed for the AI and humans with missions allowed or not, the step, corruption set at once,
// missions' results, removal and siphons; with the galaxy after each.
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
const cor = await import(url('game/galacticcorruption.js'));
const { GalacticBattles } = await import(url('game/galacticbattles.js'));
const { seedSim, simRandomState } = await import(url('game/simrandom.js'));
const { setDiplomacy } = await import(url('game/galacticrelation.js'));

const FACTIONS = ['Rebel', 'Empire', 'Underworld', 'Neutral'];
const KINDS = ['Intimidation', 'PIRACY', 'corruption_kidnapping', 'Racketeering', 'Corrupt_Militia', 'Bribery', 'Black_Market', 'Bonded_Citizens', 'Nothing'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const PLANETS = 4;
const corruptionSlots = () => [1, 2, 3].map(n => {
  const t = tag => `Corruption_${n}_${tag}`;
  return `${maybe(t('Type'), KINDS, 0.8)}${maybe(t('Credit_Cost'), ['0', '100', '500', '-5'], 0.7)}${maybe(t('Required_Unit_Type'), ['Thugs', 'Smuggler', 'Goon, Thugs', 'Missing', 'Goon'], 0.5)}` +
    `${maybe(t('Required_Unit_Count'), ['1', '2', '0'], 0.6)}${maybe(t('Required_Mission_Type'), KINDS, 0.3)}${maybe(t('Required_Mission_Count'), ['1', '2'], 0.4)}` +
    `${maybe(t('Required_Planets'), ['P0', 'p1, Missing', 'P1'], 0.3)}${maybe(t('Tactical_Map_Name'), ['Map_A', 'Map_A', ' '], 0.8)}${maybe(t('Tactical_Script_Name'), ['Plot'], 0.3)}` +
    `${maybe(t('Tactical_Game_Mode'), ['Land', 'SPACE', 'Land', 'other'], 0.8)}${maybe(t('Success_Credit_Bonus'), ['0', '250', '-3'], 0.5)}${maybe(t('Success_Unlock_Unit_Type'), ['U0', 'U1', 'Missing'], 0.5)}`;
}).join('');
const unitsFile = () => `<Units>` +
  `<GroundCompany Name="Thugs">${element('Behavior', 'DUMMY_GROUND_COMPANY')}${element('Company_Units', 'Goon')}${maybe('Company_Transport_Unit', ['Transport'], 0.8)}` +
  `${maybe('Destroy_When_Used_As_Corruption_Prereq', ['no', 'yes'], 0.4)}</GroundCompany><GroundInfantry Name="Goon"/><Squadron Name="Wing">${element('Squadron_Units', 'Goon')}</Squadron>` +
  `<SpaceUnit Name="Smuggler">${maybe('Is_Named_Hero', ['yes', 'no'], 0.8)}${maybe('Destroy_When_Used_As_Corruption_Prereq', ['no', 'yes'], 0.4)}</SpaceUnit>` +
  `<SpaceUnit Name="Transport"/><SpaceUnit Name="Cruiser"><Hyperspace>yes</Hyperspace></SpaceUnit><SpaceUnit Name="Base"/>` +
  `<SpaceUnit Name="U0">${maybe('Build_Cost_Credits', ['100', '0'], 0.9)}</SpaceUnit><SpaceUnit Name="U1">${element('Build_Cost_Credits', '50')}</SpaceUnit>` +
  `<SpaceUnit Name="Agent">${maybe('Is_Generic_Hero', ['yes', 'no'], 0.6)}<Abilities><Corruption_Ability>` +
  `${maybe('Corruption_Removal_Cost_Multiplier', ['1', '0.5', '-1', '0'], 0.6)}${maybe('Corruption_Removal_Time_In_Secs', ['10', '0', '3.5'], 0.6)}` +
  `${maybe('Min_Siphon_Percentage', ['0.1', '-0.2', '0.5'], 0.7)}${maybe('Max_Siphon_Percentage', ['0.3', '1.5'], 0.6)}${maybe('Siphon_Duration_In_Cycles', ['1', '3', '0'], 0.7)}` +
  `${maybe('Min_Respawn_Time', ['10'], 0.5)}${maybe('Max_Respawn_Time', ['20'], 0.5)}</Corruption_Ability></Abilities></SpaceUnit>` +
  `${[0, 1].map(i => `<Planet Name="P${i}">${corruptionSlots()}${maybe('Planet_Retains_Residual_Influence', ['no', 'yes'], 0.2)}` +
    `${maybe('Planet_Corruption_Removal_Base_Cost', ['2000', '0', '150'], 0.6)}${maybe('Planet_Vigilance', ['yes'], 0.2)}${maybe('Planet_Capture_Bonus_Reward', ['100'], 0.5)}</Planet>`).join('')}</Units>`;
const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">${name === 'Underworld' ? maybe('Benefits_From_Corruption', ['yes'], 0.9) : ''}` +
  `${name === 'Neutral' ? maybe('Is_Neutral', ['yes'], 0.9) + maybe('Is_Playable', ['yes'], 0.5) : ''}${maybe('Allies', FACTIONS, 0.15)}${maybe('Enemies', ['Rebel, Empire, Underworld'], 0.5)}</Faction>`).join('')}</Factions>`;
const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire', null]);
// The acting side: mostly a player of the three that corrupt.
const actorSide = () => random.pick(['Underworld', 'Underworld', 'Rebel', 'Empire', 'empire', null]);
const unit = () => ({ type: random.pick(['Thugs', 'Thugs', 'Smuggler', 'Cruiser', 'Agent', 'Wing']), owner: owner(), dead: random.chance(0.05) });
function galaxyOf() {
  const planets = Array.from({ length: PLANETS }, (_, index) => ({ index, type: `P${random.whole(0, 1)}`, owner: owner(), politicalOwner: random.chance(0.85) ? null : owner(),
    background: random.chance(0.05), destroyed: random.chance(0.05), corruption: random.pick([null, -1, -1, 3, 4, 6]),
    work: random.pick([null, null, null, 'corrupt', 'remove']), pending: random.pick([-1, 2, 4]), end: random.pick([0, 5, 12, 4.00000005, 20.00000005]), restricted: random.chance(0.1),
    siphon: random.chance(0.8) ? null : owner(), station: random.chance(0.4), garrison: Array.from({ length: random.whole(0, 3) }, unit),
    ground: Array.from({ length: random.whole(0, 2) }, () => ({ type: 'Base', owner: owner(), dead: false })) }));
  const links = Array.from({ length: PLANETS }, (_, a) => Array.from({ length: PLANETS }, (_, b) => b).filter(b => b !== a).map(b => ({ to: b, route: null, cost: 20 })));
  const fleets = Array.from({ length: random.whole(0, 5) }, () => ({ owner: random.chance(0.5) ? actorSide() : owner(), planet: random.whole(0, PLANETS - 1), leg: random.chance(0.3),
    units: Array.from({ length: random.whole(1, 3) }, unit) }));
  const players = FACTIONS.filter(() => random.chance(0.85)).map(faction => ({ faction, credits: random.pick([0, 120, 600, 5000, 5000, 600.1]),
    missions: Array.from({ length: 8 }, () => random.pick([0, 0, 1, 2])), unlocked: random.chance(0.3) ? ['U0'] : [] }));
  return { planets, links, fleets, players, time: random.pick([0, 4, 20, 4, 20]), seed: random.whole(0, 2 ** 32 - 1) };
}
function live(held) {
  const u = x => ({ type: db.type(x.type), ...(x.owner === null ? {} : { owner: x.owner }), dead: x.dead });
  return {
    planets: held.planets.map(p => ({ index: p.index, type: db.type(p.type), pos: [p.index * 20, 0, 0], owner: p.owner, ...(p.politicalOwner === null ? {} : { politicalOwner: p.politicalOwner }),
      background: p.background, destroyed: p.destroyed, ...(p.corruption === null ? {} : { currentCorruption: p.corruption }),
      ...(p.work ? { corruptionKind: p.work, corruptionPending: p.pending, corruptionStart: 0, corruptionEnd: p.end } : {}), corruptionRestricted: p.restricted,
      ...(p.siphon ? { creditSiphonOwner: p.siphon, creditSiphonPct: 0.2 } : {}), station: p.station ? db.type('Base') : null, stationOwner: null, spaceLevel: p.station ? 1 : 0,
      garrison: p.garrison.map(u), groundStructures: p.ground.map(u), orbitalStructures: [] })),
    links: held.links.map(l => l.map(x => ({ ...x }))), routes: [],
    fleets: held.fleets.map(f => ({ owner: f.owner, planet: f.leg ? -1 : f.planet, pos: null, path: [], dest: -1,
      leg: f.leg ? { a: f.planet, b: (f.planet + 1) % PLANETS, from: [0, 0, 0], to: [1, 0, 0], dir: [1, 0, 0], speed: 1, t: 0 } : null, units: f.units.map(u) })),
    players: held.players.map(p => ({ faction: p.faction, credits: p.credits, corruptionMissions: p.missions.slice(), unlockedTypes: p.unlocked.slice() })),
    time: held.time
  };
}
const name = t => t?.name ?? null;
const placeOf = (g, x) => {
  for (const [fi, f] of g.fleets.entries()) if (f.units.includes(x)) return ['fleet', fi, f.units.indexOf(x)];
  for (const p of g.planets) if (p.garrison.includes(x)) return ['garrison', p.index, p.garrison.indexOf(x)];
  return null;
};
const units = list => list.map(x => [name(x.type), name(x.carries), x.owner ?? null, !!x.dead]);
const dump = g => JSON.parse(JSON.stringify({
  planets: g.planets.map(p => [p.owner ?? null, p.currentCorruption ?? null, p.corruptionKind ?? null, p.corruptionPending ?? null, encode(p.corruptionEnd ?? 0),
    encode(p.corruptionLast ?? 0), name(p.station), units(p.garrison), units(p.groundStructures), (p.killedHeroes || []).map(e => [e.type, encode(e.dueFrame)]),
    p.creditSiphonOwner === -1 ? null : p.creditSiphonOwner ?? null, encode(p.creditSiphonPct ?? null), encode(p.creditSiphonEnd ?? 0), p.creditSiphonType ?? null]),
  fleets: g.fleets.map(f => [f.owner ?? null, f.planet, f.leg ? [f.leg.a, f.leg.b] : null, f.dest, units(f.units)]),
  players: g.players.map(p => [encode(p.credits), p.corruptionMissions, p.unlockedTypes]), random: simRandomState() }));

let despawned = [], acting = null;
const choiceRow = c => [c.slot, c.type, encode(c.cost), c.units.map(name), encode(c.unitCount), c.missionType, encode(c.missionCount), c.planets, c.map, c.script, c.mode, encode(c.bonus), c.unlock];
function step(g, game) {
  const pick = random.next(), p = random.whole(0, PLANETS - 1), pl = g.planets[p], who = actorSide();
  despawned = [];
  const choices = cor.choicesOf(pl.type);
  const agent = { type: db.type(random.pick(['Agent', 'Smuggler', 'Thugs'])), owner: who };
  const done = (op, extra, answer) => ({ op, ...extra, answer, despawned, mission: game.pendingLinkedTactical ? (r => [r.planet, r.mode, r.attacker ?? null, r.defender ?? null, r.map, r.plot, r.corruption.type])(game.pendingLinkedTactical) : null, after: dump(g) });
  game.pendingLinkedTactical = null;
  if (pick < 0.08) return { op: 'choices', p, answer: choices.map(choiceRow) };
  if (pick < 0.11) { const n = random.pick([...KINDS, 'CORRUPTION_PIRACY', ' bribery ']); return { op: 'named', name: n, answer: cor.typeNamed(n) }; }
  if (pick < 0.18) return { op: 'can', p, owner: who, answer: [cor.canCorrupt(game, { owner: who }, pl), cor.canRemove(game, { owner: who }, pl)] };
  const pl2 = random.whole(0, g.players.length - 1), player = g.players[pl2];
  if (pick < 0.28) {
    if (!player || !choices.length) return { op: 'none' };
    const c = random.whole(0, choices.length - 1), r = cor.requirements(game, player, choices[c]);
    return { op: 'requirements', p, pl: pl2, c, answer: [r.credits, r.missions, r.planets, r.units, r.haveUnits, r.haveMissions] };
  }
  if (pick < 0.34) {
    if (!player) return { op: 'none' };
    const c = cor.aiPick(game, player, choices);
    return { op: 'pick', p, pl: pl2, answer: [c ? choices.indexOf(c) : null, simRandomState()] };
  }
  const side = random.pick(['ai', 'ai', 'local', 'remote']);
  Object.assign(game, { isHuman: () => side !== 'ai', me: side === 'local' ? who : 'Nobody', setup: { noCorruptionMission: random.chance(0.2), net: random.chance(0.2) },
    linkedMission: random.chance(0.1) ? {} : null, battle: null });
  const flags = { side, missions: !game.setup.noCorruptionMission && !game.setup.net, busy: !!game.linkedMission };
  const inGalaxy = random.chance(0.4) && g.fleets.some(f => f.units.length);
  const actor = inGalaxy ? (() => { const f = random.pick(g.fleets.filter(x => x.units.length)); return random.pick(f.units); })() : agent;
  const actorHeld = inGalaxy ? placeOf(g, actor) : null;
  if (inGalaxy && actor.owner === undefined) actor.owner = null;
  const by = inGalaxy ? { type: actor.type, owner: who, record: actor } : agent;
  acting = by;
  if (pick < 0.5) return done('activate', { p, actor: name(by.type), owner: who, place: actorHeld, flags }, cor.activateCorruption(game, by, pl, null));
  if (pick < 0.62) {
    if (!choices.length) return { op: 'none' };
    const c = random.whole(0, choices.length - 1);
    return done('execute', { p, c, actor: name(by.type), owner: who, place: actorHeld, flags }, cor.executeCorruption(game, by, pl, choices[c]));
  }
  if (pick < 0.74) {
    const dt = random.pick([0, 1, 5, 12]);
    g.time += dt;
    cor.stepCorruption(game);
    return done('step', { dt }, null);
  }
  if (pick < 0.8) { const k = random.pick([-1, 0, 4, 6]); cor.setCorruptionNow(game, pl, k); return done('now', { p, kind: k }, null); }
  if (pick < 0.85) {
    const k = random.whole(0, 7), won = random.chance(0.6);
    cor.missionResult(game, { corruption: { planet: p, type: k }, attacker: who }, won);
    return done('result', { p, kind: k, owner: who, won }, null);
  }
  const ability = db.type('Agent').sub('Abilities').flatMap(n => n.children)[0];
  if (pick < 0.92) return done('removal', { p, owner: who }, cor.activateRemoval(game, { owner: who }, pl, ability));
  acting = agent;
  return done('siphon', { p, owner: who, actor: name(agent.type) }, cor.activateSiphon(game, agent, pl, ability));
}

const cases = [];
const tally = { steps: 0, corrupted: 0, missions: 0, revolts: 0, siphons: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': `<GameConstants><Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet>${maybe('Fiscal_Cycle_Time_In_Secs', ['30', '45.5'], 0.5)}${maybe('Default_Hero_Respawn_Time', ['30'], 0.5)}</GameConstants>`,
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  setDiplomacy(null);
  const held = galaxyOf(), g = live(held);
  const game = { galaxy: g, me: 'Nobody', story: { despawn: x => despawned.push(x === acting ? 'actor' : placeOf(g, x.record || x)) }, ai: { invalidate() {}, plans: {} } };
  game.battles = new GalacticBattles(game);
  seedSim(held.seed);
  const steps = Array.from({ length: random.whole(1, 10) }, () => step(g, game)).filter(s => s.op !== 'none');
  tally.steps += steps.length;
  tally.corrupted += steps.filter(s => (s.op === 'activate' || s.op === 'execute') && s.answer).length;
  tally.missions += steps.filter(s => s.mission).length;
  tally.revolts += steps.filter(s => s.op === 'step' || s.op === 'now').filter(s => s.after.planets.some(q => q[0] === 'Neutral')).length;
  tally.siphons += steps.filter(s => s.op === 'siphon' && s.answer).length;
  cases.push({ texts, galaxy: JSON.parse(JSON.stringify(held, (k, v) => (typeof v === 'number' ? encode(v) : v))), steps });
}
write(given, cases, tally);
