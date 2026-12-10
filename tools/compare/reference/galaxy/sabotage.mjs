// Sabotage through the reference's own `galacticsabotage.js` (its random stream seeded for each case), on random
// databases read by its `loadGameData`: structures of sabotage prices, tutorial prices and ground levels needed written
// every way; starbases with levels above and below; saboteurs generic heroes or companies led by one; abilities that
// can each thing or not, with cost factors, halts and respawn times; planets vigilant or not; galaxies of planets
// controlled, corrupted, halted, sabotaged before, with stations, structures alive and dead and production queued by
// players and the AI; then random steps: prices, options, checks, structures sabotaged with prices and free, sabotage
// activated for the AI and humans and a story's rewards; with the galaxy after each.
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
const sab = await import(url('game/galacticsabotage.js'));
const { seedSim, simRandomState } = await import(url('game/simrandom.js'));

const FACTIONS = ['Rebel', 'Empire', 'Underworld', 'Hutts'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const YES = ['yes', 'Yes', 'TRUE', '1', 'no', ' yes ', 'x'];
const STRUCTURES = ['Barracks', 'Turret', 'Shipyard'];
const unitsFile = () => `<Units>${STRUCTURES.map(name => `<SpaceUnit Name="${name}">${maybe('Sabotage_Cost_Credits', ['100', '0', '-5', '33.3', '250'], 0.85)}` +
  `${maybe('Tutorial_Sabotage_Cost_Credits', ['10', '0'], 0.4)}${maybe('Required_Ground_Base_Level', ['0', '1', '2', '4'], 0.6)}</SpaceUnit>`).join('')}` +
  `<SpaceUnit Name="S1">${element('Base_Level', '1')}${maybe('Next_Level_Base', ['S2', 'Missing'], 0.9)}${maybe('Prev_Level_Base', ['S3'], 0.3)}</SpaceUnit>` +
  `<SpaceUnit Name="S2">${element('Base_Level', random.pick(['2', 'x']))}${maybe('Next_Level_Base', ['S3'], 0.9)}${maybe('Prev_Level_Base', ['S1', ' S1 ', 'Missing'], 0.9)}</SpaceUnit>` +
  `<SpaceUnit Name="S3">${element('Base_Level', random.pick(['3', '7']))}${maybe('Prev_Level_Base', ['S2'], 0.9)}</SpaceUnit>` +
  `<SpaceUnit Name="Saboteur">${maybe('Is_Generic_Hero', ['yes', 'no'], 0.7)}<Abilities><Sabotage_Ability>` +
  `${['Can_Reduce_Ground_Base_Level', 'Can_Reduce_Starbase_Level', 'Can_Cancel_Production', 'Can_Destroy_Special_Structure', 'Can_Halt_Credit_Production'].map(t => maybe(t, YES, 0.7)).join('')}` +
  `${maybe('Sabotage_Cost_Increase_Factor', ['2', '1.5', '3', '0.5'], 0.6)}${maybe('Duration_Of_Credit_Halt', ['30', '0', '-4', '7.5'], 0.6)}` +
  `${maybe('Min_Respawn_Time', ['10', '0'], 0.6)}${maybe('Max_Respawn_Time', ['20', '5'], 0.6)}</Sabotage_Ability></Abilities></SpaceUnit>` +
  `<GroundCompany Name="Crew">${element('Company_Units', random.pick(['Man', 'Man, Saboteur', 'Missing']))}</GroundCompany><GroundInfantry Name="Man"/>` +
  `<Planet Name="Moon">${maybe('Planet_Vigilance', ['yes', 'no'], 0.3)}</Planet></Units>`;
const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">${maybe('Allies', FACTIONS, 0.2)}</Faction>`).join('')}</Factions>`;
const owner = () => random.pick([...FACTIONS, 'rebel', ' Empire ', null]);
const structure = (types) => ({ type: random.pick(types), owner: owner(), dead: random.chance(0.1) });
function galaxyOf() {
  return {
    planets: [0, 1, 2].map(index => ({ index, owner: owner(), politicalOwner: random.chance(0.8) ? null : owner(), background: random.chance(0.05),
      station: random.pick([null, 'S1', 'S2', 'S3']), stationOwner: random.chance(0.7) ? null : owner(), spaceLevel: random.pick([0, 1, 2, 3, NaN]),
      ground: Array.from({ length: random.whole(0, 6) }, () => structure(['Barracks', 'Turret'])),
      orbital: Array.from({ length: random.whole(0, 2) }, () => structure(['Shipyard'])),
      space: Array.from({ length: random.whole(0, 2) }, () => ({ type: random.pick(['S2', 'S3', 'Turret']), owner: owner(), cost: random.pick([100, 50.5]),
        ai: random.chance(0.3), paid: random.pick([null, 0, 20]) })),
      groundQueue: Array.from({ length: random.whole(0, 2) }, () => ({ type: 'Barracks', owner: owner(), cost: 10, ai: false, paid: null })),
      corruption: random.pick([null, -1, 2]), halt: random.pick([0, 5, 50]), count: random.pick([0, 0, 1, 3]) })),
    players: FACTIONS.filter(() => random.chance(0.85)).map(faction => ({ faction, credits: random.pick([0, 50, 1000, 100000]), tutorial: random.chance(0.15) })),
    time: random.pick([0, 10]), seed: random.whole(0, 2 ** 32 - 1)
  };
}
function live(held) {
  const u = x => ({ type: db.type(x.type), ...(x.owner === null ? {} : { owner: x.owner }), dead: x.dead });
  const item = x => ({ type: db.type(x.type), owner: x.owner, cost: x.cost, ai: x.ai, ...(x.paid === null ? {} : { paid: x.paid }) });
  return {
    planets: held.planets.map(p => ({ index: p.index, type: db.type('Moon'), owner: p.owner, ...(p.politicalOwner === null ? {} : { politicalOwner: p.politicalOwner }),
      background: p.background, station: p.station ? db.type(p.station) : null, stationOwner: p.stationOwner, spaceLevel: p.spaceLevel, pos: [p.index, 0, 0],
      groundStructures: p.ground.map(u), orbitalStructures: p.orbital.map(u), garrison: [], production: { space: p.space.map(item), ground: p.groundQueue.map(item) },
      ...(p.corruption === null ? {} : { currentCorruption: p.corruption }), incomeHaltUntil: p.halt, ...(p.count ? { sabotageCount: p.count } : {}) })),
    fleets: [], players: held.players.map(p => ({ ...p })), time: held.time
  };
}
const name = t => t?.name ?? null;
const dump = g => JSON.parse(JSON.stringify({
  planets: g.planets.map(p => [name(p.station), p.stationOwner ?? null, encode(p.spaceLevel), p.groundStructures.map(x => [name(x.type), !!x.dead]),
    p.orbitalStructures.map(x => [name(x.type), !!x.dead]), p.production.space.map(x => name(x.type)), p.production.ground.map(x => name(x.type)),
    encode(p.incomeHaltUntil), p.sabotageCount ?? 0, (p.killedHeroes || []).map(e => [e.type, encode(e.dueFrame)])]),
  credits: g.players.map(p => encode(p.credits)), random: simRandomState() }));
const ability = () => db.type('Saboteur').sub('Abilities').flatMap(n => n.children)[0];
const placeOf = (pl, x) => (pl.groundStructures.includes(x) ? ['ground', pl.groundStructures.indexOf(x)] : ['orbital', pl.orbitalStructures.indexOf(x)]);

function step(g) {
  const pick = random.next(), p = random.whole(0, 2), pl = g.planets[p], who = owner();
  const structures = sab.structuresOf(pl);
  if (pick < 0.15) {
    if (!structures.length) return { op: 'none' };
    const s = random.pick(structures), tutorial = random.chance(0.2);
    return { op: 'price', p, place: placeOf(pl, s), tutorial, answer: [structures.map(x => placeOf(pl, x)), encode(sab.sabotagePrice(ability(), pl, s, tutorial))] };
  }
  if (pick < 0.3) return { op: 'options', p, owner: who, answer: [sab.sabotageOptions(ability(), pl, who), sab.canSabotageWith({}, { owner: who }, pl, ability())] };
  const actorType = random.pick(['Saboteur', 'Crew', 'Man']);
  if (pick < 0.45) {
    if (!structures.length) return { op: 'none' };
    // Sometimes a structure already dead, which sabotage refuses.
    const dead = [...pl.groundStructures, ...pl.orbitalStructures].filter(x => x.dead);
    const s = dead.length && random.chance(0.15) ? random.pick(dead) : random.pick(structures), free = random.chance(0.2), none = free && random.chance(0.5);
    const price = random.pick([0, 50, -1, 99999]), place = placeOf(pl, s);
    const answer = sab.sabotageStructure({ galaxy: g }, none ? null : { type: db.type(actorType), owner: who }, pl, s, price, free);
    return { op: 'structure', p, place, actor: none ? null : actorType, owner: who, price, free, answer, after: dump(g) };
  }
  if (pick < 0.9) {
    const playerOwner = g.players.length ? random.pick(g.players).faction : null;
    if (!playerOwner) return { op: 'none' };
    const side = random.pick(['ai', 'ai', 'local', 'remote']);
    const game = { galaxy: g, me: side === 'local' ? playerOwner : 'Nobody', isHuman: () => side !== 'ai', panelOffers: new Map() };
    const carried = random.chance(0.2);
    // The game's actor is a story object holding the unit's record, which a carried company is read from.
    const record = { type: db.type(carried ? 'Man' : actorType), ...(carried ? { carries: db.type(actorType) } : {}), owner: playerOwner };
    const actor = { type: record.type, owner: playerOwner, record };
    const answer = sab.activateSabotage(game, actor, pl, ability());
    const offer = game.panelOffers.get(record);
    return { op: 'activate', p, actor: actorType, carried, owner: playerOwner, side, answer,
      offered: offer ? offer.rows.map(r => [placeOf(pl, r.structure), encode(r.price)]) : null, after: dump(g) };
  }
  const typeName = random.pick(['Barracks', 'turret', 'Shipyard', 'Missing']);
  return { op: 'reward', p, type: typeName, answer: sab.sabotageReward({ galaxy: g }, pl, typeName), after: dump(g) };
}

const cases = [];
const tally = { steps: 0, activated: 0, offered: 0, sabotaged: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': `<GameConstants><Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet>${maybe('Default_Hero_Respawn_Time', ['30'], 0.6)}</GameConstants>`,
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const held = galaxyOf(), g = live(held);
  seedSim(held.seed);
  const steps = Array.from({ length: random.whole(1, 10) }, () => step(g)).filter(s => s.op !== 'none');
  tally.steps += steps.length;
  tally.activated += steps.filter(s => s.op === 'activate' && s.answer).length;
  tally.offered += steps.filter(s => s.offered).length;
  tally.sabotaged += steps.filter(s => s.op === 'structure' && s.answer).length;
  cases.push({ texts, galaxy: JSON.parse(JSON.stringify(held, (k, v) => (typeof v === 'number' ? encode(v) : v))), steps });
}
write(given, cases, tally);
