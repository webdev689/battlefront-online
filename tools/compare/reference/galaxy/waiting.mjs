// A battle waiting for its players, begun and settled through the reference's own `galacticpending.js` (`PendingBattle`)
// and `galactic.js`'s `startBattle`, `isHuman` and `playable`, read from its source, on a stand-in game with the real
// battles (`GalacticBattles`) and pause (`galacticpause.js`), in the random galaxies of `world.mjs`: one machine or a
// game of several humans; seats human, computer or gone; the player's auto-resolve option, the lobby's, the campaign's
// and ground battles auto-resolved; battles that may not be queued; planets the story bars; the story deferring;
// then random steps: battles engaged or begun directly, the prompt answered, votes cast and left, steps counted and the story held.
// The battles changing merge the fleets, as the game's `galacticBattleChanged` does.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, options, write } from '../common.mjs';
import { world } from './world.mjs';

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
const { GalacticBattles } = await import(url('game/galacticbattles.js'));
const { PendingBattle } = await import(url('game/galacticpending.js'));
const { pauseGalactic } = await import(url('game/galacticpause.js'));
const { isHumanFaction, onOrbit } = await import(url('game/galaxy.js'));
const invasion = await import(url('game/invasion.js'));
const auto = await import(url('game/galacticautoresolve.js'));
const { setDiplomacy } = await import(url('game/galacticrelation.js'));
const { overrideState } = await import(url('game/abilityoverride.js'));
const { seedSim, simRandomState } = await import(url('game/simrandom.js'));
const { FACTIONS, PLANETS, unitsFile, enumFile, factionsFile, contrastOf, galaxyOf, live, name, dump } = world(random, db, simRandomState);

const source = readFileSync(join(given.reference, 'public/js/game/galactic.js'), 'utf8');
const method = (head, ...args) => {
  const found = source.match(new RegExp(`\\n {2}${head.replace(/[()[\]{}=',.]/g, c => '\\' + c)} \\{\\n([\\s\\S]*?)\\n {2}\\}\\n`));
  return new Function('db', 'isHumanFaction', ...args, found[1]);
};
const startBattle = method("startBattle(p, attacker, defender, mode = 'space', options = {})", 'p', 'attacker', 'defender', 'mode', 'options');
const isHuman = method('isHuman(faction)', 'faction');
const playable = method('playable(humans)', 'humans');
const mergeFleets = method('mergeFleets()');
const LABELS = { fight: ['CHOICE_BUTTON_LEFT', 'ATTACK_BUTTON_SINGLE'], resolve: ['CHOICE_BUTTON_RIGHT'] };
const constantsFile = () => '<GameConstants>' + (random.chance(0.6) ? `<Overrun_Auto_Resolve_Multiple>${random.pick(['0', '3', '6'])}</Overrun_Auto_Resolve_Multiple>` : '') +
  (random.chance(0.15) ? '<Strategic_Queue_Tactical_Battles>no</Strategic_Queue_Tactical_Battles>' : '') +
  (random.chance(0.4) ? `<AutoResolveVoteDefaultTimeOut>${random.pick(['0', '0.1', '1'])}</AutoResolveVoteDefaultTimeOut>` : '') +
  (random.chance(0.3) ? '<AutoResolveVoteDefaultToTactical>yes</AutoResolveVoteDefaultToTactical>' : '') +
  (random.chance(0.1) ? '<AlwaysBypassAutoResolve>yes</AlwaysBypassAutoResolve>' : '') + '</GameConstants>';
const flush = () => new Promise(done => setImmediate(done));

let calls = [];
const request = r => (r ? [r.p, r.attacker ?? null, r.defender ?? null, r.mode] : null);
const state = (game, pb) => ({
  galaxy: dump(game.galaxy, game.battles), waiting: request(pb.request), deferred: request(pb.deferred), battle: request(game.battle),
  pause: [game.galacticPauseCount || 0, !!game.paused], bounties: game.galaxy.players.map(p => p.bounty ?? 0),
  vote: pb.request?.voters ? [pb.request.id, pb.request.voters, [...pb.request.answers], pb.request.steps, pb.request.timeout, pb.request.locked, pb.request.fallback, pb.request.humans] : null
});

async function step(game, pb, setup) {
  calls = [];
  const pick = random.next();
  const done = async (op, extra) => {
    await flush();
    return { op, ...extra, calls, after: state(game, pb) };
  };
  if (pick < 0.4) {
    const p = random.whole(0, PLANETS - 1), land = random.chance(0.35);
    const here = game.galaxy.fleets.filter(f => f.planet === p && !f.leg && f.units.length);
    const attacker = here.length && random.chance(0.8) ? random.pick(here).owner : random.pick(FACTIONS);
    const defender = random.chance(0.6) ? game.galaxy.planets[p].owner : random.pick(FACTIONS);
    const ids = land ? here.flatMap(f => f.units.map((u, ui) => game.galaxy.fleets.indexOf(f) + ':' + ui)).filter(() => random.chance(0.7)) : null;
    const options = ids ? { invasionIds: ids, raid: random.chance(0.2) } : {}, direct = random.chance(0.15);
    const answer = direct ? !!pb.begin({ p, attacker, defender, mode: land ? 'land' : 'space', options })
      : !!game.battles.engage(p, attacker, defender, land ? 'land' : 'space', options);
    return done(direct ? 'begin' : 'engage', { p, attacker, defender, land, ids, answer });
  }
  if (pick < 0.55 && !setup.net) {
    const choice = random.pick(['fight', 'resolve']), label = LABELS[choice][choice === 'fight' && pb.name === 'STORY_PENDING_BATTLE_SHELL' ? 1 : 0];
    pb.click(label);
    return done('choose', { choice, label });
  }
  if (pick < 0.65 && setup.net) {
    const seat = random.whole(0, setup.players.length - 1), choice = random.pick(['fight', 'resolve']);
    const id = random.chance(0.9) ? pb.request?.id ?? 1 : 99;
    game.actingPid = seat;
    pb.answer(setup.players[seat].faction, id, choice);
    return done('answer', { seat, id, choice });
  }
  if (pick < 0.7 && setup.net) {
    const seat = random.whole(0, setup.players.length - 1), gone = random.chance(0.5);
    if (gone) setup.players[seat].left = true;
    pb.left(seat, setup.players[seat].faction, gone);
    return done('left', { seat, gone });
  }
  if (pick < 0.75) {
    const p = random.whole(0, PLANETS - 1), on = random.chance(0.6);
    pb.disable(p, on);
    return done('disable', { p, on });
  }
  if (pick < 0.82) {
    game.controlsLocked = !game.controlsLocked;
    return done('deferring', { on: game.controlsLocked });
  }
  const held = random.chance(0.2), times = random.whole(1, 12);
  game.scriptPauses = held ? 1 : 0;
  for (let n = 0; n < times; n++) pb.tick();
  return done('tick', { held, times });
}

const off = [onOrbit((pl, who, units) => calls.push(['orbit', pl.index, who ?? null, units.map(u => name(u.type))])),
  invasion.onLanded((_, pl, u) => calls.push(['landed', pl.index, pl.garrison.indexOf(u)]))];
const cases = [];
const tally = { steps: 0, fought: 0, resolved: 0, prompts: 0, votes: 0, deferred: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile(), 'Data/XML/Enum/GameObjectCategoryType.xml': enumFile };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  setDiplomacy(null);
  overrideState.any = false;
  const held = galaxyOf();
  for (const player of held.players) player.bounty = random.pick([0, 0, 25]);
  const g = live(held);
  const net = random.chance(0.4);
  const players = FACTIONS.filter(() => random.chance(0.7)).map(faction => ({ faction, human: random.chance(0.6), left: random.chance(0.1) }));
  if (!players.length) players.push({ faction: random.pick(FACTIONS), human: true, left: false });
  held.humans = net ? [...new Set(players.filter(p => p.human).map(p => p.faction))] : [];
  held.active = random.pick(FACTIONS);
  g.humans = net ? held.humans.map(f => f.toUpperCase()) : undefined;
  g.active = held.active;
  g.groundAutoResolve = random.chance(0.3) || undefined;
  g.campaignAutoResolve = random.chance(0.1) ? 0 : undefined;
  held.groundAutoResolve = !!g.groundAutoResolve;
  held.campaignAutoResolve = g.campaignAutoResolve ?? null;
  seedSim(held.seed);
  const contrast = await auto.nativeAutoContrast(held.contrast.map(([n, l]) => [n, { types: new Map(), kinds: new Map(l.kinds) }]));
  const story = held.story ? {
    ...(held.bountyOn === null ? {} : { bountyOn: held.bountyOn }), deaths: fn => fn(), scoringCall: n => calls.push(['scoring', n]), battleContext: () => null,
    stationChanged: (pl, old, nu, by) => calls.push(['station', pl.index, name(old), name(nu), by ?? null]),
    combatDeath: (rec, pl, who, killer, died) => calls.push(['death', name(rec.type), name(rec.carries), who ?? null, killer ?? null, died ?? null]),
    captureBaseCleanup: (pl, a) => calls.push(['cleanup', pl.index, a ?? null]), planetCaptured: (pl, old) => calls.push(['captured', pl.index, old ?? null]),
    battleFinished: (pl, sides, rosters, winner, space) => calls.push(['finished', pl.index, winner, space]) } : null;
  const setup = { net: net ? {} : null, players, singlePlayerCampaign: random.chance(0.3), options: random.chance(0.5) ? { autoResolve: random.pick([0, 1, 2]) } : {} };
  const ui = { visibility() {}, text() {}, place() {}, play() {}, ready: async () => {}, shells: { get: () => true } };
  const game = { galaxy: g, setup, net: setup.net, me: db.faction(g.active)?.name, localPid: -1, story, autoResolveOption: random.chance(0.15),
    controlsLocked: random.chance(0.1), storyMovie: null, scriptUI: ui, noSave: true, fadeEl: {}, planetInfo: { close() {} },
    setFastForward() {}, select() {}, planetFlash() {},
    ai: { plans: { autoContrast: contrast, conflict: (pl, sides, space, begin) => calls.push(['conflict', pl.index, sides[0] ?? null, sides[1] ?? null, space, begin]),
      block: o => o }, invalidate: () => calls.push(['invalidate']) },
    victory: { declareCondition: (c, w, n) => calls.push(['victory', c, w ?? null, n]) }, galacticBattleChanged() { calls.push(['changed']); mergeFleets.call(this, db, isHumanFaction); }, fleetViews: new Map(), scene: { remove() {} },
    pauseGalactic(on) { if (!this.setup.net) pauseGalactic(this, on); },
    isHuman(faction) { return isHuman.call(this, db, isHumanFaction, faction); },
    playable(humans) { return playable.call(this, db, isHumanFaction, humans); },
    startBattle(p, a, d, mode = 'space', o = {}) { return startBattle.call(this, db, isHumanFaction, p, a, d, mode, o); },
    get held() { return (this.scriptPauses || 0) > 0; },
    get busy() { return !!(this.battle || this.pendingBattle?.busy); } };
  game.battles = new GalacticBattles(game);
  game.battles.dirty.clear();
  const pb = (game.pendingBattle = new PendingBattle(game));
  pb.paint = pb.sound = pb.paintVote = pb.closeVote = () => {};
  pb.openVote = async () => {};
  pb.present = async (r, outcome, silent) => calls.push(['present', r.p, !!silent]);
  const start = { players: players.map(p => ({ ...p })), net, singlePlayerCampaign: setup.singlePlayerCampaign, autoResolve: setup.options.autoResolve ?? null,
    autoResolveOption: game.autoResolveOption, deferring: game.controlsLocked };
  const steps = [];
  for (let n = random.whole(1, 8); n > 0; n--) steps.push(await step(game, pb, setup));
  tally.steps += steps.length;
  tally.fought += steps.filter(s => s.after.battle).length && 1;
  tally.resolved += steps.flatMap(s => s.calls).filter(c => c[0] === 'present').length;
  tally.prompts += steps.filter(s => s.after.waiting && !s.after.vote).length;
  tally.votes += steps.filter(s => s.after.vote).length;
  tally.deferred += steps.filter(s => s.after.deferred).length;
  cases.push({ texts, contrast: [...contrast].map(([n, l]) => [n, [...l.kinds]]), galaxy: held, start, steps });
}
off.forEach(f => f());
write(given, cases, tally);
