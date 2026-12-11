// A fought space battle's result applied (`galactic.js`'s own `applyResult`, `applyTacticalCredits` and `battleTally`,
// read from its source, on `turn.mjs`'s stand-in game with the real victory, battles and `destroyPlanet`), in the
// random galaxies of `world.mjs` with stations that fall back level by level: results with and without sides, won by
// either side or neither, ships and orbital structures alive or not and fought or not, the station standing, lowered
// or lost and the type that fought named or not, retreats, planets destroyed, credits, story powers, upgrades built
// and superweapons; a story or none. The story's own parts (`globalValues`, `galaxyRewards`, `storyDelayed`) are none.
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
const { FACTIONS, PLANETS, unitsFile, enumFile, constantsFile, factionsFile, galaxyOf, live, name, dump } = world(random, db, simRandomState);
const { methods, make, stampIds } = await turnGame(given);

const calls = [];
const someOf = list => list.filter(() => random.chance(0.5));
const unitsOf = () =>
  unitsFile()
    .replace('<SpaceUnit Name="Station_3">', `<SpaceUnit Name="Station_3">${random.chance(0.8) ? '<Prev_Level_Base> Station_2 </Prev_Level_Base>' : ''}`)
    .replace('<SpaceUnit Name="Station_2">', `<SpaceUnit Name="Station_2">${random.chance(0.8) ? '<Prev_Level_Base>Station_1</Prev_Level_Base>' : ''}`)
    .replace('<SpaceUnit Name="Station_1">', `<SpaceUnit Name="Station_1">${random.pick(['', '<Prev_Level_Base>Station_1</Prev_Level_Base>', '<Prev_Level_Base>Nothing</Prev_Level_Base>'])}`)
    .replace('</Units>', '<SpaceUnit Name="Main"/></Units>');

function resultOf(g, p) {
  const here = g.fleets.flatMap((f, fi) => (f.planet === p && !f.leg ? f.units.map((u, ui) => [fi + ':' + ui, u, f]) : []));
  const orbital = g.planets[p].orbitalStructures.map((_, i) => 'o:' + i);
  const owner = () => (here.length && random.chance(0.7) ? random.pick(here)[2].owner : random.pick([...FACTIONS, g.planets[p].owner, null]));
  const r = { mode: 'space', planet: p, alive: [...someOf(here.map(([id]) => id)), ...someOf(orbital), ...(random.chance(0.1) ? ['9:9'] : [])] };
  if (random.chance(0.9)) r.sides = [owner(), owner()];
  const winner = random.pick(['attacker', 'defender', undefined]);
  if (winner) r.winner = winner;
  const victoryType = random.pick([undefined, 11, 12, 3]);
  if (victoryType) r.victoryType = victoryType;
  r.station = random.pick([true, true, false, undefined]);
  const level = random.pick([undefined, 0, 1, 2, 3, -1, 0.5]);
  if (level !== undefined) r.stationLevel = level;
  const fought = random.pick([undefined, undefined, name(g.planets[p].station), 'Station_1', 'Guard']);
  if (fought) r.stationFought = fought;
  if (random.chance(0.8)) r.orbitalFought = someOf(orbital);
  if (random.chance(0.08)) r.planetDestroyed = true;
  if (random.chance(0.5))
    r.credits = Object.fromEntries(someOf(['EMPIRE', 'REBEL', 'HUTTS', 'NOBODY']).map(id => [id,
      { credits: random.pick([500, -20, 0, 1234.5, undefined]), ai: random.chance(0.5), parts: [['Space', 10]], delta: random.pick([0, 5]) }]));
  if (random.chance(0.4))
    r.powers = Object.fromEntries(someOf(['EMPIRE', 'REBEL', 'NOBODY']).map(id => [id, Object.fromEntries(someOf(['CRUISER|A', 'GHOST|B']).map(k => [k, random.chance(0.5)]))]));
  if (random.chance(0.4))
    r.upgradesBuilt = Array.from({ length: random.whole(1, 3) }, () => ({ type: random.pick(['Guard', 'Turret']), owner: random.pick(['Empire', 'Rebel', null]) }));
  const weapons = here.filter(([, u]) => u.type.name === 'Death_Star');
  if (weapons.length && random.chance(0.7))
    r.superweapons = weapons.map(([id, u, f]) => ({ gid: random.chance(0.9) ? id : '9:9', owner: u.owner || f.owner }));
  return r;
}

// The result as the port reads it: each field the reference reads, undefined as none.
const plain = r => ({
  planet: r.planet, sides: r.sides ?? null, winner: r.winner === 'attacker' ? 0 : r.winner ? 1 : null, alive: r.alive,
  victoryType: r.victoryType ?? null, station: !!r.station, stationLevel: r.stationLevel ?? null, stationFought: r.stationFought ?? null,
  orbitalFought: r.orbitalFought ?? [], planetDestroyed: !!r.planetDestroyed,
  credits: Object.entries(r.credits || {}).map(([id, t]) => [id, encode(t.credits), t.ai, t.parts, t.delta]),
  powers: Object.entries(r.powers || {}).map(([id, map]) => [id, Object.entries(map)]),
  upgradesBuilt: (r.upgradesBuilt || []).map(u => [u.type, u.owner]), superweapons: (r.superweapons || []).map(w => [w.gid, w.owner ?? null])
});
const state = game => ({
  galaxy: dump(game.galaxy, game.battles), battle: game.battle ? game.battle.p : null,
  winner: game.victory.winner ? [game.victory.winner.type, game.victory.winner.player] : null,
  upgrades: game.galaxy.planets.map(p => (p.upgrades || []).map(u => [u.type, u.owner ?? null])),
  powers: game.galaxy.players.map(p => (p.abilityOverrides ? Object.entries(p.abilityOverrides) : null)), overridden: !!overrideState.any,
  respawns: game.galaxy.planets.map(p => (p.killedHeroes || []).length)
});

const cases = [];
const tally = { results: 0, lost: 0, stations: 0, destroyed: 0, retreats: 0, logged: 0, budgets: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsOf(), 'Data/XML/Enum/GameObjectCategoryType.xml': enumFile };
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
  const story = held.story ? {
    deaths: fn => fn(), battleContext: () => null, objectCache: null, reasonCache: new Map(),
    objectWrappers: { get: rec => (calls.push(['sold', name(rec.type)]), undefined) },
    stationChanged: (pl, old, nu, by) => calls.push(['station', pl.index, name(old), name(nu), by ?? null]),
    combatDeath: (rec, pl, who, killer, died) => calls.push(['death', name(rec.type), name(rec.carries), who ?? null, killer ?? null, died ?? null]),
    battleFinished: (pl, sides, rosters, winner, space) => calls.push(['finished', pl.index, winner, space]) } : null;
  const players = FACTIONS.map(faction => ({ faction, human: held.humans.includes(faction), left: false }));
  const setup = { net: null, players, singlePlayerCampaign: false, options: {} };
  const { game } = make({ g, story, contrast, calls, setup, autoResolveOption: false });
  game.ai.controllers = { get: id => ({ budget: { category: () => null, categories: new Map(), service: () => calls.push(['budget', id]) } }) };
  game.fadeEl = { style: {} };
  game.logBattle = (r, t) => t && t.defenders && calls.push(['logged', r.planet, t.side ?? null, t.mine, t.theirs, t.defenders, t.won]);
  game.me = random.pick([...FACTIONS, null]);
  const start = { me: game.me ?? null };
  const steps = [];
  for (let n = random.whole(1, 4); n > 0; n--) {
    calls.length = 0;
    const p = random.whole(0, PLANETS - 1);
    if (random.chance(0.2)) game.battle = { p, attacker: null, defender: null, mode: 'space' };
    const r = resultOf(game.galaxy, p);
    const result = plain(r), battle = game.battle ? game.battle.p : null;
    methods.applyResult.call(game, r);
    steps.push({ result, battle, calls: calls.filter(c => c[0] !== 'changed' && c[0] !== 'victory'), after: state(game) });
    tally.results++;
    tally.lost += calls.filter(c => c[0] === 'death').length;
    tally.stations += calls.filter(c => c[0] === 'station').length;
    tally.destroyed += r.planetDestroyed ? 1 : 0;
    tally.retreats += r.victoryType === 11 || r.victoryType === 12 ? 1 : 0;
    tally.logged += calls.filter(c => c[0] === 'logged').length;
    tally.budgets += calls.filter(c => c[0] === 'budget').length;
  }
  cases.push({ texts, contrast: [...contrast].map(([n, l]) => [n, [...l.kinds]]), galaxy: held, start, steps });
}
write(given, cases, tally);
