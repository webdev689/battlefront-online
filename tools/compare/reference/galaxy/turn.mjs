// The stand-in game the turn's comparisons run `galactic.js`'s own methods on (`landing.mjs`, `simulate.mjs`): its
// methods read from the reference's source, with the real battles (`GalacticBattles`), battle waiting
// (`PendingBattle`) and victory (`GalacticVictory`); the AI, the story and the client recorded as calls.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

export async function turnGame(given) {
  const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
  const load = file => import(url(file));
  const { db } = await load('gamedata.js');
  const { GalacticBattles } = await load('game/galacticbattles.js');
  const { PendingBattle, battleLine } = await load('game/galacticpending.js');
  const { GalacticVictory } = await load('game/galacticvictory.js');
  const { pauseGalactic } = await load('game/galacticpause.js');
  const galaxy = await load('game/galaxy.js');
  const invasion = await load('game/invasion.js');
  const fleets = await load('game/fleets.js');
  const { relation } = await load('game/galacticrelation.js');
  // A function read from its file's source, where importing the file would bring in drawing.
  const sourced = (file, head) => {
    const text = readFileSync(join(given.reference, 'public/js/game', file), 'utf8');
    const found = text.match(new RegExp(`\\nexport function ${head.replace(/[()]/g, c => '\\' + c)} \\{\\n([\\s\\S]*?)\\n\\}\\n`));
    return new Function(head.slice(head.indexOf('(') + 1, -1), found[1]);
  };
  const deps = {
    db, isHumanFaction: galaxy.isHumanFaction, nameGalacticUnits: galaxy.nameGalacticUnits,
    canLand: invasion.canLand, landFriendly: invasion.landFriendly, invasionForces: invasion.invasionForces, applyInvasionResult: invasion.applyInvasionResult,
    takeBattleGlobalValues: (await load('game/globalvalues.js')).takeBattleGlobalValues,
    takeBattlePowers: (await load('game/battlepowers.js')).takeBattlePowers, replayGalaxyRewards: (await load('game/battlepowers.js')).replayGalaxyRewards,
    shipOwner: (await load('game/galacticowner.js')).shipOwner, destroyPlanet: (await load('game/planetdestruction.js')).destroyPlanet,
    battleLine, relation, SILENT: null, snapshotGalaxy: null, stageStart: null,
    stepIncome: (await load('game/galacticeconomy.js')).stepIncome, stepCorruption: (await load('game/galacticcorruption.js')).stepCorruption,
    stepPolitics: (await load('game/galacticpolitics.js')).stepPolitics, stepDetection: (await load('game/galacticdetect.js')).stepDetection,
    stepProduction: (await load('game/galacticproduction.js')).stepProduction, stepFleets: fleets.stepFleets, LOGIC_FPS: fleets.LOGIC_FPS,
    blocks: fleets.blocks, pullIn: fleets.pullIn, isRaidForce: (await load('game/raid.js')).isRaidForce,
    routeAllied: (await load('game/humanroute.js')).allied, activateSlot: (await load('game/abilityslots.js')).activateSlot,
    stepVisibility: (await load('game/galacticfog.js')).stepVisibility, stepOtherVisibility: (await load('game/galacticfog.js')).stepOtherVisibility,
    storyMoviesDone: sourced('storyrewards.js', 'storyMoviesDone(host)'), stampIds: galaxy.stampIds,
    constructStory: () => {}
  };
  const source = readFileSync(join(given.reference, 'public/js/game/galactic.js'), 'utf8');
  const method = (head, change = s => s) => {
    const found = source.match(new RegExp(`\\n {2}${head.replace(/[()[\]{}=',.]/g, c => '\\' + c)} \\{\\n([\\s\\S]*?)\\n {2}\\}\\n`));
    const args = head.slice(head.indexOf('(') + 1, head.lastIndexOf(')'));
    return new Function(...Object.keys(deps), `return function (${args}) {\n${change(found[1])}\n}`)(...Object.values(deps));
  };
  // A landing on a planet nobody defends is applied at once, as a network game does; the room does so too.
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
    sweepEmptyFleets: method('sweepEmptyFleets()'),
    checkConflict: method('checkConflict(f, p)'),
    fireArrival: method('fireArrival(fleet, p)'),
    simulate: method('simulate(dt)'),
    netStep: method('netStep(dt)'),
    updateStoryNet: method('updateStoryNet(dt, held)'),
    startBattle: method("startBattle(p, attacker, defender, mode = 'space', options = {})"),
    isHuman: method('isHuman(faction)'),
    playable: method('playable(humans)')
  };

  // A game of the galaxy given, its story (or none) and its AI's contrast table, recording into `calls`.
  function make({ g, story, contrast, calls, setup, autoResolveOption }) {
    const ui = { visibility() {}, text() {}, place() {}, play() {}, ready: async () => {}, shells: { get: () => true } };
    const game = { galaxy: g, setup, net: setup.net, me: db.faction(g.active)?.name, localPid: -1, story, autoResolveOption,
      controlsLocked: false, storyMovie: null, scriptUI: ui, noSave: true, fadeEl: {}, planetInfo: { close() {} }, fleetViews: new Map(),
      scene: { remove() {} }, audio: { play() {}, playAudioEvent() {} }, setFastForward() {}, select() {}, planetFlash() {}, syncFleetViews() {},
      fleetView() {}, warnApproaching() {}, popCapWarning() {}, endCampaign() { this.over = true; }, over: false,
      ai: { plans: { autoContrast: contrast, conflict: (pl, sides, space, begin) => calls.push(['conflict', pl.index, sides[0] ?? null, sides[1] ?? null, space, begin]),
        block: o => o }, invalidate: () => calls.push(['invalidate']), income() {}, update() {} },
      galacticBattleChanged() { calls.push(['changed']); this.mergeFleets(); },
      pauseGalactic(on) { if (!this.setup.net) pauseGalactic(this, on); },
      get held() { return (this.scriptPauses || 0) > 0; },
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
    return { game, pb };
  }
  return { methods, make, stampIds: galaxy.stampIds, onOrbit: galaxy.onOrbit, onLanded: invasion.onLanded };
}
