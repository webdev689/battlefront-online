// The economy through the reference's own `planetabilities.js` and `galacticeconomy.js`, on random databases read by
// its `loadGameData` and trade routes read by `galaxy.js`'s `loadCampaignData` (made to read each case's files
// afresh): random galaxies of planets owned, held politically, corrupted, destroyed, halted, siphoned and gambling,
// with structures, garrisons, stations, fleets in orbit and in jumps, and players; then random steps: price cuts,
// upgrades carried into battles and given free, each planet's income and its parts, net incomes, players' incomes,
// breakdowns, caps, credits changed and fiscal cycles stepped; and the galaxy after.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, loadChanged, options, write } from '../common.mjs';
import { FACTIONS, PLANETS, UPGRADES, campaignTexts, constantsFile, factionsFile, unitsFile, useRandom } from './economy-files.mjs';

const given = options();
const random = new Random(given.seed);
useRandom(random);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const { db, loadGameData } = await import(url('gamedata.js'));
const { seedSim, simRandomDraws, simRandomState } = await import(url('game/simrandom.js'));
const abilities = await import(url('game/planetabilities.js'));
const economy = await import(url('game/galacticeconomy.js'));
// `loadCampaignData` keeps what it read first for the page; each case reads its own.
const absolute = file => [`from '${file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file.slice(2))}'`];
const [galaxyFile] = await loadChanged(given, 'galaxy-economy', [['public/js/game/galaxy.js', [
  ...['../gamedata.js', '../vfs.js', '../xml.js', './advisorhints.js', './retreat.js', './galacticfog.js', './galacticrelation.js',
    './abilityoverride.js', './galacticproduction.js', './galacticpolitics.js', './unitnames.js'].map(absolute),
  ['return (loaded ||= (async', 'return ((async']]]]);

const OWNERS = [...FACTIONS, 'empire', ' Empire ', 'Nobody', '12', '3', '', null];
const owner = () => random.pick(OWNERS);
const maybeNumber = values => (random.chance(0.5) ? null : random.pick(values));
const unitOf = names => ({ type: random.pick(names), owner: random.chance(0.8) ? random.pick(FACTIONS) : owner(), dead: random.chance(0.15) });

function galaxyOf() {
  const planets = Array.from({ length: PLANETS }, (_, index) => ({
    type: `P${index}`, owner: random.chance(0.85) ? random.pick(FACTIONS) : owner(),
    politicalOwner: random.chance(0.6) ? null : owner(), politicalValue: maybeNumber([0, 0.5, 1, 2, 4, 7, -1, NaN]),
    corruption: random.chance(0.5) ? null : random.pick([-1, 0, 1, 2, 3, 7, 9]), destroyed: random.chance(0.1),
    halted: random.chance(0.05), haltUntil: maybeNumber([0, -1, 5, 1000, NaN]), incomeMult: maybeNumber([0.5, 1.5, NaN, 0]),
    gambling: random.chance(0.2) ? { next: random.pick([0, 3, 100]), mod: random.pick([0.25, -0.5, NaN]) } : null,
    station: random.chance(0.5) ? 'Station' : null, stationOwner: random.chance(0.5) ? null : owner(),
    ground: Array.from({ length: random.whole(0, 3) }, () => unitOf(['Mine', 'Arena', 'Ship'])),
    orbital: Array.from({ length: random.whole(0, 1) }, () => unitOf(['Mine', 'Station'])),
    garrison: Array.from({ length: random.whole(0, 2) }, () => unitOf(['Company', 'Mine'])),
    siphonOwner: random.chance(0.7) ? null : random.pick([...FACTIONS, '']), siphonPct: maybeNumber([0.25, 0.5, 1, 1.5, -0.1]),
    siphonEnd: maybeNumber([0, 10, 1000, NaN]), piracy: maybeNumber([0, 50, 12.5, -3]), background: random.chance(0.15)
  }));
  const routes = Array.from({ length: random.whole(0, 5) }, () => ({ name: `R${random.whole(0, 4)}`,
    a: random.whole(0, PLANETS - 1), b: random.whole(0, PLANETS - 1) }));
  const fleets = Array.from({ length: random.whole(0, 4) }, () => ({ owner: random.chance(0.8) ? random.pick(FACTIONS) : owner(),
    planet: random.whole(-1, PLANETS - 1), leg: random.chance(0.15),
    units: Array.from({ length: random.whole(1, 3) }, () => ({ type: random.pick(['Ship', 'Mine']), carries: random.chance(0.3) ? 'Company' : null })) }));
  const players = FACTIONS.filter(() => random.chance(0.8)).map(faction => ({ faction, credits: random.pick([0, 500, 1e5, 39999.5]),
    multiplier: maybeNumber([0.5, 2, NaN]) }));
  return { planets, routes, fleets, players, time: random.pick([0, 0, 3, 44.99]), capOverride: maybeNumber([0, 300, NaN]),
    seed: random.whole(0, 2 ** 32 - 1) };
}

// The reference's galaxy from the case's.
function live(held, campaign) {
  const unit = u => ({ type: db.type(u.type), owner: u.owner, dead: u.dead });
  const g = {
    planets: held.planets.map((p, index) => {
      const planet = { type: db.type(p.type), index, owner: p.owner, currentCorruption: p.corruption ?? undefined, destroyed: p.destroyed,
        incomeHalted: p.halted, station: p.station ? db.type(p.station) : null, stationOwner: p.stationOwner,
        groundStructures: p.ground.map(unit), orbitalStructures: p.orbital.map(unit), garrison: p.garrison.map(unit),
        creditSiphonOwner: p.siphonOwner ?? -1, background: p.background };
      const set = (field, value) => value !== null && (planet[field] = value);
      set('politicalOwner', p.politicalOwner);
      set('politicalValue', p.politicalValue);
      set('incomeHaltUntil', p.haltUntil);
      set('incomeMult', p.incomeMult);
      set('gambling', p.gambling && { ...p.gambling });
      set('creditSiphonPct', p.siphonPct);
      set('creditSiphonEnd', p.siphonEnd);
      set('piracy', p.piracy);
      return planet;
    }),
    routes: held.routes.map(r => ({ type: campaign.routes.get(r.name), a: r.a, b: r.b })).filter(r => r.type),
    fleets: held.fleets.map(f => ({ owner: f.owner, planet: f.planet, leg: f.leg ? {} : null,
      units: f.units.map(u => ({ type: db.type(u.type), ...(u.carries ? { carries: db.type(u.carries) } : {}) })) })),
    players: held.players.map(p => ({ faction: p.faction, credits: p.credits, ...(p.multiplier === null ? {} : { creditMultiplier: p.multiplier }) })),
    time: held.time
  };
  if (held.capOverride !== null) g.creditCapOverride = held.capOverride;
  return g;
}

// Every number as JSON keeps it.
const deep = value => (typeof value === 'number' ? encode(value) : Array.isArray(value) ? value.map(deep)
  : value && typeof value === 'object' ? Object.fromEntries(Object.entries(value).map(([k, v]) => [k, deep(v)])) : value);
const terms = list => list.map(t => [t.label, encode(t.value)]);
const upgrades = out => Object.entries(out).map(([faction, own]) => [faction, own.space, own.land]);
function step(g) {
  const pick = random.next(), planet = random.whole(0, PLANETS - 1);
  if (pick < 0.07) {
    const who = owner();
    return { op: 'tech', owner: who, answer: encode(abilities.techFactor(g, who)) };
  }
  if (pick < 0.12) {
    const at = random.chance(0.8) ? planet : null;
    return { op: 'upgrades', planet: at, answer: upgrades(abilities.battleUpgrades(g, at === null ? null : g.planets[at])) };
  }
  if (pick < 0.16) {
    const names = UPGRADES.filter(() => random.chance(0.6)), faction = owner() ?? 'Empire', held = UPGRADES.filter(() => random.chance(0.3));
    const asked = [], givenTypes = [];
    abilities.giveFreeUpgrades(names, faction, t => (asked.push(t.name), held.includes(t.name)), t => givenTypes.push(t.name));
    return { op: 'free', names, faction, held, answer: [asked, givenTypes] };
  }
  if (pick < 0.36) {
    const who = owner(), list = [], orbit = random.chance(0.5);
    const value = economy.planetIncome(g, g.planets[planet], who, orbit ? economy.orbitFleets(g) : null, list);
    return { op: 'income', planet, owner: who, orbit, answer: [encode(value), terms(list)] };
  }
  if (pick < 0.46) {
    const who = random.chance(0.8) ? g.planets[planet].owner : owner();
    return { op: 'net', planet, owner: who, answer: encode(economy.netIncome(g, g.planets[planet], who)) };
  }
  if (pick < 0.56) {
    const who = random.pick(FACTIONS), commit = random.chance(0.5);
    return { op: 'player', owner: who, commit, answer: encode(economy.playerIncome(g, who, commit)) };
  }
  if (pick < 0.62) {
    const who = random.pick(FACTIONS), out = economy.incomeBreakdown(g, who);
    return { op: 'breakdown', owner: who, answer: [out.rows.map(r => [r.label, encode(r.value)]), out.corruption === null ? null : encode(out.corruption)] };
  }
  if (pick < 0.68) {
    const viewer = owner(), rows = economy.planetBreakdown(g, g.planets[planet], viewer, 'tint');
    return { op: 'planetBreakdown', planet, viewer, answer: rows.map(r => [r.label, encode(r.value), r.tint === 'tint']) };
  }
  if (pick < 0.72) {
    const who = random.pick(FACTIONS);
    return { op: 'cap', owner: who, answer: encode(economy.creditCap(g, who)) };
  }
  if (pick < 0.8) {
    const who = random.pick([...FACTIONS, 'empire']), change = random.pick([100, -250, 0, 1e6, -1e9, 33.3, NaN]);
    economy.adjustCredits(g, who, change);
    const player = g.players.find(p => p.faction === who);
    return { op: 'adjust', owner: who, amount: encode(change), answer: player ? encode(player.credits) : null };
  }
  if (pick < 0.84) {
    const now = random.pick([0, 1, 5, 30, 100]);
    abilities.stepGambling(g, now);
    return { op: 'gamble', now };
  }
  if (pick < 0.88) {
    // Tenths of a second, which add up just short of whole seconds.
    const paid = [];
    for (let tick = 0; tick < 10; tick++) paid.push(...economy.stepIncome(g, 0.1).map(p => [p.owner, encode(p.amount)]));
    return { op: 'ticks', answer: paid };
  }
  const seconds = random.pick([0.1, 1, 15, 45, 100]);
  return { op: 'step', seconds, answer: economy.stepIncome(g, seconds).map(p => [p.owner, encode(p.amount)]) };
}

const cases = [];
const tally = { steps: 0, incomes: 0, paid: 0, cycles: 0, gambling: 0, siphons: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionsFile(),
    'Data/XML/Units.xml': unitsFile(),
    ...campaignTexts()
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const campaign = await galaxyFile.loadCampaignData();
  const held = galaxyOf();
  const g = live(held, campaign);
  seedSim(held.seed);
  const steps = Array.from({ length: random.whole(1, 14) }, () => step(g));
  tally.steps += steps.length;
  tally.incomes += steps.filter(s => s.op === 'income' && s.answer[0] !== 0).length;
  tally.paid += steps.filter(s => s.op === 'step').reduce((sum, s) => sum + s.answer.filter(p => p[1] !== 0).length, 0);
  tally.cycles += g.fiscal?.cycle || 0;
  tally.gambling += g.planets.filter(p => p.gambling).length;
  tally.siphons += g.planets.filter(p => p.creditSiphonOwner !== -1).length;
  const table = t => [...t.values()].map(o => ({ tag: o.tag, name: o.name,
    values: ['Credit_Gain_Factor', 'Point_A', 'Locations', 'Starting_Credits', 'Width', 'Trade_Routes', 'Nested'].map(k => [o.str(k, '-'), o.list(k),
      o.tuples ? o.tuples(k) : [], encode(o.num(k, NaN)), o.sub(k).length]) }));
  cases.push({ texts, galaxy: deep(held), steps,
    campaign: [table(campaign.campaigns), table(campaign.routes), table(campaign.lines)],
    end: { planets: g.planets.map(p => [p.creditSiphonOwner === -1 ? null : p.creditSiphonOwner, encode(p.creditSiphonPct ?? null),
      encode(p.creditSiphonAmount ?? 0), p.creditSiphonType ?? null, p.gambling ? [encode(p.gambling.next), encode(p.gambling.mod)] : null,
      p.incomeMult === undefined ? null : encode(p.incomeMult), encode(p.piracy ?? 0)]),
      players: g.players.map(p => encode(p.credits)), fiscal: g.fiscal ? [g.fiscal.cycle, encode(g.fiscal.previous), encode(g.fiscal.next)] : null,
      time: encode(g.time), random: [simRandomState(), simRandomDraws()] } });
}

write(given, cases, tally);
