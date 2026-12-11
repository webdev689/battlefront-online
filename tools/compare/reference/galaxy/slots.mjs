// The galactic ability slot a unit offers through the reference's own `abilityslots.js`, on random databases read by
// its `loadGameData`: constants listing each slot's abilities every way; heroes, companies and squadrons, carried or
// not, holding abilities of every slot's tag, named or not, styled every way, enabled or not, some to be bought on the
// black market; planets counting for victory or not, held, held politically and turning, corrupted, siphoned,
// destroyed, in the background, offering corruption or not, barring the galactic abilities, the market or sabotage;
// fleets in orbit and in jumps with superweapons to hack, at a price or not; factions allied, neutral and playable;
// players with items bought and abilities switched off or on by a story; then random steps: the slot a unit offers at a planet for an owner, for the AI and humans, with the story's
// answer on neutralizing or none. The black market's items, which the reference loads once, are the same for every
// case; an owner left out is left out, not null, as the reference keeps it.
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
const slots = await import(url('game/abilityslots.js'));
const market = await import(url('game/blackmarket.js'));
const overrides = await import(url('game/abilityoverride.js'));
// The black market's items, which the reference loads once: the same for every case.
const ITEMS = '<BlackMarketItems><Item Name="Gun"><Faction>Underworld</Faction><Ability_Names>Spy_One</Ability_Names>' +
  '<Base_Cost_Credits>100</Base_Cost_Credits></Item></BlackMarketItems>';

const FACTIONS = ['Rebel', 'Empire', 'Underworld', 'Neutral'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const TAGS = { Destroy_Planet: 'Planet_Destruction_Ability', Slice: 'Slicer_Ability', Black_Market: 'Black_Market_Ability',
  Sabotage: 'Galactic_Sabotage_Ability', System_Spy: 'System_Spy_Ability', Neutralize_Hero: 'Neutralize_Hero_Ability',
  Siphon_Credits: 'Siphon_Credits_Ability', Corrupt_Planet: 'Corruption_Ability', Remove_Corruption: 'Remove_Corruption_Ability',
  Hack_Super_Weapon: 'Hack_Super_Weapon_Ability' };
const NAMES = Object.keys(TAGS).flatMap(n => [n + '_One', n + '_Two']).concat(['Spy_One']);
const constants = () => Object.keys(TAGS).map(slot => maybe(`Activated_${slot}_Ability_Names`,
  [`${slot}_One`, `${slot.toLowerCase()}_one, ${slot}_Two`, ` ${slot}_Two `, `${slot}_One ${slot}_Two`, 'Other'], 0.85)).join('') +
  maybe('Hack_Super_Weapon_Required_Type', ['Ship'], 0.6) + maybe('Hack_Super_Weapon_Cost', ['500', '0'], 0.6);
const STYLES = ['Ground_Activated', 'ground_activated', 'Galactic_Automatic', ''];
const ability = tag => `<${tag}${random.chance(0.85) ? ` Name="${random.pick(NAMES)}"` : ''}>${maybe('Activation_Style', STYLES, 0.3)}` +
  `${maybe('Initially_Enabled', ['yes', 'no'], 0.1)}${maybe('Must_Be_Bought_On_Black_Market', ['yes'], 0.15)}` +
  `${maybe('GUI_Activated_Ability_Name', ['Spy_One'], 0.2)}${maybe('Can_Halt_Credit_Production', ['yes', 'no'], 0.7)}</${tag}>`;
const abilities = () => `<Abilities>${Object.values(TAGS).filter(() => random.chance(0.45)).map(ability).join('')}</Abilities>`;
const unitsFile = () => '<Units>' +
  `<SpaceUnit Name="Hero">${abilities()}</SpaceUnit><SpaceUnit Name="Agent">${abilities()}</SpaceUnit><SpaceUnit Name="Ship"/>` +
  `<GroundCompany Name="Team">${element('Company_Units', random.pick(['Hero, Agent', 'Agent', 'Missing', 'Ship']))}${random.chance(0.3) ? abilities() : ''}</GroundCompany>` +
  `<Squadron Name="Wing">${element('Squadron_Units', random.pick(['Agent', 'Hero, Ship']))}</Squadron>` +
  `<Planet Name="World">${maybe('Behavior', ['PLANET', 'OTHER'], 0.9)}${maybe('Corruption_1_Type', ['Racketeering', 'Bribery', 'Nothing'], 0.7)}` +
  `${maybe('Planet_Retains_Residual_Influence', ['yes', 'no'], 0.4)}</Planet></Units>`;
const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">${maybe('Allies', FACTIONS, 0.2)}` +
  `${maybe('Is_Playable', ['yes', 'no'], name === 'Neutral' ? 0.1 : 0.85)}${name === 'Neutral' ? element('Is_Neutral', 'yes') : ''}</Faction>`).join('')}</Factions>`;
const owner = () => random.pick([...FACTIONS, 'rebel', null]);
const named = () => random.pick([...FACTIONS.slice(0, 3), 'rebel', ' Empire ']);
const unit = types => ({ type: random.pick(types), owner: random.chance(0.6) ? null : owner(), dead: random.chance(0.1), carried: random.chance(0.15) });
function galaxyOf() {
  return {
    planets: [0, 1, 2].map(() => ({ owner: owner(), politicalOwner: random.chance(0.8) ? null : owner(), politicalTargetOwner: random.chance(0.85) ? null : owner(),
      background: random.chance(0.05), destroyed: random.chance(0.05), corruption: random.pick([null, -1, 2, 6, 6]), siphon: random.chance(0.15) ? owner() : null,
      abilities: random.chance(0.1), market: random.chance(0.1), sabotage: random.chance(0.1), corruptionRestricted: random.chance(0.1),
      garrison: Array.from({ length: random.whole(0, 2) }, () => unit(['Hero', 'Team', 'Agent'])) })),
    fleets: Array.from({ length: random.whole(0, 4) }, () => ({ owner: owner(), planet: random.whole(0, 2), leg: random.chance(0.1),
      units: Array.from({ length: random.whole(1, 3) }, () => unit(['Hero', 'Team', 'Wing', 'Agent', 'Ship'])) })),
    players: FACTIONS.filter(() => random.chance(0.85)).map(faction => ({ faction, credits: random.pick([0, 1000]), blackMarket: random.chance(0.3) ? ['Gun'] : [],
      overrides: Array.from({ length: random.chance(0.4) ? random.whole(1, 4) : 0 }, () => [random.pick(['Team', 'Hero', 'Agent', 'Wing', 'ship']), random.pick(NAMES), random.chance(0.6)]) })),
    sabotageOff: random.chance(0.1)
  };
}
const without = (field, value) => (value === null ? {} : { [field]: value });
function live(held) {
  const u = x => ({ ...(x.carried ? { type: db.type('Ship'), carries: db.type(x.type) } : { type: db.type(x.type) }), ...without('owner', x.owner), dead: x.dead });
  return {
    planets: held.planets.map((p, index) => ({ index, name: 'P' + index, type: db.type('World'), ...without('owner', p.owner), ...without('politicalOwner', p.politicalOwner),
      ...without('politicalTargetOwner', p.politicalTargetOwner), background: p.background, destroyed: p.destroyed, pos: [index, 0, 0],
      ...without('currentCorruption', p.corruption), ...without('creditSiphonOwner', p.siphon), abilitiesRestricted: p.abilities, marketRestricted: p.market,
      sabotageRestricted: p.sabotage, corruptionRestricted: p.corruptionRestricted, garrison: p.garrison.map(u), groundStructures: [], orbitalStructures: [] })),
    fleets: held.fleets.map(f => ({ ...without('owner', f.owner), planet: f.planet, ...(f.leg ? { leg: {} } : {}), units: f.units.map(u) })),
    players: held.players.map(p => { const player = { faction: p.faction, credits: p.credits, blackMarket: [...p.blackMarket] };
      for (const [type, name, disabled] of p.overrides) overrides.setAbilityOverride(player, type, name, disabled);
      return player; }), active: 'Rebel', sabotageOff: held.sabotageOff, time: 0
  };
}

function step(g) {
  const places = [...g.fleets.flatMap((f, fi) => f.units.map((u, ui) => ['fleet', fi, ui])), ...g.planets.flatMap((p, pi) => p.garrison.map((u, ui) => ['garrison', pi, ui]))];
  if (!places.length) return { op: 'none' };
  const place = random.pick(places);
  const record = place[0] === 'fleet' ? g.fleets[place[1]].units[place[2]] : g.planets[place[1]].garrison[place[2]];
  const p = random.whole(0, 2), who = random.chance(0.9) ? named() : owner(), side = random.pick(['ai', 'ai', 'local', 'remote']);
  const neutralize = random.pick([null, true, false]);
  const ignore = random.chance(0.1);
  if (ignore) record.checkContestedSpace = false;
  const game = { galaxy: g, me: side === 'local' ? who : 'Nobody', isHuman: () => side !== 'ai', ...(neutralize === null ? {} : { story: { canNeutralize: () => neutralize } }) };
  const slot = slots.slotFor(game, record, g.planets[p], who);
  if (ignore) delete record.checkContestedSpace;
  return { op: 'slot', place, p, owner: who, side, neutralize, ignore, answer: slot ? [slot.code, slot.text] : null, hero: slots.isHero(record) };
}

const cases = [];
const tally = { steps: 0, slotted: 0, codes: {} };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': `<GameConstants><Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet>${constants()}</GameConstants>`,
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries({ ...texts, 'Data/XML/BlackMarketItems.xml': ITEMS })) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  if (!made) await market.loadBlackMarket();
  const held = galaxyOf(), g = live(held);
  const steps = Array.from({ length: random.whole(1, 12) }, () => step(g)).filter(s => s.op !== 'none');
  tally.steps += steps.length;
  for (const s of steps) if (s.answer) { tally.slotted++; tally.codes[s.answer[0]] = (tally.codes[s.answer[0]] || 0) + 1; }
  cases.push({ texts, items: ITEMS, galaxy: JSON.parse(JSON.stringify(held, (k, x) => (typeof x === 'number' ? encode(x) : x))), steps });
}
write(given, cases, tally);
