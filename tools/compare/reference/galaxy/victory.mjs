// Galactic victory through the reference's own `galacticvictory.js` (its random stream seeded for each case), on random
// databases read by its `loadGameData`: campaigns naming conditions for humans and the AI every way, with factions,
// targets, shares, leaders, planets and cycle limits; factions allied, enemies, neutral and playable, with primary
// enemies, home planets, leaders and AIs; galaxies of planets counting for victory or not, held, held politically,
// turning, destroyed and in the background, heroes killed there, fleets in orbit and in jumps of leaders, companies,
// superweapons and their killers; players human and AI, with credits; then random steps: tests, planets changing hands
// (announcing), tests held back and let go, conditions declared, a story's victory, heroes killed and come back,
// battles' dead and superweapons, the galaxy changed and frames passing; with victory's state and the galaxy after
// each. The campaign's tags are read off an object of the database, as the reference reads a campaign's. An owner left
// out is left out, not null, as the reference keeps it.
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
const { GalacticVictory, GALACTIC_VICTORIES } = await import(url('game/galacticvictory.js'));
const { seedSim, simRandomState } = await import(url('game/simrandom.js'));
db.t = () => '%d|%.0f%%';

const FACTIONS = ['Rebel', 'Empire', 'Underworld', 'Neutral'];
const PLANETS = ['Alpha', 'Beta', 'Gamma', 'Delta'];
const UNITS = ['Leader', 'LeaderCo', 'Hero', 'Weapon', 'Killer', 'KillerSquad', 'Ship'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const some = (list, chance = 0.5) => list.filter(() => random.chance(chance)).join(', ');
const conditions = () => [...GALACTIC_VICTORIES, 'galactic_credits_accrued', 'Missing'].filter(() => random.chance(0.3)).join(', ');
const campaign = () => ['Human_', 'AI_'].map(prefix =>
  `${maybe(prefix + 'Victory_Conditions', [conditions()], 0.9)}${maybe(prefix + 'Victory_Faction_Names', [some(FACTIONS), 'rebel'], 0.5)}` +
  `${maybe(prefix + 'Victory_Credit_Target', ['1000', '0', '500.7', 'x'], 0.6)}${maybe(prefix + 'Victory_Galactic_Control', ['0.5', '0.75', '1', '0.3', '2', '0.33333334'], 0.6)}` +
  `${maybe(prefix + 'Victory_Leader_Names', ['Leader', 'leader, Hero', 'Ship'], 0.5)}${maybe(prefix + 'Victory_Planet_Names', [some(PLANETS), 'alpha'], 0.6)}` +
  `${maybe(prefix + 'Victory_Cycle_Limit', ['2', '0', '3.5'], 0.6)}`).join('');
const unitsFile = () => '<Units>' +
  `<SpaceUnit Name="Main">${campaign()}</SpaceUnit>` +
  `<SpaceUnit Name="Leader">${maybe('Is_Named_Hero', ['yes'], 0.8)}</SpaceUnit><SpaceUnit Name="Hero">${maybe('Is_Named_Hero', ['yes'], 0.8)}</SpaceUnit>` +
  `<GroundCompany Name="LeaderCo">${element('Company_Units', random.pick(['Leader', 'Leader, Hero', 'Hero', 'Missing']))}</GroundCompany>` +
  `<SpaceUnit Name="Weapon"/><SpaceUnit Name="Ship"/><SpaceUnit Name="Killer">${maybe('Is_Super_Weapon_Killer', ['yes', 'no'], 0.7)}</SpaceUnit>` +
  `<Squadron Name="KillerSquad">${element('Squadron_Units', random.pick(['Killer', 'Ship', 'Missing']))}</Squadron>` +
  `<Planet Name="World">${maybe('Behavior', ['PLANET', 'planet, other', 'OTHER'], 0.85)}</Planet><Planet Name="Rock"/></Units>`;
const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">${maybe('Allies', FACTIONS, 0.2)}` +
  `${maybe('Enemies', [some(FACTIONS.filter(n => n !== name), 0.7)], 0.85)}${maybe('Is_Playable', ['yes', 'no'], 0.8)}` +
  `${name === 'Neutral' ? maybe('Is_Neutral', ['yes'], 0.85) : ''}${maybe('Primary_Enemy', FACTIONS, 0.7)}${maybe('Home_Planet', [...PLANETS, 'Nowhere'], 0.7)}` +
  `${maybe('Faction_Leader', ['Leader', 'leader', 'Hero'], 0.7)}${maybe('Faction_Leader_Company', ['LeaderCo', 'Leader', 'Missing'], 0.7)}` +
  `${maybe('Basic_AI', ['Hard', 'Human', ''], 0.5)}</Faction>`).join('')}</Factions>`;
const owner = () => random.pick([...FACTIONS, 'rebel', null]);
const named = () => random.pick([...FACTIONS, 'rebel']);
const unit = () => ({ type: random.pick(UNITS), owner: random.chance(0.6) ? null : owner(), carried: random.chance(0.1) });
function galaxyOf() {
  const players = FACTIONS.filter(() => random.chance(0.85)).map(faction => ({ faction, credits: random.pick([0, 50, 500, 1000, 1000.9, 100000, NaN]),
    ai: random.pick([null, null, 'Hard', 'Human', '']) }));
  return {
    planets: PLANETS.map((name, index) => ({ name, type: random.pick(['World', 'World', 'Rock']), owner: owner(), politicalOwner: random.chance(0.8) ? null : owner(),
      politicalTargetOwner: random.chance(0.8) ? null : owner(), background: random.chance(0.1), destroyed: random.chance(0.05),
      killed: Array.from({ length: random.whole(0, 2) }, () => ({ type: random.pick(['LeaderCo', 'Leader', 'Hero']), owner: owner(), killer: owner(), due: 9999 })),
      garrison: Array.from({ length: random.whole(0, 2) }, unit), ground: Array.from({ length: random.whole(0, 1) }, unit) })),
    fleets: Array.from({ length: random.whole(0, 5) }, () => ({ owner: owner(), planet: random.whole(0, 3), leg: random.chance(0.1),
      units: Array.from({ length: random.whole(1, 3) }, unit) })),
    players, active: random.pick(['Rebel', 'empire', 'Nobody', 'Underworld']), humans: random.chance(0.3) ? FACTIONS.filter(() => random.chance(0.4)).map(f => f.toUpperCase()) : null,
    cycle: random.pick([null, 0, 2, 3, 5]), time: random.pick([0, 1, 10.5]), saved: random.chance(0.1), killer: named(),
    controllers: random.chance(0.3) ? FACTIONS.filter(() => random.chance(0.5)).map(f => f.toUpperCase()) : null,
    me: random.pick(['Rebel', 'Empire', 'Nobody']), seed: random.whole(0, 2 ** 32 - 1)
  };
}
const without = (field, value) => (value === null ? {} : { [field]: value });
function live(held) {
  const u = x => ({ ...(x.carried ? { type: db.type('Ship'), carries: db.type(x.type) } : { type: db.type(x.type) }), ...without('owner', x.owner) });
  return {
    planets: held.planets.map((p, index) => ({ index, name: p.name, type: db.type(p.type), ...without('owner', p.owner), ...without('politicalOwner', p.politicalOwner),
      ...without('politicalTargetOwner', p.politicalTargetOwner), background: p.background, destroyed: p.destroyed, pos: [index, 0, 0],
      killedHeroes: p.killed.map(e => ({ type: e.type, ...without('owner', e.owner), killer: e.killer, startFrame: 0, dueFrame: e.due })),
      garrison: p.garrison.map(u), groundStructures: p.ground.map(u), orbitalStructures: [] })),
    fleets: held.fleets.map(f => ({ ...without('owner', f.owner), planet: f.planet, ...(f.leg ? { leg: {} } : {}), units: f.units.map(u) })),
    players: held.players.map(p => ({ ...p })), active: held.active, ...(held.humans ? { humans: held.humans } : {}),
    ...(held.cycle === null ? {} : { fiscal: { cycle: held.cycle } }), time: held.time, campaign: db.type('Main')
  };
}
const state = (v, g) => JSON.parse(JSON.stringify({ ...v.snapshot(), finished: v.finished,
  killed: g.planets.map(p => (p.killedHeroes || []).map(e => [e.type, e.owner ?? null, e.killer ?? null, encode(e.dueFrame)])),
  dead: g.fleets.map(f => f.units.map(u => !!u.dead)), random: simRandomState() }, (k, v) => (typeof v === 'number' ? encode(v) : v === undefined ? null : v)));
const ids = (g, planet) => [...g.fleets.flatMap((f, fi) => f.units.map((u, ui) => fi + ':' + ui)),
  ...g.planets[planet].garrison.map((u, i) => 'g:' + i), ...g.planets[planet].groundStructures.map((u, i) => 's:' + i)];

function step(v, g, messages) {
  const pick = random.next(), who = random.chance(0.9) ? named() : owner();
  const kind = random.pick([0, 1, 2, 3, 4, 5, 6, 8, 9, 10, 16]);
  if (pick < 0.2) return { op: 'test', kind, owner: who, answer: v.test(kind, who) };
  if (pick < 0.3) return { op: 'ownership', answer: v.ownershipChanged() ?? null };
  if (pick < 0.35) { const on = random.chance(0.5); v.enable(on); return { op: 'enable', on }; }
  if (pick < 0.4) { const frames = random.pick([5, 30, 0]); return { op: 'declare', kind, owner: who, frames, answer: v.declareCondition(kind, who, frames) }; }
  if (pick < 0.43) { const suppress = random.chance(0.5); return { op: 'story', owner: who, suppress, answer: v.storyVictory(who, suppress) }; }
  if (pick < 0.53) {
    const record = unit(), planet = random.whole(0, 3), killer = owner();
    v.heroKilled({ ...(record.carried ? { type: db.type('Ship'), carries: db.type(record.type) } : { type: db.type(record.type) }) }, g.planets[planet], who, killer);
    return { op: 'killed', unit: record, planet, owner: who, killer };
  }
  if (pick < 0.58) { const type = random.pick(UNITS); v.heroSpawned(db.type(type), who); return { op: 'spawned', type, owner: who }; }
  if (pick < 0.7) {
    const planet = random.whole(0, 3), all = ids(g, planet);
    const r = { planet, sides: random.chance(0.9) ? [named(), named()] : undefined, winner: random.pick(['attacker', 'defender']),
      mode: random.pick(['land', 'space']), alive: all.filter(() => random.chance(0.6)), participants: all.filter(() => random.chance(0.6)),
      superweapons: all.filter(id => /^\d/.test(id) && random.chance(0.3)).map(gid => ({ gid, owner: owner() })), superweaponDestroyed: random.chance(0.1) };
    const held = JSON.parse(JSON.stringify(r));
    const op = random.chance(0.5) ? 'tactical' : 'superweapon';
    if (op === 'tactical') v.tacticalDeaths(r); else v.superweaponBattle(r);
    return { op, r: held, after: [r.alive, !!r.superweaponDestroyed] };
  }
  if (pick < 0.82) {
    const p = random.whole(0, 3), change = random.pick(['owner', 'politicalOwner', 'politicalTargetOwner']), to = owner();
    if (to === null) delete g.planets[p][change]; else g.planets[p][change] = to;
    return { op: 'change', p, change, to };
  }
  const seconds = random.pick([0, 0.5, 1, 3]), credits = g.players.length && random.chance(0.4) ? [random.whole(0, g.players.length - 1), random.pick([5, 2000, 100000])] : null;
  if (credits) g.players[credits[0]].credits = credits[1];
  if (g.fiscal && random.chance(0.2)) g.fiscal.cycle++;
  g.time += seconds;
  const respawned = [];
  let ended = null;
  const game = v.game;
  game.endCampaign = w => (ended = JSON.parse(JSON.stringify(w)));
  v.update();
  return { op: 'update', seconds, credits, cycle: !!g.fiscal && g.fiscal.cycle, ended, respawned };
}

const cases = [];
const tally = { steps: 0, won: 0, ended: 0, notices: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': `<GameConstants><Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet>${maybe('Default_Hero_Respawn_Time', ['30', '-1'], 0.7)}</GameConstants>`,
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const held = galaxyOf(), g = live(held);
  seedSim(held.seed);
  const messages = [];
  const game = { galaxy: g, me: held.me, galacticLog: { message: text => messages.push(text) }, ...(held.controllers ? { ai: { controllers: new Set(held.controllers) } } : {}) };
  let v = new GalacticVictory(game);
  if (held.saved) {
    // A saved game: a leader dead, a declared winner and a held test carried over.
    v.heroKilled({ type: db.type('LeaderCo') }, g.planets[0], v.records[0]?.player, held.killer);
    v.declareCondition(0, v.records[0]?.player, 45);
    v.enable(false);
    v.test(2, v.records[0]?.player);
    g.victorySaved = v.snapshot();
    v = new GalacticVictory(game);
    delete g.victorySaved;
  }
  const first = state(v, g);
  const steps = [];
  for (let n = random.whole(1, 12); n > 0; n--) {
    messages.length = 0;
    const s = step(v, g, messages);
    s.messages = [...messages];
    s.state = state(v, g);
    steps.push(s);
  }
  tally.steps += steps.length;
  tally.won += v.winner ? 1 : 0;
  tally.ended += steps.filter(s => s.ended).length;
  tally.notices += steps.filter(s => s.messages.length).length;
  cases.push({ texts, galaxy: JSON.parse(JSON.stringify(held, (k, x) => (typeof x === 'number' ? encode(x) : x))), first, steps });
}
write(given, cases, tally);
