// The AI's equations through the reference's own `landbrain.js` (its `tokens` and `parse` made public): random
// equations written well and badly (numbers, strings, names with bracketed parts, operators, signs, random ranges,
// calls, perceptions with parameters, other equations by name in loops, white space of every kind and stray
// characters), parsed and compared whole; then `Reason` working equations and goals' desires out over targets, with
// perceptions answered alike on both sides and random ranges drawn from the seeded stream, and each perception's
// categories and types.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, loadChanged, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
globalThis.location = { search: '?nowasm', href: 'http://localhost/' };
globalThis.SWR_OVERLAY = { read: () => null, readGame: () => null, names: [], whole: false, rank: () => -1 };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
const absolute = file => [`from '${file}'`, `from '${url(file.startsWith('../') ? file.slice(3) : 'game/' + file.slice(2))}'`];
const [brain] = await loadChanged(given, 'ai-equations', [['public/js/game/landbrain.js', [
  ...['../gamedata.js', '../vfs.js', '../xml.js', './simrandom.js'].map(absolute),
  ['function tokens(src)', 'export function tokens(src)'], ['function parse(src)', 'export function parse(src)']]]]);
const { seedSim } = await import(url('game/simrandom.js'));

const NAMES = ['Alpha', 'Beta', 'Gamma', 'Delta', 'REALLYBIG', 'Zero', 'One'];
const SEES = ['Variable_Self.Credits', 'Variable_Enemy.Power', 'Game_Age', 'Planet.Owned', 'X_Y.Z', 'Is_Hero[Tag]'];
const PARAMS = ['Parameter_Category', 'parameter_category', 'Parameter_Type', 'Parameter_Count', 'Other', 'XParameter_Type2'];
const VALUES = ['"Fighter | Bomber"', '"[Corvette|Frigate] tail"', 'Capital', '"[ ]"', '3', '0.5', '"Name"', '', '-', '{'];
const SPACES = [' ', ' ', '', '  ', '\t', '\n', ' ', '\r\n'];
const STRAY = ['@', '!', '.', '[', ']', '"', '$', '`', '1.', '.5', '07', '3abc'];
const space = () => random.pick(SPACES);

function expression(depth) {
  const roll = random.whole(0, depth > 3 ? 2 : 11);
  if (roll === 0) return String(random.pick([0, 1, 2, 3.5, 10, 0.25, 100, 1000000]));
  if (roll === 1) return `Function_${random.pick(NAMES)}.Evaluate`;
  if (roll === 2) {
    const params = Array.from({ length: random.whole(0, 3) }, () => `${random.pick(PARAMS)}${space()}=${space()}${random.pick(VALUES)}`);
    return random.pick(SEES) + (params.length || random.chance(0.2) ? `${space()}{${space()}${params.join(random.pick([',', ', ', ' ']))}${space()}}` : '');
  }
  if (roll <= 6) {
    const op = random.pick(['+', '-', '*', '/', '>', '>=', '<', '<=', '==', '!=', '#', '*', '/']);
    return `${expression(depth + 1)}${space()}${op}${space()}${expression(depth + 1)}`;
  }
  if (roll === 7) return `(${space()}${expression(depth + 1)}${space()})${random.chance(0.1) ? '' : ''}`;
  if (roll === 8) return `-${space()}${expression(depth + 1)}`;
  if (roll === 9) {
    const name = random.pick(['Clamp', 'max', 'MIN', 'Abs', 'clamp']);
    const args = Array.from({ length: random.whole(0, 4) }, () => expression(depth + 1));
    return `${name}${space()}(${args.join(',' + space())})`;
  }
  if (roll === 10) return random.pick(STRAY) + expression(depth + 1);
  return `"${random.pick(['text', '', 'a b'])}"`;
}
const source = () => (random.chance(0.1) ? expression(0) + random.pick(STRAY) + expression(0) : expression(0)) + space();

class Sensed extends brain.Reason {
  see(name, params, t) {
    let n = name.length * 0.5 + params.length;
    for (const [k, v] of params) n += String(k).length * 0.25 + String(v).length;
    return n + (t ? t.v : 0) - 7;
  }
}

const shown = e => {
  switch (e[0]) {
    case 'num': return ['num', String(e[1])];
    case 'call': return ['call', e[1], e[2].map(shown)];
    case 'see': return ['see', e[1], e[2].map(([k, v]) => [k === undefined ? null : String(k), typeof k, v]),
      brain.catParam(e[2]), brain.typeParam(e[2])];
    default: return [e[0], shown(e[1]), shown(e[2])];
  }
};

const cases = [];
const tally = { equations: 0, sees: 0, functions: 0, desires: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const equations = {};
  for (const name of NAMES) if (random.chance(0.6)) equations[name.toUpperCase()] = source();
  const eq = new Map(Object.entries(equations).map(([n, s]) => [n, brain.parse(s)]));
  const goals = { ATTACK: NAMES.filter(() => random.chance(0.4)).map(n => n.toUpperCase()), DEFEND: ['ZERO', 'ONE', 'ALPHA'] };
  const fnOf = new Map(Object.entries(goals).filter(([, l]) => l.length));
  const seed = random.whole(0, 2 ** 32 - 1);
  seedSim(seed);
  const reason = new Sensed({ eq, fnOf });
  const targets = [null, { key: 'P1', v: 3 }, { key: 'P2', v: -1.5 }, { key: '', v: 10 }];
  const steps = [];
  for (let step = random.whole(1, 10); step > 0; step--) {
    const target = random.whole(0, targets.length - 1);
    if (random.chance(0.7)) {
      const name = random.pick([...NAMES, 'Missing']).toUpperCase();
      steps.push({ fn: name, target, answer: encode(reason.fn(name, targets[target])) });
      tally.functions++;
    } else {
      const goal = random.pick(['attack', 'DEFEND', 'none']);
      steps.push({ desire: goal, target, answer: encode(reason.desire(goal, targets[target])) });
      tally.desires++;
    }
  }
  tally.equations += eq.size;
  cases.push({ equations, parsed: Object.fromEntries([...eq].map(([n, e]) => [n, shown(e)])), goals, seed, steps,
    memo: [...reason.memo].map(([k, v]) => [k, encode(v)]) });
}

write(given, cases, tally);
