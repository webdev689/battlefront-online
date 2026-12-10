// Politics through the reference's own `galacticpolitics.js`, on random databases read by its `loadGameData` and trade
// routes read by `galaxy.js`'s `loadCampaignData` (made to read each case's files afresh): random galaxies of planets
// held by structures, companies, stations, production, fleets in orbit, residual influence and leanings, with
// effects of abilities, politics run and not; then random steps: who holds a planet by presence, the goal of its owner,
// the groups of effects, effects added, planets given to factions and politics stepped as time passes; and the
// galaxy after.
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
const politics = await import(url('game/galacticpolitics.js'));
const absolute = file => [`from '${file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file.slice(2))}'`];
const [galaxyFile] = await loadChanged(given, 'galaxy-politics', [['public/js/game/galaxy.js', [
  ...['../gamedata.js', '../vfs.js', '../xml.js', './advisorhints.js', './retreat.js', './galacticfog.js', './galacticrelation.js',
    './abilityoverride.js', './galacticproduction.js', './galacticpolitics.js', './unitnames.js'].map(absolute),
  ['return (loaded ||= (async', 'return ((async']]]]);

const FACTIONS = ['Empire', 'Rebel', 'Underworld', 'Neutral'];
const YES = ['yes', 'Yes', 'TRUE', '1', 'no', 'false', '0', '', 'oui'];
const ODD = ['0', '-0', '.5', '1e400', 'NaN', '', 'abc', ' 3 '];
const PLANETS = 5;
const UNITS = ['Hero', 'Saboteur', 'Builder', 'Shield', 'Ship', 'Company', 'Plain'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) =>
  random.chance(chance) ? element(tag, typeof values === 'function' ? values() : random.pick(values)) : '';
const amount = values => () => (random.chance(0.85) ? random.pick(values) : random.pick(ODD));
const cased = text => random.pick([text, text, text.toLowerCase(), text.toUpperCase()]);
const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire', ' Rebel', 'Nobody', '', null]);

function abilityOf(tag) {
  const named = random.chance(0.6) ? ` Name="${random.pick(['Rally', 'rally', 'Riot', ''])}"` : '';
  return `<${tag}${named}>${maybe('Initially_Enabled', YES, 0.3)}${maybe('Activation_Style', ['Ground_Activated', ' ground_activated ', 'Space_Automatic'], 0.3)}` +
    `${maybe('Political_Change', amount(['1', '2', '0.5', '-1', '3']), 0.7)}${maybe('Change_Duration_In_Seconds', amount(['-1', '0', '5', '30']), 0.6)}` +
    `${maybe('Stacking_Category', amount(['0', '1', '-0', '2']), 0.6)}${maybe('Time_Reduction_Percentage', amount(['0.5', '0.8', '1.2']), 0.7)}</${tag}>`;
}

function unitsFile() {
  const parts = [];
  for (let index = 0; index < PLANETS; index++)
    parts.push(`<Planet Name="P${index}">${maybe('Political_Control', amount(['0', '1', '2', '3', '6', '-1']), 0.7)}` +
      `${maybe('Political_Faction', [...FACTIONS.map(cased), ' Empire ', 'Nobody', ''], 0.5)}${maybe('Planet_Surface_Accessible', YES, 0.3)}` +
      `${maybe('Planet_Retains_Residual_Influence', YES, 0.3)}${maybe('Force_Strength', amount(['0', '0.5', '1']), 0.4)}` +
      `${maybe('The_Force', ['Light', 'dark', 'Neutral'], 0.5)}${maybe('Planet_Capture_Bonus_Reward', amount(['0', '100', '250.7', '-50']), 0.5)}` +
      `${maybe('Planet_Max_Political_Control_For_Faction', [`${cased('Empire')}, 3`, 'Rebel,x', 'Underworld', `Rebel, 0`, 'Empire, 2.5'], 0.5)}` +
      `${random.chance(0.3) ? element('Planet_Max_Political_Control_For_Faction', 'Rebel, 4') : ''}</Planet>`);
  const tags = { Hero: 'Political_Control_Bonus_Ability', Saboteur: 'Sabotage_Political_Control_Ability',
    Builder: 'Political_Transition_Bonus_Ability', Shield: 'Political_Control_Protection_Ability' };
  for (const name of UNITS) {
    const list = [];
    for (let count = random.whole(0, 2); count > 0; count--) list.push(abilityOf(tags[name] || random.pick(Object.values(tags))));
    const members = name === 'Company' ? element('Company_Units', random.pick(['Hero, Saboteur', 'Builder', 'Missing, Hero', 'Company'])) : '';
    parts.push(`<SpaceUnit Name="${name}">${maybe('Political_Control', amount(['0', '1', '2', '-1']), 0.5)}${members}` +
      `${list.length ? element('Abilities', list.join('')) : ''}</SpaceUnit>`);
  }
  return `<Units>${parts.join('')}</Units>`;
}

const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">` +
  `${maybe('Is_Neutral', name === 'Neutral' ? ['yes', 'yes', 'no'] : ['no', 'yes'], name === 'Neutral' ? 0.9 : 0.1)}` +
  `${maybe('Is_Playable', YES, 0.7)}${maybe('Force_Alignment', ['Light', 'Dark', 'Neutral', 'DARK'], 0.5)}</Faction>`).join('')}</Factions>`;
const constantsFile = () => `<GameConstants>${maybe('MaximumPoliticalControl', amount(['5', '3', '10']), 0.5)}` +
  `${maybe('Political_Control_Change_Time_Seconds', amount(['7', '1', '0', '0.0001']), 0.6)}` +
  `${maybe('MaxInfluenceTransitionAlignmentBonus', amount(['0.5', '0.2']), 0.4)}${maybe('MaxInfluenceTransitionAlignmentPenalty', amount(['0.5', '1']), 0.4)}` +
  `${maybe('Credit_Cap_Per_Planet', ['100000'], 0.9)}</GameConstants>`;
const routesFile = () => `<Routes>${[0, 1, 2].map(index => `<TradeRoute Name="R${index}">` +
  `${maybe('Political_Control_Gain', amount(['0', '1', '0.5', '-1']), 0.8)}</TradeRoute>`).join('')}</Routes>`;

const unitOf = names => ({ type: random.pick(names), owner: owner(), dead: random.chance(0.2), carries: random.chance(0.2) ? 'Company' : null });
function galaxyOf() {
  const planets = Array.from({ length: PLANETS }, (_, index) => ({
    type: `P${index}`, owner: random.chance(0.8) ? random.pick(FACTIONS) : owner(), destroyed: random.chance(0.1),
    background: random.chance(0.1), value: random.chance(0.4) ? null : random.pick([0, 0.5, 1, 2.5, 5, NaN]),
    checked: random.chance(0.5) ? null : random.pick([-1, 0, 0.1, 3, 100]), target: random.chance(0.6) ? null : random.pick([0, 1, 3]),
    rate: random.chance(0.6) ? null : random.pick([1, 0.5, 2]), protected: random.chance(0.2),
    stat: random.chance(0.8) ? null : random.pick([0, 2, NaN]), station: random.chance(0.4), stationOwner: random.chance(0.5) ? null : owner(),
    spaceLevel: random.pick([0, 1, 3, NaN]), production: [random.chance(0.15) ? [owner()] : [], random.chance(0.15) ? [owner()] : []],
    ground: Array.from({ length: random.chance(0.2) ? random.whole(5, 7) : random.whole(0, 2) }, () => unitOf(['Builder', 'Shield', 'Plain'])),
    politicalOwner: random.chance(0.7) ? null : owner(),
    orbital: Array.from({ length: random.whole(0, 1) }, () => unitOf(['Plain', 'Shield'])),
    garrison: Array.from({ length: random.whole(0, 2) }, () => unitOf(['Hero', 'Saboteur', 'Company', 'Plain'])),
    effects: Array.from({ length: random.whole(0, 2) }, () => ({ group: random.pick([3, 14, 5]), value: random.pick([1, -2, 0.5]),
      until: random.pick([-1, 0, 2, 50]), source: random.pick(['RALLY', 'HERO', '']) })),
    tactical: Array.from({ length: random.whole(0, 2) }, () => ({ owner: random.pick(FACTIONS) }))
  }));
  const fleets = Array.from({ length: random.whole(0, 5) }, () => ({ owner: owner(), planet: random.whole(-1, PLANETS - 1),
    leg: random.chance(0.15), units: Array.from({ length: random.whole(0, 3) }, () => ({ ...unitOf(UNITS), owner: random.chance(0.8) ? null : owner() })) }));
  const routes = Array.from({ length: random.whole(0, 4) }, () => ({ name: `R${random.whole(0, 2)}`, a: random.whole(0, PLANETS - 1), b: random.whole(0, PLANETS - 1) }));
  const players = FACTIONS.filter(() => random.chance(0.8)).map(faction => ({ faction, credits: random.pick([0, 500]),
    rewards: random.chance(0.2) ? ['P1'] : [] }));
  return { planets, fleets, routes, players, time: random.pick([0, 1, 10]) };
}

function live(held, campaign) {
  const unit = u => ({ type: db.type(u.type), owner: u.owner ?? undefined, dead: u.dead, ...(u.carries ? { carries: db.type(u.carries) } : {}) });
  const g = {
    planets: held.planets.map((p, index) => {
      const planet = { type: db.type(p.type), index, owner: p.owner, destroyed: p.destroyed, background: p.background,
        station: p.station ? db.type('Plain') : null, stationOwner: p.stationOwner, spaceLevel: p.spaceLevel,
        production: { space: p.production[0].map(o => ({ owner: o })), ground: p.production[1].map(o => ({ owner: o })) },
        groundStructures: p.ground.map(unit), orbitalStructures: p.orbital.map(unit), garrison: p.garrison.map(unit),
        politicalEffects: p.effects.map(e => ({ ...e })), politicalProtected: p.protected,
        tacticalStructures: p.tactical.map(u => ({ ...u })) };
      const set = (field, value) => value !== null && (planet[field] = value);
      set('politicalValue', p.value);
      set('politicalChecked', p.checked);
      set('politicalTarget', p.target);
      set('politicalRate', p.rate);
      set('statPolitical', p.stat);
      set('politicalOwner', p.politicalOwner);
      return planet;
    }),
    fleets: held.fleets.map(f => ({ owner: f.owner, planet: f.planet, leg: f.leg ? {} : null, units: f.units.map(unit) })),
    routes: held.routes.map(r => ({ type: campaign.routes.get(r.name), a: r.a, b: r.b })).filter(r => r.type),
    players: held.players.map(p => ({ faction: p.faction, credits: p.credits, captureRewards: p.rewards.slice() })),
    time: held.time
  };
  return g;
}

const orbitAt = (g, index) => g.fleets.filter(f => !f.leg && f.planet === index && f.units.length);
const BY = ['base', 'troops', 'starbase', 'production', 'orbit', 'residual', 'leaning', 'neutral'];
function step(g) {
  const pick = random.next(), planet = random.whole(0, PLANETS - 1), p = g.planets[planet];
  if (pick < 0.15) {
    const claim = politics.presenceController(g, p, orbitAt(g, planet));
    return { op: 'claim', planet, answer: [claim.owner ?? null, claim.by] };
  }
  if (pick < 0.35) {
    const by = random.chance(0.4) ? null : random.pick(BY), goal = politics.politicalGoal(g, p, orbitAt(g, planet), by);
    return { op: 'goal', planet, by, answer: [encode(goal.target), encode(goal.rate), goal.protect] };
  }
  if (pick < 0.42) {
    const groups = politics.politicalGroups(g, p, orbitAt(g, planet));
    return { op: 'groups', planet, answer: [...groups].map(([k, v]) => [k, encode(v)]) };
  }
  if (pick < 0.52) {
    const type = random.pick(['Hero', 'Saboteur', 'Builder']), list = db.type(type).sub('Abilities').flatMap(a => a.children);
    if (!list.length) return { op: 'none' };
    const ability = random.whole(0, list.length - 1), actor = random.chance(0.7) ? random.pick(UNITS) : null,
      group = random.pick([3, 14, 14]), sign = random.pick([1, -1]);
    const answer = politics.addPoliticalEffect(g, p, list[ability], actor ? { type: db.type(actor) } : null, group, sign);
    return { op: 'effect', planet, type, ability, actor, group, sign, answer };
  }
  if (pick < 0.6) {
    const faction = random.pick([...FACTIONS, 'empire', 'Nobody']), withGalaxy = random.chance(0.7);
    const old = politics.changeController(p, faction, withGalaxy ? g : null);
    return { op: 'change', planet, faction, withGalaxy, answer: old ?? null };
  }
  if (pick < 0.65) {
    const type = db.type(`P${planet}`), who = owner();
    return { op: 'max', planet, owner: who, answer: encode(politics.factionPoliticalMax(type, who)) };
  }
  if (pick < 0.7) {
    const seconds = random.pick([0.1, 0.25, 1, 5]);
    g.time += seconds;
    return { op: 'time', seconds };
  }
  const seconds = random.pick([0.1, 0.5, 1, 3, 0, -1, NaN]), captured = [];
  if (random.chance(0.6)) g.time += Number.isNaN(seconds) || seconds < 0 ? 0 : seconds;
  politics.stepPolitics(g, seconds, (planet, old, by) => captured.push([planet.index, old ?? null, by]));
  return { op: 'step', seconds: encode(seconds), time: encode(g.time), answer: captured };
}

const deep = value => (typeof value === 'number' ? encode(value) : Array.isArray(value) ? value.map(deep)
  : value && typeof value === 'object' ? Object.fromEntries(Object.entries(value).map(([k, v]) => [k, deep(v)])) : value);
const cases = [];
const tally = { steps: 0, captured: 0, effects: 0, moved: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionsFile(),
    'Data/XML/Units.xml': unitsFile(),
    'Data/XML/TradeRouteFiles.xml': '<Files><File>Routes.xml</File></Files>',
    'Data/XML/Routes.xml': routesFile()
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const campaign = await galaxyFile.loadCampaignData();
  const held = galaxyOf();
  const g = live(held, campaign);
  const before = g.planets.map(p => p.politicalValue);
  const steps = Array.from({ length: random.whole(1, 16) }, () => step(g));
  tally.steps += steps.length;
  tally.captured += steps.filter(s => s.op === 'step').reduce((sum, s) => sum + s.answer.length, 0);
  tally.effects += g.planets.reduce((sum, p) => sum + (p.politicalEffects || []).length, 0);
  tally.moved += g.planets.filter((p, i) => p.politicalValue !== before[i]).length;
  cases.push({ texts, galaxy: deep(held), steps, end: {
    planets: g.planets.map(p => [p.owner ?? null, encode(p.politicalValue ?? null), encode(p.politicalTarget ?? null),
      encode(p.politicalRate ?? null), !!p.politicalProtected, encode(p.politicalChecked ?? null),
      (p.politicalEffects || []).map(e => [e.group, encode(e.value), encode(e.until), e.source]),
      p.politicalOwner ?? null, (p.tacticalStructures || []).length]),
    players: g.players.map(p => [encode(p.credits), p.captureRewards || []]) } });
}

write(given, cases, tally);
