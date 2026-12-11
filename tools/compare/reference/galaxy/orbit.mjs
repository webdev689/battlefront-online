// Who a viewer sees in orbit through the reference's own `orbitpanes.js`, on random databases read by its
// `loadGameData`: types stealthed or not, of the Super category or not, carried or carrying; planets whose starbase
// hides fleets or not, with stations at levels of 0 and above owned by themselves or the planet; factions allied,
// enemies and neutral, relations set by a story; fleets of every owner, units dead or stealthed as set; viewers who see
// the fleets' overlay or not; then random questions: whether a fleet is stealthed, who holds an orbit among fleets
// given, and whether a viewer may see them.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const { db, loadGameData } = await import(url('gamedata.js'));
const orbit = await import(url('game/orbitpanes.js'));
const relation = await import(url('game/galacticrelation.js'));
const fog = await import(url('game/galacticfog.js'));
const overrides = await import(url('game/abilityoverride.js'));

const FACTIONS = ['Empire', 'Rebel', 'Hutts', 'Pirates'];
const PLANETS = 3;
const TYPES = ['Ship', 'Cloak', 'Star', 'Troop'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const mask = () => maybe('CategoryMask', ['Super', 'Capital | super', 'Corvette', 'SUPERx', 'Frigate, Super'], 0.5);
const unitsFile = () => `<Units><SpaceUnit Name="Ship">${mask()}</SpaceUnit>` +
  `<SpaceUnit Name="Cloak">${mask()}<Abilities><Galactic_Stealth_Ability Name="Hide">${maybe('Initially_Enabled', ['yes', 'no'], 0.3)}</Galactic_Stealth_Ability></Abilities></SpaceUnit>` +
  `<SpaceUnit Name="Star">${mask()}</SpaceUnit><GroundCompany Name="Troop">${mask()}${maybe('Is_Stealth_Company', ['yes', 'no'], 0.5)}</GroundCompany>` +
  Array.from({ length: PLANETS }, (_, index) => `<Planet Name="P${index}">${maybe('Planet_Starbase_Stealth', ['yes', 'no'], 0.6)}</Planet>`).join('') + '</Units>';
const factionsFile = () => `<Factions><Faction Name="Empire">${maybe('Allies', ['Hutts'], 0.4)}${maybe('Enemies', ['Rebel'], 0.6)}</Faction>` +
  `<Faction Name="Rebel">${maybe('Enemies', ['Empire, Hutts'], 0.6)}</Faction><Faction Name="Hutts">${maybe('Is_Neutral', ['yes'], 0.3)}</Faction>` +
  '<Faction Name="Pirates"/></Factions>';

const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire', '', null]);
const unitOf = () => ({ type: random.pick(TYPES), carries: random.chance(0.2) ? 'Troop' : null, dead: random.chance(0.1), stealth: random.pick([null, null, null, true, false]) });
function galaxyOf() {
  const planets = Array.from({ length: PLANETS }, (_, index) => ({ index, owner: owner(), station: random.chance(0.5),
    stationOwner: random.pick([null, '', ...FACTIONS]), spaceLevel: random.pick([null, 0, 1, 2]), overlay: random.pick([null, false, true]) }));
  const fleets = Array.from({ length: random.whole(0, 6) }, () => ({ planet: random.whole(0, PLANETS - 1), owner: owner(),
    units: Array.from({ length: random.whole(0, 3) }, unitOf) }));
  const diplomacy = random.chance(0.3) ? [[random.pick(FACTIONS), random.pick(FACTIONS), random.whole(0, 2)]] : [];
  const switches = random.chance(0.4) ? Array.from({ length: random.whole(1, 2) }, () => ({ player: random.whole(0, FACTIONS.length - 1), disabled: random.chance() })) : [];
  return { planets, fleets, diplomacy, visibility: random.chance(0.8), switches };
}
function live(held) {
  return {
    planets: held.planets.map(p => ({ index: p.index, type: db.type(`P${p.index}`), owner: p.owner, station: p.station ? db.type('Star') : null,
      ...(p.stationOwner === null ? {} : { stationOwner: p.stationOwner }), ...(p.spaceLevel === null ? {} : { spaceLevel: p.spaceLevel }) })),
    fleets: held.fleets.map(f => ({ planet: f.planet, owner: f.owner, units: f.units.map(u => ({ type: db.type(u.type),
      ...(u.carries ? { carries: db.type(u.carries) } : {}), dead: u.dead, ...(u.stealth === null ? {} : { stealth: u.stealth }) })) })),
    ...(held.visibility ? { visibility: { planets: held.planets.map(p => (p.overlay === null ? undefined : { fleetOverlay: p.overlay })) } } : {}),
    players: FACTIONS.map(faction => ({ faction }))
  };
}

const cases = [];
const tally = { questions: 0, stealthed: 0, visible: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': '<GameConstants/>',
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const held = galaxyOf(), g = live(held);
  relation.setDiplomacy(null);
  for (const [a, b, r] of held.diplomacy) relation.setRelation(g, a, b, r);
  overrides.overrideState.any = false;
  fog.useGalaxy(g);
  for (const set of held.switches) overrides.setAbilityOverride(g.players[set.player], 'Cloak', 'Hide', set.disabled);
  const subset = () => g.fleets.map((_, i) => i).filter(() => random.chance(0.7));
  const questions = Array.from({ length: random.whole(1, 8) }, () => {
    const pick = random.next();
    if (pick < 0.3 && g.fleets.length) {
      const fleet = random.whole(0, g.fleets.length - 1);
      return { op: 'stealthed', fleet, answer: orbit.fleetStealthed(g.fleets[fleet]) };
    }
    const p = random.whole(0, PLANETS - 1), fleets = subset();
    if (pick < 0.6) return { op: 'controller', p, fleets, answer: orbit.orbitController(g, g.planets[p], fleets.map(i => g.fleets[i])) ?? null };
    const viewer = random.pick(FACTIONS);
    return { op: 'visible', p, viewer, fleets, answer: orbit.fleetsVisibleAt(g, g.planets[p], viewer, fleets.map(i => g.fleets[i])) };
  });
  tally.questions += questions.length;
  tally.stealthed += questions.filter(q => q.op === 'stealthed' && q.answer).length;
  tally.visible += questions.filter(q => q.op === 'visible' && q.answer).length;
  cases.push({ texts, galaxy: held, questions });
}

write(given, cases, tally);
