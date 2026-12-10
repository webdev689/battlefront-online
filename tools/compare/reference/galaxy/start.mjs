// The starting galaxy through the reference's own `galaxy.js` (`startingGalaxy`, `placeStartingForce`,
// `replaceFirstFleet`, `stampIds`, `nameGalacticUnits`, `isHumanFaction`, its `loadCampaignData` made to read each case's
// files afresh) and `galacticproduction.js`'s `setTechLevel`, on random databases read by its `loadGameData` and unit
// names by `loadUnitNames`: random campaigns of locations, routes, overrides, players and starting forces of every
// kind; then forces placed, first fleets moved, ids stamped, units named, technology set and humans asked after.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, loadChanged, options, write } from '../common.mjs';
import { FACTIONS, FORCES, campaignTexts, constantsFile, factionsFile, unitsFile, useRandom } from './start-files.mjs';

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
const { seedSim } = await import(url('game/simrandom.js'));
const { loadUnitNames } = await import(url('game/unitnames.js'));
const { setTechLevel } = await import(url('game/galacticproduction.js'));
const absolute = file => [`from '${file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file.slice(2))}'`];
const [galaxyFile] = await loadChanged(given, 'galaxy-start', [['public/js/game/galaxy.js', [
  ...['../gamedata.js', '../vfs.js', '../xml.js', './advisorhints.js', './retreat.js', './galacticfog.js', './galacticrelation.js',
    './abilityoverride.js', './galacticproduction.js', './galacticpolitics.js', './unitnames.js'].map(absolute),
  ['return (loaded ||= (async', 'return ((async']]]]);
const entered = [];
galaxyFile.onOrbit((planet, owner, units) => entered.push([planet.index, owner, units.map(u => u.type.name)]));

const name = type => (type ? type.name : null);
const unit = u => [name(u.type), name(u.carries), u.owner ?? null, u.group ?? null, u.nid ?? null, !!u.dead,
  u.unitName === undefined ? 'unnamed' : u.unitName];
// Copied as it stands, as later steps change what it holds.
const dump = g => JSON.parse(JSON.stringify(dumpOf(g)));
function dumpOf(g) {
  return {
    planets: g.planets.map(p => [p.name, p.index, p.pos.map(encode), p.background, p.selectable, p.owner ?? null,
      p.forces.map(f => [f.faction, f.type.name]), p.currentCorruption, name(p.station), p.stationOwner ?? null,
      encode(p.spaceLevel ?? 0), p.groundStructures.map(unit), p.orbitalStructures.map(unit), p.garrison.map(unit),
      p.specialProduction || [], encode(p.radius), p.fleetSeq || 0]),
    fleets: g.fleets.map(f => [f.owner ?? null, f.planet, f.slot ?? null, f.dest, f.units.map(unit), f.nid ?? null]),
    players: g.players.map(p => [p.faction, p.ai ?? null, encode(p.credits), encode(p.tech), encode(p.maxTech), p.home,
      p.unlockedTypes, p.techUnlocked ?? []]),
    routes: g.routes.map(r => [r.type.name, r.a, r.b]),
    links: g.links.map(list => list.map(l => [l.to, l.route ? g.routes.indexOf(l.route) : null, encode(l.cost)])),
    active: g.active, autoReveal: g.autoReveal ?? null, aiPathfinders: g.aiPathfinders, nextId: g.nextId ?? 0
  };
}

function placeOf(g, record) {
  if (!record) return null;
  for (const [at, f] of g.fleets.entries()) if (f.units.includes(record)) return ['fleet', at, f.units.indexOf(record)];
  for (const [at, p] of g.planets.entries())
    for (const field of ['garrison', 'groundStructures', 'orbitalStructures'])
      if (p[field].includes(record)) return [field, at, p[field].indexOf(record)];
  return ['lost'];
}

function step(g) {
  const pick = random.next(), planet = g.planets.length ? random.whole(0, g.planets.length - 1) : null;
  if (pick < 0.35 && planet !== null) {
    const owner = random.pick(FACTIONS), type = random.pick(FORCES);
    entered.length = 0;
    const record = galaxyFile.placeStartingForce(g.planets[planet], owner, db.type(type), g.fleets);
    return { op: 'place', planet, owner, type, answer: [placeOf(g, record), entered.slice()] };
  }
  if (pick < 0.5 && planet !== null) {
    const moved = galaxyFile.replaceFirstFleet(g, g.planets[planet]);
    return { op: 'replace', planet, answer: moved ? g.fleets.indexOf(moved) : null };
  }
  if (pick < 0.55 && planet !== null && random.chance(0.5)) {
    // Companies enough to fill a garrison.
    const owner = random.pick(FACTIONS);
    for (let count = 0; count < 10; count++) galaxyFile.placeStartingForce(g.planets[planet], owner, db.type('Troops'), g.fleets);
    return { op: 'muster', planet, owner };
  }
  if (pick < 0.55) {
    const units = g.fleets.flatMap((f, at) => f.units.map((u, index) => [at, index])).concat(
      g.planets.flatMap((p, at) => p.garrison.map((u, index) => [-1 - at, index])));
    if (!units.length) return { op: 'none' };
    const [at, index] = random.pick(units);
    (at >= 0 ? g.fleets[at].units : g.planets[-1 - at].garrison)[index].dead = true;
    return { op: 'kill', at, index };
  }
  if (pick < 0.6) {
    if (random.chance(0.3) && g.fleets.length) g.fleets[0].nid = random.pick([5, 0, 2.5, 100]);
    const seeded = g.fleets.length ? g.fleets[0].nid ?? null : null;
    galaxyFile.stampIds(g);
    return { op: 'stamp', seeded };
  }
  if (pick < 0.7) {
    galaxyFile.nameGalacticUnits(g);
    return { op: 'name' };
  }
  if (pick < 0.85) {
    const owner = random.pick([...FACTIONS, 'empire', 'Nobody']), level = random.pick([0, 1, 2.7, 4, 9, -1, NaN]), unlock = random.chance(0.6);
    return { op: 'tech', owner, level: encode(level), unlock, answer: encode(setTechLevel(g, owner, level, { unlock }) ?? 'none') };
  }
  const humans = random.chance(0.5) ? null : FACTIONS.filter(() => random.chance(0.5)).map(f => f.toUpperCase());
  if (humans) g.humans = humans;
  else delete g.humans;
  const faction = random.pick([...FACTIONS, 'empire', '', 'Nobody']);
  return { op: 'human', humans, faction, answer: galaxyFile.isHumanFaction(g, faction) };
}

const cases = [];
const tally = { planets: 0, fleets: 0, garrisons: 0, players: 0, links: 0, named: 0 };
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
  await loadUnitNames();
  const data = await galaxyFile.loadCampaignData();
  const seed = random.whole(0, 2 ** 32 - 1);
  seedSim(seed);
  entered.length = 0;
  const g = galaxyFile.startingGalaxy(data, data.campaigns.get('MAIN'));
  const start = dump(g);
  const steps = Array.from({ length: random.whole(0, 10) }, () => step(g));
  const end = dump(g);
  tally.planets += g.planets.length;
  tally.fleets += g.fleets.length;
  tally.garrisons += g.planets.reduce((sum, p) => sum + p.garrison.length, 0);
  tally.players += g.players.length;
  tally.links += g.links.reduce((sum, list) => sum + list.length, 0);
  tally.named += g.fleets.reduce((sum, f) => sum + f.units.filter(u => u.unitName).length, 0);
  cases.push({ texts, seed, start, steps, end });
}

write(given, cases, tally);
