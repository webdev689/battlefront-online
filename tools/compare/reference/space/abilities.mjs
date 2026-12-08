// A space unit's abilities through the reference's own `parseAbilities` and `autoSpecials` (`abilities.js`), on unit
// files of random types read by its `loadGameData`: abilities of every kind, in any case, with modifiers and flags
// written every way, specs named by a type or a parent, projectiles set off and shot, and automatic laser defences.
// Every element an ability is read from carries a Mark, so the port can say which it read.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
// The case's files, by the reference's own key for a path, as windows-1252's bytes; none for any other path.
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const load = file => import(pathToFileURL(join(given.reference, 'public/js', file)).href);
const { db, loadGameData } = await load('gamedata.js');
const { parseAbilities, autoSpecials } = await load('game/abilities.js');

const KINDS = ['BARRAGE', 'CLUSTER_BOMB', 'FOW_REVEAL_PING', 'WEAKEN_ENEMY', 'BUZZ_DROIDS', 'CONCENTRATE_FIRE',
  'CORRUPT_SYSTEMS', 'ENERGY_WEAPON', 'ION_CANNON_SHOT', 'LEECH_SHIELDS', 'TRACTOR_BEAM', 'LUCKY_SHOT', 'SUPER_LASER',
  'SWAP_WEAPONS', 'HUNT', 'BLAST', 'HARMONIC_BOMB', 'INTERDICT', 'LASER_DEFENSE', 'LURE', 'MISSILE_SHIELD',
  'SELF_DESTRUCT', 'SENSOR_JAMMING', 'STEALTH', 'FULL_SALVO', 'DEPLOY_SQUAD', 'SPOILER_LOCK', 'TURBO', 'DEFEND',
  'POWER_TO_WEAPONS', 'AREA_EFFECT_HEAL', 'UNKNOWN', 'ßuper_laser', 'hÿperdrive', 'µ', 'éclair', ''];
const MODS = ['SPEED_MULTIPLIER', 'speed_multiplier', 'Shield_Regen', 'DAMAGE_MULTIPLIER', 'ßpeed', 'ÿ', '', ' '];
const FLAGS = ['ALLOW_TARGET_DIMINISHING_FIREPOWER', 'ALLOW_TARGET_DIMINISHING_FIREPOWER_FLAG',
  'allow_target_diminishing_firepower_flag', 'Allow_Target_Diminishing_Firepower',
  'ALLOW_TARGET_DIMINISHING_FIREPOWER_FLAGS', 'ALLOW_TARGET_DIMINISHING', 'OTHER_FLAG', ''];
const WORDS = ['yes', 'Yes', 'YES', 'true', 'True', 'TRUE', '1', 'no', 'No', 'false', '0', '', 'yess', '01', 'y',
  'oui'];
const STYLES = ['Space_Automatic', 'GLOBAL_AUTOMATIC', 'combat_automatic', 'Skirmish_Automatic', 'Ground_Automatic',
  'Galactic_Automatic', 'User_Input', '', 'Space_Automatics', 'space automatic', 'SPACE_AUTOMATIC'];
const SPECS = ['Laser_Defense_Ability', 'Laser_Defense_Ability', 'laser_defense_ability', 'LASER_DEFENSE_ABILITY',
  'Sensor_Jamming_Ability', 'Combat_Bonus_Ability', 'Blast_Ability', 'Super_Laser_Ability', 'Leech_Shields_Ability'];
const SPEC_NAMES = ['Jammer', 'Laser', 'Cannon', 'Beam', 'Shot', 'Laßer'];
const PROJECTILE_TAGS = ['Projectile', 'Projectile', 'projectile', 'PROJECTILE', 'Projectiles', 'SpaceUnit',
  'Particle'];
// The game's files are read as windows-1252, with no character references: white space of its own and Latin letters.
const SPACES = [' ', ' ', '\t', '\n', '\r', '\v', '\f', ' '];
const ODD = ['0', '-0', '+0', '0.0', '1e3', '2.5E-1', '.5', '5.', '+7', '1e400', '-1e400', 'Infinity', '-Infinity',
  'NaN', '', 'abc', '12abc', '0x1A', '-0x1A', '1,5', '- 3', '1e', 'e5', '1_000', ' ', '½', '1e308', '-1e308'];

const spaces = () =>
  random.chance(0.8) ? '' : Array.from({ length: random.whole(1, 2) }, () => random.pick(SPACES)).join('');
const spaced = text => spaces() + text + spaces();
const numberText = () =>
  random.pick([
    () => String(random.whole(-50, 5000)),
    () => String(random.number(-10, 100)),
    () => random.number(-1000, 1000).toFixed(random.whole(0, 3)),
    () => random.pick(ODD)
  ])();
// A text as a file may write it, in any case of its plain letters; the reader's own capitals are left to the reader,
// which turns ß to SS, ÿ and µ to letters past windows-1252.
const lower = text => text.replace(/[A-Z]/g, letter => letter.toLowerCase());
const upper = text => text.replace(/[a-z]/g, letter => letter.toUpperCase());
const cased = text => random.pick([text, text, lower(text), upper(text)]);
// An element as a file may write its tag, in any case, the same at both ends.
const tagged = (tag, attributes, inner) => {
  const name = cased(tag);
  return `<${name}${attributes}>${inner}</${name}>`;
};
let marks = 0;
const mark = () => ` Mark="m${marks++}"`;
// A value's element, its text spaced; now and then given twice, the first one read.
const field = (tag, text) =>
  tagged(tag, '', spaced(text())) + (random.chance(0.08) ? tagged(tag, '', spaced(text())) : '');
const some = (chance, tag, text) => (random.chance(chance) ? field(tag, text) : '');

function unitAbility(guiNames, objectNames) {
  const kind = random.pick(KINDS);
  let inner = some(0.95, 'Type', () => cased(kind));
  for (let index = random.pick([0, 0, 1, 1, 2, 3]); index > 0; index--) {
    const name = random.pick(MODS);
    const number = numberText();
    const forms = [`${name}, ${number}`, `${name},${number}`, `${spaced(name)} , ${number}, ${numberText()}`, name,
      `, ${number}`];
    inner += field('Mod_Multiplier', () => random.pick(forms));
  }
  for (let index = random.pick([0, 0, 0, 1, 2]); index > 0; index--) {
    const [flag, word] = [random.pick(FLAGS), random.pick(WORDS)];
    const forms = () => [`${flag}, ${word}`, flag, `${flag},${word},yes`, `${spaced(flag)},${spaced(word)}`];
    inner += field('Mod_Flag', () => random.pick(forms()));
  }
  inner += some(0.4, 'Spawned_Object_Type', () => cased(random.pick([...objectNames, '', 'Nothing'])));
  inner += some(0.8, 'GUI_Activated_Ability_Name', () => cased(random.pick([...guiNames, ...guiNames, '', 'Missing'])));
  for (const tag of ['Expiration_Seconds', 'Recharge_Seconds', 'Effective_Radius']) inner += some(0.4, tag, numberText);
  inner += some(0.5, 'Projectile_Types_Override', () => cased(random.pick([...objectNames, ''])));
  for (const tag of ['Must_Be_Bought_On_Black_Market', 'Active_By_Default', 'Disable_Movement', 'Supports_Autofire'])
    inner += some(0.3, tag, () => random.pick(WORDS));
  return tagged('Unit_Ability', mark(), inner);
}

function spec(names) {
  const name = () => spaced(cased(random.pick(names)));
  const named = random.pick([` Name="${name()}"`, ` Name="${name()}"`, '', ' Name=""', ` name="${name()}"`]);
  let inner = some(0.7, 'Activation_Style', () => random.pick(STYLES));
  inner += some(0.3, 'Initially_Enabled', () => random.pick(WORDS));
  const numbers = ['Defense_Duration_In_Secs', 'Charge_Up_Seconds', 'Duration_In_Secs', 'Fire_Frame',
    'Activation_Max_Range'];
  for (const tag of numbers) inner += some(0.3, tag, numberText);
  inner += some(0.2, 'Must_Be_Bought_On_Black_Market', () => random.pick(WORDS));
  return tagged(random.pick(SPECS), named + mark(), inner);
}

// A block of elements, now and then with one of another tag, or holding none, which the reader keeps as a value.
function block(tag, count, make) {
  if (random.chance(0.05)) return tagged(tag, '', spaced(''));
  let inner = '';
  for (let index = 0; index < count; index++) inner += make();
  const other = '<Type>HUNT</Type><Activation_Style>Space_Automatic</Activation_Style>';
  if (random.chance(0.15)) inner += tagged('Other', mark(), other);
  return inner ? tagged(tag, random.chance(0.5) ? ' SubObjectList="Yes"' : '', inner) : '';
}

// A database's unit file: units, some variants of others (now and then in a loop), and the projectiles and other types
// their abilities name.
function unitFile() {
  const units = Array.from({ length: random.whole(1, 4) }, (_, index) => `Unit${index}`);
  const objects = Array.from({ length: random.whole(0, 4) }, (_, index) => `Shot${index}`);
  const guiNames = SPEC_NAMES.slice(0, random.whole(1, 3));
  let text = '';
  for (const unit of units) {
    let inner = '';
    if (random.chance(0.4)) inner += field('Variant_Of_Existing_Type', () => cased(random.pick(units)));
    for (let count = random.pick([0, 1, 1, 1, 2]); count > 0; count--)
      inner += block('Unit_Abilities_Data', random.whole(0, 5), () => unitAbility(guiNames, [...objects, ...units]));
    for (let count = random.pick([0, 1, 1, 2]); count > 0; count--)
      inner += block('Abilities', random.whole(0, 5), () => spec(guiNames));
    text += tagged('SpaceUnit', ` Name="${unit}"`, inner);
  }
  for (const object of objects) {
    let inner = some(0.7, 'Projectile_Max_Flight_Distance', numberText);
    inner += some(0.2, 'Space_Model_Name', () => 'p.alo');
    text += tagged(random.pick(PROJECTILE_TAGS), ` Name="${object}"`, inner);
  }
  return `<Units>${text}</Units>`;
}

const bytes = text => Uint8Array.from(text, character => character.charCodeAt(0)).buffer;
const described = ability => ({
  kind: ability.kind,
  mods: [...ability.mods].map(([name, value]) => [name, encode(value)]),
  noDiminish: ability.noDiminish,
  node: ability.node.attrs.Mark,
  spec: ability.spec ? ability.spec.attrs.Mark : null,
  blast: ability.blast ? ability.blast.name : null,
  target: ability.target,
  duration: encode(ability.duration),
  mustBuy: ability.mustBuy,
  gui: ability.gui,
  recharge: encode(ability.recharge),
  byDefault: ability.byDefault,
  toggle: ability.toggle,
  range: encode(ability.range),
  immobile: ability.immobile,
  autofire: ability.autofire,
  passive: !!ability.passive
});

const cases = [];
const tally = { types: 0, abilities: 0, specs: 0, inheritedSpecs: 0, blasts: 0, shotRanges: 0, toggles: 0,
  noDiminish: 0, mustBuy: 0, automatic: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const units = unitFile();
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': '<GameConstants></GameConstants>',
    'Data/XML/Units.xml': units
  };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), bytes(text));
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions, db.sfx, db.music]) table.clear();
  await loadGameData();
  const types = [];
  for (const type of db.types.values()) {
    const own = (type.subs.get('abilities') || []).flatMap(block => block.children);
    const read = parseAbilities(type);
    tally.inheritedSpecs += read.filter(ability => ability.spec && !own.includes(ability.spec)).length;
    const abilities = read.map(described);
    const automatic = autoSpecials(type).map(described);
    tally.types++;
    tally.abilities += abilities.length;
    tally.automatic += automatic.length;
    for (const ability of abilities) {
      tally.specs += ability.spec ? 1 : 0;
      tally.blasts += ability.blast ? 1 : 0;
      tally.toggles += ability.toggle ? 1 : 0;
      tally.noDiminish += ability.noDiminish ? 1 : 0;
      tally.mustBuy += ability.mustBuy ? 1 : 0;
      tally.shotRanges += ability.kind === 'LUCKY_SHOT' && ability.range !== 0 ? 1 : 0;
    }
    types.push({ name: type.name, abilities, automatic });
  }
  cases.push({ units, types });
}

write(given, cases, tally);
