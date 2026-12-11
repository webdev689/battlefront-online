// Types and positions as scripts hold them, through the reference's own `ScriptHost` (`scripts.js`) on its Fengari, over
// its space world (`sim.js`'s `World`) on random databases read by its `loadGameData`, by random rules. Game scoring's
// script, written at random, finds types (`Find_Object_Type`) by names in any case, padded, missing, of no text and
// by the objects found; asks each of its questions; makes positions (`Create_Position`) of numbers and of what is no
// number, reads their places and the distances between them and to other things; and fills weighted lists of types
// (`WeightedTypeList`) from lists and text. What it finds is written with `_CustomScriptMessage`, objects by `tostring`
// and whether they are the same.
//
// Left out: whole numbers past 32 bits, which Fengari wraps; a script's reading of the reference's own fields of its
// objects (`__type`, `__wrap`, `__name`); and tables standing for a position or a type (`{ __pos = true }`), which the
// reference reads as one and the port does not.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { readFileSync } from 'node:fs';
import { Random, options, write } from '../common.mjs';

const given = options();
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

const TYPES = 6;
const cased = text => pick([text, text, text.toLowerCase(), text.toUpperCase()]);
const element = (tag, value) => `<${tag}>${value}</${tag}>`;
const NUMBERS = ['0', '-0', '12', '7.5', '.5', '1e3', '1e400', 'NaN', '', 'abc', '3abc', '-40', '0x10', ' 9 '];
const CATEGORIES = ['Fighter', 'Hero', 'Capital', 'SpaceHero', 'Structure', 'hero', 'Her', 'Heron'];
const PROJECTILES = ['Rocket', ' rocket ', 'MPTL_Rocket', 'Missile', 'missile', 'Laser', '', 'Rockets', 'MPTL_ROCKET '];
const WORDS = ['yes', 'Yes', 'true', '1', 'no', 'false', '0', '', 'x'];
const typeName = () => (chance(0.9) ? cased(`T${whole(0, TYPES - 1)}`) : 'Missing');

function unitsFile() {
  const parts = [];
  for (let index = 0; index < TYPES; index++) {
    const values = [];
    const some = (probability, tag, make) => {
      if (chance(probability)) values.push(element(tag, make()));
    };
    for (const tag of ['Company_Units', 'Squadron_Units'])
      some(0.2, tag, () => Array.from({ length: whole(1, 3) }, typeName).join(pick([', ', ' ', '|'])));
    some(0.7, 'CategoryMask', () => CATEGORIES.filter(() => chance(0.3)).map(cased).join(pick([' | ', ', ', ' '])));
    for (const tag of ['AI_Combat_Power', 'Score_Cost_Credits', 'Targeting_Max_Attack_Distance', 'Max_Attack_Distance',
      'Targeting_Min_Attack_Distance', 'Tactical_Build_Cost_Multiplayer', 'Tactical_Build_Cost_Campaign',
      'Build_Cost_Credits', 'Tech_Level'])
      some(0.5, tag, () => pick(NUMBERS));
    some(0.3, 'Max_Squad_Size', () => pick(['0', '1', '2', '3', '-1', '2.7', 'x']));
    some(0.3, 'Create_Team', () => pick(WORDS));
    some(0.5, 'Projectile_Category', () => pick(PROJECTILES));
    some(0.4, 'Build_Initially_Locked', () => pick(WORDS));
    const parent = index > 0 && chance(0.2) ? ` Variant_Of_Existing_Type="T${whole(0, index - 1)}"` : '';
    // Now and then a name in small letters, padded, or one a false value is written as.
    const name = index === 0 && chance(0.3) ? ' T0 ' : index === TYPES - 1 && chance(0.3) ? pick(['0', 'false'])
      : chance(0.3) ? `t${index}` : `T${index}`;
    parts.push(`<SpaceUnit Name="${name}"${parent}>${values.join('')}</SpaceUnit>`);
  }
  return `<Units>${parts.join('')}</Units>`;
}

const log = what => `_CustomScriptMessage("log", ${what})`;
const NAMES = () => pick([`"${typeName()}"`, `"${typeName()}"`, `" ${typeName()} "`, 'nil', '""', '0', '1', 'true', 'false', '"0"', '"false"',
  'false', '{}', `{ "${typeName()}" }`, 'types[1]', 'types[2]', 'Create_Position(1, 2, 3)', '"T"..1']);
const QUESTIONS = ['Get_Name', 'Is_Hero', 'Get_Combat_Rating', 'Get_Score_Cost_Credits', 'Get_Max_Range',
  'Get_Min_Range', 'Get_Build_Cost', 'Get_Tactical_Build_Cost', 'Get_Tech_Level', 'Is_Valid',
  'Is_Affected_By_Missile_Shield', 'Is_Affiliated_With', 'Is_Build_Locked', 'Is_Obsolete', 'Get_Bribe_Cost',
  'Is_Affected_By_Laser_Defense', 'Get_Type', 'Missing_One', 'Change_Owner', 'lower'];
const COORDINATES = ['0', '1', '-2.5', '1000', '"3"', '"abc"', '""', 'nil', 'true', 'false', '{}', '{ 4 }', '0/0',
  '1/0', '-1/0', '"-0"', '-0', '"1e3"', '" 7 "', 'types[1]'];
const WEIGHTS = ['1', '2', '0', '-1', '0.5', '"3"', 'nil', '{}', '"x"', 'true'];
const KINDS = ['"T1"', '" t2 "', '"Fighter"', '" corvette "', '""', '" "', '"Missing"', 'types[1]', 'nil', '5',
  'Create_Position(0, 0, 0)', '{ "T3" }'];
const LISTS = () => pick([
  `"${typeName()}, ${pick(['1', '2', 'x', '0.5'])}, ${typeName()}, ${pick(['3', '', '-1'])}"`,
  `"${typeName()},${typeName()} , Fighter"`, '""', 'nil', `{ ${pick(KINDS)}, ${pick(KINDS)} }`, '{}', '7',
  `"${typeName()}"`]);
const WEIGHT_LISTS = () => pick(['nil', '2', '"5"', `{ ${pick(WEIGHTS)}, ${pick(WEIGHTS)} }`, '{}']);

const ask = () => {
  const question = pick(QUESTIONS.filter(name => name !== 'Get_Type' && name !== 'lower'));
  const argument = pick(['', 'types[1]', 'nil', '"Empire"', 'Create_Position(0, 0, 0)']);
  const asked = `t.${question}(${argument})`;
  return `do local t = types[${whole(1, 3)}] if t then ${log(asked)} ${log(`count(${asked})`)} end end`;
};

function statement() {
  return pick([ask, ask, ask, ask, ask, ask,
    () => `types[table.getn(types) + 1] = Find_Object_Type(${NAMES()})`,
    () => log(`tostring((Find_Object_Type(${NAMES()})))`),
    () => log(`Find_Object_Type(${NAMES()}) == Find_Object_Type(${NAMES()})`),
    () => `do local t = types[${whole(1, 3)}] if t then ${log(`type(t.${pick(QUESTIONS)})`)} end end`,
    () => `places[table.getn(places) + 1] = Create_Position(${pick(COORDINATES)}, ${pick(COORDINATES)}, ${pick(COORDINATES)})`,
    () => `do local p = places[${whole(1, 3)}] if p then ${log('p.x')} ${log('p.y')} ${log('p.z')} ${log('tostring(p)')} end end`,
    () => `do local p = places[${whole(1, 3)}] if p then local a, b, c = p.Get_XYZ() ${log('a')} ${log('b')} ${log('c')} end end`,
    () => `do local p = places[${whole(1, 3)}] if p then ${log(`p.Get_Distance(${pick(['places[1]', 'places[2]', 'types[1]', 'nil', '5', '{}'])})`)} end end`,
    () => `do local p = places[${whole(1, 3)}] if p then ${log(`count(p.${pick(['Get_Game_Object', 'Is_Valid', 'Missing', 'Change_Owner'])}())`)} end end`,
    () => `do local p = places[${whole(1, 3)}] if p then ${log(`type(p.${pick(['Get_Game_Object', 'Missing', 'Get_Unit_Table', 'lower', 'Get_Type'])})`)} end end`,
    () => `lists[table.getn(lists) + 1] = WeightedTypeList.Create()`,
    () => `do local l = lists[${whole(1, 2)}] if l then l.Parse(${LISTS()}, ${WEIGHT_LISTS()}) end end`,
    () => `do local l = lists[${whole(1, 2)}] if l then l.Add_Type(${pick(KINDS)}, ${pick(WEIGHTS)}) end end`,
    () => `do local l = lists[${whole(1, 2)}] if l then ${log('l.Get_Count()')} ${log(`l.Get_Weight(${pick(KINDS)})`)} end end`,
    () => `do local l = lists[${whole(1, 2)}] if l then ${log(`tostring((l.Get_Type_At(${pick(['1', '2', '0', '-1', '1.5', '"2"', 'nil', '3'])})))`)} ${log('l.Get_Type_At(1) == types[1]')} end end`,
    () => `do local l = lists[${whole(1, 2)}] if l then ${log(`count(l.${pick(['Is_Valid', 'Missing', 'Parse'])}())`)} end end`,
    () => log(`tostring(${pick(['WeightedTypeList', 'lists[1]', 'places[1]', 'types[1]'])})`),
    () => log(`count(WeightedTypeList.${pick(['Missing', 'Get_Type'])}())`)
  ])();
}

function scoring() {
  const opening = [`types[1] = Find_Object_Type("${typeName()}")`, `types[2] = Find_Object_Type(${NAMES()})`,
    `places[1] = Create_Position(${pick(COORDINATES)}, ${pick(COORDINATES)}, ${pick(COORDINATES)})`,
    'lists[1] = WeightedTypeList.Create()'];
  const body = [...opening, ...Array.from({ length: whole(10, 60) }, statement)].join('\n');
  // How many results a call gave: Fengari's Lua has \`select\`, 5.0's \`arg.n\`.
  const count = 'count = select and (loadstring or load)(\'return function(...) return select("#", ...) end\')() or ' +
    'function(...) return arg.n end';
  return `types = {}\nplaces = {}\nlists = {}\n${count}\nfunction main()\n${body}\nend`;
}

const tally = { cases: 0, messages: 0, errors: 0, types: 0 };
const cases = [];
for (let index = 0; index < Number(given.count); index++) {
  const texts = {
    'Data/XML/GameObjectFiles.xml': '<Files><File>Units.xml</File></Files>',
    'Data/XML/GameConstants.xml': '<GameConstants/>',
    'Data/XML/Factions.xml': '<Factions><Faction Name="Neutral"/><Faction Name="Empire"/></Factions>',
    'Data/XML/Units.xml': unitsFile()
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
  const rules = { campaign: chance(0.5), skirmish: chance(0.3), corrupted: false };
  world.tacticalRules = setTacticalRules(rules);
  const script = scoring();
  const path = 'DATA\\SCRIPTS\\MISCELLANEOUS\\GAMESCORING.LUA';
  const host = new ScriptHost({ world, setup: { mapFile: 'Space' } }, fengari, [path]);
  for (const [key, file] of host.index) if (file === path) host.sources.set(key, script);
  await host.prime();
  for (let step = 0; step < 3; step++) {
    world.time += 1;
    host.update(1);
  }
  const messages = [...host.messages].map(([file, lines]) => [file, lines]);
  tally.cases++;
  tally.messages += messages.reduce((sum, [, lines]) => sum + lines.length, 0);
  tally.errors += host.errors.size;
  tally.types += (script.match(/Find_Object_Type/g) || []).length;
  cases.push({ seed, texts, rules, script, draws: simRandomDraws(), messages,
    errors: [...host.errors].map(([name, error]) => [name, String(error).split('\n')[0]]) });
}

write(given, cases, tally);
