// Units as scripts read them, through the reference's own `ScriptHost` (`scripts.js`'s `unitWrap`) on its Fengari, over
// its space world (`sim.js`'s `World`) with random units and squadrons of random types, on random databases read by
// its `loadGameData`. Each unit and squadron is handed to game scoring's script (`tell`, `wrap`); over rounds of the
// battle's time, units are damaged, killed, ordered, set on targets, put in fields and lose engines, and the script
// asks each unit, its station and what the answers lead to every question, with arguments of every kind. What it
// finds is written with `_CustomScriptMessage`.
//
// Left out: units leaving the world, which only its step does; jumps in from hyperspace; a script's reading of the
// reference's own fields of its objects.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { readFileSync } from 'node:fs';
import { Random, options, useLibm, write } from '../common.mjs';

const given = options();
useLibm(given.libm);
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
new Function('window', readFileSync(join(given.reference, 'public/vendor/fengari/fengari-web.js'), 'utf8'))(globalThis);
const files = new Map();
const keyOf = path => path.replace(/[\\/]+/g, '\\').toUpperCase();
const read = key => files.get(key) ?? null;
globalThis.SWR_OVERLAY = { read, readGame: read, names: [], whole: false, rank: () => -1 };
const load = file => import(pathToFileURL(join(given.reference, 'public/js', file)).href);
const { db, loadGameData } = await load('gamedata.js');
const { loadFengari } = await load('lua.js');
const sim = await load('game/sim.js');
const { ScriptHost } = await load('game/scripts.js');
const { seedSim, simRandomDraws } = await load('game/simrandom.js');
const { setTacticalRules } = await load('game/tacticalrules.js');
const THREE = await load('../vendor/three/build/three.module.js');
const fengari = await loadFengari();
console.warn = () => {};
const nowhere = new Proxy({}, { get: () => () => undefined });

const pick = list => random.pick(list);
const whole = (low, high) => random.whole(low, high);
const chance = probability => random.chance(probability);

const FACTIONS = ['Empire', 'Rebel'];
const WORDS = ['yes', 'Yes', 'true', '1', 'no', 'false', ''];
const CATEGORIES = ['Fighter', 'Bomber', 'Capital', 'Frigate', 'Corvette', 'Structure'];
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const some = (probability, tag, make) => (chance(probability) ? element(tag, make()) : '');

function hardpointsFile() {
  const engine = `<HardPoint Name="HP_Engine">${element('Type', pick(['HARD_POINT_ENGINE', 'hard_point_engine']))}` +
    `${element('Health', pick(['50', '0']))}${element('Is_Destroyable', 'Yes')}</HardPoint>`;
  const gun = `<HardPoint Name="HP_Gun">${element('Type', 'HARD_POINT_WEAPON_LASER')}${element('Health', '40')}</HardPoint>`;
  return `<HardPoints>${engine}${gun}</HardPoints>`;
}

// What any type may say about what the questions read.
function common() {
  return some(0.7, 'CategoryMask', () => Array.from({ length: whole(1, 2) }, () => pick(CATEGORIES)).join(pick([' | ', ', ']))) +
    some(0.5, 'AI_Combat_Power', () => pick(['100', '2.5', '0', 'x'])) +
    some(0.3, 'Num_Garrison_Guns', () => pick(['0', '2', '-1'])) +
    some(0.3, 'Is_Named_Hero', () => pick(WORDS)) +
    some(0.2, 'Is_Generic_Hero', () => pick(WORDS)) +
    some(0.4, 'Property_Flags', () => pick(['Leader', 'leader | Big', ' Big ', 'Small|'])) +
    some(0.3, 'Projectile_Category', () => pick(['Rocket', 'missile', 'MPTL_Rocket', 'Laser']));
}

function unitsFile() {
  const ships = Array.from({ length: 3 }, (_, index) => `<SpaceUnit Name="Ship${index}">` +
    element('Behavior', pick(['SELECTABLE, STARSHIP_LOCOMOTOR', 'STARSHIP_LOCOMOTOR', 'SELECTABLE', ''])) +
    some(0.8, 'Max_Speed', () => pick(['2', '0', 'x'])) + some(0.8, 'Tactical_Health', () => pick(['500', '0', '120'])) +
    some(0.6, 'Shield_Points', () => pick(['200', '0'])) +
    some(0.6, 'HardPoints', () => pick(['HP_Engine, HP_Gun', 'HP_Gun', 'HP_Engine'])) + common() + '</SpaceUnit>');
  const station = `<StarBase Name="Station0">${element('Behavior', 'SELECTABLE')}${element('Tactical_Health', '2000')}` +
    `${some(0.5, 'Shield_Points', () => '500')}${common()}</StarBase>`;
  const fighters = Array.from({ length: 2 }, (_, index) => `<SpaceUnit Name="Fighter${index}">` +
    element('Behavior', 'SELECTABLE, FIGHTER_LOCOMOTOR') + some(0.8, 'Max_Speed', () => pick(['5', '0'])) +
    some(0.8, 'Tactical_Health', () => pick(['40', '10'])) + common() + '</SpaceUnit>');
  const squadron = `<Squadron Name="Squadron0">${element('Squadron_Units', pick(['Fighter0, Fighter1, Fighter0', 'Fighter1']))}` +
    `${common()}</Squadron>`;
  return `<Units>${ships.join('')}${station}${fighters.join('')}${squadron}</Units>`;
}

const CATEGORY_ENUM = '<GameObjectCategoryType><Fighter>1</Fighter><Bomber>3</Bomber><Capital>4</Capital>' +
  '<Frigate>8</Frigate><Corvette>8</Corvette><Structure>16</Structure></GameObjectCategoryType>';

const log = what => `_CustomScriptMessage("log", ${what})`;
const someUnit = () => `units[${whole(1, 8)}]`;
const QUESTIONS = ['Is_Valid', 'Get_Hull', 'Get_Health', 'Get_Shield', 'Get_Rate_Of_Damage_Taken', 'Is_In_Garrison',
  'Can_Garrison', 'Has_Garrison', 'Get_AI_Power_Vs_Unit', 'Can_Garrison_Fire', 'Contains_Hero', 'Has_Active_Orders',
  'Are_Engines_Online', 'Has_Attack_Target', 'Get_Time_Till_Dead', 'Is_Selectable', 'Is_In_Nebula',
  'Is_In_Asteroid_Field', 'Is_In_Ion_Storm', 'Get_Contained_Object_Count', 'Get_Parent_Mode_Object_ID', 'Can_Move',
  'Is_Affected_By_Missile_Shield', 'Is_Affected_By_Laser_Defense', 'Service_Wrapper', 'Missing_One', 'Garrison'];
const OBJECTS = ['Get_Owner', 'Get_Type', 'Get_Game_Scoring_Type', 'Get_Parent_Object', 'Get_Attack_Target',
  'Get_Game_Object'];
const NAMES = () => pick(['"Fighter"', '"capital"', '"Frigate | Bomber"', '"Corvette|Capital"', '" Capital"', '""',
  'nil', '0', '"Structure |"', '"Leader"', '"big"', '" Big "', '"Small"']);
const asked = what => `do local u = ${someUnit()} if u then ${what} end end`;
// Each object written as what it is: a unit by its number, a player by their faction, a type by its name.
const written = what => `said(${what})`;

function statement() {
  return pick([
    () => asked(log(`u.${pick(QUESTIONS)}()`)),
    () => asked(log(`u.${pick(QUESTIONS)}()`)),
    () => asked(log(`u.${pick(QUESTIONS)}()`)),
    () => asked(log(`count(u.${pick(QUESTIONS)}())`)),
    () => asked(log(written(`u.${pick(OBJECTS)}()`))),
    () => asked(log(written(`u.${pick(OBJECTS)}()`))),
    () => asked(log(`u.${pick(['Is_Category', 'Has_Property'])}(${NAMES()})`)),
    () => asked(log(`u.Get_Distance(${pick([someUnit(), 'Create_Position(100, -50, 7)', 'nil', '"x"', 'players[1]'])})`)),
    () => asked(`local p = u.Get_Position() ${log('p.Get_XYZ()')} ${log(`p.Get_Distance(${someUnit()})`)}`),
    () => asked(`local h = u.Get_Contained_Heroes() ${log('table.getn(h)')} ${log('said(h[1])')}`),
    () => asked(`local h = u.Get_Contained_Heroes()[1] if h then ${log('said(h.Get_Parent_Object())')} ${log('h.Is_In_Nebula()')} end`),
    () => asked(`local g = u.Get_Garrisoned_Units() ${log('table.getn(g)')}`),
    () => asked(log('u == u.Get_Game_Object()')),
    () => asked(`local t = u.Get_Type() ${log('t.Is_Affected_By_Missile_Shield()')}`),
    () => `do local p = players[${whole(1, 3)}] if p then ${log(written('p.Get_Space_Station()'))} end end`,
    () => `do local u = units[${whole(1, 8)}] local o = units[${whole(1, 8)}] if u and o then ${log('u == o')} end end`
  ])();
}

function scoring(rounds) {
  const said = 'function said(o) if o == nil then return "nil" end local ok, n = pcall(function() return ' +
    'o.Get_Parent_Mode_Object_ID() end) if ok and n then return "unit " .. n end ok, n = pcall(function() return ' +
    'o.Get_Faction_Name() end) if ok and n then return "player " .. n end ok, n = pcall(function() return ' +
    'o.Get_Name() end) if ok and n then return "type " .. n end return tostring(o) end';
  const count = 'count = select and (loadstring or load)(\'return function(...) return select("#", ...) end\')() or ' +
    'function(...) return arg.n end';
  const opening = ['players[1] = Find_Player("Empire")', 'players[2] = Find_Player("Rebel")',
    'players[3] = Find_Player("Neutral")'];
  // Every round, each unit's damage measured, as scripts that watch damage do.
  const every = `for i = 1, table.getn(units) do ${log('units[i].Get_Rate_Of_Damage_Taken()')} ${log('units[i].Get_Time_Till_Dead()')} end`;
  const body = Array.from({ length: rounds }, () =>
    `${Array.from({ length: whole(5, 20) }, statement).join('\n')}\n${every}\ncoroutine.yield()`).join('\n');
  const rate = chance(0.5) ? `ServiceRate = ${pick(['0.1', '0.3', '0.05'])}\n` : '';
  return `${rate}units = {}\nplayers = {}\n${count}\n${said}\nfunction Unit_Given(u) units[table.getn(units) + 1] = u end\n` +
    `function main()\n${opening.join('\n')}\n${body}\nend`;
}

const TYPES = ['Ship0', 'Ship1', 'Ship2', 'Station0', 'Squadron0', 'Fighter0'];

// A change to the world between rounds, by the place of a unit or squadron among those made.
function change(made) {
  const thing = whole(0, made - 1);
  return pick([
    () => ({ kind: 'damage', thing, amount: pick([10, 50, 300, 1000]) }),
    () => ({ kind: 'damage', thing, amount: pick([5, 20]) }),
    () => ({ kind: 'kill', thing }),
    () => ({ kind: 'order', thing, order: pick(['idle', 'move', 'attack', 'guard']), target: whole(0, made - 1) }),
    () => ({ kind: 'target', thing, target: chance(0.8) ? whole(0, made - 1) : null }),
    () => ({ kind: 'field', thing, member: whole(0, 2), field: pick(['nebula', 'asteroids', 'ion']), on: chance(0.7) }),
    () => ({ kind: 'wipe', thing }),
    () => ({ kind: 'engine', thing }),
    () => ({ kind: 'selectable', thing, on: chance(0.3) }),
    () => ({ kind: 'carrier', thing, member: whole(0, 2), carrier: whole(0, made - 1) })
  ])();
}

// Each change made to the reference's world. A squadron's change falls on its first fighter, where it has one, or
// on the fighter at the place the change names, counted round; a wipe kills every fighter.
function apply(w, things, step) {
  const lead = thing => (thing && thing.isSquad ? thing.fighters[0] : thing);
  const e = things[step.thing];
  const u = e && e.isSquad && step.member !== undefined ? e.fighters[step.member % (e.fighters.length || 1)] : lead(e);
  if (step.kind === 'wipe') {
    for (const fighter of e.isSquad ? e.fighters.slice() : [e]) w.kill(fighter, null);
    return;
  }
  if (step.kind === 'order') {
    const e = things[step.thing];
    e.order = step.order === 'idle' ? { kind: 'idle' } : { kind: step.order, target: things[step.target] };
  } else if (!u) return;
  else if (step.kind === 'damage') w.damage(u, step.amount, { damageType: '', hp: null, attacker: null, from: null, proj: null });
  else if (step.kind === 'kill') w.kill(u, null);
  else if (step.kind === 'target') u.target = step.target === null ? null : lead(things[step.target]) || null;
  else if (step.kind === 'field')
    u[{ nebula: 'inNebula', asteroids: 'inAsteroids', ion: 'inIon' }[step.field]] = step.on;
  else if (step.kind === 'engine') {
    for (const hp of u.hardpoints) if (hp.kind === 'HARD_POINT_ENGINE') hp.alive = false;
  }
  else if (step.kind === 'selectable') u.selectable = step.on;
  else if (step.kind === 'carrier') u.carrier = lead(things[step.carrier]) || null;
}

const tally = { cases: 0, messages: 0, errors: 0, units: 0 };
const cases = [];
for (let index = 0; index < Number(given.count); index++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/HardPointDataFiles.xml': '<Files><File>HardPoints.xml</File></Files>',
    'Data/XML/GameConstants.xml': '<GameConstants/>',
    'Data/XML/Factions.xml': '<Factions><Faction Name="Empire"/><Faction Name="Rebel"/>' +
      '<Faction Name="Neutral"><Is_Neutral>Yes</Is_Neutral></Faction></Factions>',
    'Data/XML/Units.xml': unitsFile(),
    'Data/XML/HardPoints.xml': hardpointsFile(),
    'Data/XML/Enum/GameObjectCategoryType.xml': CATEGORY_ENUM
  };
  files.clear();
  for (const [path, text] of Object.entries(texts))
    files.set(keyOf(path), Uint8Array.from(text, character => character.charCodeAt(0)).buffer);
  for (const table of [db.types, db.typesByCrc, db.hardpoints, db.factions]) table.clear();
  await loadGameData();
  const seed = whole(1, 1e9);
  seedSim(seed);
  sim.resetEntityIds();
  const map = { playMin: { x: -1000, y: -1000 }, playMax: { x: 1000, y: 1000 }, objects: [] };
  const world = new sim.World({ scene: new THREE.Scene(), fx: nowhere, audio: nowhere, map });
  world.tacticalRules = setTacticalRules({});
  const teams = FACTIONS.map((faction, at) => world.addTeam(new sim.Team(at, faction)));
  for (let id = 0; id < 2; id++)
    world.addPlayer(new sim.Player(id, teams[id], { human: id === 0, credits: 0, name: '', difficulty: 'easy',
      color: new THREE.Color(0, 0, 0) }));
  const spawns = Array.from({ length: whole(1, 6) }, () => ({ type: pick(TYPES), player: pick([-1, 0, 1, 1]),
    x: whole(-500, 500), y: whole(-500, 500), heading: pick([0, 1.5]) }));
  const things = [];
  for (const made of spawns) {
    const owner = made.player < 0 ? world.neutral : world.players[made.player];
    const thing = world.spawn(db.type(made.type), owner, made.x, made.y, made.heading);
    if (thing) things.push(thing);
  }
  const rounds = whole(1, 5);
  const changes = Array.from({ length: rounds }, () => Array.from({ length: whole(0, 4) }, () => change(things.length)));
  const lengths = Array.from({ length: rounds + 1 }, () => pick([1, 1, 0.02, 0.1, 0.3, 2.5]));
  const script = scoring(rounds);
  const path = 'DATA\\SCRIPTS\\MISCELLANEOUS\\GAMESCORING.LUA';
  const host = new ScriptHost({ world, human: world.players[0], setup: { mapFile: 'Space' } }, fengari, [path]);
  for (const [key, file] of host.index) if (file === path) host.sources.set(key, script);
  for (const thing of things) host.tell('Unit_Given', host.wrap(thing));
  await host.prime();
  for (let round = 0; round < rounds + 1; round++) {
    for (const step of changes[round] || []) apply(world, things, step);
    world.time += lengths[round];
    host.update(1);
  }
  await new Promise(resolve => setTimeout(resolve, 0));
  const messages = [...host.messages].map(([file, lines]) => [file, lines]);
  tally.cases++;
  tally.units += things.length;
  tally.messages += messages.reduce((sum, [, lines]) => sum + lines.length, 0);
  tally.errors += host.errors.size;
  cases.push({ seed, texts, spawns, made: things.length, changes, lengths, script, draws: simRandomDraws(), messages,
    errors: [...host.errors].map(([name, error]) => [name, String(error).split('\n')[0]]) });
}

write(given, cases, tally);
