// How the AI's fleets may move through the reference's own `airoute.js`, on random databases read by its
// `loadGameData`: factions neutral, benefiting from corruption and naming enemies and allies; galaxies of planets held
// and held politically (empty too), with political values, stations, corruption, in the background, destroyed,
// restricted, revealed and discovered by the fog, linked by jumps; fleets in orbit, in jumps, dead and hidden. Then
// statuses read by name, planets' hostility, what entering a planet costs a fleet in each status, whether a first hop
// is held back, and the planets reachable for a plan.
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
const route = await import(url('game/airoute.js'));
// Relations are kept for the page until a galaxy starts; each case starts one.
const { setDiplomacy } = await import(url('game/galacticrelation.js'));

const FACTIONS = ['Empire', 'Rebel', 'Hutts', 'Neutral'];
const OWNERS = [null, '', 'Empire', 'Empire', 'Rebel', 'Rebel', 'rebel', ' Rebel ', 'Hutts', 'Neutral'];
const MODES = [null, '', 'ANY', 'any', 'Friendly_Only', 'ENEMY_UNDEFENDED', 'Single_Hop_Disconnected', 'HIGH_THREAT',
  'FRIENDLY_IGNORE_THREAT', 'Nonsense', 'enemy_destination', 'NO_THREAT'];
const PLANETS = 7;
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const cased = text => random.pick([text, text, text.toLowerCase(), text.toUpperCase()]);

const factionsFile = () => `<Factions>${FACTIONS.map(name => {
  const lists = ['Allies', 'Enemies'].filter(() => random.chance(0.7)).map(tag => element(tag, cased(random.pick(FACTIONS))));
  const neutral = name === 'Neutral' ? maybe('Is_Neutral', ['yes', 'Yes', 'no'], 0.9) : maybe('Is_Neutral', ['no', 'yes'], 0.1);
  return `<Faction Name="${name}">${lists.join('')}${neutral}${maybe('Benefits_From_Corruption', ['yes', 'no', 'TRUE'], 0.4)}</Faction>`;
}).join('')}</Factions>`;
const unitsFile = () => `<Units><SpaceUnit Name="Ship"/><SpaceUnit Name="Station"/></Units>`;

const cases = [];
const tally = { statuses: 0, hostile: 0, penalties: 0, entered: 0, hops: 0, blocked: 0, reaches: 0, reached: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': '<GameConstants/>', 'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile()
  };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  setDiplomacy(null);

  const count = random.whole(2, PLANETS);
  const planets = Array.from({ length: count }, (_, index) => {
    const planet = { index, owner: random.pick(OWNERS), background: random.chance(0.05), destroyed: random.chance(0.05),
      restricted: random.chance(0.08), revealed: random.chance(0.6), spaceLevel: random.pick([0, 0, 0, 1, 3]),
      station: null, stationOwner: undefined };
    if (planet.spaceLevel) planet.station = db.type('Station');
    if (random.chance(0.2)) planet.stationOwner = random.pick(OWNERS);
    if (random.chance(0.25)) planet.politicalOwner = random.pick(OWNERS);
    if (random.chance(0.3)) planet.politicalValue = random.pick([0, 0.5, 1, 3]);
    if (random.chance(0.25)) planet.currentCorruption = random.pick([-1, 0, 2]);
    return planet;
  });
  const links = planets.map(() => []);
  for (let a = 0; a < count; a++)
    for (let b = a + 1; b < count; b++)
      if (random.chance(0.45)) {
        links[a].push({ to: b });
        links[b].push({ to: a });
      }
  const fleets = Array.from({ length: random.whole(1, 6) }, () => ({ owner: random.pick(OWNERS), planet: random.whole(-1, count - 1),
    leg: random.chance(0.15) ? {} : null, units: Array.from({ length: random.whole(0, 2) }, () => {
      const unit = { type: db.type('Ship'), dead: random.chance(0.2) };
      if (random.chance(0.3)) unit.stealth = random.chance(0.5);
      return unit;
    }) }));
  const humans = random.chance(0.15) ? ['EMPIRE'] : null;
  const autoReveal = random.pick([undefined, true, false, false]);
  const visibility = random.chance(0.4) ? { planets: planets.map(() => (random.chance(0.7) ? { discovered: random.chance(0.5) } : null)) } : null;
  const galaxy = { planets, links, fleets, humans, autoReveal, visibility };

  const steps = [];
  for (let step = random.whole(1, 16); step > 0; step--) {
    const roll = random.whole(0, 4);
    if (roll === 0) {
      const mode = random.pick(MODES);
      steps.push({ status: mode, answer: route.statusOf(mode) });
      tally.statuses++;
    } else if (roll === 1) {
      const planet = random.whole(0, count - 1), mover = random.pick(OWNERS);
      steps.push({ hostile: planet, mover, answer: route.hostilePlace(galaxy, planets[planet], mover) });
      tally.hostile++;
    } else if (roll === 2) {
      const fleet = random.whole(0, fleets.length - 1), status = random.whole(0, 10);
      const planet = random.whole(0, count - 1), from = random.whole(0, count - 1), target = random.chance(0.3);
      const answer = route.aiRoute(galaxy, fleets[fleet], status)(planets[planet], target, planets[from]);
      steps.push({ penalty: fleet, status, planet, from, target, answer: answer ?? null });
      tally.penalties++;
      if (answer !== null) tally.entered++;
    } else if (roll === 3) {
      const fleet = random.whole(0, fleets.length - 1), status = random.whole(0, 10);
      const hop = random.whole(0, count - 1), destination = random.chance(0.4) ? hop : random.whole(0, count - 1);
      const answer = route.hopBlocked(galaxy, fleets[fleet], hop, destination, status);
      steps.push({ hop, fleet, destination, status, answer });
      tally.hops++;
      if (answer) tally.blocked++;
    } else {
      const mover = random.pick(OWNERS), target = random.whole(0, count - 1), status = random.whole(0, 10);
      const answer = route.reachList(galaxy, mover, planets[target], status).map(p => p.index);
      steps.push({ reach: target, mover, status, answer });
      tally.reaches++;
      if (answer.length) tally.reached++;
    }
  }
  const held = { planets: planets.map(p => ({ owner: p.owner, background: p.background, destroyed: p.destroyed, restricted: p.restricted,
    revealed: p.revealed, spaceLevel: p.spaceLevel, station: !!p.station, stationOwner: p.stationOwner ?? null,
    politicalOwner: 'politicalOwner' in p ? p.politicalOwner : 'unset', politicalValue: p.politicalValue ?? null,
    currentCorruption: p.currentCorruption ?? null })), links: links.map(l => l.map(x => x.to)),
  fleets: fleets.map(f => ({ owner: f.owner, planet: f.planet, leg: !!f.leg, units: f.units.map(u => [u.dead, u.stealth ?? null]) })),
  humans: !!humans, autoReveal: autoReveal ?? null, visibility: visibility && visibility.planets.map(p => (p ? p.discovered : null)) };
  cases.push({ texts, galaxy: held, steps });
}

write(given, cases, tally);
