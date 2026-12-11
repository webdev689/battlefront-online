// A planet's base layout through the reference's own `baselayoutdata.js`, on random databases read by its
// `loadGameData`: markers inside and outside the base and for defenders, named with underscores and spaces every way,
// markers for types of their own, ids repeated, placed anywhere; structures placing other types at every marker of
// their own, adding structures, standing outside the base or not; companies with transports or not, planets barring
// them or not, reachable or not, with room or not; then random steps: the markers grouped, the base laid out (its
// markers kept or not), who may see it, the companies in orbit, and companies embarked and landed.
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
const layout = await import(url('game/baselayoutdata.js'));
const invasion = await import(url('game/invasion.js'));

const FACTIONS = ['Empire', 'Rebel'];
const PLANETS = 2;
const MARKERS = ['In_Base_Special_Structure_Position', 'Out Base__Special_Structure_Position', 'Defending_Forces_Position',
  'defending forces  position', 'Turret_Marker', 'Shield_Marker', 'Plain_Marker'];
const STRUCTURES = ['Turret', 'Shield', 'Gen', 'Barracks', 'Factory'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const unitsFile = () => '<Units>' + MARKERS.map(name => `<Marker Name="${name}">` +
  (name === 'Turret_Marker' ? element('Marker_For_Specific_Object_Type', random.pick(['Turret', 'turret, Gen'])) : '') +
  (name === 'Shield_Marker' ? maybe('Marker_For_Specific_Object_Type', ['Shield', 'Gen Shield', 'Barracks'], 0.8) : '') +
  (name === 'Plain_Marker' ? maybe('Marker_For_Specific_Object_Type', ['Factory'], 0.3) : '') +
  (name.startsWith('Out') ? maybe('Marker_For_Specific_Object_Type', ['Gen', 'Shield'], 0.3) : '') + '</Marker>').join('') +
  `<GroundStructure Name="Turret">${maybe('Place_Other_Type_At_Every_Specific_Marker_Position', ['Gen', 'Missing'], 0.3)}${maybe('Tactical_Additional_Structure_Type', ['Shield', 'Shield, Gen', 'Missing'], 0.4)}</GroundStructure>` +
  `<GroundStructure Name="Shield">${maybe('Base_Position', ['Out_Base', 'In_Base'], 0.5)}</GroundStructure><GroundStructure Name="Gen"/>` +
  `<GroundStructure Name="Barracks">${maybe('Base_Position', ['OUT_BASE', 'out_base '], 0.6)}${maybe('Tactical_Additional_Structure_Type', ['Gen'], 0.3)}</GroundStructure>` +
  `<GroundStructure Name="Factory">${maybe('Place_Other_Type_At_Every_Specific_Marker_Position', ['Turret'], 0.2)}</GroundStructure>` +
  `<GroundCompany Name="Troop">${element('Behavior', 'DUMMY_GROUND_COMPANY')}${maybe('Company_Transport_Unit', ['Lander', 'Missing'], 0.85)}</GroundCompany>` +
  `<GroundCompany Name="Tank">${element('Behavior', 'DUMMY_GROUND_COMPANY')}${maybe('Company_Transport_Unit', ['Lander'], 0.7)}</GroundCompany>` +
  `<SpaceUnit Name="Lander">${element('Behavior', 'DUMMY_STARSHIP')}</SpaceUnit>` +
  Array.from({ length: PLANETS }, (_, index) => `<Planet Name="P${index}">${maybe('Planet_Surface_Accessible', ['no'], 0.15)}` +
    `${maybe('Planet_Restricted_Unit_Types', ['Tank'], 0.2)}</Planet>`).join('') + '</Units>';
const constantsFile = () => `<GameConstants>${maybe('Max_Ground_Forces_On_Planet', ['2', '4', '0'], 0.5)}</GameConstants>`;

const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire', null]);
const markerId = () => random.pick([null, -1, 0, 1, 2, 3, 4, 5]);
function galaxyOf() {
  const planets = Array.from({ length: PLANETS }, (_, index) => ({ index, owner: random.pick([...FACTIONS, null]), destroyed: random.chance(0.05),
    ground: Array.from({ length: random.whole(0, 5) }, () => ({ type: random.pick(STRUCTURES), owner: random.chance(0.8) ? 'own' : owner(), markerId: markerId() })),
    garrison: Array.from({ length: random.whole(0, 4) }, () => ({ type: random.pick(['Troop', 'Tank']), owner: random.chance(0.8) ? 'own' : owner(), markerId: markerId() })),
    groundContents: random.pick([null, false, true]) }));
  const fleets = Array.from({ length: random.whole(0, 4) }, () => ({ planet: random.whole(0, PLANETS - 1), owner: random.pick([...FACTIONS, ...FACTIONS, 'empire']), leg: random.chance(0.1),
    units: Array.from({ length: random.whole(0, 3) }, () => (random.chance(0.6) ? { type: 'Lander', carries: random.pick(['Troop', 'Tank', null]) } : { type: random.pick(['Troop', 'Tank']), carries: null })) }));
  const markers = Array.from({ length: random.whole(0, 10) }, () => ({ type: random.pick(MARKERS), x: random.pick([0, 0.25, 0.5, 0.75, 1, random.next()]), y: random.pick([0, 0.5, 1, random.next()]), id: random.whole(0, 6) }));
  return { planets, fleets, markers };
}
function live(held) {
  const ownerOf = (u, p) => (u.owner === 'own' ? p.owner : u.owner);
  const record = (u, p) => ({ type: db.type(u.type), owner: ownerOf(u, p), ...(u.markerId === null ? {} : { markerId: u.markerId }) });
  return {
    planets: held.planets.map(p => ({ index: p.index, type: db.type(`P${p.index}`), owner: p.owner, destroyed: p.destroyed, station: null,
      groundStructures: p.ground.map(u => record(u, p)), garrison: p.garrison.map(u => record(u, p)), orbitalStructures: [] })),
    fleets: held.fleets.map(f => ({ planet: f.planet, owner: f.owner, path: [], dest: -1, ...(f.leg ? { leg: { a: f.planet, b: 0 } } : { leg: null }),
      units: f.units.map(u => ({ type: db.type(u.type), ...(u.carries ? { carries: db.type(u.carries) } : {}) })) })),
    visibility: { planets: held.planets.map(p => (p.groundContents === null ? undefined : { groundContents: p.groundContents })) },
    players: []
  };
}
const name = t => t?.name ?? null;
const unit = u => [name(u.type), name(u.carries), u.owner ?? null, u.markerId ?? null];
const dump = g => JSON.parse(JSON.stringify({
  planets: g.planets.map(p => [p.groundStructures.map(unit), p.garrison.map(unit)]),
  fleets: g.fleets.map(f => [f.planet, f.owner ?? null, f.units.map(unit)])
}));

let calls = [];
function step(g, markers) {
  calls = [];
  const pick = random.next(), p = random.whole(0, PLANETS - 1), planet = g.planets[p];
  if (pick < 0.12) {
    const groups = layout.layoutMarkerGroups(markers);
    return { op: 'groups', answer: ['inside', 'outside', 'specific', 'units'].map(k => groups[k].map(m => markers.indexOf(m))) };
  }
  if (pick < 0.4) {
    const persist = random.chance();
    const out = layout.assignBaseLayout(planet, markers, persist);
    const answer = [out.buildings.map(s => [markers.indexOf(s.marker), s.record ? planet.groundStructures.indexOf(s.record) : null, name(s.type), s.fixed, s.alpha === undefined ? null : encode(s.alpha)]),
      out.units.map(s => [markers.indexOf(s.marker), s.record ? planet.garrison.indexOf(s.record) : null])];
    return { op: 'assign', p, persist, answer, after: dump(g) };
  }
  if (pick < 0.5) {
    const viewer = random.pick(FACTIONS);
    return { op: 'view', p, viewer, answer: layout.canViewBaseLayout(g, planet, viewer) };
  }
  if (pick < 0.6) {
    const who = random.pick([...FACTIONS, 'empire']);
    return { op: 'orbit', p, owner: who, answer: layout.layoutOrbitCompanies(g, planet, who).map(e => [g.fleets.indexOf(e.fleet), e.fleet.units.indexOf(e.unit), name(e.type)]) };
  }
  const who = random.chance(0.85) ? planet.owner : random.pick(FACTIONS);
  if (pick < 0.78) {
    const record = random.whole(0, planet.garrison.length);
    return { op: 'embark', p, owner: who, record, answer: layout.embarkLayoutCompany(g, planet, who, planet.garrison[record] ?? null), after: dump(g) };
  }
  if (!g.fleets.length) return { op: 'none' };
  const mine = g.fleets.map((f, i) => i).filter(i => g.fleets[i].planet === p && g.fleets[i].owner === who);
  const fleet = mine.length && random.chance(0.85) ? random.pick(mine) : random.whole(0, g.fleets.length - 1), f = g.fleets[fleet];
  if (!f.units.length) return { op: 'none' };
  const at = random.whole(0, f.units.length - 1), u = f.units[at], type = invasion.carriedCompany(u);
  if (!type) return { op: 'none' };
  const id = random.whole(-1, 6), marker = random.chance(0.6) ? random.pick(MARKERS.slice(2, 4)) : random.pick(MARKERS);
  const target = { marker: { id, type: { name: marker } }, record: planet.garrison.find(r => r.markerId === id) || null };
  const record = target.record ? planet.garrison.indexOf(target.record) : null;
  const answer = layout.landLayoutCompany(g, planet, who, { fleet: f, unit: u, type }, target);
  return { op: 'land', p, owner: who, fleet, unit: at, id, marker, record, answer, calls, after: dump(g) };
}

const cases = [];
const tally = { steps: 0, laid: 0, placed: 0, embarked: 0, landed: 0 };
invasion.onLanded((g, pl, u) => calls.push(['landed', pl.index, name(u.type)]));
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': `<Factions><Faction Name="Empire">${maybe('Enemies', ['Rebel'], 0.7)}</Faction><Faction Name="Rebel">${maybe('Enemies', ['Empire'], 0.7)}</Faction></Factions>`, 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const held = galaxyOf(), g = live(held);
  const markers = held.markers.map(m => ({ ...m, type: db.type(m.type) }));
  const steps = Array.from({ length: random.whole(1, 10) }, () => step(g, markers)).filter(s => s.op !== 'none');
  tally.steps += steps.length;
  tally.laid += steps.filter(s => s.op === 'assign').length;
  tally.placed += steps.filter(s => s.op === 'assign').flatMap(s => s.answer[0]).filter(b => b[1] !== null).length;
  tally.embarked += steps.filter(s => s.op === 'embark' && s.answer).length;
  tally.landed += steps.filter(s => s.op === 'land' && s.answer).length;
  cases.push({ texts, galaxy: held, steps });
}

write(given, cases, tally);
