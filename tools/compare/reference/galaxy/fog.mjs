// The fog through the reference's own `galacticfog.js` (trade routes read by `galaxy.js`'s `loadCampaignData`, made
// to read each case's files afresh), on random databases read by its `loadGameData`: random galaxies of planets with
// stealthy bases, corrupted, held politically, in the background, revealed by stories, with sight granted by stories;
// fleets in orbit or in hyperspace, stealthed or spying; players whose abilities stories switch; a viewer's fog kept or
// not, or one for each human; then random steps: each viewer's fog and the other humans' stepped, units, owners,
// incomes and fleets in transit asked about, and planets and fleets changed between.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, loadChanged, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const { db, loadGameData } = await import(url('gamedata.js'));
const fog = await import(url('game/galacticfog.js'));
const overrides = await import(url('game/abilityoverride.js'));
const absolute = file => [`from '${file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file.slice(2))}'`];
const [galaxyFile] = await loadChanged(given, 'galaxy-fog', [['public/js/game/galaxy.js', [
  ...['../gamedata.js', '../vfs.js', '../xml.js', './advisorhints.js', './retreat.js', './galacticfog.js', './galacticrelation.js',
    './abilityoverride.js', './galacticproduction.js', './galacticpolitics.js', './unitnames.js'].map(absolute),
  ['return (loaded ||= (async', 'return ((async']]]]);

const FACTIONS = ['Empire', 'Rebel', 'Underworld', 'Hutts'];
const UNITS = ['Cruiser', 'Smuggler', 'Spy', 'Wing', 'Hero', 'Agent', 'Base'];
const YES = ['yes', 'no', 'TRUE', ''];
const SEES = ['See_Base_Levels', 'See_Credit_Income', 'See_Num_Fleets', 'See_Most_Powerful_Ship', 'See_Fleet_Contents',
  'See_Num_Ground_Companies', 'See_Ground_Company_Contents', 'See_Special_Structures', 'See_Minor_Stealth_Heroes', 'See_Major_Stealth_Heroes'];
const MASKS = [0, 1, 0x11, 0x40, 0x100, 0x200, 0x2000, 0x4000, 0x9fff, 0x8008, 0x8000, 0x10000];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const PLANETS = 6;

const cloak = () => `<Galactic_Stealth_Ability Name="Cloak">${maybe('Initially_Enabled', YES, 0.4)}</Galactic_Stealth_Ability>`;
const spy = () => `<System_Spy_Ability>${maybe('Activation_Style', ['Galactic_Automatic', 'Galactic_Automatic', 'Space_Automatic'], 0.95)}` +
  `${maybe('Duration_In_Secs', ['-1', '-1', '30'], 0.95)}${SEES.filter(() => random.chance(0.3)).map(see => element(see, 'yes')).join('')}</System_Spy_Ability>`;
const unitsFile = () => `<Units>${UNITS.map(name => {
  const tag = name === 'Wing' ? 'Squadron' : 'SpaceUnit';
  const abilities = [name === 'Smuggler' || name === 'Agent' ? cloak() : '', name === 'Spy' || (name === 'Base' && random.chance(0.4)) ? spy() : ''].join('');
  return `<${tag} Name="${name}">${name === 'Wing' ? element('Squadron_Units', random.pick(['Smuggler', 'Smuggler, Cruiser', 'Smuggler, Smuggler'])) : ''}` +
    `${name === 'Hero' ? maybe('Is_Named_Hero', ['yes', 'no'], 0.9) : ''}${name === 'Agent' ? maybe('Is_Generic_Hero', ['yes', 'no'], 0.9) : ''}` +
    `${name === 'Agent' ? maybe('Is_Named_Hero', ['yes'], 0.1) : ''}${maybe('Galactic_Influence_Range', ['0', '20', '60'], 0.7)}` +
    `${maybe('Is_Stealth_Company', ['yes'], 0.05)}${abilities ? element('Abilities', abilities) : ''}</${tag}>`;
}).join('')}${[0, 1, 2].map(i => `<Planet Name="P${i}">${maybe('Planet_Groundbase_Stealth', YES, 0.4)}${maybe('Planet_Starbase_Stealth', YES, 0.4)}` +
  `${maybe('Hyperspace_Fleet_Reveal_Range', ['0', '20', '80'], 0.7)}${maybe('Planet_Credit_Value', ['100', '40.5'], 0.8)}` +
  `${maybe('Planet_Destroyed_Credit_Value', ['7', '0'], 0.6)}` +
  `${maybe('Galactic_Influence_Range', ['0', '30'], 0.5)}${random.chance(0.3) ? element('Abilities', spy()) : ''}</Planet>`).join('')}</Units>`;
const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">${maybe('Benefits_From_Corruption', YES, 0.5)}` +
  `${maybe('Allies', FACTIONS, 0.3)}${maybe('Is_Neutral', ['yes', 'no'], 0.15)}${maybe('Minimum_Visible_Base_Level', ['0', '1', '2', '6'], 0.6)}</Faction>`).join('')}</Factions>`;
const constantsFile = () => `<GameConstants>${maybe('MaximumFleetMovementDistance', ['0', '30', '60', '100'], 0.8)}` +
  `${maybe('Planet_Reveal_Delay_Time', ['0', '0.5', '1.7', '3', '0.55', '0.12'], 0.8)}${maybe('Bribery_Fleet_Reveal_Range', ['0', '40'], 0.7)}</GameConstants>`;
const routesFile = () => `<Routes>${[0, 1].map(i => `<TradeRoute Name="R${i}">${maybe('Credit_Gain_Factor', ['0.5', '0'], 0.8)}</TradeRoute>`).join('')}</Routes>`;

// Places on a grid of tens put planets and fleets at exactly a range apart.
const spot = () => (random.chance(0.5) ? [random.whole(-6, 6) * 10, random.whole(-6, 6) * 10, 0] : [random.whole(-60, 60), random.whole(-60, 60), random.pick([0, 0, 5])]);
const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire', 'REBEL', '', null]);
const viewerOf = () => random.pick([...FACTIONS, ...FACTIONS, 'rebel', 'UNDERWORLD', '']);
const unitOf = () => ({ type: random.pick(UNITS), owner: owner(), carries: random.chance(0.1) ? random.pick(UNITS) : null,
  stealth: random.chance(0.1) ? random.chance(0.5) : null });
const intelOf = () => [random.chance(0.6), random.pick([0, 3, 15.5, 20, 60]), random.chance(0.7) ? null : owner(), random.pick(MASKS),
  ...Array.from({ length: 12 }, () => random.chance(0.3))];
const stateOf = viewer => ({ viewer, clock: random.pick([0, 0.25, 0.9]), revealed: random.chance(0.2), revealPending: random.chance(0.2),
  planets: Array.from({ length: random.whole(0, PLANETS) }, () => (random.chance(0.8) ? intelOf() : null)) });
function galaxyOf() {
  const planets = Array.from({ length: PLANETS }, (_, index) => ({ index, type: `P${random.whole(0, 2)}`,
    pos: spot(), owner: random.chance(0.8) ? random.pick(FACTIONS) : owner(),
    politicalOwner: random.chance(0.8) ? null : owner(), politicalTargetOwner: random.chance(0.8) ? null : owner(),
    corruption: random.pick([null, -1, -1, 0, 1, 5]), station: random.chance(0.5), stationOwner: random.chance(0.6) ? null : owner(),
    spaceLevel: random.pick([0, 0, 1, 3, NaN]), background: random.chance(0.08), destroyed: random.chance(0.05), storyRevealed: random.chance(0.15),
    ground: Array.from({ length: random.chance(0.15) ? random.whole(5, 7) : random.whole(0, 3) }, () => ({ type: 'Base', owner: owner() })),
    orbital: Array.from({ length: random.whole(0, 1) }, () => ({ type: 'Base', owner: owner() })),
    garrison: Array.from({ length: random.whole(0, 2) }, unitOf),
    modifiers: Array.from({ length: random.chance(0.3) ? random.whole(1, 2) : 0 }, () => ({ owner: owner(), mask: random.pick(MASKS),
      expires: random.pick([null, 10, 50, 80]) })) }));
  const routes = [];
  for (let a = 0; a < PLANETS; a++) for (let b = a + 1; b < PLANETS; b++) if (random.chance(0.2)) routes.push({ name: `R${random.whole(0, 1)}`, a, b });
  const fleets = Array.from({ length: random.whole(0, 6) }, () => {
    const leg = random.chance(0.3) ? [random.whole(0, PLANETS - 1), random.whole(0, PLANETS - 1)] : null;
    return { owner: random.chance(0.9) ? random.pick(FACTIONS) : owner(), planet: leg ? -1 : random.whole(-1, PLANETS - 1), leg,
      pos: spot(), units: Array.from({ length: random.whole(0, 3) }, unitOf) };
  });
  const players = FACTIONS.filter(() => random.chance(0.9)).map(faction => ({ faction }));
  const humans = random.chance(0.4) ? FACTIONS.filter(() => random.chance(0.5)).map(f => random.pick([f, f.toUpperCase()])) : null;
  const visibility = random.chance(0.3) ? stateOf(viewerOf()) : null;
  const byFaction = humans && random.chance(0.4) ? humans.filter(() => random.chance(0.5)).map(f => [f.toUpperCase(), stateOf(f)]) : null;
  return { planets, routes, fleets, players, humans, visibility, byFaction, observer: random.chance(0.08),
    autoReveal: random.pick([null, true, false]), time: random.pick([0, 50, 100]) };
}

const liveUnit = u => ({ type: db.type(u.type), owner: u.owner, ...(u.carries ? { carries: db.type(u.carries) } : {}),
  ...(u.stealth === null ? {} : { stealth: u.stealth }) });
const KEYS = ['groundBlocked', 'spaceBlocked', 'groundLevel', 'spaceLevel', 'groundContents', 'groundCount', 'fleetContents',
  'fleetCount', 'fleetPresence', 'fleetOverlay', 'income', 'ownerKnown'];
const liveIntel = v => (v ? { discovered: v[0], revealFrames: v[1], rememberedOwner: v[2], mask: v[3], ...Object.fromEntries(KEYS.map((k, i) => [k, v[4 + i]])) } : null);
const liveState = s => ({ viewer: s.viewer, clock: s.clock, revealed: s.revealed, revealPending: s.revealPending, planets: s.planets.map(liveIntel) });
function live(held, campaign) {
  const g = {
    planets: held.planets.map(p => {
      const planet = { index: p.index, type: db.type(p.type), pos: p.pos.slice(), owner: p.owner, station: p.station ? db.type('Base') : null,
        stationOwner: p.stationOwner, spaceLevel: p.spaceLevel, background: p.background, destroyed: p.destroyed, storyRevealed: p.storyRevealed,
        groundStructures: p.ground.map(liveUnit), orbitalStructures: p.orbital.map(liveUnit), garrison: p.garrison.map(liveUnit),
        visibilityModifiers: p.modifiers.map(m => ({ ...m, ...(m.expires === null ? { expires: undefined } : {}) })) };
      if (p.corruption !== null) planet.currentCorruption = p.corruption;
      if (p.politicalOwner !== null) planet.politicalOwner = p.politicalOwner;
      if (p.politicalTargetOwner !== null) planet.politicalTargetOwner = p.politicalTargetOwner;
      return planet;
    }),
    routes: held.routes.map(r => ({ type: campaign.routes.get(r.name), a: r.a, b: r.b })),
    fleets: held.fleets.map(f => ({ owner: f.owner, planet: f.planet, pos: f.pos.slice(), leg: f.leg ? { a: f.leg[0], b: f.leg[1] } : null,
      units: f.units.map(liveUnit) })),
    players: held.players.map(p => ({ faction: p.faction })), time: held.time, observer: held.observer
  };
  if (held.autoReveal !== null) g.autoReveal = held.autoReveal;
  if (held.humans) g.humans = held.humans.slice();
  if (held.visibility) g.visibility = liveState(held.visibility);
  if (held.byFaction) g.visibilityByFaction = Object.fromEntries(held.byFaction.map(([k, s]) => [k, liveState(s)]));
  return g;
}

const intel = v => (v ? [!!v.discovered, encode(v.revealFrames ?? 0), v.rememberedOwner ?? null, v.mask ?? 0, ...KEYS.map(k => !!v[k])] : null);
const state = s => (s ? [s.viewer ?? null, encode(s.clock ?? 0), !!s.revealed, !!s.revealPending, [...s.planets].map(intel)] : null);
const dump = g => JSON.parse(JSON.stringify({ visibility: state(g.visibility),
  byFaction: g.visibilityByFaction ? Object.entries(g.visibilityByFaction).map(([k, s]) => [k, state(s)]) : null }));

function step(g) {
  const pick = random.next(), p = random.whole(0, PLANETS - 1), viewer = viewerOf();
  if (pick < 0.3) {
    const frames = random.pick([0, 0, 0.1, 0.2, 0.3, 0.4, 0.7, 1, 3, 10, 30, 100]);
    fog.stepVisibility(g, viewer, frames);
    return { op: 'step', viewer, frames, answer: dump(g) };
  }
  if (pick < 0.38) {
    const frames = random.pick([0, 1, 10, 100]);
    fog.stepOtherVisibility(g, frames);
    return { op: 'others', frames, answer: dump(g) };
  }
  if (pick < 0.55) {
    const unit = { ...unitOf(), ...(random.chance(0.4) ? { type: 'Agent', carries: null, stealth: null } : {}) }, ground = random.chance(0.5),
      structure = random.chance(0.2), who = random.chance(0.4) ? undefined : random.pick(FACTIONS);
    const answer = fog.unitVisible(g, liveUnit(unit), viewer, g.planets[p], { ground, structure, ...(who === undefined ? {} : { owner: who }) });
    return { op: 'unit', unit, viewer, p, ground, structure, owner: who === undefined ? null : who, defaulted: who === undefined, answer };
  }
  if (pick < 0.65) {
    const planet = g.planets[p];
    return { op: 'owner', p, answer: [fog.displayOwner(g, planet) ?? null, encode(fog.displayIncome(g, planet)), fog.connectionOwner(g, planet) ?? null] };
  }
  if (pick < 0.7) {
    const words = ['planet_ownership', 'FLEET_CONTENTS', 'Good_Default', 'MAXIMUM', 'Super_Weapons', 'nothing', '__proto__', ''];
    const text = random.chance(0.1) ? null : Array.from({ length: random.whole(0, 3) }, () => random.pick(words))
      .join(random.pick(['|', ' ', ' | ', '\t', '\u00a0', ',']));
    const answer = fog.visibilityLevel(text);
    return { op: 'level', text, answer: answer ?? null };
  }
  if (pick < 0.75) return { op: 'transit', viewer, answer: g.fleets.map(f => fog.visibleTransit(g, f, viewer)) };
  if (pick < 0.86) {
    const player = random.whole(0, g.players.length), type = random.pick(UNITS), disabled = random.chance(0.5);
    overrides.setAbilityOverride(g.players[player] ?? null, type, 'Cloak', disabled);
    return { op: 'switch', player: player < g.players.length ? player : null, type, disabled };
  }
  // A change to the galaxy: a planet's owner or corruption, or a fleet moved or sent into hyperspace.
  const kind = random.whole(0, 3), f = random.whole(0, g.fleets.length - 1), to = owner(), q = random.whole(0, PLANETS - 1);
  if (kind === 0) g.planets[p].owner = to;
  else if (kind === 1) g.planets[p].currentCorruption = random.pick([-1, 0, 5]);
  else if (g.fleets.length && kind === 2) Object.assign(g.fleets[f], { planet: q, leg: null });
  else if (g.fleets.length) Object.assign(g.fleets[f], { planet: -1, leg: { a: p, b: q } });
  return { op: 'change', kind, p, f, q, to, corruption: g.planets[p].currentCorruption ?? null };
}

const cases = [];
const tally = { steps: 0, found: 0, revealed: 0, seen: 0, transit: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': constantsFile(), 'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile(),
    'Data/XML/TradeRouteFiles.xml': '<Files><File>Routes.xml</File></Files>', 'Data/XML/Routes.xml': routesFile()
  };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const campaign = await galaxyFile.loadCampaignData();
  const held = galaxyOf();
  const g = live(held, campaign);
  overrides.overrideState.any = false;
  fog.useGalaxy(g);
  const steps = Array.from({ length: random.whole(1, 12) }, () => step(g));
  tally.steps += steps.length;
  for (const s of steps.filter(s => s.op === 'step')) {
    tally.found += s.answer.visibility[4].filter(v => v?.[0]).length;
    tally.revealed += s.answer.visibility[2] ? 1 : 0;
  }
  tally.seen += steps.filter(s => s.op === 'unit' && s.answer).length;
  tally.transit += steps.filter(s => s.op === 'transit').reduce((n, s) => n + s.answer.filter(Boolean).length, 0);
  cases.push({ texts, galaxy: JSON.parse(JSON.stringify(held, (k, v) => (typeof v === 'number' ? encode(v) : v))), steps });
}

write(given, cases, tally);
