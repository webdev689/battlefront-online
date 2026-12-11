// Each faction's history through the reference's own `galacticlogdata.js`, on random databases read by its
// `loadGameData`: types of combat powers written every way, companies and squadrons of members, some missing, some
// looping back on themselves; galaxies of planets held or not and in the background, stations owned by themselves or
// the planet, structures and garrisons, transports carrying companies, fleets of every owner; players of factions
// alike in name but for case, with credits and technology; then random steps: time passing and the history brought
// up to date, frames sampled, and credits, technology and owners changed between.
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
const log = await import(url('game/galacticlogdata.js'));

const FACTIONS = ['Empire', 'Rebel', 'Hutts'];
const PLANETS = 3;
const TYPES = ['Ship', 'Frigate', 'Squad', 'Fighter', 'Company', 'Trooper', 'Loop', 'Back'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const power = () => maybe('AI_Combat_Power', ['10', '250.5', '0', '-3', 'x', '1e3', '0.1'], 0.85);
const unitsFile = () => `<Units><SpaceUnit Name="Ship">${power()}</SpaceUnit><SpaceUnit Name="Frigate">${power()}</SpaceUnit>` +
  `<Squadron Name="Squad">${power()}${element('Squadron_Units', random.pick(['Fighter, Fighter', 'Fighter Missing', 'Missing']))}</Squadron>` +
  `<SpaceUnit Name="Fighter">${power()}</SpaceUnit>` +
  `<GroundCompany Name="Company">${power()}${element('Company_Units', random.pick(['Trooper Trooper Trooper', 'Trooper', 'Loop']))}</GroundCompany>` +
  `<GroundInfantry Name="Trooper">${power()}</GroundInfantry>` +
  `<GroundCompany Name="Loop">${power()}${element('Company_Units', random.pick(['Back, Trooper', 'Loop', 'Back']))}</GroundCompany>` +
  `<GroundCompany Name="Back">${power()}${element('Company_Units', random.pick(['Loop', 'Loop Fighter', 'Trooper']))}</GroundCompany>` +
  `<SpaceUnit Name="Station">${power()}</SpaceUnit>` +
  Array.from({ length: PLANETS }, (_, index) => `<Planet Name="P${index}">${power()}</Planet>`).join('') + '</Units>';

const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire', '', null]);
const unitOf = () => ({ type: random.pick(TYPES), carries: random.chance(0.2) ? random.pick(['Company', 'Loop', 'Trooper']) : null, owner: owner() });
const units = n => Array.from({ length: random.whole(0, n) }, unitOf);
function galaxyOf() {
  const planets = Array.from({ length: PLANETS }, (_, index) => ({ index, owner: owner(), background: random.chance(0.15),
    station: random.chance(0.4), stationOwner: random.pick([null, '', ...FACTIONS]), ground: units(2), orbital: units(2), garrison: units(3) }));
  const fleets = Array.from({ length: random.whole(0, 4) }, () => ({ planet: random.whole(0, PLANETS - 1), owner: owner(), units: units(4) }));
  const players = Array.from({ length: random.whole(1, 4) }, () => ({ faction: random.pick([...FACTIONS, 'empire']), credits: random.pick([0, 1000, 1234.567, -50, 1e9 + 0.3]), tech: random.pick([1, 2, 3.5, 5]) }));
  return { planets, fleets, players, time: random.pick([0, 0.01, 1, 100]) };
}
function live(held) {
  const record = u => ({ type: db.type(u.type), ...(u.carries ? { carries: db.type(u.carries) } : {}), ...(u.owner === null ? {} : { owner: u.owner }) });
  return {
    planets: held.planets.map(p => ({ index: p.index, type: db.type(`P${p.index}`), owner: p.owner, background: p.background,
      station: p.station ? db.type('Station') : null, ...(p.stationOwner === null ? {} : { stationOwner: p.stationOwner }),
      groundStructures: p.ground.map(record), orbitalStructures: p.orbital.map(record), garrison: p.garrison.map(record) })),
    fleets: held.fleets.map(f => ({ planet: f.planet, owner: f.owner, units: f.units.map(record) })),
    players: held.players.map(p => ({ ...p })), time: held.time
  };
}
const dump = g => JSON.parse(JSON.stringify({
  history: Object.entries(log.logState(g).history).map(([faction, rows]) => [faction, rows.map(r => [r.frame, encode(r.economy), r.planets, encode(r.tech), encode(r.military)])]),
  frame: log.logState(g).historyFrame ?? null
}));

function step(g) {
  const pick = random.next();
  if (pick < 0.15) {
    const player = random.whole(0, g.players.length - 1), credits = random.pick([0, 77.7, 5000, -1]), tech = random.pick([1, 2, 4]);
    g.players[player].credits = credits;
    g.players[player].tech = tech;
    return { op: 'player', player, credits, tech };
  }
  if (pick < 0.25) {
    const p = random.whole(0, PLANETS - 1), who = owner();
    g.planets[p].owner = who;
    return { op: 'owner', p, owner: who };
  }
  if (pick < 0.4) {
    const frame = random.pick([0, 1, 5, 30, 31, 600, Math.trunc(g.time * 30)]);
    log.sampleHistory(g, frame);
    return { op: 'sample', frame, after: dump(g) };
  }
  const dt = random.pick([0, 0.02, 0.05, 1, 10, 60, 400]);
  g.time += dt;
  log.updateHistory(g);
  return { op: 'update', dt, after: dump(g) };
}

const cases = [];
const tally = { steps: 0, rows: 0, halved: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': '<GameConstants/>',
    'Data/XML/Factions.xml': `<Factions>${FACTIONS.map(name => `<Faction Name="${name}"/>`).join('')}</Factions>`, 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const held = galaxyOf(), g = live(held);
  const steps = Array.from({ length: random.whole(1, 8) }, () => step(g));
  const rows = Object.values(log.logState(g).history).flat();
  tally.steps += steps.length;
  tally.rows += rows.length;
  tally.halved += rows.filter((r, i, all) => i > 0 && r.frame - all[i - 1].frame > 30).length;
  cases.push({ texts, galaxy: held, steps });
}

write(given, cases, tally);
