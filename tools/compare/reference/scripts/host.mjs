// The battle's script host through the reference's own `ScriptHost` (`scripts.js`) on its Fengari, over a world of
// time alone: game scoring's script (`GAMESCORING`), written at random with the library scripts it requires, started
// by `prime` or by a step, served step by step, and told the calls the battle's events make (`tell`). Its statements
// draw random numbers (`GameRandom`, `math.random`, `DiscreteDistribution`), keep values (`ThreadValue`,
// `GlobalValue`), read the time, create, test and kill threads, take events, call the engine's functions that do
// nothing, yield, yield false, exit and raise errors; what they find is written with `_CustomScriptMessage`. After
// each step the script's state and how many numbers were drawn are kept; at the end every message, error and global
// value.
//
// Left out: whole numbers past 32 bits, which Fengari refuses to give Lua, and Lua's own writing of numbers, which is
// 5.3's in Fengari ([[Scripts]], Where the reference departs from 5.0). A yield outside a coroutine raises 5.0's
// message in the port and Fengari's in the reference; only that it was one is compared.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
new Function('window', readFileSync(join(given.reference, 'public/vendor/fengari/fengari-web.js'), 'utf8'))(globalThis);
const load = file => import(pathToFileURL(join(given.reference, 'public/js', file)).href);
const { loadFengari } = await load('lua.js');
const { ScriptHost } = await load('game/scripts.js');
const { seedSim, simRandomDraws } = await load('game/simrandom.js');
const fengari = await loadFengari();
console.warn = () => {};

const pick = list => random.pick(list);
const whole = (low, high) => random.whole(low, high);
const chance = probability => random.chance(probability);

const PLAIN = ['Lock_Controls', 'Suspend_AI', 'Fade_Screen_In', 'Letter_Box_Out', 'Play_Music', 'Find_Path', 'EvaluateTypeList',
  'GiveDesireBonus', '_ScriptMessage', '_OuputDebug'];
const KEYS = ['"k"', '"j"', '1', '"1"', 'nil', '{}'];
const VALUES = ['1', '2.5', '"text"', 'true', 'false', 'nil', '{ 1, 2 }', '{ a = 1 }', 'Script', '-0', '1e-7'];
const WEIGHTS = ['1', '2', '0', '-1', '0.5', '"3"', 'nil', '{}', '1e-7'];
const BOUNDS = ['1', '6', '0', '-3', '2.5', '"2"', 'nil', 'true', '{ 4 }', '100'];
const log = what => `_CustomScriptMessage(${pick(['"log"', '"log"', '"other"', 'nil', '0', '""'])}, ${what})`;

function statement(depth) {
  return pick([
    () => log(`GameRandom(${pick(BOUNDS)}, ${pick(BOUNDS)})`),
    () => log(`GameRandom.Free_Random(${pick(BOUNDS)}, ${pick(BOUNDS)})`),
    () => log(pick(['GameRandom.Get_Float()', `GameRandom.Get_Float(${pick(BOUNDS)}, ${pick(BOUNDS)})`])),
    () => log(pick(['math.random(1, 6)', 'math.random(3)', 'math.random() < 0.5'])),
    () => {
      const items = Array.from({ length: whole(0, 3) }, () => `d.Insert(${pick(VALUES)}, ${pick(WEIGHTS)})`);
      return `do local d = DiscreteDistribution.Create() ${items.join(' ')} ${log('d.Sample()')} ${log('d.Is_Valid()')} end`;
    },
    () => log(`StringCompare(${pick(['"abc"', '"ABC"', 'nil', '""', '1', '"1"', '"κ"', '"Κ"'])}, ${pick(['"abc"', 'nil', '""', '"1"', '"Κ"'])})`),
    () => log(pick(['GetThreadID()', 'Thread.Get_Current_ID()', 'Get_Game_Mode()', 'Script.Get_Name()', 'tostring(Script)'])),
    () => log(pick(['Script.Debug_Should_Issue_Event_Alert()', 'type(Script.Lower_Case)', 'type(Script.Missing_One)',
      'type(Thread.Missing)', 'type(Thread.Get_Unit_Table)', 'type(DiscreteDistribution.Other)'])),
    () => `ThreadValue.Set(${pick(KEYS)}, ${pick(VALUES)})`,
    () => log(`${pick(['ThreadValue.Get', 'ThreadValue'])}(${pick(KEYS)})`),
    () => 'ThreadValue.Reset()',
    () => `ids[table.getn(ids) + 1] = Create_Thread(${pick(['"worker"', '"worker"', '"brief"', '"nothing"', 'nil'])}, ${pick(VALUES)})`,
    () => log(`Create_Thread.Is_Thread_Active(ids[${whole(1, 4)}])`),
    () => `${pick(['Create_Thread.Kill', 'Thread.Kill'])}(ids[${whole(1, 4)}] or ${whole(0, 3)})`,
    () => 'Thread.Kill_All()',
    () => `GlobalValue.Set(${pick(['"g"', '"h"', '1', 'nil'])}, ${pick(VALUES)})`,
    () => log(`GlobalValue.Get(${pick(['"g"', '"h"', '"given"', '1', 'nil'])})`),
    () => log(pick(['GetCurrentTime()', 'GetCurrentTime.Frame()'])),
    () => `${pick(PLAIN)}(${pick(VALUES)})`,
    () => log(`type(GetEvent())`),
    () => log('GetEvent.Params()'),
    () => 'GetEvent.Reset()',
    () => pick(['coroutine.yield()', 'coroutine.yield()', 'coroutine.yield(false)', 'coroutine.yield(1)']),
    () => (chance(0.3) ? '_ScriptExit()' : 'coroutine.yield()'),
    () => (chance(0.2) ? pick(['error("broke")', 'error("plain", 0)', 'error(7, 0)']) : 'coroutine.yield()'),
    () => log(pick(['shared', 'helper and helper()', 'type(require)'])),
    () => (depth < 2 ? `for i = 1, ${whole(1, 3)} do ${body(depth + 1)} end` : 'coroutine.yield()'),
    () => (depth < 2 ? `if GameRandom(1, 2) == 1 then ${body(depth + 1)} end` : log('"leaf"'))
  ])();
}

const body = depth => Array.from({ length: whole(1, 5) }, () => statement(depth)).join('\n');

function scoring() {
  const parts = ['ids = {}', `require("${pick(['helper', 'Helper.lua', 'library\\\\helper', 'HELPER'])}")`];
  if (chance(0.4)) parts.push(`ServiceRate = ${pick(['0.5', '0.01', '0.03', '0', '-1', '"0.3"', 'true', '{ 2 }', '{}', '3', 'nil'])}`);
  if (chance(0.85)) parts.push(`function main()\n${body(0)}\nwhile true do\n${body(1)}\ncoroutine.yield()\nend\nend`);
  if (chance(0.5)) parts.push(`function Base_Definitions()\n${chance(0.1) ? 'error("no definitions")' : body(2)}\nend`);
  parts.push(`function worker(given)\n${log('given')}\nfor i = 1, ${whole(1, 6)} do\n${body(1)}\ncoroutine.yield()\nend\nend`);
  parts.push(`function brief(given)\n${body(2)}\nend`);
  for (const name of ['Game_Mode_Starting_Event', 'Tactical_Unit_Destroyed_Event', 'Told'])
    if (chance(0.7)) parts.push(`function ${name}(a, b)\n${log('a')} ${log('b')}\n${body(2).replace(/coroutine\.yield\([^)]*\)/g, '')}\nreturn a\nend`);
  return parts.join('\n');
}

const LIBRARY = 'shared = "from the library"\nfunction helper() return GameRandom(1, 100) end';

function value() {
  return pick([
    () => ['n', encode(pick([0, 1, -2.5, 1e-7, NaN]))],
    () => ['s', pick(['', 'Kuat', 'κ'])],
    () => ['b', chance(0.5)],
    () => ['l', [['n', 1], ['s', 'z']]]
  ])();
}
const decode = v => (v[0] === 'n' ? Number(v[1]) : v[0] === 'l' ? v[1].map(decode) : v[1]);

// A value as the case writes it: engine objects and Lua's functions by kind alone.
function encodeValue(v) {
  if (v === undefined || v === null) return ['u'];
  if (typeof v === 'boolean') return ['b', v];
  if (typeof v === 'number') return ['n', encode(v)];
  if (typeof v === 'string') return ['s', v];
  if (Array.isArray(v)) return ['l', v.map(encodeValue)];
  if (v.__wrap) return ['o'];
  if (v.constructor && v.constructor.name === 'LuaRef') return ['f'];
  return ['r', Object.entries(v).map(([k, x]) => [k, encodeValue(x)])];
}

const outside = error => error.replace('attempt to yield from outside a coroutine', 'a yield outside');

const tally = { cases: 0, started: 0, over: 0, messages: 0, errors: 0, told: 0, threads: 0 };
const cases = [];
for (let index = 0; index < Number(given.count); index++) {
  const seed = whole(1, 1e9);
  seedSim(seed);
  const files = [];
  if (chance(0.95)) files.push(['DATA\\SCRIPTS\\MISCELLANEOUS\\GAMESCORING.LUA', scoring()]);
  if (chance(0.9)) files.push(['DATA\\SCRIPTS\\LIBRARY\\HELPER.LUA', LIBRARY]);
  if (chance(0.3)) files.push(['DATA\\SCRIPTS\\STORY\\HELPER.LUA', 'shared = "not the library"']);
  const mapFile = pick(['', 'SPACE_KUAT.TED', 'space_kuat.ted', 'Map', undefined]);
  const values = Array.from({ length: whole(0, 2) }, () => [pick(['given', 'g', '1']), value()]);
  const world = { time: 0, players: [], units: [], squads: [], teams: [], onEvent() {} };
  const game = { world, setup: { mapFile, campaign: values.length ? { globalValues: Object.fromEntries(values.map(([k, v]) => [k, decode(v)])) } : undefined } };
  const host = new ScriptHost(game, fengari, files.map(([path]) => path));
  for (const [path, text] of files)
    for (const [key, file] of host.index) if (file === path) host.sources.set(key, text);
  const prime = chance(0.5);
  if (prime) await host.prime();
  const steps = [];
  for (let step = whole(1, 40); step > 0; step--) {
    const dt = pick([0.1, 0.25, 1 / 15, 0.5, 2, 0.02]);
    world.time += dt;
    const tells = chance(0.3) ? [[pick(['Told', 'Tactical_Unit_Destroyed_Event', 'Nothing']), [pick([1, 'x', true]), whole(0, 9)]]] : [];
    const results = tells.map(([name, args]) => encodeValue(host.tell(name, ...args)));
    host.update(dt);
    const s = host.scoring;
    steps.push({ dt, tells, results, state: s ? s.state : 'none', threads: s?.threads?.length ?? 0, draws: simRandomDraws() });
    tally.threads += s?.threads?.length ?? 0;
  }
  const s = host.scoring;
  tally.cases++;
  tally.started += s && s.state !== 'new' ? 1 : 0;
  tally.over += s && s.state === 'over' ? 1 : 0;
  tally.errors += host.errors.size;
  tally.told += steps.filter(step => step.tells.length).length;
  const messages = [...host.messages].map(([file, lines]) => [file, lines]);
  tally.messages += messages.reduce((sum, [, lines]) => sum + lines.length, 0);
  cases.push({
    seed,
    files,
    mapFile: mapFile ?? '',
    values,
    prime,
    steps,
    messages,
    errors: [...host.errors].map(([name, error]) => [name, outside(String(error).split('\n')[0])]),
    globals: [...host.values].map(([k, v]) => [k, encodeValue(v)])
  });
}

write(given, cases, tally);
