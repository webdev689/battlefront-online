// Engine objects and functions through the reference's own `lua.js` on its Fengari: a toy engine, described in each
// case so the port builds the same one, of objects with names or none, fields holding values and other objects,
// methods that echo, count, give several results, nothing, null, objects, lists and records, throw, or call back into
// Lua, objects that answer for missing methods (`__missing`) or may be called (`__call`), and functions of the
// engine's among a script's globals. Random scripts read fields, call methods with `.` and `:`, count results,
// compare objects, key tables by them, write them, call what cannot be called and catch errors; every result is read
// back and the engine's objects given to Lua and back again.
//
// Left out: keys beginning `__`, which the reference's objects hold for themselves (`__wrap`, `__name`).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
new Function('window', readFileSync(join(given.reference, 'public/vendor/fengari/fengari-web.js'), 'utf8'))(globalThis);
const { LuaVM, LuaRef, Multi, loadFengari } = await import(pathToFileURL(join(given.reference, 'public/js/lua.js')).href);
const fengari = await loadFengari();

const pick = list => random.pick(list);
const whole = (low, high) => random.whole(low, high);
const chance = probability => random.chance(probability);

const BEHAVIOURS = ['echo', 'count', 'first', 'nothing', 'null', 'pair', 'throw', 'object', 'list', 'record', 'callback'];
const FIELDS = ['x', 'y', 'name', 'Health', 'owner', 'tags'];
const METHODS = ['Get_Owner', 'Is_Valid', 'Move_To', 'Get_Health', 'Echo', 'Count', 'Pair', 'Throws', 'Call_Back'];

// A value of the toy engine's as the case describes it: other objects by their place.
function fieldValue(objects) {
  return pick([
    () => ['n', encode(pick([0, 1, -3, 2.5, 1e21, NaN]))],
    () => ['s', pick(['', 'Rebel', 'κ', 'x y'])],
    () => ['b', chance(0.5)],
    () => ['u'],
    () => ['o', whole(0, objects - 1)],
    () => ['l', [['n', 1], ['o', whole(0, objects - 1)], ['s', 'z']]],
    () => ['r', [['a', ['n', 1]], ['b', ['o', whole(0, objects - 1)]]]]
  ])();
}

function describe() {
  const objects = whole(1, 4);
  const specs = Array.from({ length: objects }, () => ({
    name: chance(0.8) ? pick(['Unit', 'Player', 'Type', 'Position', 'Thread', 'Reveal']) : null,
    fields: Array.from({ length: whole(0, 3) }, () => [pick(FIELDS), fieldValue(objects)]),
    methods: Array.from({ length: whole(1, 5) }, () => [pick(METHODS), pick(BEHAVIOURS), whole(0, objects - 1)]),
    missing: chance(0.5),
    call: chance(0.4) ? [pick(BEHAVIOURS), whole(0, objects - 1)] : null
  }));
  const functions = Array.from({ length: whole(1, 3) }, () => [pick(BEHAVIOURS), whole(0, objects - 1)]);
  return { specs, functions };
}

// The toy engine built from its description.
function build({ specs, functions }, vm) {
  const objects = specs.map(spec => ({ __wrap: true }));
  const value = held => {
    const [kind, inner] = held;
    if (kind === 'u') return undefined;
    if (kind === 'n') return inner === 'NaN' ? NaN : inner;
    if (kind === 's' || kind === 'b') return inner;
    if (kind === 'o') return objects[inner];
    if (kind === 'l') return inner.map(value);
    return Object.fromEntries(inner.map(([key, item]) => [key, value(item)]));
  };
  const behaviour = (kind, other) => (...args) => {
    if (kind === 'echo') return new Multi(...args);
    if (kind === 'count') return args.length;
    if (kind === 'first') return args[0];
    if (kind === 'nothing') return undefined;
    if (kind === 'null') return null;
    if (kind === 'pair') return new Multi(1, 'two');
    if (kind === 'throw') throw new Error('engine says no');
    if (kind === 'object') return objects[other];
    if (kind === 'list') return [objects[other], 1, 'x'];
    if (kind === 'record') return { a: 1, b: objects[other] };
    const callback = args.find(arg => arg instanceof LuaRef);
    if (!callback) return 'no callback';
    const result = vm.callRef(callback, 5, objects[other]);
    return result.ok ? result.value : 'failed: ' + result.error;
  };
  specs.forEach((spec, place) => {
    const object = objects[place];
    if (spec.name !== null) object.__name = spec.name;
    for (const [key, held] of spec.fields) object[key] = value(held);
    for (const [key, kind, other] of spec.methods) object[key] = behaviour(kind, other);
    if (spec.missing) object.__missing = name => (/^[A-Z]/.test(name) ? () => {} : undefined);
    if (spec.call) object.__call = behaviour(spec.call[0], spec.call[1]);
  });
  return { objects, functions: functions.map(([kind, other]) => behaviour(kind, other)) };
}

// Fengari's words for calling nil, in 5.0's order: "attempt to call a nil value (method 'X')" is 5.0's "attempt to
// call method `X' (a nil value)", its quote read as Fengari's by the port's side.
const CALLED_NIL = /attempt to call a nil value \((\w+) '([^']*)'\)/g;

// A value as the case holds it: engine objects by their place, functions of Lua's by their place among those seen.
function encodeValue(value, objects, refs) {
  if (value === undefined || value === null) return ['u'];
  if (typeof value === 'boolean') return ['b', value];
  if (typeof value === 'number') return ['n', encode(value)];
  if (typeof value === 'string') return ['s', value.replace(CALLED_NIL, "attempt to call $1 '$2' (a nil value)")];
  if (value instanceof LuaRef) {
    let index = refs.indexOf(value);
    if (index < 0) index = refs.push(value) - 1;
    return ['f', index];
  }
  if (objects.includes(value)) return ['o', objects.indexOf(value)];
  if (Array.isArray(value)) return ['l', value.map(item => encodeValue(item, objects, refs))];
  return ['r', Object.keys(value).map(name => [name, encodeValue(value[name], objects, refs)])];
}

// A Lua expression using the engine, its result kept in a global.
function statement(objects, functions, index) {
  const object = () => `obj${whole(0, objects - 1)}`;
  const method = () => pick([...METHODS, 'Missing_Thing']);
  const argument = () => pick(['1', '"a"', 'nil', object(), '{1, 2}', 'function(x, o) return x * 2, o end', 'true']);
  const args = () => Array.from({ length: whole(0, 3) }, argument).join(', ');
  const after = () => Array.from({ length: whole(0, 3) }, () => ', ' + argument()).join('');
  const target = `r${index}`;
  return pick([
    () => `${target} = ${object()}.${pick(FIELDS)}`,
    () => `${target} = {pcall(${object()}.${method()}${after()})}`,
    () => `local o = ${object()} ${target} = {pcall(function() return o:${method()}(${args()}) end)}`,
    () => `local o = ${object()} ${target} = {pcall(function() return o.${method()}(${args()}) end)}`,
    () => `local o = ${object()} ${target} = {pcall(function() return count(o.${method()}(${args()})) end)}`,
    () => `${target} = tostring(${object()})`,
    () => `${target} = type(${object()})`,
    () => `${target} = ${object()} == ${object()}`,
    () => `local o = ${object()} ${target} = o.${method()} == o.${method()}`,
    () => `local t = {[${object()}] = 1} ${target} = t[${object()}]`,
    () => `${target} = type(${object()}.${method()})`,
    () => `${target} = ${object()}[${pick(['1', 'true', '"x"'])}]`,
    () => `${target} = {pcall(${object()}${after()})}`,
    () => `${target} = {pcall(function() return fn${whole(0, functions - 1)}(${args()}) end)}`,
    () => `${target} = {${object()}, {${object()}, k = ${object()}}}`,
    () => `local o = ${object()} ${target} = {pcall(function() return o.${method()}(${args()}) == ${object()} end)}`,
    () => `local t = {[${object()}] = "found"} ${target} = {pcall(function() return t[fn${whole(0, functions - 1)}(${args()})] end)}`
  ])();
}

const cases = [];
const tally = { objects: 0, statements: 0, failures: 0, reads: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const engine = describe();
  const vm = new LuaVM(fengari, { source: () => null });
  const { objects, functions } = build(engine, vm);
  const values = {};
  objects.forEach((object, place) => (values[`obj${place}`] = object));
  functions.forEach((engineFunction, place) => (values[`fn${place}`] = engineFunction));
  const environment = vm.environment(values);
  // Counting results as 5.0 can, which has no `select`: the reference gives a function of `...` its `arg` too.
  vm.run('function count(...) return arg.n end', 'count', environment);
  const refs = [];
  const steps = [];
  const count = whole(1, 12);
  for (let index = 0; index < count; index++) {
    const source = statement(objects.length, functions.length, index);
    const result = vm.run(source, 'story', environment);
    tally.statements++;
    tally.failures += result === null ? 0 : 1;
    steps.push({ source, result, name: `r${index}`, read: encodeValue(vm.read(environment, `r${index}`), objects, refs) });
    tally.reads++;
  }
  const pushed = Array.from({ length: whole(0, 2) }, () => (chance(0.5) ? objects[whole(0, objects.length - 1)] : [objects[0], { k: objects[objects.length - 1] }]));
  for (const value of pushed) {
    vm.set(environment, 'p', value);
    const source = 'q = p r = type(p) == "table" and p[1] == obj0';
    steps.push({ set: encodeValue(value, objects, refs), source, result: vm.run(source, 'set', environment), read: encodeValue(vm.read(environment, 'q'), objects, refs), same: encodeValue(vm.read(environment, 'r'), objects, refs) });
  }
  tally.objects += objects.length;
  cases.push({ engine, steps });
}

write(given, cases, tally);
