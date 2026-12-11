// The strategic weights through the reference's own `galacticforces.js`, on random databases read by its
// `loadGameData`: types' categories, power and power in a tactical battle, with members in chains, loops, twice and
// missing, and combat powers written every way; what types spawn at technology levels, whole, between and past the
// last; factions' own lists asked by owners in any case, with spaces and none; and orbits held at planets. The steps of
// a case run in a random order on one database, as its caches keep what was asked first.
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
// The memo of factions' relations is kept by owner's name for the page's life; each case's database starts it afresh,
// as a room's does.
const absolute = file => [`from '${file.startsWith('../') ? file : './' + file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file)}'`];
const [forces] = await loadChanged(given, 'ai-forces', [
  ['public/js/game/galacticforces.js', [absolute('../gamedata.js'), absolute('galaxy.js'), absolute('galacticowner.js'),
    ['export function strategicCategories', 'export const forgetRelations = () => relationMemo.clear();\nexport function strategicCategories']]]
]);

const FACTIONS = ['Empire', 'Rebel', 'Underworld', 'Pirates'];
const OWNERS = [null, '', 'Empire', 'empire', 'EMPIRE', 'Rebel', ' Rebel', 'Underworld', 'Pirates', 'pirates', 'Nobody'];
const POWERS = ['0', '-0', '-5', '12', '7.3', '1e3', '1e40', '.5', 'NaN', '', 'abc', '3abc', '0x10', '1e400'];
const COUNTS = ['0', '1', '2', '3', '-1', '2.5', 'NaN', '', 'x', '-0', '1e3'];
const LEVELS = ['0', '1', '2', '3', '4', '5', '6', '2.5'];
const TECHS = [0, 1, 2, 3, 4, 5, 6, 2.5, 0.5, -0, -1, NaN, Infinity, -Infinity];
const CATEGORIES = ['Fighter', 'Bomber', 'Corvette', 'Frigate', 'Capital', 'Infantry', 'Vehicle', 'Air', 'Structure'];
const TYPES = 8;
const cased = text => random.pick([text, text, text.toLowerCase(), text.toUpperCase()]);
const words = list => list.join(random.pick([', ', ' ', '|', ',']));
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const typeName = () => (random.chance(0.9) ? cased(`T${random.whole(0, TYPES - 1)}`) : 'Missing');

function unitsFile() {
  const parts = [];
  for (let index = 0; index < TYPES; index++) {
    const values = [];
    for (const tag of ['Company_Units', 'Squadron_Units'])
      if (random.chance(0.25)) values.push(element(tag, words(Array.from({ length: random.whole(1, 3) }, typeName))));
    if (random.chance(0.8))
      values.push(element('CategoryMask', words(CATEGORIES.filter(() => random.chance(0.3)).map(cased))));
    if (random.chance(0.8)) values.push(element('AI_Combat_Power', random.pick(POWERS)));
    if (random.chance(0.3)) values.push(element('Max_Squad_Size', random.pick(['0', '1', '2', '3', '5', '-1', '2.7', 'x'])));
    if (random.chance(0.3)) values.push(element('Create_Team', random.pick(['yes', 'No', 'true', '1', 'x'])));
    for (const level of LEVELS)
      if (random.chance(0.2)) {
        const pairs = Array.from({ length: random.whole(0, 5) }, () => (random.chance(0.5) ? typeName() : random.pick(COUNTS)));
        values.push(element(`Starting_Spawned_Units_Tech_${level}`, words(pairs)));
      }
    parts.push(`<SpaceUnit Name="T${index}">${values.join('')}</SpaceUnit>`);
  }
  return `<Units>${parts.join('')}</Units>`;
}

function factionsFile() {
  const named = list => words(Array.from({ length: random.whole(1, 3) }, () => cased(random.pick([...FACTIONS, 'Nobody']))));
  return `<Factions>${FACTIONS.map(name => {
    const lists = ['Allies', 'Enemies'].filter(() => random.chance(0.6)).map(tag => element(tag, named(tag)));
    return `<Faction Name="${name}">${lists.join('')}</Faction>`;
  }).join('')}</Factions>`;
}

const cases = [];
const tally = { categories: 0, powers: 0, spawns: 0, relations: 0, blockades: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': '<GameConstants/>',
    'Data/XML/Factions.xml': factionsFile(),
    'Data/XML/Units.xml': unitsFile()
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  forces.forgetRelations();

  const planets = Array.from({ length: random.whole(1, 3) }, (_, index) => ({ index, owner: random.pick(OWNERS) }));
  const fleets = Array.from({ length: random.whole(0, 4) }, () => ({
    planet: random.whole(-1, planets.length - 1), leg: random.chance(0.2) ? {} : null, owner: random.pick(OWNERS),
    units: Array.from({ length: random.whole(0, 2) }, () => ({ dead: random.chance(0.3) }))
  }));
  const galaxy = { planets, fleets };
  const steps = [];
  for (let step = random.whole(1, 14); step > 0; step--) {
    const type = `T${random.whole(0, TYPES - 1)}`;
    const roll = random.whole(0, 5);
    if (roll === 0) {
      steps.push({ categories: type, answer: [...forces.strategicCategories(db.type(type))] });
      tally.categories++;
    } else if (roll === 1 || roll === 2) {
      const tactical = roll === 2;
      const power = tactical ? forces.tacticalPower(db.type(type)) : forces.strategicPower(db.type(type));
      steps.push({ power: type, tactical, answer: encode(power) });
      tally.powers++;
    } else if (roll === 3) {
      const tech = random.pick(TECHS), exact = random.chance(0.3);
      const answer = forces.startingSpawns(db.type(type), tech, exact).map(x => [x.type.name, encode(x.count)]);
      steps.push({ spawns: type, tech: encode(tech), exact, answer });
      tally.spawns++;
    } else if (roll === 4) {
      const owner = random.pick(OWNERS), other = random.pick(OWNERS), friendly = random.chance(0.6);
      steps.push({ related: [owner, other], friendly, answer: forces.factionRelated(owner, other, friendly) });
      tally.relations++;
    } else {
      const planet = random.whole(0, planets.length - 1);
      steps.push({ blockaded: planet, answer: forces.orbitBlockaded(galaxy, planets[planet]) });
      tally.blockades++;
    }
  }
  cases.push({ texts, planets: planets.map(p => p.owner),
    fleets: fleets.map(f => ({ planet: f.planet, leg: !!f.leg, owner: f.owner, dead: f.units.map(u => u.dead) })), steps });
}

write(given, cases, tally);
