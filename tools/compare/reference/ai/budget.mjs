// The AI's budget through the reference's own `galacticbudget.js`: random runs of weights set (complete or not, names
// in any case and twice, values not finite, negative and 0), rows reserved, allotted, paid, waited on and released,
// fiscal cycles of every length and income, credits gained and lost and spare credits, with the whole budget compared
// after each step.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, options, write } from '../common.mjs';

const given = options();
const random = new Random(given.seed);
const { GalacticBudget } = await import(pathToFileURL(join(given.reference, 'public/js/game/galacticbudget.js')).href);

const NAMES = ['Military', 'military', 'Infrastructure', 'Research', 'Spy', 'Missing'];
const amount = () => random.pick([0, 0, 1, 50, 100, 250.5, 1000, 3333.3, 12000, -40, random.number(0, 5000)]);
const time = () => random.pick([0, 0, 1, 10, 45, 90.5, 300, -5]);
const limit = () => random.pick([-1, -1, -1, 0, 20, 60, -2]);
const value = () => random.pick([0, 1, 2, 0.5, 10, -3, NaN, Infinity, -Infinity, random.number(0, 5)]);
const dump = b => ({ initialized: b.initialized, duration: encode(b.duration), dirty: b.dirty, spare: encode(b.spare),
  blocked: !!b.blocked, categories: [...b.categories.values()].map(c => [c.name, ...[c.weight, c.oldWeight, c.cash, c.income,
    c.total, c.totalIncome].map(encode), [...c.rows].map(r => rows.indexOf(r))]),
  rows: rows.map(r => [r.category.name, ...[r.requested, r.allocated, r.horizon, r.rate, r.saved, r.immediate, r.minimum].map(encode),
    r.released]) });

let rows;
const cases = [];
const tally = { steps: 0, weights: 0, reserved: 0, refused: 0, paid: 0, cycles: 0, released: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const budget = new GalacticBudget();
  rows = [];
  const steps = [];
  const row = () => (rows.length && random.chance(0.9) ? random.whole(0, rows.length - 1) : null);
  for (let step = random.whole(1, 30); step > 0; step--) {
    const roll = random.pick([0, 1, 2, 2, 3, 3, 4, 4, 4, 5, 6, 7, 8, 9, 10, 11]);
    let op;
    if (roll === 0 || (!budget.initialized && random.chance(0.5))) {
      const values = NAMES.filter(() => random.chance(0.5)).map(name => [name, value()]);
      const credits = random.chance(0.7) ? random.pick([2000, 8000, 30000.5]) : amount(), complete = random.chance(0.85);
      budget.weights(values, credits, complete);
      op = { weights: values.map(([n, v]) => [n, encode(v)]), credits: encode(credits), complete };
      tally.weights++;
    } else if (roll <= 2) {
      const name = random.pick(NAMES), cost = amount(), t = time(), l = limit();
      const r = budget.reserve(name, cost, t, l);
      if (r) rows.push(r);
      op = { reserve: name, cost: encode(cost), time: encode(t), limit: encode(l), answer: r ? rows.length - 1 : null };
      tally[r ? 'reserved' : 'refused']++;
    } else if (roll === 3) {
      const at = row(), sum = at !== null && random.chance(0.6) ? rows[at].requested : amount();
      op = { allocate: at, amount: encode(sum), answer: budget.allocate(at === null ? null : rows[at], sum) };
    } else if (roll === 4) {
      const at = row(), sum = at !== null && random.chance(0.5) ? random.pick([rows[at].allocated, rows[at].allocated / 2, budget.spendable(rows[at])]) : amount();
      const paid = budget.pay(at === null ? null : rows[at], sum);
      op = { pay: at, amount: encode(sum), answer: paid === false ? null : encode(paid) };
      if (paid !== false) tally.paid++;
    } else if (roll === 5 && rows.length) {
      const at = random.whole(0, rows.length - 1), cost = amount();
      op = { wait: at, cost: encode(cost), answer: encode(budget.wait(rows[at], cost)) };
    } else if (roll === 6) {
      const at = row();
      op = { spendable: at, answer: encode(budget.spendable(at === null ? null : rows[at])) };
    } else if (roll === 7) {
      const name = random.pick(NAMES), cost = amount(), t = time(), l = limit();
      op = { ask: name, cost: encode(cost), time: encode(t), limit: encode(l),
        answer: [encode(budget.available(name, t, l)), budget.admits(name, cost, t, l)] };
    } else if (roll === 8) {
      const income = amount(), credits = amount(), duration = random.pick([0, 1, 30, 45, 45, 60.5]);
      budget.fiscal(income, credits, duration);
      op = { fiscal: encode(income), credits: encode(credits), duration: encode(duration) };
      tally.cycles++;
    } else if (roll === 9) {
      const sum = amount();
      budget.creditChange(sum);
      op = { change: encode(sum) };
    } else if (roll === 10) {
      const at = row();
      budget.release(at === null ? null : rows[at]);
      op = { release: at };
      tally.released++;
    } else {
      const spare = random.pick([0, 10, 500.5]);
      budget.spare = spare;
      budget.service();
      op = { spare: encode(spare) };
    }
    steps.push({ op, state: dump(budget) });
    tally.steps++;
  }
  cases.push({ steps });
}

write(given, cases, tally);
