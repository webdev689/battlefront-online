// Detecting stealthed heroes through the reference's own `galacticdetect.js`, on random databases read by its
// `loadGameData`: heroes named, generic and neither, stealthed by an ability or a stealth company or as set on the unit,
// evading by their abilities' chances; detectors of either kind, alone or in companies, with detection abilities
// named alike or not, enabled or not, at intervals of every sign, detecting siphons or not, and eliminating abilities
// styled every way, despawning their user or not; factions allied; planets held, held politically, siphoned, in the
// background or destroyed, with garrisons and fleets in orbit and in jumps, some units dead; then random steps: time
// passing and detection stepped, and how likely the units hostile to a viewer are to see through stealth.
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
const detect = await import(url('game/galacticdetect.js'));
const { seedSim, simRandomState } = await import(url('game/simrandom.js'));

const FACTIONS = ['Empire', 'Rebel', 'Hutts'];
const PLANETS = 3;
const TYPES = ['Spy', 'Spy', 'Agent', 'Hunter', 'Hunter', 'HunterCo', 'Cruiser', 'Wing'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const hero = () => random.pick(['', element('Is_Named_Hero', 'yes'), element('Is_Generic_Hero', 'Yes'), element('Is_Named_Hero', 'no')]);
const detector = name => `<Detect_Hero_Ability Name="${name}">${maybe('Detection_Chance', ['0.5', '1', '1', '0', '2', '-1', '0.75'], 0.95)}` +
  `${maybe('Detect_Interval_In_Seconds', ['1', '1', '3', '0', '-2', '0.5'], 0.95)}${maybe('Initially_Enabled', ['Yes', 'no', ' TRUE '], 0.3)}` +
  `${maybe('Detect_Credit_Siphon_Effects', ['yes', 'yes', 'no'], 0.6)}</Detect_Hero_Ability>`;
const eliminator = () => `<Eliminate_Hero_Ability>${maybe('Activation_Style', ['Hero_Detected', ' HERO_DETECTED ', 'Ground_Activated'], 0.9)}` +
  `${maybe('Causes_Despawn', ['yes', 'no'], 0.5)}${maybe('Min_Respawn_Time', ['4', '0'], 0.5)}${maybe('Max_Respawn_Time', ['9', '2'], 0.5)}` +
  `${maybe('Initially_Enabled', ['no'], 0.15)}</Eliminate_Hero_Ability>`;
const stealth = () => (random.chance(0.75) ? `<Galactic_Stealth_Ability>${maybe('Initially_Enabled', ['yes', 'no'], 0.3)}</Galactic_Stealth_Ability>` : '');
const evade = () => (random.chance(0.6) ? `<Other_Ability>${element('Evade_Detection_Chance', random.pick(['0.5', '1', '0', '0.9']))}</Other_Ability>` : '');
const unitsFile = () => '<Units>' +
  `<SpaceUnit Name="Spy">${hero()}<Abilities>${stealth()}${evade()}</Abilities></SpaceUnit>` +
  `<GroundCompany Name="Agent">${maybe('Is_Stealth_Company', ['yes', 'no'], 0.4)}${element('Company_Units', random.pick(['SpyMan', 'SpyMan, Missing', 'Missing']))}</GroundCompany>` +
  `<GroundInfantry Name="SpyMan">${hero()}<Abilities>${stealth()}${evade()}</Abilities></GroundInfantry>` +
  `<SpaceUnit Name="Hunter">${hero()}<Abilities>${random.chance(0.8) ? detector(random.pick(['Look', 'Seek'])) : ''}` +
  `${random.chance(0.4) ? detector(random.pick(['Look', 'Seek', ''])) : ''}${random.chance(0.8) ? eliminator() : ''}${random.chance(0.3) ? eliminator() : ''}${evade()}</Abilities></SpaceUnit>` +
  `<GroundCompany Name="HunterCo">${element('Company_Units', random.pick(['Hunter', 'HunterMan', 'Spy, Hunter']))}</GroundCompany>` +
  `<GroundInfantry Name="HunterMan">${hero()}${maybe('Respawn_Tied_To_Structure', ['Cruiser'], 0.3)}<Abilities>${detector('Look')}${eliminator()}</Abilities></GroundInfantry>` +
  `<SpaceUnit Name="Cruiser"/><Squadron Name="Wing">${element('Squadron_Units', random.pick(['Spy', 'Hunter', 'Cruiser']))}</Squadron>` +
  '<Planet Name="Moon"/></Units>';
const constantsFile = () => `<GameConstants>${maybe('Default_Hero_Respawn_Time', ['-1', '0', '5'], 0.8)}</GameConstants>`;
const factionsFile = () => `<Factions><Faction Name="Empire">${maybe('Allies', ['Hutts', 'hutts, Rebel'], 0.3)}</Faction>` +
  `<Faction Name="Rebel">${maybe('Allies', ['Empire'], 0.2)}</Faction><Faction Name="Hutts"/></Factions>`;

const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire', null]);
const unitOf = () => ({ type: random.pick(TYPES), carries: random.chance(0.15) ? random.pick(['Agent', 'HunterCo']) : null,
  owner: owner(), dead: random.chance(0.08), stealth: random.pick([null, null, null, true, false]) });
function galaxyOf() {
  const planets = Array.from({ length: PLANETS }, (_, index) => ({ index, owner: random.chance(0.85) ? random.pick(FACTIONS) : owner(),
    politicalOwner: random.chance(0.8) ? null : owner(), background: random.chance(0.08), destroyed: random.chance(0.08),
    siphon: random.pick([null, -1, 'Rebel', 'Empire', 'Hutts', 'Rebel', 'Empire']), siphonPct: random.pick([0, 0.25]),
    garrison: Array.from({ length: random.whole(0, 5) }, unitOf) }));
  const fleets = Array.from({ length: random.whole(0, 6) }, () => ({ planet: random.whole(0, PLANETS - 1), owner: owner(),
    leg: random.chance(0.15), units: Array.from({ length: random.whole(0, 4) }, unitOf) }));
  return { planets, fleets, time: random.pick([0, 1, 2.5]), seed: random.whole(0, 2 ** 31) };
}
const recordOf = u => ({ type: db.type(u.type), ...(u.carries ? { carries: db.type(u.carries) } : {}),
  ...(u.owner === null ? {} : { owner: u.owner }), dead: u.dead, ...(u.stealth === null ? {} : { stealth: u.stealth }) });
function live(held) {
  return {
    planets: held.planets.map(p => ({ index: p.index, type: db.type('Moon'), pos: [p.index * 10, 0, 0], owner: p.owner,
      ...(p.politicalOwner === null ? {} : { politicalOwner: p.politicalOwner }), station: null, background: p.background,
      destroyed: p.destroyed, creditSiphonOwner: p.siphon, creditSiphonPct: p.siphonPct, creditSiphonEnd: 5, creditSiphonAmount: 7,
      creditSiphonType: p.siphon ? 'Pirates' : null, creditSiphonFound: false,
      garrison: p.garrison.map(recordOf), groundStructures: [], orbitalStructures: [] })),
    fleets: held.fleets.map(f => ({ planet: f.planet, owner: f.owner, ...(f.leg ? { leg: { a: f.planet, b: 0 } } : {}),
      units: f.units.map(recordOf) })),
    players: [], time: held.time
  };
}
const name = t => t?.name ?? null;
const unit = u => [name(u.type), name(u.carries), !!u.dead, Object.entries(u.detectNext || {}).map(([k, v]) => [k, encode(v)])];
const dump = g => JSON.parse(JSON.stringify({
  planets: g.planets.map(p => [p.garrison.map(unit), p.creditSiphonOwner === -1 ? null : p.creditSiphonOwner ?? null,
    encode(p.creditSiphonPct), p.creditSiphonFound, encode(p.creditSiphonEnd), encode(p.creditSiphonAmount), p.creditSiphonType ?? null,
    (p.killedHeroes || []).map(e => [e.type, e.owner ?? null, e.killer ?? null, encode(e.startFrame), encode(e.dueFrame)])]),
  fleets: g.fleets.map(f => [f.planet, f.owner ?? null, f.units.map(unit)]),
  next: g.heroRespawnNext === undefined ? null : encode(g.heroRespawnNext),
  random: simRandomState()
}));

let calls = [];
function step(g, game) {
  calls = [];
  if (random.chance(0.75)) {
    const dt = random.pick([0, 0.5, 1, 3, 10]);
    g.time += dt;
    detect.stepDetection(game);
    return { op: 'step', dt, calls, after: dump(g) };
  }
  const p = random.whole(0, PLANETS - 1), viewer = random.pick(FACTIONS);
  const hostile = (who, seen) => String(who || '').toUpperCase() !== seen.toUpperCase();
  return { op: 'anti', p, viewer, answer: encode(detect.antiStealth(g, g.planets[p], viewer, hostile)) };
}

const cases = [];
const tally = { steps: 0, despawned: 0, killed: 0, found: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const held = galaxyOf(), g = live(held);
  seedSim(held.seed);
  const game = { galaxy: g, story: { despawn: u => calls.push(['despawn', name(u.type), name(u.carries)]) } };
  const steps = Array.from({ length: random.whole(1, 10) }, () => step(g, game));
  tally.steps += steps.length;
  tally.despawned += steps.flatMap(s => s.calls || []).length;
  tally.killed += g.planets.reduce((n, p) => n + (p.killedHeroes || []).length, 0);
  tally.found += g.planets.filter(p => p.creditSiphonFound).length;
  cases.push({ texts, galaxy: held, steps });
}

write(given, cases, tally);
