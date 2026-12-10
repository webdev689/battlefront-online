// The slicer through the reference's own `galacticslicer.js` (with production's `raiseTech`, its random stream seeded
// for each case), on random databases read by its `loadGameData`: types a slicer may unlock or not, of affiliations,
// technology, slice and build costs written every way, stations and ground structures; slicers generic heroes and
// companies led by one; slicing abilities with curves, affinities and respawn times written every way; planets of
// ratings, affinities and vigilance; players of technology, credits and types unlocked and locked; then random steps:
// pools, options, respawn rolls, checks, vigilance, slices executed and slicers activated for the AI and humans; with
// the players, killed heroes and random stream after each slice.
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
const slicer = await import(url('game/galacticslicer.js'));
const { seedSim, simRandomState } = await import(url('game/simrandom.js'));
const production = await import(url('game/galacticproduction.js'));

const FACTIONS = ['Rebel', 'Empire', 'Underworld', 'Hutts'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const UNLOCKS = 5;
const CURVES = ['0 0.5 5 -0.5', '0,1, 2,2, 5,0', '1 1', 'x y', '0 0 0 1 5 2', '', '0 x 1 2 5 3', '0 -1 1 0.3 3 -0.2'];
const unitsFile = () => `<Units>${Array.from({ length: UNLOCKS }, (_, i) => `<SpaceUnit Name="U${i}">` +
  `${maybe('Build_Can_Be_Unlocked_By_Slicer', ['yes', 'no'], 0.85)}${maybe('Build_Initially_Locked', ['yes', 'no'], 0.85)}` +
  `${maybe('Affiliation', ['Rebel', 'Empire, Underworld', 'rebel, Empire', 'Hutts'], 0.9)}${maybe('Tech_Level', ['0', '1', '2', '4'], 0.6)}` +
  `${maybe('Slice_Cost_Credits', ['100', '0', '250.5', '-10'], 0.8)}${maybe('Build_Cost_Credits', ['100', '0'], 0.8)}` +
  `${maybe('Required_Star_Base_Level', ['0', '2'], 0.3)}${maybe('Required_Ground_Base_Level', ['0', '1'], 0.3)}` +
  `${maybe('Behavior', ['DUMMY_STAR_BASE', 'DUMMY_GROUND_STRUCTURE', 'dummy_star_base'], 0.4)}${maybe('Base_Level', ['1', '2'], 0.5)}</SpaceUnit>`).join('')}` +
  `<SpaceUnit Name="Slicer">${maybe('Is_Generic_Hero', ['yes', 'no'], 0.8)}<Abilities><Slice_Ability>` +
  `${maybe('Cost_Multiplier_By_Planet_Tech_Availability', CURVES)}${maybe('Chance_Modifier_By_Base_Level', CURVES, 0.9)}${maybe('Chance_Modifier_By_Planet_Difficulty', CURVES)}` +
  `${maybe('Cost_Affinity_Modifier', ['0.5', '-2', 'x'])}${maybe('Chance_Affinity_Modifier', ['0.25', '-1'])}` +
  `${maybe('Min_Respawn_Time_Per_Tech_Level', ['10 20 30', '5,5,5,5,5', 'x'], 0.8)}${maybe('Max_Respawn_Time_Per_Tech_Level', ['40 50', '6 7 8 9 10'], 0.7)}` +
  `</Slice_Ability></Abilities></SpaceUnit>` +
  `<GroundCompany Name="Crew">${element('Company_Units', random.pick(['Man', 'Man, Slicer', 'Missing']))}</GroundCompany><GroundInfantry Name="Man"/>` +
  `${[0, 1].map(i => `<Planet Name="P${i}">${maybe('Planet_Slice_Affinity_Types', ['U0', 'u1, U2', 'U3'], 0.5)}` +
    `${maybe('Planet_Tech_Availability_Rating', ['0', '2.5', '5', '7'], 0.7)}${maybe('Planet_Slice_Difficulty_Rating', ['0', '1', '6'], 0.7)}` +
    `${maybe('Planet_Vigilance', ['yes', 'no'], 0.3)}</Planet>`).join('')}</Units>`;
const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">${maybe('Allies', FACTIONS, 0.2)}</Faction>`).join('')}</Factions>`;
const owner = () => random.pick([...FACTIONS, 'rebel', ' Empire ', null]);
const names = () => Array.from({ length: UNLOCKS }, (_, i) => `U${i}`).filter(() => random.chance(0.2)).map(n => random.pick([n, n.toLowerCase()]));
function galaxyOf() {
  return {
    planets: [0, 1, 2].map(index => ({ index, type: `P${random.whole(0, 1)}`, owner: owner(), politicalOwner: random.chance(0.8) ? null : owner(),
      destroyed: random.chance(0.05), background: random.chance(0.05), station: random.chance(0.5), spaceLevel: random.pick([0, 1, 3, NaN]),
      ground: Array.from({ length: random.whole(0, 3) }, () => random.pick(FACTIONS)) })),
    players: FACTIONS.filter(() => random.chance(0.85)).map(faction => ({ faction, credits: random.pick([0, 50, 1000, 100000]), tech: random.pick([0, 1, 2, 3, 4, 5, 1.5]),
      maxTech: random.pick([2, 4, 5]), unlocked: names(), locked: names() })),
    seed: random.whole(0, 2 ** 32 - 1)
  };
}
function live(held) {
  return {
    planets: held.planets.map(p => ({ index: p.index, type: db.type(p.type), owner: p.owner, ...(p.politicalOwner === null ? {} : { politicalOwner: p.politicalOwner }),
      destroyed: p.destroyed, background: p.background, station: p.station ? db.type('U0') : null, spaceLevel: p.spaceLevel, pos: [p.index, 0, 0],
      groundStructures: p.ground.map(o => ({ type: db.type('U1'), owner: o })), orbitalStructures: [], garrison: [] })),
    fleets: [],
    players: held.players.map(p => ({ faction: p.faction, credits: p.credits, tech: p.tech, maxTech: p.maxTech, unlockedTypes: p.unlocked.slice(),
      lockedTypes: p.locked.slice(), disabledTypes: [], techUnlocked: [] })),
    time: 2
  };
}
const dump = g => JSON.parse(JSON.stringify({ players: g.players.map(p => [encode(p.credits), p.tech, p.unlockedTypes]),
  killed: g.planets.map(p => (p.killedHeroes || []).map(e => [e.type, e.owner ?? null, encode(e.dueFrame)])), random: simRandomState() }));
const rowsOf = rows => rows.map(r => [r.type.name, encode(r.cost), encode(r.chance)]);
const ability = () => db.type('Slicer').sub('Abilities').flatMap(n => n.children)[0];

function step(g) {
  const pick = random.next(), p = random.whole(0, 2), pl = random.whole(0, g.players.length - 1), player = g.players[pl];
  if (!player) return { op: 'none' };
  if (pick < 0.12) {
    const locks = random.chance(0.7);
    return { op: 'pool', pl, locks, answer: slicer.pool(g, player, locks).map(t => t.name) };
  }
  if (pick < 0.25) return { op: 'options', p, pl, answer: rowsOf(slicer.options({}, player.faction, g.planets[p], ability(), slicer.pool(g, player))) };
  if (pick < 0.32) return { op: 'respawn', pl, answer: [encode(slicer.respawnRoll(player, ability())), simRandomState()] };
  if (pick < 0.36) {
    const { engineRoll } = production;
    const draw = random.next(), n = random.whole(1, 4);
    return { op: 'engine', draw, n, answer: encode(engineRoll(0, n, () => draw)) };
  }
  const actorType = random.pick(['Slicer', 'Crew', 'Man']), who = random.chance(0.8) ? player.faction : owner();
  if (pick < 0.42) return { op: 'can', p, owner: who, actor: actorType, answer: [slicer.canSlice({ galaxy: g }, { owner: who }, g.planets[p]), slicer.vigilant(g.planets[p], { type: db.type(actorType) })] };
  const actor = { type: db.type(actorType), owner: who, dead: random.chance(0.05) };
  if (pick < 0.7) {
    const rows = slicer.options({}, player.faction, g.planets[p], ability(), slicer.pool(g, player, random.chance(0.5)));
    if (!rows.length) return { op: 'none' };
    const row = random.whole(0, rows.length - 1), only = random.chance(0.3), respawn = random.pick([0, 5, 12.5]);
    const answer = slicer.executeSlice({ galaxy: g, me: 'Nobody' }, actor, g.planets[p], rows[row], only, respawn);
    return { op: 'execute', p, pl, rowsFrom: player.faction, row, rows: rowsOf(rows), only, respawn, actor: actorType, owner: who, dead: actor.dead, answer, after: dump(g) };
  }
  const side = random.pick(['ai', 'ai', 'local', 'remote']);
  let offered = null;
  const game = { galaxy: g, me: side === 'local' ? who : 'Nobody', isHuman: () => side !== 'ai', panelOffers: new Map() };
  const before = JSON.parse(JSON.stringify(dump(g)));
  const answer = slicer.activateSlicer(game, actor, g.planets[p], ability());
  const offer = game.panelOffers.get(actor);
  if (offer) offered = [rowsOf(offer.rows), encode(offer.respawn), offer.only];
  return { op: 'activate', p, actor: actorType, owner: who, dead: actor.dead, side, answer, offered, before, after: dump(g) };
}

const cases = [];
const tally = { steps: 0, sliced: 0, offered: 0, vigilance: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': `<GameConstants>${maybe('Default_Hero_Respawn_Time', ['30', '-1'], 0.7)}</GameConstants>`,
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const held = galaxyOf(), g = live(held);
  seedSim(held.seed);
  const steps = Array.from({ length: random.whole(1, 10) }, () => step(g)).filter(s => s.op !== 'none');
  tally.steps += steps.length;
  tally.sliced += steps.filter(s => s.answer === true).length;
  tally.vigilance += steps.filter(s => s.op === 'execute' && s.after.killed.some(k => k.length)).length;
  tally.offered += steps.filter(s => s.offered).length;
  cases.push({ texts, galaxy: JSON.parse(JSON.stringify(held, (k, v) => (typeof v === 'number' ? encode(v) : v))), steps });
}
write(given, cases, tally);
