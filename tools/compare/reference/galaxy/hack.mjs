// Hacking, spying and destroying planets through the reference's own `galactichack.js`, `galacticspy.js` and
// `planetdestruction.js`'s `destroyPlanet` (its random stream seeded for each case), on random databases read by its
// `loadGameData`: superweapons named every way, costs, respawn times, heroes named, tied to structures and in companies,
// spy abilities seeing each thing or not, with durations, ranges and despawns, factions allied, neutral and playable;
// galaxies of planets held, corrupted, siphoned, destroyed and in the background with garrisons, structures and fleets
// in orbit and in hyperspace; then random steps: checks, hacks activated for the AI and humans and executed paid and
// free, spies and planets destroyed; with the galaxy after each. An owner left out is left out, not null, as the
// reference keeps it: its counts of a faction's units tell the two apart.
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
const hack = await import(url('game/galactichack.js'));
const spy = await import(url('game/galacticspy.js'));
const { destroyPlanet } = await import(url('game/planetdestruction.js'));
const { seedSim, simRandomState } = await import(url('game/simrandom.js'));

const FACTIONS = ['Rebel', 'Empire', 'Underworld', 'Neutral'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const YES = ['yes', 'Yes', 'TRUE', '1', 'no', ' yes ', 'x'];
const SEES = ['See_Base_Levels', 'See_Credit_Income', 'See_Credit_Income_Breakdown', 'See_Num_Fleets', 'See_Fleet_Contents',
  'See_Ground_Company_Contents', 'See_Political_Control_Breakdown', 'See_Super_Weapons'];
const unitsFile = () => '<Units>' +
  `<SpaceUnit Name="Weapon">${maybe('Is_Named_Hero', ['yes'], 0.2)}</SpaceUnit><SpaceUnit Name="Ship"/>` +
  `<SpaceUnit Name="Hero">${maybe('Is_Named_Hero', ['yes', 'no'], 0.8)}${maybe('Respawn_Tied_To_Structure', ['Barracks'], 0.2)}</SpaceUnit>` +
  `<SpaceUnit Name="Barracks"/><GroundCompany Name="Crew">${element('Company_Units', random.pick(['Hero', 'Man', 'Missing']))}</GroundCompany><GroundInfantry Name="Man"/>` +
  `<SpaceUnit Name="Spy">${maybe('Galactic_Influence_Range', ['0', '1.5', '3', '-2', 'x'], 0.7)}<Abilities><System_Spy_Ability>` +
  `${SEES.map(t => maybe(t, YES, 0.4)).join('')}${maybe('Duration_In_Secs', ['10', '0', '-5', '7.5'], 0.6)}` +
  `${maybe('Activation_Style', ['Ground_Activated', 'ground_activated', 'Galactic_Automatic'], 0.6)}${maybe('Causes_Despawn', YES, 0.6)}` +
  `${maybe('Min_Respawn_Time', ['10', '0'], 0.6)}${maybe('Max_Respawn_Time', ['20', '5'], 0.6)}</System_Spy_Ability></Abilities></SpaceUnit>` +
  `<Planet Name="Moon">${maybe('Planet_Capture_Bonus_Reward', ['100', '0', '7.9', '-3'], 0.5)}</Planet></Units>`;
const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">${maybe('Allies', FACTIONS, 0.2)}` +
  `${maybe('Is_Playable', ['yes', 'no'], 0.6)}${name === 'Neutral' ? maybe('Is_Neutral', ['yes', 'no'], 0.85) : ''}</Faction>`).join('')}</Factions>`;
const owner = () => random.pick([...FACTIONS, 'rebel', ' Empire ', null]);
const unit = types => ({ type: random.pick(types), owner: random.chance(0.6) ? null : owner(), dead: random.chance(0.1),
  killer: random.chance(0.8) ? null : owner() });
function galaxyOf() {
  return {
    planets: [0, 1, 2, 3].map(index => ({ index, owner: owner(), background: random.chance(0.1), destroyed: random.chance(0.08),
      pos: [index * random.pick([1, 2]), random.pick([0, 1]), 0], corruption: random.pick([null, -1, 2, 5]),
      siphon: random.chance(0.3) ? owner() : null, found: random.chance(0.3),
      garrison: Array.from({ length: random.whole(0, 3) }, () => unit(['Hero', 'Crew', 'Man'])),
      ground: Array.from({ length: random.whole(0, 2) }, () => unit(['Barracks'])),
      tactical: Array.from({ length: random.whole(0, 2) }, () => ({ type: random.pick(['Barracks', 'Hero']), owner: owner() })) })),
    fleets: Array.from({ length: random.whole(0, 5) }, () => ({ owner: owner(), planet: random.whole(0, 3), leg: random.chance(0.15),
      units: Array.from({ length: random.whole(1, 3) }, () => ({ ...unit(['Weapon', 'Weapon', 'Ship', 'Hero', 'Crew']), carried: random.chance(0.15) })) })),
    players: FACTIONS.filter(() => random.chance(0.85)).map(faction => ({ faction, credits: random.pick([0, 50, 1000, 100000]) })),
    time: random.pick([0, 10, 3.5]), seed: random.whole(0, 2 ** 32 - 1)
  };
}
function live(held) {
  const u = x => ({ type: db.type(x.type), ...(x.owner === null ? {} : { owner: x.owner }), dead: x.dead,
    ...(x.killer === null ? {} : { finalBlowOwner: x.killer }) });
  const carried = x => (x.carried ? { ...u(x), type: db.type('Man'), carries: db.type(x.type) } : u(x));
  return {
    planets: held.planets.map(p => ({ index: p.index, name: `P${p.index}`, type: db.type('Moon'), ...(p.owner === null ? {} : { owner: p.owner }), background: p.background,
      destroyed: p.destroyed, pos: p.pos, garrison: p.garrison.map(u), groundStructures: p.ground.map(u), orbitalStructures: [],
      tacticalStructures: p.tactical.map(x => ({ type: db.type(x.type), ...(x.owner === null ? {} : { owner: x.owner }) })),
      ...(p.corruption === null ? {} : { currentCorruption: p.corruption }),
      ...(p.siphon === null ? {} : { creditSiphonOwner: p.siphon, creditSiphonPct: 0.25 }), creditSiphonFound: p.found })),
    fleets: held.fleets.map(f => ({ ...(f.owner === null ? {} : { owner: f.owner }), planet: f.planet, ...(f.leg ? { leg: {} } : {}), units: f.units.map(carried) })),
    players: held.players.map(p => ({ ...p })), time: held.time
  };
}
const name = t => t?.name ?? null;
const units = list => list.map(x => [name(x.carries || x.type), !!x.dead]);
const dump = g => JSON.parse(JSON.stringify({
  planets: g.planets.map(p => [p.owner ?? null, !!p.destroyed, units(p.garrison), units(p.groundStructures),
    (p.tacticalStructures || []).map(x => [name(x.type), x.owner ?? null]), encode(p.groundLevel ?? null), encode(p.structureSlots ?? null),
    p.currentCorruption ?? null, p.corruptionKind || null, encode(p.corruptionEnd ?? 0), p.creditSiphonOwner === -1 ? null : p.creditSiphonOwner ?? null,
    encode(p.creditSiphonPct ?? null), !!p.creditSiphonFound, p.politicalOwner ?? null,
    (p.killedHeroes || []).map(e => [e.type, e.owner ?? null, e.killer ?? null, encode(e.dueFrame)]),
    (p.visibilityModifiers || []).map(m => [m.owner ?? null, m.source, m.mask, encode(m.expires)])]),
  fleets: g.fleets.map(f => [f.owner ?? null, f.planet, units(f.units)]),
  credits: g.players.map(p => encode(p.credits)), rewards: g.players.map(p => p.captureRewards || []), random: simRandomState() }));
const ability = () => db.type('Spy').sub('Abilities').flatMap(n => n.children)[0];

function step(g) {
  const pick = random.next(), p = random.whole(0, 3), pl = g.planets[p];
  const playerOwner = g.players.length && random.chance(0.85) ? random.pick(g.players).faction : random.pick([...FACTIONS, 'rebel', ' Empire ']);
  const actorType = random.pick(['Hero', 'Crew', 'Spy', 'Ship']), carried = random.chance(0.15), dead = random.chance(0.08);
  const record = { type: db.type(carried ? 'Man' : actorType), ...(carried ? { carries: db.type(actorType) } : {}), owner: playerOwner, dead };
  const actor = { type: record.type, owner: playerOwner, record, dead };
  const side = random.pick(['ai', 'ai', 'local', 'remote']);
  const game = { galaxy: g, me: side === 'local' ? playerOwner : 'Nobody', isHuman: () => side !== 'ai', panelOffers: new Map() };
  const base = { p, actor: actorType, carried, dead, owner: playerOwner, side };
  if (pick < 0.2) return { op: 'can', ...base, answer: [hack.canHack(game, actor, pl), spy.canSpy(game, actor, pl), encode(hack.hackCost())] };
  if (pick < 0.45) {
    const answer = hack.activateHack(game, actor, pl, null);
    return { op: 'activate', ...base, answer, offered: game.panelOffers.has(record), after: dump(g) };
  }
  if (pick < 0.65) {
    const free = random.chance(0.4);
    return { op: 'execute', ...base, free, answer: hack.executeHack(game, actor, pl, free), after: dump(g) };
  }
  if (pick < 0.94) {
    const typeName = random.pick(['Spy', 'Spy', 'Ship', null]);
    const answer = spy.activateSpy(game, actor, pl, ability(), typeName ? db.type(typeName) : null);
    return { op: 'spy', ...base, type: typeName, answer, after: dump(g) };
  }
  return { op: 'destroy', p, answer: destroyPlanet(game, pl), after: dump(g) };
}

const cases = [];
const tally = { steps: 0, hacked: 0, offered: 0, spied: 0, destroyed: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const constants = `${maybe('Hack_Super_Weapon_Required_Type', ['Weapon', 'Weapon', 'weapon', '', 'Missing', 'Ship'], 0.9)}` +
    `${maybe('Hack_Super_Weapon_Cost', ['500', '0', '-10', '75.5'], 0.7)}${maybe('Default_Hero_Respawn_Time', ['30', '0', '-1'], 0.7)}`;
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': `<GameConstants><Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet>${constants}</GameConstants>`,
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const held = galaxyOf(), g = live(held);
  seedSim(held.seed);
  const steps = Array.from({ length: random.whole(1, 10) }, () => step(g));
  tally.steps += steps.length;
  tally.hacked += steps.filter(s => (s.op === 'execute' || s.op === 'activate') && s.answer).length;
  tally.offered += steps.filter(s => s.offered).length;
  tally.spied += steps.filter(s => s.op === 'spy' && s.answer).length;
  tally.destroyed += steps.filter(s => s.op === 'destroy' && s.answer).length;
  cases.push({ texts, galaxy: JSON.parse(JSON.stringify(held, (k, v) => (typeof v === 'number' ? encode(v) : v))), steps });
}
write(given, cases, tally);
