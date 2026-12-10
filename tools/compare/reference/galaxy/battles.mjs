// The galaxy's battles found through the reference's own `galacticbattles.js` (`GalacticBattles` on a stand-in game
// whose auto-resolved fight is the defender's retreat, and whose battles waiting for a player begin or not as the case
// says), on random databases read by its `loadGameData`: random galaxies of planets with stations of levels, fleets of
// enemies, allies and the cloaked, raiding or not, and companies; then random steps: fleets arriving, the battles
// stepped paused, busy, under way or not, battles engaged by ids and records, records found, retreats, and states
// saved and taken up; and the battles' and fleets' state after each.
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
const { GalacticBattles, battleHostile } = await import(url('game/galacticbattles.js'));
const { setDiplomacy } = await import(url('game/galacticrelation.js'));
const { overrideState } = await import(url('game/abilityoverride.js'));

const FACTIONS = ['Empire', 'Rebel', 'Hutts', 'Pirates'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const PLANETS = 5;
const UNITS = ['Cruiser', 'Cloaked', 'Transport'];

const unitsFile = () => `<Units><SpaceUnit Name="Cruiser"><Hyperspace>yes</Hyperspace></SpaceUnit>` +
  `<SpaceUnit Name="Cloaked"><Hyperspace>yes</Hyperspace><Abilities><Galactic_Stealth_Ability/></Abilities></SpaceUnit>` +
  `<SpaceUnit Name="Transport">${maybe('Hyperspace', ['yes'], 0.8)}</SpaceUnit>` +
  `<GroundCompany Name="Troopers"><Behavior>DUMMY_GROUND_COMPANY</Behavior><Company_Transport_Unit>Transport</Company_Transport_Unit></GroundCompany>` +
  `<SpaceUnit Name="Station"/><Planet Name="Moon">${maybe('Planet_Restricted_Unit_Types', ['Troopers'], 0.15)}</Planet></Units>`;
const factionsFile = () => `<Factions>${FACTIONS.map(name => `<Faction Name="${name}">` +
  `${maybe('Enemies', ['Empire, Rebel, Hutts, Pirates', 'Empire, Rebel, Hutts, Pirates', 'rebel, empire', 'Empire', 'Hutts, Pirates'], 0.95)}${maybe('Allies', FACTIONS, 0.2)}` +
  `${maybe('Is_Neutral', ['yes'], 0.05)}</Faction>`).join('')}</Factions>`;

const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire', null]);
const unitOf = () => {
  const type = random.pick(UNITS);
  return { type, carries: type === 'Transport' && random.chance(0.7) ? 'Troopers' : null, raiding: random.chance(0.15), dead: random.chance(0.05) };
};
function galaxyOf() {
  const planets = Array.from({ length: PLANETS }, (_, index) => ({ index, owner: random.chance(0.85) ? random.pick(FACTIONS) : owner(),
    station: random.chance(0.5), stationOwner: random.chance(0.6) ? null : owner(), spaceLevel: random.pick([0, 1, 2, NaN]),
    garrison: random.chance(0.5) ? [random.pick(FACTIONS)] : [] }));
  const links = Array.from({ length: PLANETS }, () => []);
  for (let a = 0; a < PLANETS; a++) for (let b = a + 1; b < PLANETS; b++) if (random.chance(0.5)) {
    links[a].push({ to: b, route: null, cost: 20 });
    links[b].push({ to: a, route: null, cost: 20 });
  }
  const fleets = Array.from({ length: random.whole(2, 9) }, () => ({ owner: random.chance(0.9) ? random.pick(FACTIONS) : owner(),
    planet: random.whole(0, 2), leg: random.chance(0.1), units: Array.from({ length: random.whole(0, 3) }, unitOf) }));
  return { planets, links, fleets, humans: FACTIONS.filter(() => random.chance(0.3)) };
}

function live(held) {
  return {
    planets: held.planets.map(p => ({ index: p.index, type: db.type('Moon'), pos: [p.index * 20, (p.index % 2) * 7, 0], owner: p.owner,
      station: p.station ? db.type('Station') : null, stationOwner: p.stationOwner, spaceLevel: p.spaceLevel,
      garrison: p.garrison.map(o => ({ type: db.type('Troopers'), owner: o })), groundStructures: [], orbitalStructures: [] })),
    links: held.links.map(list => list.map(l => ({ ...l }))), routes: [],
    fleets: held.fleets.map(f => ({ owner: f.owner, planet: f.leg ? -1 : f.planet, pos: null, path: [], dest: -1,
      leg: f.leg ? { a: f.planet, b: (f.planet + 1) % PLANETS, from: [0, 0, 0], to: [1, 0, 0], dir: [1, 0, 0], speed: 1, t: 0 } : null,
      units: f.units.map(u => ({ type: db.type(u.type), ...(u.carries ? { carries: db.type(u.carries) } : {}), ...(u.raiding ? { raiding: true } : {}), dead: u.dead })) })),
    players: [], time: 0
  };
}

let calls = [];
const gidOf = (g, u) => {
  const fi = g.fleets.findIndex(f => f.units.includes(u));
  return fi >= 0 ? fi + ':' + g.fleets[fi].units.indexOf(u) : null;
};
const dump = (g, battles) => ({ dirty: [...battles.dirty], attackers: [...battles.attackers].map(([p, l]) => [p, l.map(o => o ?? null)]),
  resume: battles.resume ? [battles.resume.p, battles.resume.attacker ?? null, battles.resume.defender ?? null, battles.resume.mode, !!battles.resume.raid, battles.resume.ids ?? []] : null,
  fleets: g.fleets.map(f => [f.planet, f.leg ? [f.leg.a, f.leg.b] : null, f.dest, f.path.slice(), f.units.map(u => !!u.raiding)]) });

function step(g, battles, game) {
  const pick = random.next(), p = random.whole(0, PLANETS - 1);
  calls = [];
  const done = (op, extra, answer = null) => ({ op, ...extra, answer, calls, after: JSON.parse(JSON.stringify(dump(g, battles))) });
  if (pick < 0.2 && g.fleets.length) {
    const f = random.whole(0, g.fleets.length - 1);
    battles.arrive(g.fleets[f], p);
    return done('arrive', { f, p });
  }
  if (pick < 0.6) {
    Object.assign(game, { paused: random.chance(0.05), battle: random.chance(0.05), busy: random.chance(0.15) });
    const pending = random.chance(0.85), answers = Array.from({ length: 4 }, () => random.chance(0.5));
    game.pendingBattle = pending ? { begin: () => answers[Math.min(3, calls.length)] } : null;
    const begin = game.pendingBattle?.begin;
    if (begin) game.pendingBattle.begin = r => {
      const answer = begin();
      const o = r.options || {};
      calls.push(['begin', r.p, r.attacker ?? null, r.defender ?? null, r.mode, !!o.raid, (o.leads || null) && o.leads.map(u => gidOf(g, u)),
        (o.records || null) && o.records.map(u => gidOf(g, u)), o.invasionIds ?? null, answer]);
      return answer;
    };
    battles.update();
    return done('update', { paused: game.paused, battle: game.battle, busy: game.busy, pending, answers });
  }
  if (pick < 0.7) {
    const attacker = owner(), defender = owner(), land = random.chance(0.6);
    const units = g.fleets.flatMap(f => f.units);
    const ids = units.map(u => gidOf(g, u)).filter(() => random.chance(0.4)).concat(random.chance(0.2) ? ['9:0', 'x:1', '0'] : []);
    const byIds = random.chance(0.5);
    const records = byIds ? null : units.filter(() => random.chance(0.4));
    Object.assign(game, { busy: random.chance(0.1) });
    const answer = random.chance(0.7);
    game.pendingBattle = random.chance(0.9) ? { begin: r => {
      const o = r.options || {};
      calls.push(['begin', r.p, r.attacker ?? null, r.defender ?? null, r.mode, !!o.raid, (o.leads || null) && o.leads.map(u => gidOf(g, u)),
        (o.records || null) && o.records.map(u => gidOf(g, u)), o.invasionIds ?? null, answer]);
      return answer;
    } } : null;
    const raid = random.chance(0.2);
    const out = battles.engage(p, attacker, defender, land ? 'land' : 'space', { ...(byIds ? { invasionIds: ids } : { records }), ...(raid ? { raid: true } : {}) });
    return done('engage', { p, attacker, defender, land, raid, ids: byIds ? ids : null, records: byIds ? null : records.map(u => gidOf(g, u)),
      busy: game.busy, pending: !!game.pendingBattle, begun: answer }, out);
  }
  if (pick < 0.78) {
    const ids = g.fleets.flatMap((f, fi) => f.units.map((_, ui) => fi + ':' + ui)).filter(() => random.chance(0.5)).concat(random.chance(0.3) ? ['7:7', ' 0:0', '0:x'] : []);
    return { op: 'records', ids, answer: battles.landRecords(ids).map(u => gidOf(g, u)) };
  }
  if (pick < 0.86) {
    const who = owner();
    battles.retreat(p, who);
    return done('retreat', { p, owner: who });
  }
  if (pick < 0.92) {
    const a = owner(), b = owner();
    return { op: 'hostile', a, b, answer: battleHostile(a, b) };
  }
  const attackers = Array.from({ length: random.whole(0, 3) }, () => [random.whole(0, PLANETS - 1), Array.from({ length: random.whole(0, 2) }, owner)]);
  const request = random.chance(0.5) ? { p: random.whole(0, PLANETS), attacker: owner(), defender: owner(), mode: random.pick(['space', 'land']),
    ...(random.chance(0.3) ? { raid: true } : {}), ...(random.chance(0.4) ? { ids: ['0:0', '1:0'] } : {}) } : null;
  battles.restore({ attackers, request });
  game.net = true;
  const snapshot = battles.snapshot().attackers.map(([q, l]) => [q, l.map(o => o ?? null)]);
  return done('restore', { attackers, request }, snapshot);
}

const cases = [];
const tally = { steps: 0, fights: 0, begun: 0, retreats: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': '<GameConstants/>',
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  setDiplomacy(null);
  overrideState.any = false;
  const held = galaxyOf(), g = live(held);
  const humans = new Set(held.humans.map(f => f.toUpperCase()));
  const game = { galaxy: g, isHuman: f => humans.has(String(f || '').toUpperCase()), ai: { plans: {}, invalidate() {} }, story: null };
  const battles = new GalacticBattles(game);
  battles.space = (p, attacker, defender) => {
    calls.push(['space', p, attacker ?? null, defender ?? null]);
    battles.retreat(p, defender);
  };
  const steps = Array.from({ length: random.whole(1, 10) }, () => step(g, battles, game));
  tally.steps += steps.length;
  tally.fights += steps.flatMap(s => s.calls || []).filter(c => c[0] === 'space').length;
  tally.begun += steps.flatMap(s => s.calls || []).filter(c => c[0] === 'begin' && c[9]).length;
  tally.retreats += steps.filter(s => s.op === 'retreat' && s.after.fleets.some(f => f[1])).length;
  cases.push({ texts, galaxy: JSON.parse(JSON.stringify(held, (k, v) => (typeof v === 'number' ? encode(v) : v))), steps });
}

write(given, cases, tally);
