// The black market through the reference's own `blackmarket.js` (a fresh copy of it for each case, as it keeps its
// items once loaded; its random stream seeded for each case), on random databases read by its `loadGameData` and random
// `BlackMarketItems.xml` files, some missing: items of every faction with tech levels, costs, multipliers, abilities and
// tutorial values written every way; abilities that must be bought or not, named by their GUI name or their own, with
// price modifiers and respawn times by tech level; planets with market modifiers and technology price cuts, corrupted by the black market or not,
// held politically, of playable factions or not; players with tech levels, adjustments, tutorials, credits and items
// bought, human and AI; then random steps: locks, prices, offers, respawns, the AI's picks, checks, the market used by
// the AI and humans, and purchases completed; with the galaxy after each.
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
const { seedSim, simRandomState } = await import(url('game/simrandom.js'));

const FACTIONS = ['Rebel', 'Empire', 'Underworld'];
const ABILITIES = ['Buy_A', 'Buy_B', 'Buy_C'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const itemsFile = () => `<BlackMarketItems>${Array.from({ length: random.whole(0, 5) }, (_, i) =>
  `<Item${random.chance(0.9) ? ` Name="Item${i}"` : ''}>${maybe('Faction', [...FACTIONS, 'rebel', ' Empire '], 0.95)}` +
  `${maybe('Tech_Level', ['1', '2', '3', '5', 'x'], 0.7)}${maybe('Ability_Names', ['Buy_A', 'buy_b, Buy_C', 'Buy_C Other', 'Missing'], 0.8)}` +
  `${maybe('Base_Cost_Credits', ['100', '250.5', '0', '-50', 'x'], 0.8)}${maybe('Uncommon_Price_Multiplier', ['2', '1.5', '0.5'], 0.5)}` +
  `${maybe('Icon_Name', ['i_item.tga'], 0.5)}${maybe('Localized_Name', ['TEXT_ITEM'], 0.5)}${maybe('Localized_Description', ['TEXT_DESC'], 0.3)}` +
  `${maybe('Used_By_Units', ['Ship, Hero', 'Hero'], 0.4)}${maybe('Tutorial_Tech_Level', ['1', '4'], 0.3)}${maybe('Tutorial_Base_Cost_Credits', ['10', '0'], 0.3)}` +
  '</Item>').join('')}</BlackMarketItems>`;
const YES = ['yes', 'Yes', 'TRUE', '1', 'no', ' yes '];
const ability = (tag, name) => `<${tag}${random.chance(0.6) ? ` Name="${name}"` : ''}>${maybe('Must_Be_Bought_On_Black_Market', YES, 0.7)}` +
  `${maybe('GUI_Activated_Ability_Name', [...ABILITIES, 'buy_a', 'Other'], 0.6)}${maybe('Price_Modifier', ['1', '1.5', '0.5', 'x'], 0.5)}` +
  `${maybe('Min_Respawn_Times', ['10, 20, 30, 40, 50', '10 20', 'x, 5', '5'], 0.8)}${maybe('Max_Respawn_Times', ['20, 30, 40, 50, 60', '15', 'x'], 0.6)}</${tag}>`;
const unitsFile = () => `<Units><SpaceUnit Name="Buyer"><Abilities>${ability('Black_Market_Ability', random.pick(ABILITIES))}` +
  `${ability('Other_Ability', random.pick(ABILITIES))}</Abilities></SpaceUnit>` +
  `<Planet Name="Moon">${maybe('Planet_Black_Market_Modifier', ['50', '-20', '0', 'x'], 0.6)}` +
  `${random.chance(0.4) ? `<Abilities><Reduce_Technology_Price_Ability>${maybe('Price_Reduction_Percentage', ['0.25', '0.5', '2'], 0.9)}</Reduce_Technology_Price_Ability></Abilities>` : ''}</Planet></Units>`;
const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">${maybe('Allies', FACTIONS, 0.2)}` +
  `${maybe('Is_Playable', ['yes', 'no'], 0.85)}${maybe('Displayed_Tech_Level_Adjustment', ['1', '0', '-1'], 0.3)}</Faction>`).join('')}</Factions>`;
const owner = () => random.pick([...FACTIONS, 'rebel', ' Underworld ', null]);
function galaxyOf() {
  return {
    planets: [0, 1, 2].map(index => ({ index, owner: owner(), politicalOwner: random.chance(0.8) ? null : owner(),
      corruption: random.pick([null, -1, 6, 6, 6, 2]) })),
    players: FACTIONS.filter(() => random.chance(0.85)).map(faction => ({ faction, credits: random.pick([0, 50, 300, 1000, 100000]),
      tech: random.pick([1, 2, 3, 4, 5, 0, 2.5]), tutorial: random.chance(0.15), blackMarket: random.chance(0.3) ? [random.pick(['Item0', 'item1'])] : [] })),
    humans: random.chance(0.4) ? FACTIONS.filter(() => random.chance(0.5)).map(f => f.toUpperCase()) : null,
    seed: random.whole(0, 2 ** 32 - 1), missing: random.chance(0.05)
  };
}
const without = (field, value) => (value === null ? {} : { [field]: value });
function live(held) {
  return {
    planets: held.planets.map(p => ({ index: p.index, type: db.type('Moon'), ...without('owner', p.owner), ...without('politicalOwner', p.politicalOwner),
      ...without('currentCorruption', p.corruption), pos: [p.index, 0, 0], garrison: [], groundStructures: [], orbitalStructures: [] })),
    fleets: [], players: held.players.map(p => ({ ...p, blackMarket: [...p.blackMarket] })), ...(held.humans ? { humans: held.humans } : {}), time: 0
  };
}
const dump = g => JSON.parse(JSON.stringify({ players: g.players.map(p => [encode(p.credits), p.blackMarket || []]),
  killed: g.planets.map(p => (p.killedHeroes || []).map(e => [e.type, e.owner ?? null, encode(e.dueFrame)])), random: simRandomState() }));
const abilities = () => db.type('Buyer').sub('Abilities').flatMap(n => n.children);
const rowOut = (items, r) => [items.indexOf(r.item), encode(r.price), r.bought];

function step(g, market, items) {
  const pick = random.next(), p = random.whole(0, 2), pl = g.planets[p], at = random.whole(0, 1), ab = abilities()[at];
  const playerAt = g.players.length ? random.whole(0, g.players.length - 1) : -1, player = g.players[playerAt];
  const who = player && random.chance(0.85) ? player.faction : owner();
  if (pick < 0.1) return { op: 'locked', owner: who, at, answer: market.galacticAbilityLocked(g, who, ab) };
  if (pick < 0.25) {
    if (!items.length) return { op: 'none' };
    const item = random.whole(0, items.length - 1), useAbility = random.chance(0.7), buyer = player && random.chance(0.8) ? playerAt : -1;
    return { op: 'price', item, p, at: useAbility ? at : -1, buyer, answer: encode(market.itemPrice(g, items[item], pl, useAbility ? ab : null, buyer >= 0 ? g.players[buyer] : null)) };
  }
  if (!player) return { op: 'none' };
  if (pick < 0.35) return { op: 'offers', player: playerAt, p, at, answer: market.offers(g, player, pl, ab).map(r => rowOut(items, r)) };
  if (pick < 0.45) return { op: 'respawn', player: playerAt, at, answer: encode(market.rollRespawn(g, player, ab)), after: dump(g) };
  if (pick < 0.55) {
    const rows = market.offers(g, player, pl, ab), credits = random.pick([0, 100, 500, 100000]), chosen = market.aiChoice(rows, credits);
    return { op: 'choice', player: playerAt, p, at, credits, answer: chosen ? rowOut(items, chosen) : null, after: dump(g) };
  }
  const actor = { type: db.type('Buyer'), owner: who, dead: random.chance(0.05) };
  if (pick < 0.65) return { op: 'can', owner: who, p, answer: market.canBlackMarket({ galaxy: g }, actor, pl) };
  if (pick < 0.9) {
    const side = random.pick(['ai', 'ai', 'local', 'remote']);
    const game = { galaxy: g, me: side === 'local' ? who : 'Nobody', isHuman: () => side !== 'ai', panelOffers: new Map() };
    const answer = market.activateBlackMarket(game, actor, pl, ab);
    const offer = game.panelOffers.get(actor);
    return { op: 'activate', owner: who, dead: actor.dead, p, at, side, answer,
      offered: offer ? [offer.rows.map(r => rowOut(items, r)), encode(offer.respawn)] : null, after: dump(g) };
  }
  const rows = market.offers(g, player, pl, ab);
  if (!rows.length) return { op: 'none' };
  const row = random.pick(rows), respawn = random.pick([0, 20, 45.5]);
  return { op: 'complete', owner: who, dead: actor.dead, p, at, row: rowOut(items, row), respawn,
    answer: market.completePurchase({ galaxy: g }, actor, pl, row, respawn), after: dump(g) };
}

const cases = [];
const tally = { steps: 0, items: 0, bought: 0, offered: 0, locked: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const held = galaxyOf();
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': `<GameConstants><Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet>${maybe('Default_Hero_Respawn_Time', ['30'], 0.5)}</GameConstants>`,
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile(), ...(held.missing ? {} : { 'Data/XML/BlackMarketItems.xml': itemsFile() }) };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const market = await import(url('game/blackmarket.js') + `?case=${given.seed}-${made}`);
  const items = await market.loadBlackMarket();
  const g = live(held);
  seedSim(held.seed);
  const first = JSON.parse(JSON.stringify(items, (k, v) => (typeof v === 'number' ? encode(v) : v)));
  const steps = Array.from({ length: random.whole(1, 10) }, () => step(g, market, items)).filter(s => s.op !== 'none');
  tally.steps += steps.length;
  tally.items += items.length;
  tally.bought += steps.filter(s => (s.op === 'activate' || s.op === 'complete') && s.answer).length;
  tally.offered += steps.filter(s => s.offered).length;
  tally.locked += steps.filter(s => s.op === 'locked' && s.answer).length;
  cases.push({ texts, galaxy: JSON.parse(JSON.stringify(held, (k, x) => (typeof x === 'number' ? encode(x) : x))), items: first, steps });
}
write(given, cases, tally);
