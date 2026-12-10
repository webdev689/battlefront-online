// Production through the reference's own `galacticproduction.js` (with `invasion.js`'s `planetAllowsCompany`), on random
// databases read by its `loadGameData`: random galaxies of planets with stations, structures, garrisons, queues and
// levels seen, fleets in orbit, players with technology, locks and counts, and humans; then random steps: what may be
// built where and why not, by the AI too, costs, times, populations and counts, units and AI items queued, items
// cancelled, and production stepped with an AI that pays within a budget; and the galaxy after.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, loadChanged, options, write } from '../common.mjs';
import { FACTIONS, PLANETS, TYPES, categoriesFile, constantsFile, factionsFile, galaxyOf, unitsFile, useRandom } from './production-files.mjs';

const given = options();
const random = new Random(given.seed);
useRandom(random);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const { db, loadGameData } = await import(url('gamedata.js'));
const { onOrbit } = await import(url('game/galaxy.js'));
// `availableUnits` keeps its candidates for the page's database; each case's database is its own.
const absolute = file => [`from '${file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file.slice(2))}'`];
const [production] = await loadChanged(given, 'galaxy-production', [['public/js/game/galacticproduction.js', [
  ...['../gamedata.js', './planetabilities.js', './galaxy.js', './invasion.js', './galacticeconomy.js', './galacticfog.js',
    './planetstats.js'].map(absolute), ['if (!candidates.has(key))', 'if (true)']]]]);
const entered = [];
onOrbit((planet, owner, units) => entered.push([planet.index, owner, units.map(u => u.type.name)]));

const name = type => (type ? type.name : null);
function live(held) {
  const unit = u => ({ type: db.type(u.type), owner: u.owner ?? undefined, dead: u.dead, ...(u.carries ? { carries: db.type(u.carries) } : {}) });
  const item = (q, at) => ({ type: db.type(q.type), owner: q.owner, cost: q.cost, total: q.total, left: q.left,
    ...(q.payg ? { payg: true } : {}), ...(q.ai ? { ai: true, planet: at } : {}), ...(q.paid === null ? {} : { paid: q.paid }) });
  const g = {
    planets: held.planets.map((p, index) => {
      const planet = { type: db.type(p.type), index, name: p.type, owner: p.owner, destroyed: p.destroyed,
        station: p.station ? db.type(p.station) : null, stationOwner: p.stationOwner, spaceLevel: p.spaceLevel,
        groundStructures: p.ground.map(unit), orbitalStructures: p.orbital.map(unit), garrison: p.garrison.map(unit),
        specialProduction: p.special.slice(), production: { space: p.space.map(q => item(q, index)), ground: p.groundQueue.map(q => item(q, index)) } };
      if (p.corruption !== null) planet.currentCorruption = p.corruption;
      return planet;
    }),
    fleets: held.fleets.map(f => ({ owner: f.owner, planet: f.planet, leg: f.leg ? {} : null, units: f.units.map(unit) })),
    players: held.players.map(p => ({ faction: p.faction, credits: p.credits, tech: p.tech, maxTech: p.maxTech,
      unlockedTypes: p.unlocked.slice(), lockedTypes: p.locked.slice(), disabledTypes: p.disabled.slice(), builtCounts: { ...p.built } })),
    routes: [], active: held.active, time: 0
  };
  if (held.humans) g.humans = held.humans.slice();
  if (held.popCap) g.popCapOverride = held.popCap;
  return g;
}

const unitDump = u => [name(u.type), name(u.carries), u.owner ?? null, !!u.dead];
const itemDump = q => [name(q.type), q.owner ?? null, encode(q.cost), encode(q.total), encode(q.left), !!q.payg, !!q.ai, encode(q.paid ?? null)];
const dump = g => JSON.parse(JSON.stringify({
  planets: g.planets.map(p => [p.production.space.map(itemDump), p.production.ground.map(itemDump), p.groundStructures.map(unitDump),
    p.orbitalStructures.map(unitDump), p.garrison.map(unitDump), name(p.station), p.stationOwner ?? null, encode(p.spaceLevel ?? 0)]),
  fleets: g.fleets.map(f => [f.owner ?? null, f.planet, f.slot ?? null, f.units.map(unitDump)]),
  players: g.players.map(p => [p.faction, encode(p.credits), encode(p.tech), p.builtCounts, p.unlockedTypes, p.techUnlocked ?? []])
}));
const placeOf = (g, record) => {
  if (!record) return null;
  for (const [at, f] of g.fleets.entries()) if (f.units.includes(record)) return ['fleet', at, f.units.indexOf(record)];
  for (const [at, p] of g.planets.entries())
    for (const field of ['garrison', 'groundStructures', 'orbitalStructures'])
      if (p[field].includes(record)) return [field, at, p[field].indexOf(record)];
  // Cleared since it was placed.
  return null;
};

function step(g, held) {
  let owner;
  const pick = random.next(), planet = random.whole(0, PLANETS - 1), type = random.pick(TYPES);
  owner = random.chance(0.7) ? g.planets[planet].owner : random.chance(0.9) ? random.pick(FACTIONS) : random.pick(['empire', null]);
  if (pick < 0.2) {
    const strategic = random.chance(0.4), snap = random.chance(0.3) ? production.productionSnapshot(g, owner) : null;
    const why = production.strategicPrerequisite && strategic ? production.strategicPrerequisite(g, planet, owner, db.type(type)) : null;
    const room = random.chance(0.3) ? random.pick([0, 2, 10]) : null;
    const plain = production.aiProductionBlock(g, planet, owner, db.type(type), room, snap);
    return { op: 'why', planet, owner, type, strategic, snap: !!snap, room, answer: [why, plain, production.aiTypeBlocked(g, owner, db.type(type), null, snap)] };
  }
  if (pick < 0.3) {
    owner ??= 'Empire';
    const context = production.productionContext(g, g.planets[planet], owner);
    return { op: 'price', planet, owner, type, answer: [encode(production.productionCost(g, g.planets[planet], owner, db.type(type), context)),
      encode(production.productionTime(g, g.planets[planet], owner, db.type(type), context)), production.productionBlock(g, planet, owner ?? 'Empire', db.type(type), context)] };
  }
  if (pick < 0.37) {
    const who = owner ?? 'Empire';
    return { op: 'population', owner: who, type, answer: [encode(production.populationCap(g, who)), encode(production.populationUsed(g, who)),
      encode(production.currentCount(g, who, db.type(type))), production.ownedTypes(g, who).map(name)] };
  }
  if (pick < 0.42) {
    const who = owner ?? 'Empire', kind = random.pick(['space', 'ground']);
    return { op: 'available', planet, owner: who, kind, answer: production.availableUnits(g, planet, who, kind).map(name) };
  }
  if (pick < 0.6) {
    // Often a type the planet's owner may build there.
    const who = random.chance(0.6) ? g.planets[planet].owner ?? 'Empire' : owner ?? 'Empire';
    const offered = production.availableUnits(g, planet, who, random.pick(['space', 'ground'])).map(name);
    const chosen = offered.length && random.chance(0.6) ? random.pick(offered) : type;
    return { op: 'queue', planet, owner: who, type: chosen, answer: production.queueUnit(g, planet, who, db.type(chosen)) };
  }
  if (pick < 0.68) {
    const who = owner ?? 'Empire', multiplier = random.pick([1, 0.5, 2]);
    const q = production.queueAIProduction(g, planet, who, db.type(type), multiplier === 1 && random.chance(0.5) ? null : { build: { galactic: multiplier } });
    return { op: 'ai', planet, owner: who, type, multiplier, answer: q ? [q.left, g.planets[planet].production.space.includes(q) ? 'space' : 'ground'] : null };
  }
  if (pick < 0.71) {
    // A ground structure razed, or a station lost, so a planet's levels fall.
    const p = g.planets[planet];
    const station = random.chance(0.5) ? null : random.pick(FACTIONS);
    if (station === null) p.groundStructures.pop();
    else p.stationOwner = station;
    return { op: 'raze', planet, station };
  }
  if (pick < 0.74) {
    const p = g.planets[planet], kind = random.pick(['space', 'ground']), list = p.production[kind];
    if (!list.length) return { op: 'none' };
    const at = random.whole(0, list.length - 1), who = random.chance(0.8) ? list[at].owner ?? 'Empire' : 'Rebel';
    return { op: 'cancel', planet, owner: who, kind, at, answer: production.cancelProduction(g, planet, who, list[at]) };
  }
  const seconds = random.pick([1, 5, 10, 30, 100, 0.3]), battle = random.chance(0.2) ? planet : -1, calls = [];
  let budget = held.budget;
  const ai = random.chance(0.8) ? {
    pay: (q, amount) => { const ok = amount <= budget; calls.push(['pay', name(q.type), encode(amount), ok]); if (ok) budget -= amount; return ok; },
    failed: q => calls.push(['failed', name(q.type)]),
    complete: (q, record) => calls.push(['complete', name(q.type), placeOf(g, record)])
  } : null;
  entered.length = 0;
  const done = production.stepProduction(g, seconds, ai, i => i === battle);
  return { op: 'step', seconds, battle, withAi: !!ai, budget: held.budget, answer: [done.map(c => [c.planet, name(c.type), c.owner ?? null, placeOf(g, c.record),
    c.tech === undefined ? 'none' : encode(c.tech ?? 'null')]), (done.interrupted || []).map(x => [x.planet.index, x.owner ?? null, name(x.type)]), calls, entered.slice()] };
}

const cases = [];
const tally = { steps: 0, queued: 0, built: 0, refused: 0, interrupted: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionsFile(),
    'Data/XML/Units.xml': unitsFile(),
    'Data/XML/Enum/GameObjectCategoryType.xml': categoriesFile()
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const held = galaxyOf();
  const g = live(held);
  const steps = Array.from({ length: random.whole(1, 12) }, () => step(g, held));
  tally.steps += steps.length;
  tally.queued += steps.filter(s => s.op === 'queue' && s.answer === null).length;
  tally.refused += steps.filter(s => s.op === 'queue' && s.answer !== null).length;
  tally.built += steps.filter(s => s.op === 'step').reduce((sum, s) => sum + s.answer[0].length, 0);
  tally.interrupted += steps.filter(s => s.op === 'step').reduce((sum, s) => sum + s.answer[1].length, 0);
  cases.push({ texts, galaxy: held, steps, end: dump(g) });
}

write(given, cases, tally);
