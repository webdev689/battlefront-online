// The galaxy's step, through `galactic.js`'s own `simulate`, `checkConflict`, `fireArrival` and what they call, read
// from its source, on `turn.mjs`'s stand-in game, in `world.mjs`'s random galaxies stamped with ids (the Empire not
// always naming the Hutts its enemies, though they name it theirs): planets held
// politically or not, building ships, companies or stations or not; a battle under way or none; fleets in orbit,
// merged or not, some empty; fleets in jumps, some raiding forces, arriving, bound for a slot, sent to raid or land
// there, by a player's order or not, their units waiting to use an ability there; one machine or a game of humans; a
// story or none; then up to 4 steps of random lengths, each stamping ids at its end as a network game's step does,
// or the room's steps (`netStep`), paused, held by the story (before or as it steps) or over or not, a vote open and
// near its time or not, the pump stepping no paused network game,
// with what each tells and the game after.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, options, write } from '../common.mjs';
import { world } from './world.mjs';
import { turnGame } from './turn.mjs';

const given = options();
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
Object.assign(globalThis, { innerWidth: 1024, innerHeight: 768 });
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const { db, loadGameData } = await import(url('gamedata.js'));
const auto = await import(url('game/galacticautoresolve.js'));
const { setDiplomacy } = await import(url('game/galacticrelation.js'));
const { overrideState } = await import(url('game/abilityoverride.js'));
const { seedSim, simRandomState } = await import(url('game/simrandom.js'));
const { pauseGalactic } = await import(url('game/galacticpause.js'));
const { FACTIONS, PLANETS, unitsFile, enumFile, constantsFile, factionsFile, galaxyOf, live, name, dump } = world(random, db, simRandomState);
const { methods, make, stampIds, onOrbit, onLanded } = await turnGame(given);

const victories = ['Galactic_All_Planets_Controlled', 'Galactic_Opponent_Controls_No_Planets', 'Galactic_Percentage_Control'];
const campaignOf = () => ['Human_', 'AI_'].map(prefix =>
  (random.chance(0.8) ? `<${prefix}Victory_Conditions>${victories.filter(() => random.chance(0.5)).join(', ')}</${prefix}Victory_Conditions>` : '') +
  (random.chance(0.7) ? `<${prefix}Victory_Galactic_Control>${random.pick(['0.3', '0.6', '1'])}</${prefix}Victory_Galactic_Control>` : '')).join('');
const RAIDS = '<Raid_Force_Limited_Object_Category_Mask>Infantry</Raid_Force_Limited_Object_Category_Mask><Raid_Force_Max_Limited_Objects>3</Raid_Force_Max_Limited_Objects></GameConstants>';
const flush = () => new Promise(done => setImmediate(done));

const calls = [];
const request = r => (r ? [r.p, r.attacker ?? null, r.defender ?? null, r.mode] : null);
const state = (game, pb) => ({
  galaxy: dump(game.galaxy, game.battles), waiting: request(pb.request), battle: request(game.battle), over: !!game.over,
  ids: game.galaxy.fleets.map(f => [f.nid ?? null, f.units.map(u => u.nid ?? null), f.raid ?? null, f.landOn ?? null, f.slot ?? null]),
  pending: game.galaxy.fleets.map(f => f.units.map(u => u.pendingAbility ?? null)),
  fog: [game.galaxy.visibility?.viewer ?? null, encode(game.galaxy.visibility?.clock ?? 0), (game.galaxy.visibility?.planets || []).map(v => !!v?.discovered),
    Object.keys(game.galaxy.visibilityByFaction || {}).sort().map(k => [k, encode(game.galaxy.visibilityByFaction[k].clock)])],
  queues: game.galaxy.planets.map(p => [p.production.space.length, p.production.ground.length]),
  political: game.galaxy.planets.map(p => (p.politicalValue === undefined ? null : encode(p.politicalValue))),
  time: encode(game.galaxy.time), winner: game.victory.winner ? [game.victory.winner.type, game.victory.winner.player] : null
});

const off = [onOrbit((pl, who, units) => calls.push(['orbit', pl.index, who ?? null, units.map(u => name(u.type))])),
  onLanded((_, pl, u) => calls.push(['landed', pl.index, pl.garrison.indexOf(u)]))];
const cases = [];
const tally = { steps: 0, queued: 0, arrived: 0, raids: 0, landings: 0, captured: 0, battles: 0, won: 0, room: 0, story: 0, votes: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const units = unitsFile().replace('</Units>', `<SpaceUnit Name="Main">${campaignOf()}</SpaceUnit></Units>`)
    .replace('<Planet Name="Moon">', '<Planet Name="Moon"><Behavior>PLANET</Behavior><Land_Tactical_Map>m.ted</Land_Tactical_Map>')
    .replace('<Planet Name="NalHutta"/>', '<Planet Name="NalHutta"><Behavior>PLANET</Behavior></Planet>');
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': constantsFile().replace('</GameConstants>', RAIDS),
    'Data/XML/Factions.xml': random.chance(0.4) ? factionsFile().replace('Rebel, Hutts', 'Rebel') : factionsFile(), 'Data/XML/Units.xml': units, 'Data/XML/Enum/GameObjectCategoryType.xml': enumFile };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  setDiplomacy(null);
  overrideState.any = false;
  const held = galaxyOf();
  for (const f of held.fleets)
    if (f.leg && random.chance(0.5)) f.units = Array.from({ length: random.whole(1, 3) }, () => ({ type: 'Transport', carries: 'Troopers', owner: null, raiding: false, dead: false }));
  if (random.chance(0.3)) held.fleets.push({ owner: random.pick(FACTIONS), planet: random.whole(0, PLANETS - 1), leg: false, leaving: false, units: [] });
  const g = live(held);
  const net = random.chance(0.3);
  held.humans = FACTIONS.filter(() => random.chance(0.4));
  g.humans = held.humans.map(f => f.toUpperCase());
  g.active = held.active = random.pick(FACTIONS);
  g.campaign = db.type('Main');
  held.production = g.planets.map(p => {
    const item = random.chance(0.4) ? { type: random.pick(['Cruiser', 'Fighter', 'Troopers', 'Station_1', 'Station_2']), owner: random.chance(0.8) ? p.owner : random.pick(FACTIONS),
      left: random.pick([0.01, 0.5, 3]) } : null;
    p.production = { space: [], ground: [] };
    if (item) p.production[item.type === 'Troopers' ? 'ground' : 'space'].push({ type: db.type(item.type), owner: item.owner, cost: 100, total: 5, left: item.left });
    return item;
  });
  held.political = g.planets.map(p => (random.chance(0.5) ? (p.politicalValue = random.pick([0.2, 0.5, 1])) : null));
  held.arrivals = g.fleets.map(f => {
    if (!f.leg) return null;
    const b = f.leg.b, extra = { raid: random.chance(0.4), landOn: random.chance(0.4), playerOrder: random.chance(0.2), pending: f.units.map(() => random.chance(0.3)),
      slot: random.chance(0.3) };
    if (extra.slot) Object.assign(f, { dest: b, destinationSlot: 0 });
    if (extra.raid) f.raid = b;
    if (extra.landOn) f.landOn = b;
    f.playerOrder = extra.playerOrder;
    f.units.forEach((u, i) => extra.pending[i] && (u.pendingAbility = b));
    return extra;
  });
  seedSim(held.seed);
  const contrast = await auto.nativeAutoContrast(held.contrast.map(([n, l]) => [n, { types: new Map(), kinds: new Map(l.kinds) }]));
  const storyHolds = random.chance(0.15);
  let game = null;
  const story = held.story ? {
    ...(held.bountyOn === null ? {} : { bountyOn: held.bountyOn }), deaths: fn => fn(), battleContext: () => null, objectCache: null, reasonCache: new Map(),
    scoringCall: n => n === 'Reset_Tactical_Stats' && calls.push(['scoring', n]), signalTech() {}, planet: p => p, type: t => t,
    update: (dt, click, real) => {
      calls.push(['story', encode(dt), click, encode(real)]);
      if (storyHolds) game.scriptPauses = 1;
    },
    object: (rec, pl, owner) => ({ __object: { rec, pl, owner } }), activate: o => (calls.push(['activate', name(o.rec.type), o.pl.index, o.owner ?? null]), false),
    fleetEntered: (f, pl) => calls.push(['entered', pl.index, f.owner ?? null, f.raid ?? null]),
    fleetBounced: (f, pl) => calls.push(['bounced', pl.index, f.owner ?? null]),
    stationChanged: (pl, old, nu, by) => calls.push(['station', pl.index, name(old), name(nu), by ?? null]),
    combatDeath: (rec, pl, who, killer, died) => calls.push(['death', name(rec.type), name(rec.carries), who ?? null, killer ?? null, died ?? null]),
    captureBaseCleanup: (pl, a) => calls.push(['cleanup', pl.index, a ?? null]), planetCaptured: (pl, old) => calls.push(['captured', pl.index, old ?? null]),
    battleFinished: (pl, sides, rosters, winner, space) => calls.push(['finished', pl.index, winner, space]) } : null;
  g.onBounce = (fleet, to) => story?.fleetBounced?.(fleet, g.planets[to]);
  const players = FACTIONS.map(faction => ({ faction, human: held.humans.includes(faction), left: false }));
  const setup = { net: net ? {} : null, players, singlePlayerCampaign: false, options: {} };
  const autoResolveOption = random.chance(0.3);
  const made = make({ g, story, contrast, calls, setup, autoResolveOption });
  game = made.game;
  const pb = made.pb;
  const merged = random.chance(0.7);
  if (merged) game.mergeFleets();
  stampIds(g);
  if (random.chance(0.15)) game.battle = { p: random.whole(0, PLANETS - 1), attacker: random.pick(FACTIONS), defender: random.pick(FACTIONS), mode: 'space' };
  const netStep = random.chance(0.6), paused = netStep && random.chance(0.2), holds = netStep && random.chance(0.2) ? 1 : 0;
  const over = netStep && random.chance(0.05);
  if (paused) pauseGalactic(game, true);
  const vote = netStep && net && random.chance(0.4) ? [random.whole(0, PLANETS - 1), random.pick(FACTIONS), random.pick(FACTIONS), random.chance(0.5)] : null;
  const voteLeft = vote ? random.whole(1, 3) : null;
  if (vote) {
    pb.begin({ p: vote[0], attacker: vote[1], defender: vote[2], mode: vote[3] ? 'land' : 'space', options: {} });
    if (pb.request?.voters) pb.request.steps = pb.request.timeout - voteLeft;
  }
  Object.assign(game, { scriptPauses: holds, over: over || game.over });
  const start = { net, autoResolveOption, battle: request(game.battle), merged, netStep, paused, holds, over, vote, voteLeft, storyHolds };
  const steps = [];
  for (let n = random.whole(1, 4); n > 0; n--) {
    calls.length = 0;
    const dt = random.pick([0.05, 0.2, 1]);
    if (!netStep) {
      game.simulate(dt);
      stampIds(g);
    } else if (!(game.net && game.paused)) game.netStep(dt);
    await flush();
    steps.push({ dt, calls: calls.filter(c => c[0] !== 'changed'), after: state(game, pb) });
  }
  const all = steps.flatMap(s => s.calls);
  tally.steps += steps.length;
  tally.room += netStep ? steps.length : 0;
  tally.story += all.filter(c => c[0] === 'story').length;
  tally.votes += vote && steps.some(s => !s.after.waiting) ? 1 : 0;
  tally.arrived += all.filter(c => c[0] === 'entered').length;
  tally.queued += held.production.filter(Boolean).length;
  tally.raids += held.arrivals.filter(a => a?.raid).length;
  tally.landings += all.filter(c => c[0] === 'landed').length;
  tally.captured += all.filter(c => c[0] === 'captured').length;
  tally.battles += all.filter(c => c[0] === 'conflict').length;
  tally.won += steps.some(s => s.after.winner) ? 1 : 0;
  cases.push({ texts, contrast: [...contrast].map(([n, l]) => [n, [...l.kinds]]), galaxy: held, start, steps });
}
off.forEach(f => f());
write(given, cases, tally);
