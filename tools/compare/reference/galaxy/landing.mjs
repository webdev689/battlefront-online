// Landing companies as the game does it, through `galactic.js`'s own `land`, `computerRaid`, `raidLanding`,
// `applyResult`, `asFaction` and `mergeFleets`, read from its source, on a stand-in game with the real battles
// (`GalacticBattles`), battle waiting (`PendingBattle`) and victory (`GalacticVictory`), in the random galaxies of
// `world.mjs`, stamped with ids: fleets landing on their own planets, on planets nobody defends and on defended ones,
// as the turn's faction or not, all their companies or some, raiding or not, the story bouncing invasions; raids
// arriving, a human's or the computer's; the computer's raids directly; a battle under way and the campaign over.
// `land` runs as a network game's, applying a landing on a planet nobody defends at once, as the room does.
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
const { GalacticVictory } = await import(url('game/galacticvictory.js'));
const { pauseGalactic } = await import(url('game/galacticpause.js'));
const { isHumanFaction, onOrbit, stampIds } = await import(url('game/galaxy.js'));
const invasion = await import(url('game/invasion.js'));
const auto = await import(url('game/galacticautoresolve.js'));
const { takeBattleGlobalValues } = await import(url('game/globalvalues.js'));
const { replayGalaxyRewards, takeBattlePowers } = await import(url('game/battlepowers.js'));
const { shipOwner } = await import(url('game/galacticowner.js'));
const { destroyPlanet } = await import(url('game/planetdestruction.js'));
const { battleLine } = await import(url('game/galacticpending.js'));
const { setDiplomacy, relation } = await import(url('game/galacticrelation.js'));
const { overrideState } = await import(url('game/abilityoverride.js'));
const { seedSim, simRandomState } = await import(url('game/simrandom.js'));
const { FACTIONS, PLANETS, unitsFile, enumFile, constantsFile, factionsFile, galaxyOf, live, name, dump } = world(random, db, simRandomState);

const source = readFileSync(join(given.reference, 'public/js/game/galactic.js'), 'utf8');
const deps = { db, isHumanFaction, canLand: invasion.canLand, landFriendly: invasion.landFriendly, invasionForces: invasion.invasionForces,
  applyInvasionResult: invasion.applyInvasionResult, takeBattleGlobalValues, takeBattlePowers, replayGalaxyRewards, shipOwner, destroyPlanet,
  battleLine, relation, SILENT: null, snapshotGalaxy: null, stageStart: null };
const method = (head, change = s => s) => {
  const found = source.match(new RegExp(`\\n {2}${head.replace(/[()[\]{}=',.]/g, c => '\\' + c)} \\{\\n([\\s\\S]*?)\\n {2}\\}\\n`));
  const args = head.slice(head.indexOf('(') + 1, head.lastIndexOf(')'));
  return new Function(...Object.keys(deps), `return function (${args}) {\n${change(found[1])}\n}`)(...Object.values(deps));
};
const asNet = body => {
  if (!body.includes('if (this.net) {')) throw new Error('land no longer takes the network path this way');
  return body.replace('if (this.net) {', 'if (true) {');
};
const methods = {
  land: method('land(fleet, p, { records = null, raid = false } = {})', asNet),
  computerRaid: method('computerRaid(fleet, units, p)'),
  raidLanding: method('raidLanding(units, p)'),
  applyResult: method('applyResult(r)'),
  battleTally: method('battleTally(r)'),
  logBattle: method('logBattle(r, t)'),
  asFaction: method('asFaction(faction, fn)'),
  mergeFleets: method('mergeFleets()'),
  startBattle: method("startBattle(p, attacker, defender, mode = 'space', options = {})"),
  isHuman: method('isHuman(faction)'),
  playable: method('playable(humans)')
};
const victories = ['Galactic_All_Planets_Controlled', 'Galactic_Opponent_Controls_No_Planets', 'Galactic_Percentage_Control'];
const campaignOf = () => ['Human_', 'AI_'].map(prefix =>
  (random.chance(0.8) ? `<${prefix}Victory_Conditions>${victories.filter(() => random.chance(0.5)).join(', ')}</${prefix}Victory_Conditions>` : '') +
  (random.chance(0.7) ? `<${prefix}Victory_Galactic_Control>${random.pick(['0.3', '0.6', '1'])}</${prefix}Victory_Galactic_Control>` : '')).join('');
const flush = () => new Promise(done => setImmediate(done));

let calls = [];
const request = r => (r ? [r.p, r.attacker ?? null, r.defender ?? null, r.mode] : null);
const winner = v => (v.winner ? [v.winner.type, v.winner.player] : null);
const state = (game, pb) => ({
  galaxy: dump(game.galaxy, game.battles), waiting: request(pb.request), battle: request(game.battle), pause: [game.galacticPauseCount || 0, !!game.paused],
  ids: game.galaxy.fleets.map(f => [f.nid ?? null, f.units.map(u => u.nid ?? null)]), winner: winner(game.victory)
});
const someOf = list => list.filter(() => random.chance(0.6));

async function step(game, pb) {
  calls = [];
  const g = game.galaxy, pick = random.next();
  const done = async (op, extra) => {
    await flush();
    return { op, ...extra, calls: calls.filter(c => c[0] !== 'changed'), after: state(game, pb) };
  };
  if (pick < 0.08) {
    game.battle = game.battle ? null : { p: random.whole(0, PLANETS - 1), attacker: random.pick(FACTIONS), defender: random.pick(FACTIONS), mode: 'space' };
    return done('battle', { battle: request(game.battle) });
  }
  if (pick < 0.11) {
    game.over = !game.over;
    return done('over', { on: game.over });
  }
  if (!g.fleets.length) return done('none', {});
  const fi = random.whole(0, g.fleets.length - 1), f = g.fleets[fi];
  const p = f.planet >= 0 && random.chance(0.85) ? f.planet : random.whole(0, PLANETS - 1);
  const sides = [f.owner ?? null, g.planets[p].owner ?? null];
  if (pick < 0.5) {
    const records = random.chance(0.5) ? null : someOf(f.units.map((_, i) => i)), raid = random.chance(0.2);
    game.me = random.chance(0.7) ? f.owner : random.pick(FACTIONS);
    const answer = !!methods.land.call(game, f, p, { records: records && records.map(i => f.units[i]), raid });
    return done('land', { fleet: fi, p, records, raid, me: game.me, sides, answer });
  }
  const others = g.fleets.flatMap(o => o.units).filter(() => random.chance(0.1));
  const units = [...someOf(f.units), ...others];
  if (!units.length && f.units.length) units.push(f.units[0]);
  const ids = units.map(u => u.nid);
  for (const u of units) if (random.chance(0.8)) u.raiding = true;
  const raiding = units.map(u => !!u.raiding);
  if (pick < 0.8) {
    game.me = random.pick(FACTIONS);
    const found = g.fleets.find(o => o.planet === p && !o.leg && o.units.some(u => units.includes(u)));
    methods.raidLanding.call(game, units, p);
    return done('raid', { ids, raiding, p, me: game.me, sides: [found?.owner ?? null, sides[1]] });
  }
  const answer = !!methods.computerRaid.call(game, f, units, p);
  return done('computer', { fleet: fi, ids, raiding, p, sides, answer });
}

const off = [onOrbit((pl, who, units) => calls.push(['orbit', pl.index, who ?? null, units.map(u => name(u.type))])),
  invasion.onLanded((_, pl, u) => calls.push(['landed', pl.index, pl.garrison.indexOf(u)]))];
const cases = [];
const tally = { steps: 0, landed: 0, taken: 0, engaged: 0, raids: 0, won: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const units = unitsFile().replace('</Units>', `<SpaceUnit Name="Main">${campaignOf()}</SpaceUnit></Units>`)
    .replace('<Planet Name="Moon">', '<Planet Name="Moon"><Behavior>PLANET</Behavior>').replace('<Planet Name="NalHutta"/>', '<Planet Name="NalHutta"><Behavior>PLANET</Behavior></Planet>');
  const maps = random.chance(0.8);
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': maps ? units.replace('<Planet Name="Moon">', '<Planet Name="Moon"><Land_Tactical_Map>m.ted</Land_Tactical_Map>') : units,
    'Data/XML/Enum/GameObjectCategoryType.xml': enumFile };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  setDiplomacy(null);
  overrideState.any = false;
  const held = galaxyOf();
  const g = live(held);
  held.humans = FACTIONS.filter(() => random.chance(0.4));
  g.humans = held.humans.map(f => f.toUpperCase());
  g.active = held.active = random.pick(FACTIONS);
  g.campaign = db.type('Main');
  stampIds(g);
  seedSim(held.seed);
  const contrast = await auto.nativeAutoContrast(held.contrast.map(([n, l]) => [n, { types: new Map(), kinds: new Map(l.kinds) }]));
  const bounced = Array.from({ length: PLANETS }, () => random.chance(0.15));
  const story = held.story ? {
    ...(held.bountyOn === null ? {} : { bountyOn: held.bountyOn }), deaths: fn => fn(), scoringCall: n => calls.push(['scoring', n]), battleContext: () => null,
    objectCache: null, reasonCache: new Map(), invasionBounced: pl => bounced[pl.index],
    stationChanged: (pl, old, nu, by) => calls.push(['station', pl.index, name(old), name(nu), by ?? null]),
    combatDeath: (rec, pl, who, killer, died) => calls.push(['death', name(rec.type), name(rec.carries), who ?? null, killer ?? null, died ?? null]),
    captureBaseCleanup: (pl, a) => calls.push(['cleanup', pl.index, a ?? null]), planetCaptured: (pl, old) => calls.push(['captured', pl.index, old ?? null]),
    battleFinished: (pl, sides, rosters, winner, space) => calls.push(['finished', pl.index, winner, space]) } : null;
  const players = FACTIONS.map(faction => ({ faction, human: held.humans.includes(faction), left: false }));
  const setup = { net: null, players, singlePlayerCampaign: false, options: {} };
  const ui = { visibility() {}, text() {}, place() {}, play() {}, ready: async () => {}, shells: { get: () => true } };
  const game = { galaxy: g, setup, net: null, me: db.faction(g.active)?.name, localPid: -1, story, autoResolveOption: random.chance(0.3),
    controlsLocked: false, storyMovie: null, scriptUI: ui, noSave: true, fadeEl: {}, planetInfo: { close() {} }, fleetViews: new Map(), scene: { remove() {} },
    setFastForward() {}, select() {}, planetFlash() {}, syncFleetViews() {}, endCampaign() {}, over: false,
    ai: { plans: { autoContrast: contrast, conflict: (pl, sides, space, begin) => calls.push(['conflict', pl.index, sides[0] ?? null, sides[1] ?? null, space, begin]),
      block: o => o }, invalidate: () => calls.push(['invalidate']) },
    galacticBattleChanged() { calls.push(['changed']); this.mergeFleets(); },
    pauseGalactic(on) { if (!this.setup.net) pauseGalactic(this, on); },
    get held() { return false; },
    get busy() { return !!(this.battle || this.pendingBattle?.busy); } };
  for (const [key, fn] of Object.entries(methods)) game[key] = fn;
  game.victory = new GalacticVictory(game);
  const declare = game.victory.declareCondition.bind(game.victory);
  game.victory.declareCondition = (c, w, n, s) => (c === 3 && calls.push(['victory', c, w ?? null, n]), declare(c, w, n, s));
  game.battles = new GalacticBattles(game);
  game.battles.dirty.clear();
  const pb = (game.pendingBattle = new PendingBattle(game));
  pb.paint = pb.sound = pb.paintVote = pb.closeVote = () => {};
  pb.openVote = async () => {};
  pb.present = async (r, outcome, silent) => calls.push(['present', r.p, !!silent]);
  const start = { autoResolveOption: game.autoResolveOption, bounced };
  const steps = [];
  for (let n = random.whole(1, 6); n > 0; n--) steps.push(await step(game, pb));
  tally.steps += steps.length;
  tally.landed += steps.filter(s => s.calls.some(c => c[0] === 'landed')).length;
  tally.taken += steps.filter(s => s.calls.some(c => c[0] === 'conflict' && !c[5])).length;
  tally.engaged += steps.filter(s => s.after.waiting || s.after.battle).length && 1;
  tally.raids += steps.filter(s => s.op === 'raid').length;
  tally.won += steps.some(s => s.after.winner) ? 1 : 0;
  cases.push({ texts, contrast: [...contrast].map(([n, l]) => [n, [...l.kinds]]), galaxy: held, start, steps });
}
off.forEach(f => f());
write(given, cases, tally);
