// The story's effects that wipe a faction's forces or hand a planet over, through the reference's own
// `galacticobliterate.js`, on random databases read by its `loadGameData`: planets held by factions in any case, with
// stations owned by themselves or the planet at levels of 0 and above, ground bases held apart, structures and
// garrisons of every owner, some dead, structures left from battles, fleets in orbit, in jumps and elsewhere, units of
// their own owners or none; players, playable or not, rewarded for planets before or not; then random steps: a
// faction's forces wiped at a planet, or a planet handed to a faction.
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
const wipe = await import(url('game/galacticobliterate.js'));

const FACTIONS = ['Empire', 'Rebel', 'Hutts'];
const PLANETS = 3;
const TYPES = ['Trooper', 'Cruiser', 'Turret', 'Station'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const unitsFile = () => '<Units><GroundInfantry Name="Trooper"/><SpaceUnit Name="Cruiser"/><GroundStructure Name="Turret"/>' +
  `<SpaceUnit Name="Station"/><Planet Name="Moon">${maybe('Planet_Capture_Bonus_Reward', ['100', '250.7', '-40', 'x'], 0.7)}</Planet></Units>`;
const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">${maybe('Is_Playable', ['yes', 'no'], 0.7)}</Faction>`).join('')}</Factions>`;

const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire', null]);
const unitOf = () => ({ type: random.pick(TYPES), owner: random.chance(0.8) ? owner() : null, dead: random.chance(0.1) });
const units = (low, high) => Array.from({ length: random.whole(low, high) }, unitOf);
function galaxyOf() {
  const planets = Array.from({ length: PLANETS }, (_, index) => ({ index, owner: owner(),
    station: random.chance(0.6), stationOwner: random.pick([null, null, '', ...FACTIONS]), spaceLevel: random.pick([null, 0, 1, 3]),
    groundBaseOwner: random.chance(0.75) ? null : owner(), politicalOwner: random.chance(0.8) ? null : owner(),
    orbital: units(0, 2), ground: units(0, 2), garrison: units(0, 4),
    tactical: Array.from({ length: random.whole(0, 2) }, () => ({ owner: owner() })) }));
  const fleets = Array.from({ length: random.whole(0, 5) }, () => ({ planet: random.whole(0, PLANETS - 1), owner: owner(),
    leg: random.chance(0.15), units: units(0, 3) }));
  const players = FACTIONS.filter(() => random.chance(0.7)).map(faction => ({ faction, credits: 1000, rewarded: random.chance(0.3) }));
  return { planets, fleets, players };
}
const recordOf = u => ({ type: db.type(u.type), ...(u.owner === null ? {} : { owner: u.owner }), dead: u.dead });
function live(held) {
  return {
    planets: held.planets.map(p => ({ index: p.index, type: db.type('Moon'), owner: p.owner,
      station: p.station ? db.type('Station') : null, ...(p.stationOwner === null ? {} : { stationOwner: p.stationOwner }),
      ...(p.spaceLevel === null ? {} : { spaceLevel: p.spaceLevel }), ...(p.groundBaseOwner === null ? {} : { groundBaseOwner: p.groundBaseOwner }),
      ...(p.politicalOwner === null ? {} : { politicalOwner: p.politicalOwner }),
      orbitalStructures: p.orbital.map(recordOf), groundStructures: p.ground.map(recordOf), garrison: p.garrison.map(recordOf),
      tacticalStructures: p.tactical.map(t => ({ type: 'Turret', owner: t.owner, pos: [0, 0] })) })),
    fleets: held.fleets.map(f => ({ planet: f.planet, owner: f.owner, ...(f.leg ? { leg: { a: f.planet, b: 0 } } : {}), units: f.units.map(recordOf) })),
    players: held.players.map(p => ({ faction: p.faction, credits: p.credits, ...(p.rewarded ? { captureRewards: ['Moon'] } : {}) })),
    time: 0
  };
}
const name = t => t?.name ?? null;
const unit = u => [name(u.type), u.owner ?? null];
const dump = g => JSON.parse(JSON.stringify({
  planets: g.planets.map(p => [p.owner ?? null, name(p.station), p.stationOwner ?? null, encode(p.spaceLevel || 0), p.politicalOwner ?? null,
    p.orbitalStructures.map(unit), p.groundStructures.map(unit), p.garrison.map(unit), p.tacticalStructures.map(t => t.owner ?? null)]),
  fleets: g.fleets.map(f => [f.planet, f.owner ?? null, f.units.map(unit)]),
  players: g.players.map(p => [encode(p.credits), p.captureRewards ?? []])
}));

let calls = [];
function step(g, game) {
  calls = [];
  const p = random.whole(0, PLANETS - 1), who = random.pick([...FACTIONS, 'rebel', 'Nobody']);
  if (random.chance(0.5)) {
    wipe.obliterate(game, g.planets[p], who);
    return { op: 'obliterate', p, owner: who, answer: null, calls, after: dump(g) };
  }
  const answer = wipe.planetFactionChange(game, g.planets[p], who);
  return { op: 'change', p, owner: who, answer: answer ?? null, calls, after: dump(g) };
}

const cases = [];
const tally = { steps: 0, despawned: 0, stations: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': '<GameConstants/>',
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const held = galaxyOf(), g = live(held);
  const game = { galaxy: g, story: { despawn: u => calls.push(['despawn', name(u.type), u.owner ?? null]),
    stationChanged: (p, station, a, b) => calls.push(['station', p.index, name(station), a, b]) } };
  const steps = Array.from({ length: random.whole(1, 6) }, () => step(g, game));
  tally.steps += steps.length;
  tally.despawned += steps.flatMap(s => s.calls).filter(c => c[0] === 'despawn').length;
  tally.stations += steps.flatMap(s => s.calls).filter(c => c[0] === 'station').length;
  cases.push({ texts, galaxy: held, steps });
}

write(given, cases, tally);
