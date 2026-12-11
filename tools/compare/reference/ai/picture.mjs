// The AI's picture of forces through the reference's own `galacticforces.js` (`GalacticForces`) and
// `evaluatetypelist.js` (`typesPresent`), on random databases read by its `loadGameData` and random galaxies: types of
// every kind of force, with members, categories, spawns, costs and garrison categories written every way; planets with
// owners, stations and structures alive and dead; fleets in orbit, in jumps and nowhere, with ships of their own owners
// and transports carrying companies; players' technology. The picture is compared whole, then its sums and the types
// found at planets are asked in a random order on the same caches.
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
// The memo of factions' relations is kept by owner's name for the page's life; each case's database starts it afresh.
const absolute = file => [`from '${file.startsWith('../') ? file : './' + file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file)}'`];
const [forces, typeList] = await loadChanged(given, 'ai-picture', [
  ['public/js/game/galacticforces.js', [absolute('../gamedata.js'), absolute('galaxy.js'), absolute('galacticowner.js'),
    ['export function strategicCategories', 'export const forgetRelations = () => relationMemo.clear();\nexport function strategicCategories']]],
  ['public/js/game/evaluatetypelist.js', []]
]);

const FACTIONS = ['Empire', 'Rebel', 'Underworld'];
const OWNERS = [null, '', 'Empire', 'Empire', 'empire', 'Rebel', 'Rebel', 'REBEL', ' Rebel', 'Underworld', 'Underworld', 'Nobody'];
const BEHAVIOURS = ['DUMMY_STARSHIP', 'Dummy_Starship', 'DUMMY_SPACE_FIGHTER_SQUADRON', 'DUMMY_GROUND_COMPANY',
  'DUMMY_ORBITAL_STRUCTURE', 'dummy_orbital_structure', 'DUMMY_GROUND_STRUCTURE', 'DUMMY_STAR_BASE', 'DUMMY_GROUND_BASE',
  'PLANET', 'SELECTABLE'];
const CATEGORIES = ['Fighter', 'Bomber', 'Corvette', 'Capital', 'Infantry', 'Vehicle', 'Structure'];
const ODD = ['0', '-0', '-3', '2', '7.5', '40', '1e3', 'NaN', '', 'x', '1e400', '.5'];
const TYPES = 10;
const cased = text => random.pick([text, text, text.toLowerCase(), text.toUpperCase()]);
const words = list => list.join(random.pick([', ', ' ', '|', ',']));
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const typeName = () => (random.chance(0.92) ? cased(`T${random.whole(0, TYPES - 1)}`) : 'Missing');
const maybe = (tag, values, chance = 0.5) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
// Mostly a plain number, now and then an odd one.
const NUMBERS = [...ODD, ...Array.from({ length: 24 }, (_, at) => String(at + 1))];

function unitsFile() {
  const parts = [];
  for (let index = 0; index < TYPES; index++) {
    const values = [];
    if (random.chance(0.85)) values.push(element('Behavior', words(BEHAVIOURS.filter(() => random.chance(0.2)))));
    for (const tag of ['Company_Units', 'Squadron_Units'])
      if (random.chance(0.15)) values.push(element(tag, words(Array.from({ length: random.whole(1, 3) }, typeName))));
    if (random.chance(0.8)) values.push(element('CategoryMask', words(CATEGORIES.filter(() => random.chance(0.3)).map(cased))));
    values.push(maybe('AI_Combat_Power', NUMBERS, 0.9));
    values.push(maybe('Is_Special_Weapon_In_Space', ['yes', 'no', 'True'], 0.2));
    values.push(maybe('Space_Or_Garrison_Category', ['Capital', 'fighter, bomber', '', ' Corvette', 'a||b'], 0.3));
    values.push(maybe('Garrison_Category', ['Infantry', '', 'Vehicle Air'], 0.3));
    values.push(maybe('Build_Cost_Credits', NUMBERS, 0.8), maybe('Build_Time_Seconds', NUMBERS, 0.8), maybe('Maintenance_Cost', NUMBERS, 0.8));
    for (const level of ['0', '1', '2', '3'])
      if (random.chance(0.15)) {
        const pairs = Array.from({ length: random.whole(0, 4) }, () => (random.chance(0.5) ? typeName() : random.pick(['1', '2', '-1', 'x'])));
        values.push(element(`Starting_Spawned_Units_Tech_${level}`, words(pairs)));
      }
    parts.push(`<SpaceUnit Name="T${index}">${values.join('')}</SpaceUnit>`);
  }
  return `<Units>${parts.join('')}</Units>`;
}

function factionsFile() {
  const named = () => words(Array.from({ length: random.whole(1, 2) }, () => cased(random.pick([...FACTIONS, 'Nobody']))));
  return `<Factions>${FACTIONS.map(name => {
    const lists = ['Allies', 'Enemies'].filter(() => random.chance(0.85)).map(tag => element(tag, named()));
    return `<Faction Name="${name}">${lists.join('')}${maybe('Maintenance_Cost', NUMBERS, 0.8)}</Faction>`;
  }).join('')}</Factions>`;
}

const pickType = () => db.type(`T${random.whole(0, TYPES - 1)}`);
function unit(place) {
  const made = { type: pickType(), dead: random.chance(0.15), __place: place };
  if (random.chance(0.3)) made.owner = random.pick(OWNERS);
  if (random.chance(0.2)) made.carries = pickType();
  return made;
}
const many = (count, make) => Array.from({ length: random.whole(0, count) }, (_, at) => make(at));
const typeOf = record => record?.type?.name ?? null;
const shown = entry => [typeOf(entry), entry.owner ?? null, encode(entry.power), [...entry.cats], entry.record?.__place ?? null];

const cases = [];
const tally = { entries: 0, units: 0, maintenance: 0, totals: 0, aggregates: 0, selves: 0, lists: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': `<GameConstants>${maybe('Production_Speed_Factor', ['1', '2', '0.5', '0', 'x'])}</GameConstants>`,
    'Data/XML/Factions.xml': factionsFile(),
    'Data/XML/Units.xml': unitsFile()
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  forces.forgetRelations();

  const planets = Array.from({ length: random.whole(1, 3) }, (_, index) => ({
    index, type: pickType(), owner: random.pick(OWNERS), station: random.chance(0.4) ? pickType() : null,
    stationOwner: random.chance(0.3) ? random.pick(OWNERS) : undefined,
    garrison: many(3, at => unit(`g${index}.${at}`)), groundStructures: many(2, at => unit(`s${index}.${at}`)),
    orbitalStructures: many(2, at => unit(`o${index}.${at}`))
  }));
  const fleets = many(6, at => ({ planet: random.whole(-1, planets.length - 1), leg: random.chance(0.2) ? {} : null,
    owner: random.pick(OWNERS), units: many(4, unitAt => unit(`f${at}.${unitAt}`)) }));
  const players = FACTIONS.filter(() => random.chance(0.7)).map(faction => ({ faction: cased(faction),
    tech: random.pick([0, 1, 2, 3, 2.5, NaN, -0]) }));
  const galaxy = { planets, fleets, players };
  const view = new forces.GalacticForces({ galaxy });
  const picture = { space: view.space.map(list => list.map(shown)), ground: view.ground.map(list => list.map(shown)),
    units: view.units.map(u => [u.record.__place, typeOf(u), u.owner ?? null, u.planet ? u.planet.index : null, u.fleet ? fleets.indexOf(u.fleet) : null]),
    objects: view.objects.map(o => [o.record?.__place ?? null, typeOf(o), o.owner ?? null, o.planet ? o.planet.index : null]) };
  tally.entries += picture.space.flat().length + picture.ground.flat().length;
  tally.units += picture.units.length;

  const categories = () => (random.chance(0.6) ? [] : CATEGORIES.filter(() => random.chance(0.3)).map(cased));
  const steps = [];
  for (let step = random.whole(1, 12); step > 0; step--) {
    const owner = random.pick(OWNERS), friendly = random.chance(0.5), space = random.chance(0.5);
    const roll = random.whole(0, 4);
    if (roll === 0) {
      steps.push({ maintenance: owner, answer: encode(view.maintenance(owner)) });
      tally.maintenance++;
    } else if (roll === 1) {
      const cats = random.chance(0.2) ? null : categories(), planet = random.chance(0.6) ? random.whole(0, planets.length - 1) : null;
      steps.push({ total: owner, friendly, space, cats, planet,
        answer: encode(view.total(owner, friendly, space, cats, planet === null ? null : planets[planet])) });
      tally.totals++;
    } else if (roll === 2) {
      const cats = random.chance(0.4) ? null : categories(), most = random.chance(0.5);
      steps.push({ aggregate: owner, friendly, space, cats, most, answer: encode(view.aggregate(owner, friendly, space, cats, most)) });
      tally.aggregates++;
    } else if (roll === 3) {
      const cats = random.chance(0.2) ? null : categories();
      steps.push({ self: owner, space, cats, answer: encode(view.selfTotal(owner, space, cats)) });
      tally.selves++;
    } else {
      const weighted = many(3, () => [pickType(), 1]), kinds = many(3, () => [random.pick(CATEGORIES).toUpperCase(), 1]);
      const planet = random.chance(0.9) ? random.whole(0, planets.length - 1) : null;
      const answer = typeList.typesPresent(galaxy, owner, planet === null ? null : planets[planet], { __weighted: weighted, __kinds: kinds });
      steps.push({ list: owner, planet, types: weighted.map(([t]) => t.name), kinds: kinds.map(([k]) => k), answer });
      tally.lists++;
    }
  }
  const record = r => ({ type: r.type.name, dead: r.dead, owner: 'owner' in r ? r.owner : null, carries: r.carries?.name ?? null });
  cases.push({ texts, planets: planets.map(p => ({ type: p.type.name, owner: p.owner, station: p.station?.name ?? null,
    stationOwner: p.stationOwner ?? null, garrison: p.garrison.map(record), groundStructures: p.groundStructures.map(record),
    orbitalStructures: p.orbitalStructures.map(record) })),
  fleets: fleets.map(f => ({ planet: f.planet, leg: !!f.leg, owner: f.owner, units: f.units.map(record) })),
  players: players.map(p => [p.faction, encode(p.tech)]), picture, steps });
}

write(given, cases, tally);
