// What a type gives a land unit through the reference's own `land.js` helpers, on random databases read by its
// `loadGameData`: `landHealth`, `buildsFor`, `isHeroCompany`, `isUpgrade`, `costOf`, `landPop`, `memberPopShare` and
// `timeOf` on every type, in every rule mode, for factions named in any case, none and not there; `incomeSplit` on
// random income abilities. Types of every tag, with values missing, odd and not numbers, build lists mixing factions
// and types, companies of units there and not, and land heroes by category.
import { register } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
process.env.THREE_URL = url('../vendor/three/build/three.module.js');
register(new URL('./three.mjs', import.meta.url).href);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const { db, loadGameData } = await import(url('gamedata.js'));
const { setTacticalRules } = await import(url('game/tacticalrules.js'));
const { parseXML } = await import(url('xml.js'));
const land = await import(url('game/land.js'));

const FACTIONS = ['Empire', 'Rebel', 'Underworld'];
const NAMES = ['U0', 'U1', 'U2', 'U3', 'U4', 'U5', 'U6', 'U7'];
const TAGS = ['Unit', 'GroundInfantry', 'HeroUnit', 'GroundCompany', 'Hero_Company', 'UpgradeObject', 'Ground_Upgrade',
  'SpecialStructure', 'Squadron', 'Tactical_UPGRADE'];
const NUMBERS = ['0', '1', '2.5', '-1', '10', '450', 'x', '', ' 3 ', '1e3', '0.5'];
const element = (tag, text) => `<${tag}>${text}</${tag}>`;
const maybe = (tag, values, chance = 0.5) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const words = (pool, low, high) => Array.from({ length: random.whole(low, high) }, () => random.pick(pool))
  .join(random.pick([', ', ' ', ',', ' | ']));
const LIST = [...FACTIONS, 'empire', 'REBEL', ...NAMES, 'Missing'];

function unitsFile() {
  return `<Units>${NAMES.map(name => {
    const tag = random.pick(TAGS);
    return `<${tag} Name="${name}">` +
      maybe('Tactical_Health', NUMBERS, 0.7) + maybe('Population_Value', NUMBERS, 0.6) +
      maybe('Land_Override_Population_Value', NUMBERS, 0.3) + maybe('Tactical_Build_Time_Seconds', NUMBERS, 0.5) +
      maybe('Tactical_Build_Cost_Multiplayer', NUMBERS, 0.6) + maybe('Tactical_Build_Cost_Campaign', NUMBERS, 0.4) +
      (random.chance(0.4) ? element('Company_Units', words([...NAMES, 'Missing'], 0, 4)) : '') +
      (random.chance(0.4) ? element('Tactical_Buildable_Objects_Multiplayer', words(LIST, 0, 7)) : '') +
      (random.chance(0.3) ? element('Tactical_Buildable_Objects_Campaign', words(LIST, 0, 7)) : '') +
      maybe('CategoryMask', ['LandHero', 'Infantry | LandHero', 'Vehicle', 'landhero'], 0.3) + `</${tag}>`;
  }).join('')}</Units>`;
}

const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">` +
  maybe('Corruption_Tactical_Build_Pad_Price_Multipliers', ['1, 1.5', '2 0.5 3', 'x, y', '1'], 0.6) + '</Faction>').join('')}</Factions>`;
const constantsFile = () => `<GameConstants>${maybe('Object_Max_Health_Multiplier_Land', NUMBERS, 0.6)}</GameConstants>`;

const INCOME = ['yes', 'Yes ', 'true', 'no', '', 'x'];
const incomeOf = () => `<Income_Stream_Ability>${maybe('Split_Income_With_Allies', INCOME, 0.7)}` +
  `${maybe('Full_Amount_To_Everyone', INCOME)}${maybe('Split_Favors_Owner', INCOME)}` +
  `${maybe('Owner_Income_Percentage', NUMBERS)}</Income_Stream_Ability>`;

const cases = [];
const tally = { types: 0, builds: 0, heroes: 0, upgrades: 0, splits: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionsFile(),
    'Data/XML/Units.xml': unitsFile()
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const mode = { campaign: random.chance(), skirmish: random.chance(0.3), corrupted: random.chance() };
  setTacticalRules(mode);
  const faction = random.pick([...FACTIONS, 'empire', 'Nobody', '', null]);
  const campaign = random.chance();
  const types = NAMES.map(name => db.type(name)).filter(Boolean).map(type => {
    const builds = land.buildsFor(type, faction, campaign).map(built => built.name);
    tally.types++;
    tally.builds += builds.length;
    if (land.isHeroCompany(type)) tally.heroes++;
    if (land.isUpgrade(type)) tally.upgrades++;
    const member = db.type(random.pick(NAMES)) || type;
    const none = random.pick([50, 0, NaN]);
    return { name: type.name, member: member.name, health: encode(land.landHealth(type, none)), none: encode(none), builds, hero: land.isHeroCompany(type), upgrade: land.isUpgrade(type),
      cost: encode(land.costOf(type, faction)), pop: encode(land.landPop(type)),
      share: encode(land.memberPopShare(type, member)), time: encode(land.timeOf(type)) };
  });
  const incomes = Array.from({ length: random.whole(0, 3) }, () => {
    const text = incomeOf(), split = land.incomeSplit(parseXML(text).children[0]);
    if (split.split !== undefined) tally.splits++;
    return { text, split: split.split === undefined ? null :
      [split.split, split.full, split.favors, split.ownerShare === undefined ? null : encode(split.ownerShare)] };
  });
  cases.push({ files: texts, mode, faction, campaign, types, incomes });
}

write(given, cases, tally);
