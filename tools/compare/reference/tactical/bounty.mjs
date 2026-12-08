// Bounties through the reference's own `bounty.js`, on databases read by its `loadGameData`: what killing each type
// is worth (`bountyValue`) by its overrides and its categories' worth, categories sharing bits; and random runs of a
// `BountyBook`: bounty abilities added for owners and their allies, from sources given again, in stacking categories
// written every way and in runs of several against one faction, then each player's share against factions named in
// any case, and what kills pay; and `roundAway`.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, encodeAll, options, write } from '../common.mjs';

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
const { BountyBook, bountyValue, roundAway } = await load('game/bounty.js');

const CATEGORIES = ['Fighter', 'Bomber', 'Corvette', 'Frigate', 'Capital', 'SpaceStructure', 'Transport', 'Hero'];
const FACTIONS = ['Empire', 'Rebel', 'Empire', 'Rebel', 'Underworld', 'Pirates', 'Hutts'];
const ASKED = ['Empire', 'empire', ' EMPIRE ', 'Rebel', 'rebel\t', 'Underworld', 'Pirates', 'Hutts', '', 'Empire,Rebel'];
const SOURCES = ['UPGRADE_A', 'UPGRADE_B', 'UPGRADE_C', 'Upgrade_A', ''];
const WORDS = ['yes', 'Yes', 'YES', 'true', 'TRUE', '1', 'no', 'false', '0', '', 'yess', '01'];
const SPACES = [' ', ' ', '\t', '\n', '\r', ' '];
const ODD = ['0', '-0', '+0', '0.0', '1e3', '2.5E-1', '.5', '5.', '+7', '1e400', '-1e400', 'Infinity', '-Infinity',
  'NaN', '', 'abc', '12abc', '0x1A', '1,5', '- 3', '1e', ' ', '½', '1e308'];
const WHOLES = ['1', '2', '3', ' 3x', '-0', '0', '', 'abc', '1e3', '2.9', '-2', '+2', '99999999999999999999',
  '100000000000000000000', '9007199254740993', '9007199254740992', '9'.repeat(320), '0'.repeat(30) + '7'];

const spaces = () => (random.chance(0.8) ? '' : random.pick(SPACES));
const spaced = text => spaces() + text + spaces();
const lower = text => text.replace(/[A-Z]/g, letter => letter.toLowerCase());
const upper = text => text.replace(/[a-z]/g, letter => letter.toUpperCase());
const cased = text => random.pick([text, text, lower(text), upper(text)]);
const numberText = () =>
  random.pick([
    () => String(random.whole(-50, 500)),
    () => String(random.number(-1, 2)),
    () => random.number(-100, 1000).toFixed(random.whole(0, 3)),
    () => random.pick(ODD)
  ])();
const field = (tag, text) => `<${tag}>${spaced(text)}</${tag}>`;
const some = (chance, tag, text) => (random.chance(chance) ? field(tag, text()) + (random.chance(0.05) ? field(tag, text()) : '') : '');

// Categories with masks, some sharing bits, some written in hexadecimal and some not numbers.
function enumFile() {
  let inner = '';
  for (const name of CATEGORIES) {
    if (random.chance(0.1)) continue;
    const mask = random.pick([1, 2, 4, 8, 16, 3, 6, 12, 24, 5]) * random.pick([1, 1, 32]);
    inner += `<${name}>${random.pick([String(mask), String(mask), '0x' + mask.toString(16), 'x', ''])}</${name}>`;
  }
  return `<GameObjectCategoryType>${inner}</GameObjectCategoryType>`;
}

function worthRow() {
  const category = cased(random.pick([...CATEGORIES, 'Unknown']));
  return random.pick([
    () => `${category}, ${numberText()}`,
    () => `${category},${numberText()},${numberText()}`,
    () => category,
    () => `, ${numberText()}`,
    () => `${category} , ${random.whole(0, 400)}`
  ])();
}

function constantsFile() {
  let inner = '';
  for (const tag of ['Default_Bounty_By_Category_SP', 'Default_Bounty_By_Category_MP'])
    for (let count = random.pick([0, 1, 1, 2, 3, 4]); count > 0; count--) inner += field(tag, worthRow());
  return `<GameConstants>${inner}</GameConstants>`;
}

let marks = 0;
function bountyAbility() {
  let inner = some(0.85, 'Bounty_Percentage_Amount', () => (random.chance(0.6) ? String(random.pick([0.1, 0.25, 0.5, 1, 0.05, 0.3])) : numberText()));
  inner += some(0.85, 'Stacking_Category', () => (random.chance(0.5) ? String(random.whole(1, 5)) : random.pick(WHOLES)));
  const names = () => Array.from({ length: random.whole(0, 3) }, () => cased(random.pick(FACTIONS)));
  inner += some(0.9, 'Target_Faction_Names', () => names().join(random.pick([', ', ',', ' ', '\t', ' , ', '|'])));
  inner += some(0.5, 'Apply_To_All_Allies', () => random.pick(WORDS));
  return `<${random.pick(['Bounty_On_Faction_Ability', 'bounty_on_faction_ability'])} Mark="b${marks++}">${inner}</Bounty_On_Faction_Ability>`;
}

// An upgrade of bounties against one faction in several categories, so a share sums them in the order they came.
function stackedUpgrade(stacked) {
  const faction = random.pick(['Empire', 'Rebel']);
  let block = '';
  for (let count = random.whole(3, 6); count > 0; count--) {
    stacked.push({ holder: 'Stacked', mark: `b${marks}` });
    const share = field('Bounty_Percentage_Amount', String(random.number(0, 1)));
    const category = field('Stacking_Category', String(random.whole(1, 6)));
    block += `<Bounty_On_Faction_Ability Mark="b${marks++}">${share}${category}${field('Target_Faction_Names', cased(faction))}</Bounty_On_Faction_Ability>`;
  }
  return `<Upgrade Name="Stacked"><Abilities SubObjectList="Yes">${block}</Abilities></Upgrade>`;
}

// Units with categories and overrides, some variants of others; upgrades holding bounty abilities.
function unitFile() {
  const units = Array.from({ length: random.whole(1, 5) }, (_, index) => `Unit${index}`);
  const upgrades = Array.from({ length: random.whole(1, 3) }, (_, index) => `Upgrade${index}`);
  let text = '';
  for (const unit of units) {
    let inner = some(0.3, 'Variant_Of_Existing_Type', () => random.pick(units));
    const categories = () => Array.from({ length: random.whole(1, 3) }, () => cased(random.pick([...CATEGORIES, 'Unknown'])));
    inner += some(0.8, 'CategoryMask', () => categories().join(random.pick([' | ', '|', ', ', ' '])));
    for (const tag of ['Override_Bounty_SP', 'Override_Bounty_MP']) inner += some(0.3, tag, numberText);
    text += `<SpaceUnit Name="${unit}">${inner}</SpaceUnit>`;
  }
  const abilities = [];
  for (const upgrade of upgrades) {
    let inner = some(0.2, 'Variant_Of_Existing_Type', () => random.pick(upgrades));
    for (let count = random.pick([0, 1, 2, 2, 3]); count > 0; count--) {
      let block = '';
      for (let each = random.whole(1, 4); each > 0; each--) {
        const first = marks;
        block += random.chance(0.85) ? bountyAbility() : '<Income_Stream_Mod_Ability Name="x"><Income_Multiplier>2</Income_Multiplier></Income_Stream_Mod_Ability>';
        if (marks > first) abilities.push({ holder: upgrade, mark: `b${first}` });
      }
      inner += `<Abilities SubObjectList="Yes">${block}</Abilities>`;
    }
    text += `<Upgrade Name="${upgrade}">${inner}</Upgrade>`;
  }
  const stacked = [];
  if (random.chance(0.5)) text += stackedUpgrade(stacked);
  return { text: `<Units>${text}</Units>`, units, abilities: [...abilities, ...stacked], stacked };
}

const bytes = text => Uint8Array.from(text, character => character.charCodeAt(0)).buffer;
const abilityNode = (holder, mark) =>
  db.type(holder) && db.type(holder).sub('Abilities').flatMap(block => block.children).find(node => node.attrs.Mark === mark);
const ROUNDED = [0, -0, 0.5, -0.5, 1.5, -1.5, 2.5, 0.49999999999999994, -0.49999999999999994, 4503599627370495.5,
  4503599627370497, 1e300, -1e300, Infinity, -Infinity, NaN, 1e-300];

const cases = [];
const tally = { types: 0, worthy: 0, adds: 0, allies: 0, shares: 0, paid: 0, payouts: 0, offAsked: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const unitsFile = unitFile();
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Enum/GameObjectCategoryType.xml': enumFile(),
    'Data/XML/Units.xml': unitsFile.text
  };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), bytes(text));
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions, db.sfx, db.music]) table.clear();
  await loadGameData();
  const worths = [];
  for (const unit of unitsFile.units) {
    const type = db.type(unit);
    const both = [bountyValue(type, false), bountyValue(type, true)];
    tally.types++;
    tally.worthy += both.filter(value => value > 0).length;
    worths.push({ name: unit, worth: encodeAll(both) });
  }
  const players = Array.from({ length: random.whole(1, 6) }, (_, index) => ({ index, team: random.whole(0, 2) }));
  const book = new BountyBook();
  const allied = (one, other) => one.team === other.team;
  const events = [];
  for (let count = random.whole(1, 25); count > 0; count--) {
    const kind = random.pick(['add', 'add', 'add', 'add', 'ask', 'pay', 'pay', 'pay', 'pay', 'switch']);
    if (kind === 'add' && unitsFile.abilities.length) {
      const { holder, mark } = random.pick(unitsFile.stacked.length && random.chance(0.5) ? unitsFile.stacked : unitsFile.abilities);
      const node = abilityNode(holder, mark);
      if (!node) continue;
      const owner = random.chance(0.5) ? players[0] : random.pick(players);
      const allies = random.pick([
        () => players.filter(player => player.team === owner.team),
        () => players.filter(player => player.team === owner.team),
        () => [],
        () => Array.from({ length: random.whole(1, 4) }, () => random.pick(players))
      ])();
      const source = random.pick(SOURCES);
      book.add(owner, node, source, allies);
      tally.adds++;
      tally.allies += allies.length;
      events.push({ kind, holder, mark, owner: owner.index, allies: allies.map(player => player.index), source });
    } else if (kind === 'ask') {
      const shares = players.map(player => ASKED.map(faction => encode(book.percent(player, faction))));
      tally.shares += shares.flat().filter(share => share !== 0).length;
      events.push({ kind, shares });
    } else if (kind === 'pay') {
      const killer = random.chance(0.85) ? random.pick(players) : random.pick([null, undefined]);
      const faction = random.chance(0.7) ? random.pick(ASKED.slice(0, 5)) : random.pick(ASKED);
      const odd = [0, -0, -1, NaN, Infinity, 0.4, 2.5, 1e300, 100, 350, 1, 75, 200, 1000, 0.01];
      const worth = random.chance(0.4) ? random.pick(worths).worth[random.whole(0, 1)] : random.pick(odd);
      const value = typeof worth === 'string' ? (worth === '-0' ? -0 : Number(worth)) : worth;
      const paid = book.payouts(players, killer, faction, value, allied);
      tally.payouts++;
      tally.paid += paid.length;
      events.push({ kind, killer: killer ? killer.index : null, faction, worth: encode(value), paid: paid.map(([player, amount]) => [player.index, encode(amount)]) });
    } else if (kind === 'switch') {
      book.enabled = random.chance(0.6);
      tally.offAsked += book.enabled ? 0 : 1;
      events.push({ kind, enabled: book.enabled });
    }
  }
  const numbers = Array.from({ length: 8 }, () => (random.chance(0.4) ? random.pick(ROUNDED) : random.number(-1e6, 1e6) * random.pick([1, 1e-6, 1e12])));
  cases.push({
    files: texts,
    asked: ASKED,
    worths,
    teams: players.map(player => player.team),
    events,
    rounded: numbers.map(number => [encode(number), encode(roundAway(number))])
  });
}

write(given, cases, tally);
