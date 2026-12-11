// A battle waiting for its players, through the reference's own `galacticpending.js` (its fighting and auto-resolving
// recorded, as they are the turn's) and `galactic.js`'s `playable`, read from its source: random databases read by
// `loadGameData`, with constants bypassing auto-resolve or not and votes timed every way; campaigns read by
// `galaxy.js`'s `loadCampaignData`, allowing auto-resolve or not, telling stories or not, excluding planets' battles
// of either kind; galaxies with or without a campaign, ground battles auto-resolved or not, tutorial players, planets
// with stations and orbital structures and fleets in orbit and in jumps whose types bar a story's auto-resolve; seats
// human or not, left or not; then random steps: battles begun, votes counted on, answered, held, left, auto-resolving
// barred at planets, and whether a battle's auto-resolve is forbidden or locked by a story.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, loadChanged, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
globalThis.innerWidth = 1024;
globalThis.innerHeight = 768;
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const { db, loadGameData } = await import(url('gamedata.js'));
const { PendingBattle } = await import(url('game/galacticpending.js'));
// `loadCampaignData` keeps what it read first for the page; each case reads its own.
const absolute = file => [`from '${file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file.slice(2))}'`];
const [galaxyFile] = await loadChanged(given, 'galaxy-pending', [['public/js/game/galaxy.js', [
  ...['../gamedata.js', '../vfs.js', '../xml.js', './advisorhints.js', './retreat.js', './galacticfog.js', './galacticrelation.js',
    './abilityoverride.js', './galacticproduction.js', './galacticpolitics.js', './unitnames.js'].map(absolute),
  ['return (loaded ||= (async', 'return ((async']]]]);
// `galactic.js`'s `playable`, a method of its game, taken from its source.
const source = readFileSync(join(given.reference, 'public/js/game/galactic.js'), 'utf8');
const body = source.match(/\n {2}playable\(humans\) \{\n([\s\S]*?)\n {2}\}\n/)[1];
const playable = new Function('humans', body);

const FACTIONS = ['Empire', 'Rebel', 'Hutts'];
const PLANETS = 3;
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const flag = () => maybe('Prevents_Story_Campaign_Autoresolve', ['yes', 'no'], 0.4);
const unitsFile = () => `<Units><SpaceUnit Name="Ship">${flag()}</SpaceUnit><SpaceUnit Name="Freighter">${flag()}</SpaceUnit>` +
  `<GroundCompany Name="Troop">${flag()}</GroundCompany><SpaceUnit Name="Station">${flag()}</SpaceUnit>` +
  Array.from({ length: PLANETS }, (_, index) => `<Planet Name="P${index}"/>`).join('') + '</Units>';
const constantsFile = () => `<GameConstants>${maybe('AlwaysBypassAutoResolve', ['yes', 'no'], 0.2)}` +
  `${maybe('AutoResolveVoteDefaultTimeOut', ['0.1', '0.5', '2', '-3', 'x'], 0.8)}${maybe('AutoResolveVoteDefaultToTactical', ['yes', 'no'], 0.4)}</GameConstants>`;
const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}"/>`).join('')}</Factions>`;
const campaignTexts = () => ({
  'Data/XML/CampaignFiles.xml': '<Files><File>Campaigns.xml</File></Files>',
  'Data/XML/Campaigns.xml': `<Campaigns><Campaign Name="Main">${maybe('Is_Autoresolve_Allowed', ['yes', 'no'], 0.4)}` +
    `${maybe('Is_Story_Campaign', ['yes', 'no'], 0.7)}${maybe('Autoresolve_Exclusion_Locations', ['P0, Space', 'p1 land P2', 'P0 LAND, P1, space, P2', 'P1', 'X P1 Land P2 space'], 0.7)}</Campaign></Campaigns>`
});

const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire', null]);
const unitOf = () => ({ type: random.pick(['Ship', 'Freighter', 'Troop']), carries: random.chance(0.2) ? 'Troop' : null, owner: owner(), dead: random.chance(0.1) });
function galaxyOf() {
  const planets = Array.from({ length: PLANETS }, (_, index) => ({ index, owner: owner(), station: random.chance(0.4),
    orbital: Array.from({ length: random.whole(0, 2) }, () => ({ owner: owner(), dead: random.chance(0.1) })) }));
  const fleets = Array.from({ length: random.whole(0, 4) }, () => ({ planet: random.whole(0, PLANETS - 1), owner: owner(), leg: random.chance(0.15),
    units: Array.from({ length: random.whole(0, 3) }, unitOf) }));
  const players = FACTIONS.map(faction => ({ faction, tutorial: random.chance(0.1) }));
  const seats = Array.from({ length: random.whole(0, 5) }, () => ({ faction: random.pick([...FACTIONS, ...FACTIONS, 'rebel', null]), human: random.chance(0.85), left: random.chance(0.1) }));
  return { planets, fleets, players, seats, campaign: random.chance(0.8), groundAuto: random.pick([null, true, false]),
    humans: random.chance(0.8) ? FACTIONS.filter(() => random.chance(0.75)).map(f => f.toUpperCase()) : null, active: random.pick(FACTIONS),
    single: random.chance(0.2), autoResolve: random.pick([null, 0, 1, 2]), me: random.pick(FACTIONS), linked: random.chance(0.1) };
}
function live(held, campaigns) {
  const record = (type, u) => ({ type: db.type(type), ...(u.carries ? { carries: db.type(u.carries) } : {}), ...(u.owner === null ? {} : { owner: u.owner }), dead: u.dead });
  return {
    planets: held.planets.map(p => ({ index: p.index, type: db.type(`P${p.index}`), owner: p.owner, station: p.station ? db.type('Station') : null,
      orbitalStructures: p.orbital.map(u => record('Station', u)), garrison: [], groundStructures: [] })),
    fleets: held.fleets.map(f => ({ planet: f.planet, owner: f.owner, ...(f.leg ? { leg: { a: f.planet, b: 0 } } : {}), units: f.units.map(u => record(u.type, u)) })),
    players: held.players.map(p => ({ ...p })),
    ...(held.campaign ? { campaign: [...campaigns.campaigns.values()][0] } : {}),
    ...(held.groundAuto === null ? {} : { groundAutoResolve: held.groundAuto }),
    ...(held.humans ? { humans: held.humans } : {}), active: held.active
  };
}
const choice = c => (c === 'fight' ? 'fight' : 'resolve');
const voteOf = r => (r ? [r.id, r.voters, r.humans.map(h => h ?? ''), r.locked, [...r.answers].map(([v, c]) => [v, choice(c)]), r.steps, r.timeout, r.fallback] : null);
const side = () => (random.chance(0.85) ? random.pick(FACTIONS) : owner());
const requestOf = () => ({ p: random.whole(0, PLANETS - 1), attacker: side(), defender: side(), mode: random.pick(['land', 'space']) });

let calls = [];
function step(pending, game, held) {
  calls = [];
  const pick = random.next();
  const done = (op, extra, answer = null) => ({ op, ...extra, answer, calls, vote: voteOf(pending.request), disabled: [...pending.disabled] });
  if (pick < 0.25) {
    const request = requestOf();
    if (pending.request) return done('skip', {});
    pending.netBegin({ ...request });
    return done('begin', { request });
  }
  if (pick < 0.45) {
    game.held = random.chance(0.15);
    const count = random.pick([1, 3, 30, 300, 600]);
    for (let i = 0; i < count; i++) pending.tick();
    return done('tick', { held: game.held, count });
  }
  if (pick < 0.65) {
    const seat = random.chance(0.85) && pending.request?.voters?.length ? random.pick(pending.request.voters) : random.whole(0, held.seats.length), id = random.pick([pending.request?.id ?? 1, 1, 2]), c = random.pick(['fight', 'resolve']);
    game.actingPid = seat;
    pending.answer(null, id, c);
    return done('answer', { seat, id, choice: c });
  }
  if (pick < 0.72) {
    const seat = random.whole(0, held.seats.length), faction = random.pick([...FACTIONS, 'rebel']), gone = random.chance();
    pending.left(seat, faction, gone);
    return done('left', { seat, faction, gone });
  }
  if (pick < 0.8) {
    const p = random.whole(0, PLANETS - 1), on = random.chance(0.6);
    pending.disable(p, on);
    return done('disable', { p, on });
  }
  const request = requestOf();
  return done('ask', { request }, [pending.forbidden(request), pending.storyLocked(request), pending.allowed(request), pending.single(request), pending.groundAuto(request)]);
}

const cases = [];
const tally = { steps: 0, begun: 0, votes: 0, fights: 0, resolves: 0, forbidden: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile(), ...campaignTexts() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const campaigns = await galaxyFile.loadCampaignData();
  const held = galaxyOf(), g = live(held, campaigns);
  const game = { galaxy: g, me: held.me, net: true, localPid: -1, held: false, actingPid: -1,
    ...(held.linked ? { pendingLinkedTactical: {} } : {}),
    setup: { players: held.seats.map(s => ({ ...s })), singlePlayerCampaign: held.single, ...(held.autoResolve === null ? {} : { options: { autoResolve: held.autoResolve } }) },
    isHuman: f => galaxyFile.isHumanFaction(g, f) };
  game.playable = playable.bind(game);
  const pending = new PendingBattle(game);
  pending.fight = r => (calls.push(['fight', r.p, r.attacker ?? null, r.defender ?? null, r.mode]), true);
  pending.resolve = (r, h = false) => (calls.push(['resolve', r.p, r.attacker ?? null, r.defender ?? null, r.mode, h]), true);
  const steps = Array.from({ length: random.whole(1, 14) }, () => step(pending, game, held));
  tally.steps += steps.length;
  tally.begun += steps.filter(s => s.op === 'begin').length;
  tally.votes += steps.filter(s => s.op === 'begin' && s.vote).length;
  tally.fights += steps.flatMap(s => s.calls).filter(c => c[0] === 'fight').length;
  tally.resolves += steps.flatMap(s => s.calls).filter(c => c[0] === 'resolve').length;
  tally.forbidden += steps.filter(s => s.op === 'ask' && s.answer[0]).length;
  cases.push({ texts, galaxy: held, steps });
}

write(given, cases, tally);
