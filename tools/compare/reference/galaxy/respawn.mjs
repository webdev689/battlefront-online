// Heroes respawning through the reference's own `galacticherorespawn.js`, and panels through its `panelside.js`, on
// random databases read by its `loadGameData`: heroes named and not, leading companies and squadrons, tied to
// structures or not, of every force kind; respawn times written every way; galaxies of planets held, held
// politically and in the background, with the structures heroes are tied to, and heroes already due; then random
// steps: kills scheduled with times given or not and by abilities, time passing, heroes forced back, abilities'
// respawn times drawn, and panels chosen; with what came back and the galaxy after each.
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
const respawn = await import(url('game/galacticherorespawn.js'));
const { panelSide } = await import(url('game/panelside.js'));
const { onOrbit } = await import(url('game/galaxy.js'));

const FACTIONS = ['Empire', 'Rebel'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const maybe = (tag, values, chance = 0.6) => (random.chance(chance) ? element(tag, random.pick(values)) : '');
const PLANETS = 5;
const TYPES = ['Hero', 'HeroCo', 'Wing', 'Cruiser', 'Shipyard', 'Trooper'];
const KINDS = ['DUMMY_STARSHIP', 'DUMMY_GROUND_COMPANY', 'DUMMY_SPACE_FIGHTER_SQUADRON', 'DUMMY_ORBITAL_STRUCTURE', 'NOTHING'];

const unitsFile = () => `<Units>` +
  `<SpaceUnit Name="Hero">${element('Behavior', random.pick(['DUMMY_STARSHIP', 'DUMMY_STARSHIP', 'NOTHING']))}${maybe('Is_Named_Hero', ['yes', 'no'], 0.8)}` +
  `${maybe('Respawn_Tied_To_Structure', ['Shipyard', 'shipyard', 'Missing'], 0.3)}<Abilities><Respawn_Ability>${maybe('Min_Respawn_Time', ['10', '0', 'x'], 0.7)}${maybe('Max_Respawn_Time', ['20', '5', '-3'], 0.7)}</Respawn_Ability></Abilities></SpaceUnit>` +
  `<GroundCompany Name="HeroCo">${element('Behavior', random.pick(['DUMMY_GROUND_COMPANY', 'NOTHING']))}${element('Company_Units', random.pick(['HeroMan', 'Trooper, HeroMan', 'Missing']))}</GroundCompany>` +
  `<GroundInfantry Name="HeroMan">${maybe('Is_Named_Hero', ['yes'], 0.8)}${maybe('Respawn_Tied_To_Structure', ['Shipyard'], 0.6)}</GroundInfantry>` +
  `<Squadron Name="Wing">${element('Behavior', 'DUMMY_SPACE_FIGHTER_SQUADRON')}${element('Squadron_Units', random.pick(['Pilot', 'Missing']))}</Squadron>` +
  `<SpaceUnit Name="Pilot">${maybe('Is_Named_Hero', ['yes'], 0.7)}</SpaceUnit>` +
  `<SpaceUnit Name="Cruiser">${element('Behavior', 'DUMMY_STARSHIP')}</SpaceUnit>` +
  `<SpaceUnit Name="Shipyard">${element('Behavior', random.pick(['DUMMY_ORBITAL_STRUCTURE', 'DUMMY_GROUND_STRUCTURE']))}</SpaceUnit>` +
  `<GroundInfantry Name="Trooper">${element('Behavior', 'DUMMY_GROUND_COMPANY')}${maybe('Company_Transport_Unit', ['Cruiser'], 0.5)}</GroundInfantry>` +
  `<Planet Name="Moon"/><Planet Name="Gas">${maybe('Planet_Surface_Accessible', ['no'], 0.9)}</Planet></Units>`;
const constantsFile = () => `<GameConstants>${maybe('Default_Hero_Respawn_Time', ['-1', '0', '5', '12.34', '0.01', '0.05', '1.99'], 0.8)}</GameConstants>`;
const factionsFile = () => `<Factions>${[...FACTIONS, 'Hutts'].map(name => `<Faction Name="${name}"/>`).join('')}</Factions>`;

// Hutts hold no planet, so their heroes have nowhere to come back.
const owner = () => random.pick([...FACTIONS, ...FACTIONS, 'empire', null, 'Hutts']);
const entryOf = () => ({ type: random.pick([...TYPES, 'Missing']), owner: owner(), killer: random.pick([null, 'Rebel']), startFrame: 0,
  dueFrame: random.pick([0, 30, 300, 1000]) });
function galaxyOf() {
  const planets = Array.from({ length: PLANETS }, (_, index) => ({ index, type: random.pick(['Moon', 'Moon', 'Gas']), heroCo: random.chance(0.3), pos: [random.whole(-50, 50), random.whole(-50, 50), 0],
    owner: random.chance(0.85) ? random.pick(FACTIONS) : random.pick([...FACTIONS, 'empire', null]), politicalOwner: random.chance(0.85) ? null : owner(), background: random.chance(0.1),
    shipyard: random.chance(0.3) ? owner() : undefined, killed: random.chance(0.3) ? Array.from({ length: random.whole(1, 2) }, entryOf) : [] }));
  return { planets, time: random.pick([0, 1, 10.5, 0.123]), next: random.pick([null, 0, 300, 2000]) };
}
function live(held) {
  const g = {
    planets: held.planets.map(p => ({ index: p.index, type: db.type(p.type), pos: p.pos.slice(), owner: p.owner, station: null,
      ...(p.politicalOwner === null ? {} : { politicalOwner: p.politicalOwner }), background: p.background,
      garrison: p.heroCo ? [{ type: db.type('HeroCo'), owner: p.owner }] : [], groundStructures: [], orbitalStructures: p.shipyard === undefined ? [] : [{ type: db.type('Shipyard'), owner: p.shipyard }],
      ...(p.killed.length ? { killedHeroes: p.killed.map(e => ({ ...e })) } : {}) })),
    fleets: [], players: [], time: held.time
  };
  if (held.next !== null) g.heroRespawnNext = held.next;
  return g;
}
const name = t => t?.name ?? null;
const dump = g => JSON.parse(JSON.stringify({
  killed: g.planets.map(p => (p.killedHeroes || []).map(e => [e.type, e.owner ?? null, e.killer ?? null, encode(e.startFrame), encode(e.dueFrame)])),
  next: g.heroRespawnNext === undefined ? null : encode(g.heroRespawnNext),
  fleets: g.fleets.map(f => [f.planet, f.owner ?? null, f.units.map(u => [name(u.type), name(u.carries)])]),
  garrisons: g.planets.map(p => [p.garrison.map(u => name(u.type)), p.groundStructures.map(u => name(u.type)), p.orbitalStructures.map(u => name(u.type))])
}));

let calls = [];
function step(g, game) {
  const pick = random.next(), p = random.whole(0, PLANETS - 1);
  calls = [];
  const done = (op, extra, answer = null) => ({ op, ...extra, answer, calls, after: dump(g) });
  if (pick < 0.35) {
    const unit = { type: random.pick(TYPES), carries: random.chance(0.2) ? random.pick(TYPES) : null, finalBlowOwner: random.pick([null, null, 'Empire']) };
    const who = owner(), killer = random.pick([null, '', 'Rebel']), time = random.pick([0, 0, -1, 3, 7.77, 0.05, 1.99]), ability = random.chance(0.2);
    const record = { type: db.type(unit.type), ...(unit.carries ? { carries: db.type(unit.carries) } : {}), ...(unit.finalBlowOwner ? { finalBlowOwner: unit.finalBlowOwner } : {}) };
    return done('schedule', { unit, p, owner: who, killer, time, ability }, respawn.scheduleHeroRespawn(game, record, g.planets[p], who, killer, time, ability));
  }
  if (pick < 0.7) {
    const dt = random.pick([0, 0.5, 3, 20, 40, 0.01, 0.07]);
    g.time += dt;
    respawn.stepHeroRespawns(game);
    return done('step', { dt });
  }
  if (pick < 0.78) {
    const type = random.pick([...TYPES, 'hero', 'Missing']);
    return done('force', { type }, respawn.forceHeroRespawn(game, type));
  }
  if (pick < 0.88) {
    const draw = random.next(), none = random.chance(0.1);
    const ability = none ? null : db.type('Hero').sub('Abilities').flatMap(n => n.children)[0];
    return { op: 'ability', draw, none, answer: encode(respawn.abilityRespawnTime(ability, () => draw)) };
  }
  const isHuman = random.pick([undefined, true, false]), ai = random.pick([null, undefined, 'Hard']), who = owner(),
    me = random.pick(['Empire', 'rebel']), local = random.pick([undefined, null, 'Rebel']);
  const g2 = { me, ...(local === undefined ? {} : { localFaction: local }), ...(isHuman === undefined ? {} : { isHuman: () => isHuman }) };
  return { op: 'panel', isHuman: isHuman ?? null, ai: ai === undefined ? 'undefined' : ai, owner: who, me, local: local ?? null,
    answer: panelSide(g2, who, ai === undefined ? null : { ai }) };
}

const cases = [];
const tally = { steps: 0, scheduled: 0, back: 0, forced: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const texts = { 'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>', 'Data/XML/GameConstants.xml': constantsFile(),
    'Data/XML/Factions.xml': factionsFile(), 'Data/XML/Units.xml': unitsFile() };
  files.clear();
  for (const [path, text] of Object.entries(texts)) files.set(keyOf(path), Uint8Array.from(text, c => c.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const held = galaxyOf(), g = live(held);
  const game = { galaxy: g, me: 'Nobody', battles: { arrive: (f, q) => calls.push(['arrive', g.fleets.indexOf(f), q]) },
    victory: { heroSpawned: (type, who) => calls.push(['hero', type.name, who ?? null]) }, ai: { invalidate() {} } };
  const off = onOrbit((pl, who, units) => calls.push(['orbit', pl.index, who ?? null, units.map(u => name(u.type))]));
  const steps = Array.from({ length: random.whole(1, 12) }, () => step(g, game));
  off();
  tally.steps += steps.length;
  tally.scheduled += steps.filter(s => s.op === 'schedule' && s.answer).length;
  tally.back += steps.flatMap(s => s.calls || []).filter(c => c[0] === 'hero').length;
  tally.forced += steps.filter(s => s.op === 'force' && s.answer).length;
  cases.push({ texts, galaxy: JSON.parse(JSON.stringify(held, (k, v) => (typeof v === 'number' ? encode(v) : v))), steps });
}

write(given, cases, tally);
