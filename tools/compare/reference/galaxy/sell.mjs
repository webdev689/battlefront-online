// Selling through the reference's own `galacticsell.js` (with `abilityslots.js`'s `isHero`), on random databases read
// by its `loadGameData`: types of costs written every way, sellable always, never or by default in any case, super
// weapons, heroes named and generic and companies led by them; galaxies of planets with garrisons and structures,
// fleets in orbit and in jumps, owners given or not, and players with credits; then random steps: units located,
// asked about and sold by factions written in any case; with the galaxy after each sale.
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
const sell = await import(url('game/galacticsell.js'));
const { isHero } = await import(url('game/abilityslots.js'));

const FACTIONS = ['Empire', 'Rebel'];
const TYPES = ['Cruiser', 'Super', 'Hero', 'Agent', 'Company', 'Squad', 'Base'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const PLANETS = 3;
const unitsFile = () => `<Units>${TYPES.map(name => `<SpaceUnit Name="${name}">` +
  `${maybe('Build_Cost_Credits', ['100', '75', '1', '0', '-30', '-31', 'x', '33.9'], 0.85)}` +
  `${maybe('Is_Sellable', ['Sellable_Never', 'SELLABLE_ALWAYS', ' sellable_always ', 'Sellable_Default', ''], 0.4)}` +
  `${name === 'Super' ? maybe('CategoryMask', ['Super', 'super | Capital', 'SUPER', 'Superweapon'], 0.9) : maybe('CategoryMask', ['Capital'], 0.3)}` +
  `${name === 'Hero' ? maybe('Is_Named_Hero', ['yes', 'no'], 0.9) : ''}${name === 'Agent' ? maybe('Is_Generic_Hero', ['yes'], 0.9) : ''}` +
  `${name === 'Company' ? maybe('Company_Units', ['Man', 'Man, HeroMan', 'Missing'], 0.9) : ''}</SpaceUnit>`).join('')}` +
  `<GroundInfantry Name="Man"/><GroundInfantry Name="HeroMan">${maybe('Is_Named_Hero', ['yes'], 0.8)}</GroundInfantry><Planet Name="Moon"/></Units>`;
const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire', null]);
const unitOf = () => ({ type: random.pick(TYPES), carries: random.chance(0.2) ? random.pick(TYPES) : null, owner: random.chance(0.6) ? owner() : null, dead: random.chance(0.1) });
function galaxyOf() {
  const lists = () => Array.from({ length: random.whole(0, 3) }, unitOf);
  return {
    planets: Array.from({ length: PLANETS }, (_, index) => ({ index, owner: owner(), garrison: lists(), ground: lists(), orbital: lists() })),
    fleets: Array.from({ length: random.whole(0, 4) }, () => ({ owner: owner(), planet: random.whole(0, PLANETS - 1), leg: random.chance(0.15),
      units: Array.from({ length: random.whole(1, 3) }, unitOf) })),
    players: FACTIONS.filter(() => random.chance(0.9)).map(faction => ({ faction, credits: random.pick([0, 100, 999999, 0.1]) }))
  };
}
const liveUnit = u => ({ type: db.type(u.type), ...(u.carries ? { carries: db.type(u.carries) } : {}), ...(u.owner === null ? {} : { owner: u.owner }), dead: u.dead });
function live(held) {
  return {
    planets: held.planets.map(p => ({ index: p.index, type: db.type('Moon'), owner: p.owner, garrison: p.garrison.map(liveUnit),
      groundStructures: p.ground.map(liveUnit), orbitalStructures: p.orbital.map(liveUnit), station: null })),
    fleets: held.fleets.map(f => ({ owner: f.owner, planet: f.leg ? -1 : f.planet, leg: f.leg ? { a: f.planet, b: 0 } : null, units: f.units.map(liveUnit) })),
    players: held.players.map(p => ({ ...p })), time: 0
  };
}
// Every unit's place, as the port names it: a fleet's, or a planet's garrison, ground or orbital structures.
const places = g => [
  ...g.fleets.flatMap((f, fi) => f.units.map((u, ui) => [u, ['fleet', fi, ui]])),
  ...g.planets.flatMap((p, pi) => [['garrison', p.garrison], ['ground', p.groundStructures], ['orbital', p.orbitalStructures]]
    .flatMap(([kind, list]) => list.map((u, ui) => [u, [kind, pi, ui]])))
];
const name = t => t?.name ?? null;
const dump = g => ({ fleets: g.fleets.map(f => [f.owner ?? null, f.units.map(u => name(u.type))]),
  planets: g.planets.map(p => [p.garrison, p.groundStructures, p.orbitalStructures].map(l => l.map(u => name(u.type)))),
  credits: g.players.map(p => encode(p.credits)) });
function step(g) {
  const all = places(g);
  if (!all.length) return { op: 'none' };
  const [record, place] = random.pick(all), faction = random.pick([...FACTIONS, 'EMPIRE', ' Rebel', null]);
  const pick = random.next();
  if (pick < 0.25) {
    const at = sell.locateRecord(g, record);
    return { op: 'locate', place, answer: [at.owner ?? null, at.fleet ? g.fleets.indexOf(at.fleet) : null, at.planet] };
  }
  if (pick < 0.55) return { op: 'ask', place, faction, answer: [sell.canSell(g, record, faction), isHero(record), encode(sell.sellPrice(record))] };
  const answer = sell.sellRecord(g, record, faction);
  return { op: 'sell', place, faction, answer: encode(answer), after: JSON.parse(JSON.stringify(dump(g))) };
}

const cases = [];
const tally = { steps: 0, sold: 0, sellable: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': '<GameConstants><Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet></GameConstants>',
    'Data/XML/Factions.xml': `<Factions>${FACTIONS.map(f => `<Faction Name="${f}"/>`).join('')}</Factions>`, 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const held = galaxyOf(), g = live(held);
  const steps = Array.from({ length: random.whole(1, 10) }, () => step(g)).filter(s => s.op !== 'none');
  tally.steps += steps.length;
  tally.sold += steps.filter(s => s.op === 'sell' && s.answer !== 0).length;
  tally.sellable += steps.filter(s => s.op === 'ask' && s.answer[0]).length;
  cases.push({ texts, galaxy: held, steps });
}
write(given, cases, tally);
