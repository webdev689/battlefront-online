// The campaign's global values through the reference's own `globalvalues.js`: random values as Lua's bridge gives
// them (numbers, text, booleans, undefined and null, functions Lua holds, the engine's objects and functions, lists
// and records of them nested past the depth that crosses), named as scripts name them; which cross from a table of
// values (`plainGlobalValues`), in what order, and a battle's taken into a galaxy's story that holds some already
// (`takeBattleGlobalValues`).
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
const load = file => import(pathToFileURL(join(given.reference, 'public/js', file)).href);
const { plainGlobalValues, takeBattleGlobalValues } = await load('game/globalvalues.js');
const { LuaRef } = await load('lua.js');

const NAMES = ['Katanas', 'Locked_Planets', '1', '2', '10', '01', 'x', 'Hero_Dead', '4294967294', '4294967295', ''];

function value(depth) {
  return random.pick([
    () => random.pick([0, 1, -2.5, 1e21, NaN, Infinity, -0]),
    () => random.pick(['', 'Kuat', 'κ']),
    () => random.chance(0.5),
    () => undefined,
    () => null,
    () => new LuaRef(null, 1),
    () => ({ __wrap: true, __name: 'Unit' }),
    () => () => 1,
    () => (depth < 11 ? Array.from({ length: random.whole(0, 3) }, () => value(depth + 1)) : []),
    () => (depth < 11 ? Array.from({ length: random.whole(1, 2) }, () => list(depth + 1)) : []),
    () => (depth < 11 ? record(depth + 1) : {}),
    () => (depth < 11 ? record(depth + 1) : {})
  ])();
}

// Containers alone, lists or records, so a value reaches past the depth that crosses.
function list(depth) {
  const inner = depth < 11 && random.chance(0.8) ? list(depth + 1) : random.whole(1, 9);
  return random.chance(0.5) ? [inner] : { [random.pick(NAMES)]: inner };
}

function record(depth) {
  const made = {};
  for (let count = random.whole(0, 3); count > 0; count--) made[random.pick(NAMES)] = random.chance(0.3) ? list(depth) : value(depth);
  return made;
}

// A value as the case holds it.
function encodeValue(held) {
  if (held === undefined || held === null) return ['u'];
  if (typeof held === 'boolean') return ['b', held];
  if (typeof held === 'number') return ['n', encode(held)];
  if (typeof held === 'string') return ['s', held];
  if (typeof held === 'function') return ['e'];
  if (held instanceof LuaRef) return ['f'];
  if (held.__wrap) return ['o'];
  if (Array.isArray(held)) return ['l', held.map(encodeValue)];
  return ['r', Object.keys(held).map(name => [name, encodeValue(held[name])])];
}

const entries = () => Array.from({ length: random.whole(0, 6) }, () => [random.pick(NAMES), random.chance(0.3) ? list(0) : value(0)]);

const cases = [];
const tally = { values: 0, crossed: 0, taken: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const values = new Map(entries());
  const crossed = plainGlobalValues(values);
  const story = { values: new Map(entries()) };
  const before = [...story.values].map(([name, held]) => [name, encodeValue(held)]);
  const battle = record(0);
  takeBattleGlobalValues(story, battle);
  tally.values += values.size;
  tally.crossed += Object.keys(crossed).length;
  tally.taken += story.values.size;
  cases.push({
    values: [...values].map(([name, held]) => [name, encodeValue(held)]),
    crossed: encodeValue(crossed),
    story: before,
    battle: encodeValue(battle),
    after: [...story.values].map(([name, held]) => [name, encodeValue(held)])
  });
}

write(given, cases, tally);
