// The bridge between the engine and its scripts through the reference's own `lua.js` on its Fengari: random scripts
// run in a script's globals (`environment`, with values of the engine's), building tables of every kind of key and
// value, nested past `get`'s depth, holding themselves, functions and holes; each read back (`read`); values of the
// engine's set (`set`) and walked by Lua; functions called by name and by reference (`call`, `ref`, `callRef`),
// returning, raising errors or missing; references compared (`sameRef`) and freed; scripts required under every
// spelling of their names, missing, failing, requiring each other and themselves; threads run and resumed.
//
// Left out, as each is Fengari's own and the port follows 5.0 (bible/Systems/Scripts.md, Lua.md): whole numbers
// past 32 bits and -0 made in Lua, which Fengari's whole numbers refuse or lose; invalid UTF-8; arithmetic on whole
// numbers; messages of syntax errors and of indexing nil, and 5.0's `name' where Fengari writes 'name'; a number
// raised as an error with its position, which 5.0 makes text; tracebacks, cut from errors before they are compared; a
// dead thread resumed, which throws.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
new Function('window', readFileSync(join(given.reference, 'public/vendor/fengari/fengari-web.js'), 'utf8'))(globalThis);
const { LuaVM, LuaRef, loadFengari } = await import(pathToFileURL(join(given.reference, 'public/js/lua.js')).href);
const fengari = await loadFengari();

const NAMES = ['a', 'b', 'name', 'Unit', 'x1', '_hidden', 'n'];
const TEXT_KEYS = ['1', '01', '-1', '2', '4294967294', '4294967295', '1.5', '', 'a b', 'é', 'κλειδί', 'n'];
const NUMBERS = ['0', '1', '2', '3', '5', '8', '-1', '-7', '1.5', '-2.25', '0.1', '1e21', '1e-7', '123456.789', '2147483647', '4294967295', '1e300', '1e20', '123456789012345678901', '1e-6'];
const STRINGS = ['""', '"a"', '"hello"', '"1"', '"x y"', '"\\228\\189\\160"', '"é"', '"line\\nnext"'];

const pick = list => random.pick(list);
const whole = (low, high) => random.whole(low, high);
const chance = probability => random.chance(probability);

// A Lua expression for a value: depth limits how deep tables nest.
function expression(depth, globals) {
  const kind = pick(['number', 'number', 'string', 'string', 'boolean', 'nil', 'table', 'table', 'table', 'function', 'global']);
  if (kind === 'number') return pick(NUMBERS);
  if (kind === 'string') return pick(STRINGS);
  if (kind === 'boolean') return pick(['true', 'false']);
  if (kind === 'nil') return 'nil';
  if (kind === 'function') return pick(['function(a) return a end', 'function() end', 'type']);
  if (kind === 'global') return globals.length ? pick(globals) : '0';
  return depth > 0 ? constructor(depth - 1, globals) : '{}';
}

function key() {
  return pick([
    () => pick(NUMBERS),
    () => String(whole(1, 9)),
    () => String(whole(1, 9)),
    () => JSON.stringify(pick(TEXT_KEYS)),
    () => pick(['true', 'false', '{}', 'type'])
  ])();
}

function constructor(depth, globals) {
  const items = [];
  for (let count = pick([0, 1, 2, 3, 4, 6]); count > 0; count--) {
    const shape = whole(0, 2);
    if (shape === 0) items.push(expression(depth, globals));
    else if (shape === 1) items.push(`[${key()}] = ${expression(depth, globals)}`);
    else items.push(`${pick(NAMES)} = ${expression(depth, globals)}`);
  }
  return `{ ${items.join(', ')} }`;
}

// Statements building globals v1, v2, ...: tables made, changed, emptied in places and given themselves.
function builder(globals) {
  const lines = [];
  for (let count = whole(1, 5); count > 0; count--) {
    const name = `v${globals.length + 1}`;
    lines.push(`${name} = ${expression(chance(0.2) ? 9 : 3, globals)}`);
    globals.push(name);
    if (chance(0.4)) lines.push(`if type(${name}) == "table" then ${name}[${key()}] = ${expression(1, globals)} end`);
    if (chance(0.2)) lines.push(`if type(${name}) == "table" then ${name}[${key()}] = nil end`);
    if (chance(0.1)) lines.push(`if type(${name}) == "table" then ${name}.self = ${name} end`);
    if (chance(0.1)) lines.push(`if type(${name}) == "table" then for i = 1, ${whole(1, 12)} do ${name}[i] = i end end`);
  }
  return lines.join('\n');
}

// A value of the engine's, as JavaScript holds it.
function engineValue(depth, refs) {
  const kind = pick(['number', 'number', 'string', 'boolean', 'nil', 'list', 'list', 'record', 'record', 'function']);
  if (kind === 'number')
    return pick([() => whole(-1000, 1000), () => random.number(-1e6, 1e6), () => pick([0.5, 1e21, -1e-9, 2147483647, -2147483648, 1e300, Infinity, -Infinity, NaN, -0, 1e20])])();
  if (kind === 'string') return pick(['', 'a', 'Rebel', '1', 'κ', 'x y']);
  if (kind === 'boolean') return chance(0.5);
  if (kind === 'nil') return undefined;
  if (kind === 'function') {
    const live = refs.filter(ref => ref.ref !== undefined);
    return live.length ? pick(live) : 1;
  }
  if (depth <= 0) return [];
  if (kind === 'list') return Array.from({ length: pick([0, 1, 2, 3, 5]) }, () => engineValue(depth - 1, refs));
  const record = {};
  for (let count = pick([0, 1, 2, 3, 5]); count > 0; count--) record[pick([...TEXT_KEYS, ...NAMES])] = engineValue(depth - 1, refs);
  return record;
}

// A value as the case holds it, functions by their place among the references the case has seen.
function encodeValue(value, refs) {
  if (value === undefined || value === null) return ['u'];
  if (typeof value === 'boolean') return ['b', value];
  if (typeof value === 'number') return ['n', encode(value)];
  if (typeof value === 'string') return ['s', value];
  if (value instanceof LuaRef) {
    let index = refs.indexOf(value);
    if (index < 0) index = refs.push(value) - 1;
    return ['f', index];
  }
  if (Array.isArray(value)) return ['l', Array.from(value, item => encodeValue(item, refs))];
  return ['r', Object.keys(value).map(name => [name, encodeValue(value[name], refs)])];
}

const firstPart = message => (message == null ? null : String(message).split('\nstack traceback:')[0]);
const called = (result, refs) =>
  result.missing ? { missing: true } : result.ok ? { value: encodeValue(result.value, refs) } : { error: firstPart(result.error) };

// Scripts to require, by key, each with spellings of its name: some return values, nothing or errors, some require
// others or themselves, one does not compile, and some are not there.
function modules() {
  const made = {};
  const names = [];
  for (let count = whole(1, 4); count > 0; count--) {
    const parts = Array.from({ length: whole(1, 2) }, () => pick(['lib', 'Util', 'story', 'AI', 'x']));
    const keyName = parts.join('/').toUpperCase() + count;
    const spellings = [
      parts.join('.') + count,
      parts.join('\\') + count,
      parts.join('/').toUpperCase() + count + '.lua',
      parts.join('.').toLowerCase() + count + '.LUA'
    ];
    names.push({ key: keyName, spellings });
  }
  for (const { key: keyName } of names) {
    const other = pick(names);
    made[keyName] = pick([
      `return { loaded = "${keyName}", n = ${whole(1, 9)} }`,
      'return nil',
      `return ${pick(NUMBERS)}`,
      `return require("${pick(other.spellings).replace(/\\/g, '\\\\')}")`,
      'error("broken module", 0)',
      `shared = (shared or 0) + 1 return shared`,
      'return = 1'
    ]);
  }
  return { made, names };
}

const cases = [];
const tally = { reads: 0, functions: 0, sets: 0, calls: 0, errors: 0, missing: 0, requires: 0, resumes: 0, same: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const { made: sources, names } = modules();
  const vm = new LuaVM(fengari, { source: name => sources[name] ?? null });
  const refs = [];
  const values = engineValue(2, refs);
  const record = values && typeof values === 'object' && !Array.isArray(values) ? values : { given: values };
  const environment = vm.environment(record);
  const ops = [];
  const globals = [];
  const threads = [];
  for (let step = whole(3, 14); step > 0; step--) {
    const op = pick(['build', 'build', 'read', 'read', 'set', 'call', 'ref', 'require', 'thread', 'resume', 'resume', 'resume', 'same', 'free', 'fail']);
    if (op === 'build') {
      const source = builder(globals) + '\nfunction f(a, b, c) return { a, b, c } end\nfunction g(a) return a end\n' +
        'function h(a) error("bad " .. "call", 0) end\nfunction k(a) error("raised") end\n' +
        'function co(a) local b = coroutine.yield(a) local c = coroutine.yield("two", b) return c end\n' +
        'function cn(a) coroutine.yield(a) error(7, 0) end\nfunction m(a) return a, "second" end\n' +
        'function cf(a) coroutine.yield(a) error("in thread", 0) end';
      ops.push({ op: 'run', source, name: 'story', result: vm.run(source, 'story', environment) });
    } else if (op === 'read') {
      const name = pick([...globals, '_G', 'given', ...NAMES, 'f', 'type', 'nothing']);
      const value = vm.read(environment, name);
      tally.reads++;
      ops.push({ op, name, result: encodeValue(value, refs) });
    } else if (op === 'set') {
      const name = pick(['p', 'q', ...NAMES]);
      const value = engineValue(3, refs);
      vm.set(environment, name, value);
      const walk = `w = ${name}; ks = {}; ts = {}; local count = 0
        if type(w) == "table" then for key, value in pairs(w) do count = count + 1; ks[count] = key; ts[count] = type(value) end end`;
      const result = vm.run(walk, 'walk', environment);
      tally.sets++;
      ops.push({ op, name, value: encodeValue(value, refs), walk, result });
      for (const read of ['w', 'ks', 'ts']) ops.push({ op: 'read', name: read, result: encodeValue(vm.read(environment, read), refs) });
    } else if (op === 'call') {
      const name = pick(['f', 'g', 'h', 'k', 'm', 'nothing', ...globals]);
      const args = Array.from({ length: whole(0, 3) }, () => engineValue(2, refs));
      const result = called(vm.call(environment, name, ...args), refs);
      tally.calls++;
      tally.errors += result.error !== undefined ? 1 : 0;
      tally.missing += result.missing ? 1 : 0;
      ops.push({ op, name, args: args.map(arg => encodeValue(arg, refs)), result });
    } else if (op === 'ref') {
      const name = pick(['f', 'g', 'h', 'nothing', ...globals]);
      const found = vm.ref(environment, name);
      ops.push({ op, name, result: found ? encodeValue(found, refs) : null });
      if (found && chance(0.7)) {
        const args = Array.from({ length: whole(0, 2) }, () => engineValue(1, refs));
        ops.push({ op: 'callRef', id: refs.indexOf(found), args: args.map(arg => encodeValue(arg, refs)), result: called(vm.callRef(found, ...args), refs) });
      }
      tally.functions++;
    } else if (op === 'require') {
      const chosen = chance(0.85) ? pick(names) : { key: 'MISSING', spellings: ['missing', 'Missing.lua'] };
      const spelling = pick(chosen.spellings).replace(/\\/g, '\\\\');
      // A message of a syntax error is 5.0's in the port and Fengari's in the reference: only that it was one is kept.
      const source = `local o, g = pcall(require, "${spelling}") ok = o
        if o or not string.find(g, "near", 1, true) then got = g else got = "syntax" end`;
      const result = vm.run(source, 'needs', environment);
      tally.requires++;
      ops.push({ op: 'run', source, name: 'needs', result });
      ops.push({ op: 'read', name: 'ok', result: encodeValue(vm.read(environment, 'ok'), refs) });
      ops.push({ op: 'read', name: 'got', result: encodeValue(vm.read(environment, 'got'), refs) });
      ops.push({ op: 'read', name: 'shared', result: encodeValue(vm.read(environment, 'shared'), refs) });
    } else if (op === 'thread') {
      const name = pick(['co', 'co', 'cf', 'cn', 'nothing']);
      const thread = vm.thread(environment, name);
      ops.push({ op, name, made: thread !== null });
      if (thread) threads.push({ thread, done: false });
    } else if (op === 'resume') {
      const index = threads.findIndex(each => !each.done);
      if (index < 0) continue;
      const args = Array.from({ length: whole(0, 2) }, () => engineValue(1, refs));
      const step = vm.resume(threads[index].thread, ...args);
      threads[index].done = step.done;
      tally.resumes++;
      const result = step.done ? (step.error !== undefined ? { error: firstPart(step.error) } : { ended: true }) : { value: encodeValue(step.value, refs) };
      ops.push({ op, index, args: args.map(arg => encodeValue(arg, refs)), result });
    } else if (op === 'same' && refs.length) {
      const first = whole(0, refs.length - 1);
      const second = whole(0, refs.length - 1);
      const result = vm.sameRef(refs[first], refs[second]);
      tally.same += result ? 1 : 0;
      ops.push({ op, first, second, result });
    } else if (op === 'free' && refs.length) {
      const index = whole(0, refs.length - 1);
      vm.free(refs[index]);
      ops.push({ op, index });
    } else if (op === 'fail') {
      const source = pick(['error("stop", 0)', 'error({})', 'error("at")', 'error(12, 0)', 'local t = nil; t.x = 1']);
      const result = vm.run(source, 'fails', environment);
      ops.push({ op: 'run', source, name: 'fails', result: source.startsWith('local') ? (result === null ? null : 'error') : result });
    }
  }
  cases.push({ sources, values: encodeValue(record, refs), ops });
}

write(given, cases, tally);
