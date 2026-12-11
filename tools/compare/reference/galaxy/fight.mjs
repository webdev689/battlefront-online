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
import { Random, options, write } from '../common.mjs';
import { world } from './world.mjs';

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

const { FACTIONS, PLANETS, unitsFile, enumFile, constantsFile, factionsFile, contrastOf, owner, galaxyOf, live, name, dump, combatant, gidOf } =
  world(random, db, simRandomState);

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
