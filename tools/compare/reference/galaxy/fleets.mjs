// Fleets through the reference's own `galacticbribe.js`, `humanroute.js`, `fleetretreat.js` and `fleets.js` (its routes
// read by `galaxy.js`'s `loadCampaignData`, made to read each case's files afresh), on random databases read by its
// `loadGameData`: random galaxies of planets linked by jumps and trade routes, corrupted, restricted, with stations,
// politics and fog, fleets of ships and squadrons in hyperspace or not, stealthed, slowed and bribing; then random
// steps: controllers, bribes and quotes, hostility, reach, retreats, speeds, paths, slots, orders to move, retreats and
// fleets stepped; and the galaxy after. The AI's moves come with the AI and are left out.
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
const bribe = await import(url('game/galacticbribe.js'));
const route = await import(url('game/humanroute.js'));
const { retreatDestination } = await import(url('game/fleetretreat.js'));
const fleets = await import(url('game/fleets.js'));
// Relations are kept for the page until a galaxy starts; each case starts one.
const { setDiplomacy } = await import(url('game/galacticrelation.js'));
const absolute = file => [`from '${file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file.slice(2))}'`];
const [galaxyFile] = await loadChanged(given, 'galaxy-fleets', [['public/js/game/galaxy.js', [
  ...['../gamedata.js', '../vfs.js', '../xml.js', './advisorhints.js', './retreat.js', './galacticfog.js', './galacticrelation.js',
    './abilityoverride.js', './galacticproduction.js', './galacticpolitics.js', './unitnames.js'].map(absolute),
  ['return (loaded ||= (async', 'return ((async']]]]);

const FACTIONS = ['Empire', 'Rebel', 'Hutts'];
const UNITS = ['Cruiser', 'Frigate', 'Wing', 'Smuggler', 'Slow'];
const YES = ['yes', 'no', 'TRUE', ''];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const PLANETS = 6;

const unitsFile = () => `<Units>${UNITS.map(name => {
  const tag = name === 'Wing' ? 'Squadron' : 'SpaceUnit';
  return `<${tag} Name="${name}">${maybe('Hyperspace', ['yes', 'yes', 'no'], 0.9)}${maybe('Hyperspace_Speed', ['1', '2', '0.5', 'x'], 0.6)}` +
    `${name === 'Wing' ? element('Squadron_Units', random.pick(['Frigate', 'Frigate, Slow', 'Missing'])) : ''}` +
    `${maybe('Cheap_Bribe_Cost', ['10', '25'], 0.6)}${maybe('Expensive_Bribe_Cost', ['50', '100'], 0.6)}${maybe('Piracy_Value_Credits', ['5', '0', '12'], 0.5)}` +
    `${name === 'Smuggler' && random.chance(0.6) ? '<Abilities><Galactic_Stealth_Ability/></Abilities>' : ''}</${tag}>`;
}).join('')}</Units>`;
const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">${maybe('Benefits_From_Corruption', YES, 0.5)}` +
  `${maybe('Easily_Bribed', YES, 0.4)}${maybe('Allies', FACTIONS, 0.3)}${maybe('Enemies', [FACTIONS.join(', '), 'Rebel', 'Empire, Hutts'], 0.7)}${maybe('Hyperspace_Speed_Factor', ['0.07', '0.2', '1'], 0.6)}` +
  `${maybe('Is_Neutral', ['yes', 'no'], 0.1)}</Faction>`).join('')}</Factions>`;
const constantsFile = () => `<GameConstants>${maybe('Object_Max_Speed_Multiplier_Galactic', ['5', '10', '1'], 0.6)}` +
  `${maybe('Corruption_Hyperspace_Bonus', ['1', '2', '3'], 0.6)}<Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet></GameConstants>`;
const routesFile = () => `<Routes>${[0, 1, 2].map(i => `<TradeRoute Name="R${i}">${maybe('HS_Speed_Factor', ['1', '2', '0', '4'], 0.8)}</TradeRoute>`).join('')}</Routes>`;

const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire', ' Rebel ', null]);
function galaxyOf() {
  const shared = [random.whole(-50, 50), random.whole(-50, 50), 0];
  const planets = Array.from({ length: PLANETS }, (_, index) => ({ index, pos: random.chance(0.15) ? shared.slice() : [random.whole(-50, 50), random.whole(-50, 50), random.pick([0, 0, 5])],
    radius: random.pick([0, 2, 4.92, NaN]), owner: random.chance(0.85) ? random.pick(FACTIONS) : owner(), corruption: random.pick([null, -1, -1, 1, 3]),
    station: random.chance(0.4), stationOwner: random.chance(0.6) ? null : owner(), spaceLevel: random.pick([0, 0, 1, 2]),
    politicalOwner: random.chance(0.8) ? null : owner(), politicalValue: random.pick([null, 0, 1, 3]), restricted: random.chance(0.15),
    destroyed: random.chance(0.05), background: random.chance(0.05), garrison: random.whole(0, 1), ground: random.whole(0, 1),
    groundBaseOwner: random.chance(0.8) ? null : owner(), piracy: random.pick([null, 0, 4]) }));
  const links = Array.from({ length: PLANETS }, () => []);
  const routes = [];
  for (let a = 0; a < PLANETS; a++)
    for (let b = a + 1; b < PLANETS; b++) {
      if (!random.chance(0.45)) continue;
      const routed = random.chance(0.4) ? routes.push({ name: `R${random.whole(0, 2)}`, a, b }) - 1 : null;
      const cost = random.pick([10, 25.5, 40, 0]);
      links[a].push({ to: b, route: routed, cost });
      links[b].push({ to: a, route: routed, cost });
    }
  const fleetList = Array.from({ length: random.whole(1, 6) }, () => ({ owner: random.chance(0.9) ? random.pick(FACTIONS) : owner(),
    planet: random.whole(0, PLANETS - 1), slot: random.pick([null, 0, 1, 2]),
    units: Array.from({ length: random.whole(0, 3) }, () => ({ type: random.pick(UNITS), dead: random.chance(0.1), speedScale: random.pick([null, null, 0.5]),
      carries: random.chance(0.1) ? 'Slow' : null })) }));
  const players = FACTIONS.filter(() => random.chance(0.9)).map(faction => ({ faction, credits: random.pick([0, 30, 500, 10000]),
    ai: random.pick([null, null, 'Hard', '']), bribeMultiplier: random.pick([null, null, 0.5, 2.5]) }));
  const visibility = random.chance(0.3) ? Array.from({ length: PLANETS }, () => (random.chance(0.85) ? { discovered: random.chance(0.8), mask: random.pick([0, 16, 0x9fff]) } : null)) : null;
  const humans = random.chance(0.3) ? FACTIONS.filter(() => random.chance(0.5)).map(f => f.toUpperCase()) : null;
  return { planets, links, routes, fleets: fleetList, players, visibility, humans, active: random.pick(['Empire', 'Rebel']) };
}

function live(held, campaign) {
  const routes = held.routes.map(r => ({ type: campaign.routes.get(r.name), a: r.a, b: r.b }));
  const filler = { type: db.type('Cruiser') };
  const g = {
    planets: held.planets.map(p => {
      const planet = { index: p.index, pos: p.pos.slice(), radius: p.radius, owner: p.owner, station: p.station ? filler.type : null,
        stationOwner: p.stationOwner, spaceLevel: p.spaceLevel, restricted: p.restricted, destroyed: p.destroyed, background: p.background,
        garrison: Array(p.garrison).fill(0).map(() => ({ ...filler })), groundStructures: Array(p.ground).fill(0).map(() => ({ ...filler })) };
      if (p.corruption !== null) planet.currentCorruption = p.corruption;
      if (p.politicalOwner !== null) planet.politicalOwner = p.politicalOwner;
      if (p.politicalValue !== null) planet.politicalValue = p.politicalValue;
      if (p.groundBaseOwner !== null) planet.groundBaseOwner = p.groundBaseOwner;
      if (p.piracy !== null) planet.piracy = p.piracy;
      return planet;
    }),
    links: held.links.map(list => list.map(l => ({ to: l.to, route: l.route === null ? null : routes[l.route], cost: l.cost }))),
    routes, fleets: held.fleets.map(f => ({ owner: f.owner, planet: f.planet, pos: null, path: [], dest: -1, leg: null,
      ...(f.slot === null ? {} : { slot: f.slot }),
      units: f.units.map(u => ({ type: db.type(u.type), dead: u.dead, ...(u.speedScale === null ? {} : { speedScale: u.speedScale }),
        ...(u.carries ? { carries: db.type(u.carries) } : {}) })) })),
    players: held.players.map(p => ({ faction: p.faction, credits: p.credits, ai: p.ai, ...(p.bribeMultiplier === null ? {} : { bribeMultiplier: p.bribeMultiplier }) })),
    active: held.active, time: 0
  };
  if (held.visibility) g.visibility = { planets: held.visibility.map(v => v ?? undefined) };
  if (held.humans) g.humans = held.humans.slice();
  g.storyEntry = (fleet, planet) => planet.index % 2 === 0;
  return g;
}

const bounced = [];
const enc = list => list.map(encode);
function step(g) {
  const pick = random.next(), p = random.whole(0, PLANETS - 1), f = random.whole(0, g.fleets.length - 1), fleet = g.fleets[f], who = owner();
  if (pick < 0.08) return { op: 'controller', p, answer: bribe.controllerOf(g, p) ?? null };
  if (pick < 0.14) {
    const path = Array.from({ length: random.whole(0, 3) }, () => random.whole(0, PLANETS - 1)), human = random.chance(0.5);
    const run = bribe.bribeRun(g, fleet, path, human);
    return { op: 'bribes', f, p, path, human, me: who, answer: [run.nodes.map(n => [n.planet, n.owner ?? null, encode(n.cost)]), encode(run.total),
      encode(bribe.hudQuote(g, fleet, path, who)), encode(bribe.orderCost(g, fleet, p, human))] };
  }
  if (pick < 0.18) return { op: 'pass', f, p, answer: bribe.passByBribe(g, fleet, p) };
  if (pick < 0.24) {
    const land = random.chance(0.5), forced = random.chance(0.5);
    return { op: 'presence', f, p, me: who, land, forced, answer: [route.hostilePresence(g, g.planets[p], who), [...route.humanReach(g, fleet)],
      retreatDestination(g, g.planets[p], who, land, forced).index] };
  }
  if (pick < 0.3) {
    const q = random.whole(0, PLANETS - 1);
    return { op: 'speed', f, p, q, answer: enc([fleets.hyperspaceSpeed(fleet.units), fleets.baseSpeed(fleet), fleets.legFactor(g, p, q, fleet.owner)]) };
  }
  if (pick < 0.38) {
    const q = random.whole(0, PLANETS - 1), human = random.chance(0.6);
    const path = fleets.findPath(g, p, q, null, human ? route.humanRoute(g, fleet) : null);
    return { op: 'path', f, p, q, human, me: who, answer: [path, encode(fleets.bribeQuote(g, fleet, q, who)), fleets.arrivalSlot(g, fleet, p)] };
  }
  if (pick < 0.62) {
    const q = random.whole(0, PLANETS - 1), human = random.pick([undefined, true, false]), free = random.chance(0.2), slot = random.pick([null, 1, 2]);
    const givenPath = random.chance(0.2) ? Array.from({ length: random.whole(1, 3) }, () => random.whole(0, PLANETS - 1)) : undefined;
    let denied = null;
    bounced.length = 0;
    const moved = fleets.orderMove(g, fleet, q, null, slot, { human, free, path: givenPath, denied: run => (denied = [run.nodes.map(n => [n.planet, n.owner ?? null, encode(n.cost)]), encode(run.total)]) });
    return { op: 'move', f, q, human: human === undefined ? null : human, free, slot, path: givenPath ?? null, answer: [moved, denied, bounced.length > 0] };
  }
  if (pick < 0.68) return { op: 'retreat', f, q: p, answer: fleets.retreatFleet(g, fleet, p) };
  if (pick < 0.72) return { op: 'pull', f, p, answer: fleets.pullIn(g, p, fleet).map(o => g.fleets.indexOf(o)) };
  const frames = random.pick([1, 3, 10, 60, 300]), arrived = [];
  bounced.length = 0;
  fleets.stepFleets(g, frames, (o, q) => arrived.push([g.fleets.indexOf(o), q]));
  return { op: 'step', frames, answer: [arrived, bounced.slice()] };
}

const leg = L => (L ? [L.a, L.b, enc(L.from), enc(L.to), enc(L.dir), encode(L.speed), encode(L.t ?? null)] : null);
const dump = g => JSON.parse(JSON.stringify({
  fleets: g.fleets.map(f => [f.planet, leg(f.leg), f.pos ? enc(f.pos) : null, f.path, f.dest, f.slot ?? null, f.departSlot ?? null,
    f.destinationSlot ?? null, !!f.humanOrder, !!f.playerOrder]),
  players: g.players.map(p => encode(p.credits)), piracy: g.planets.map(p => encode(p.piracy ?? 0))
}));

const cases = [];
const tally = { steps: 0, moved: 0, arrived: 0, bounced: 0, paths: 0 };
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
  setDiplomacy(null);
  const held = galaxyOf();
  const g = live(held, campaign);
  g.onBounce = (o, q) => bounced.push([g.fleets.indexOf(o), q]);
  const steps = Array.from({ length: random.whole(1, 14) }, () => step(g));
  tally.steps += steps.length;
  tally.moved += steps.filter(s => s.op === 'move' && s.answer[0]).length;
  tally.arrived += steps.filter(s => s.op === 'step').reduce((n, s) => n + s.answer[0].length, 0);
  tally.bounced += steps.filter(s => s.op === 'step').reduce((n, s) => n + s.answer[1].length, 0);
  tally.paths += steps.filter(s => s.op === 'path' && s.answer[0]?.length).length;
  cases.push({ texts, galaxy: JSON.parse(JSON.stringify(held, (k, v) => (typeof v === 'number' ? encode(v) : v))), steps, end: dump(g) });
}

write(given, cases, tally);
