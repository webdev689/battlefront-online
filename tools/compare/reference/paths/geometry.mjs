// Random cases through pathcore.js's geometry: outlines meeting along their steps (`touch`), the run onto the arrival
// circle (`arrivalTangent`), the time to change speed (`speedTime`), the states a search may spend (`searchBudget`)
// and the route read back from a search's nodes (`routeOf`).
import { Random, encode, encodeAll, options, write } from '../common.mjs';
import { loadPaths } from './reference.mjs';

const given = options();
const { core } = await loadPaths(given);
const random = new Random(given.seed);
const ODD = [NaN, 0, -0, Infinity, -Infinity, -1, 1e-300, 1e300];
const number = (low, high, edge = 0.02) => random.number(low, high, edge, ODD);

// A unit facing, or now and then a facing that is not one.
function facing() {
  if (random.chance(0.05)) return [number(-2, 2, 0.3), number(-2, 2, 0.3)];
  const angle = number(-7, 7, 0.01);
  return [Math.cos(angle), Math.sin(angle)];
}

function extent() {
  if (random.chance(0.1)) return { ax: random.pick([0, number(0, 50)]), sd: random.pick([0, number(0, 50)]) };
  return { ax: number(0, 300), sd: number(0, 300) };
}

function touchCase() {
  const mover = extent(),
    other = extent(),
    [moverX, moverY] = facing(),
    [otherX, otherY] = facing();
  const spread = random.pick([50, 200, 600, 2000]);
  const fromX = number(-spread, spread),
    fromY = number(-spread, spread);
  const still = random.chance(0.15);
  const toX = still ? fromX : fromX + number(-spread, spread),
    toY = still ? fromY : fromY + number(-spread, spread);
  const otherFromX = random.chance(0.05) ? fromX : number(-spread, spread),
    otherFromY = random.chance(0.05) ? fromY : number(-spread, spread);
  const fixed = random.chance(0.4);
  const otherToX = fixed ? otherFromX : otherFromX + number(-spread, spread),
    otherToY = fixed ? otherFromY : otherFromY + number(-spread, spread);
  return touched(mover, other, [moverX, moverY, fromX, fromY, toX, toY, otherX, otherY, otherFromX, otherFromY, otherToX, otherToY]);
}

function touched(mover, other, values) {
  const hit = core.touch(mover, ...values.slice(0, 6), other, ...values.slice(6));
  return { kind: 'touch', mover: encodeAll([mover.ax, mover.sd]), other: encodeAll([other.ax, other.sd]), values: encodeAll(values), hit };
}

// Exact geometry: sizes that are powers of two, facings along the axes and places on a 16-unit lattice, so outlines
// meet exactly at a step's start, its end or between, as random places never do.
const AXES = [[1, 0], [0, 1], [-1, 0], [0, -1]];
function touchEdgeCase() {
  const sizes = [0, 16, 32, 64, 128];
  const mover = { ax: random.pick(sizes), sd: random.pick(sizes) },
    other = { ax: random.pick(sizes), sd: random.pick(sizes) };
  let [moverX, moverY] = random.pick(AXES);
  const [otherX, otherY] = random.pick(AXES);
  const lattice = () => 16 * random.whole(-16, 16);
  let fromX = lattice(),
    fromY = lattice(),
    toX = lattice(),
    toY = lattice();
  const otherFromX = random.chance(0.7) ? 0 : lattice(),
    otherFromY = random.chance(0.7) ? 0 : lattice();
  const fixed = random.chance(0.6);
  let otherToX = fixed ? otherFromX : lattice(),
    otherToY = fixed ? otherFromY : lattice();
  const shape = random.next();
  // A pass by at three-four-five angles, grazing at its middle; and runs ending, or starting, just touching.
  if (shape < 0.45) {
    mover.ax = mover.sd = 32;
    other.ax = other.sd = 64;
    [otherToX, otherToY] = [otherFromX, otherFromY];
    if (shape < 0.15) {
      [moverX, moverY] = [1, 0];
      [fromX, fromY, toX, toY] = [otherFromX - 128, otherFromY + 96, otherFromX + 128, otherFromY + 96];
    } else if (shape < 0.3) [fromX, fromY, toX, toY] = [otherFromX + 200, otherFromY, otherFromX + 96, otherFromY];
    else [fromX, fromY, toX, toY] = [otherFromX + 96, otherFromY, otherFromX + 200, otherFromY];
  }
  return touched(mover, other, [moverX, moverY, fromX, fromY, toX, toY, otherX, otherY, otherFromX, otherFromY, otherToX, otherToY]);
}

function arrival() {
  const radius = random.chance(0.05) ? random.pick([0, -number(0, 100)]) : number(0, 800);
  return { gx: number(-3000, 3000), gy: number(-3000, 3000), face: number(-7, 7), rs: radius, dec: number(-5, 60) };
}

function tangentCase() {
  const goal = arrival(),
    left = random.chance();
  let x, y;
  const where = random.next();
  if (where < 0.08) [x, y] = [goal.gx, goal.gy];
  else if (where < 0.12) {
    // On the circle's centre.
    const ahead = Math.cos(goal.face),
      aside = Math.sin(goal.face);
    [x, y] = left ? [goal.gx - aside * goal.rs, goal.gy + ahead * goal.rs] : [goal.gx + aside * goal.rs, goal.gy - ahead * goal.rs];
  } else if (where < 0.3) [x, y] = [goal.gx + number(-goal.rs * 2, goal.rs * 2), goal.gy + number(-goal.rs * 2, goal.rs * 2)];
  else [x, y] = [number(-4000, 4000), number(-4000, 4000)];
  return tangent(goal, left, x, y, number(-10, 10));
}

// A ship on the goal's facing line, behind or ahead of it, where the run meets the circle at the goal itself.
function tangentEdgeCase() {
  const goal = arrival(),
    left = random.chance(),
    along = random.pick([-1, 1]) * number(0, 3000, 0);
  const heading = random.chance() ? goal.face : number(-10, 10);
  return tangent(goal, left, goal.gx - Math.cos(goal.face) * along, goal.gy - Math.sin(goal.face) * along, heading);
}

function tangent(goal, left, x, y, heading) {
  const out = core.arrivalTangent(x, y, heading, goal.gx, goal.gy, goal.face, goal.rs, left, [0, 0, 0]);
  return { kind: 'tangent', values: encodeAll([x, y, heading, goal.gx, goal.gy, goal.face, goal.rs]), left, out: encodeAll(out) };
}

function speedCase() {
  const from = number(0, 400),
    to = random.chance(0.15) ? from : number(0, 400);
  return speed(from, to, random.pick([number(0, 50), number(0, 3000)]), number(0, 60), number(0, 90));
}

// A distance just the length the change of speed takes.
function speedEdgeCase() {
  const from = random.whole(0, 40) * 4,
    to = random.whole(0, 40) * 4,
    accelerate = random.pick([1, 2, 4, 8, 16]),
    decelerate = random.pick([1, 2, 4, 8, 16]);
  const rate = to < from ? decelerate : accelerate;
  return speed(from, to, Math.abs(from * from - to * to) / (2 * rate), accelerate, decelerate);
}

function speed(from, to, distance, accelerate, decelerate) {
  const values = [from, to, distance, accelerate, decelerate];
  return { kind: 'speed', values: encodeAll(values), out: encode(core.speedTime(...values)) };
}

function budgetCase() {
  const constants = {
    maxExp: random.pick([number(0, 5000), random.whole(0, 5000), number(-10, 10)]),
    tries: random.pick([random.whole(0, 12), 12 * random.next(), NaN, -1, 0]),
    expGrow: random.pick([number(-2, 3), 1.7, 0, 1])
  };
  const values = [constants.maxExp, constants.tries, constants.expGrow];
  return { kind: 'budget', values: encodeAll(values), out: encode(core.searchBudget(constants)) };
}

const OPERATORS = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 15, 16, 17];
function routeCase() {
  const count = random.whole(1, 40),
    nodes = [];
  const goal = random.chance(0.8) ? arrival() : null;
  for (let index = 0; index < count; index++) {
    const parent = index === 0 ? -1 : random.chance(0.8) ? index - 1 : random.whole(0, index - 1);
    let operator = index === 0 ? -1 : random.pick(OPERATORS);
    if (index > 0 && random.chance(0.2)) operator = random.pick([15, 16, 17]);
    const from = nodes[parent];
    const near = from && random.chance(0.5);
    nodes.push({
      x: near ? from.x + number(-600, 600) : number(-5000, 5000),
      y: near ? from.y + number(-600, 600) : number(-5000, 5000),
      heading: number(-8, 8),
      time: from ? from.time + number(0, 20) : 0,
      speed: random.chance(0.2) && from ? from.speed * random.next() : number(0, 300),
      operator,
      parent
    });
  }
  // Now and then the arc's meeting point set on the circle, as the search leaves it.
  if (goal)
    for (const node of nodes)
      if (node.operator === 17 && random.chance(0.5)) {
        const turn = nodes[node.parent];
        if (turn.operator === 15 || turn.operator === 16) {
          const before = nodes[turn.parent];
          const point = core.arrivalTangent(before.x, before.y, before.heading, goal.gx, goal.gy, goal.face, goal.rs, turn.operator === 15, [0, 0, 0]);
          [turn.x, turn.y] = point;
        }
      }
  const column = (Kind, name) => Kind.from(nodes, node => node[name]);
  const end = random.whole(0, count - 1),
    now = number(0, 600);
  const route = core.routeOf(
    column(Float64Array, 'x'), column(Float64Array, 'y'), column(Float64Array, 'speed'), column(Float64Array, 'time'),
    column(Float64Array, 'heading'), column(Int8Array, 'operator'), column(Int32Array, 'parent'), end, now, goal
  );
  return {
    kind: 'route',
    nodes: nodes.map(node => encodeAll([node.x, node.y, node.heading, node.time, node.speed, node.operator, Math.max(0, node.parent)])),
    end,
    now: encode(now),
    arrival: goal && encodeAll([goal.gx, goal.gy, goal.face, goal.rs, goal.dec]),
    route: route.map(point => [...encodeAll([point.x, point.y, point.speed, point.t, point.h, point.close ?? NaN]), point.turn, !!point.arc])
  };
}

const makers = [
  touchCase, touchCase, touchCase, touchEdgeCase, tangentCase, tangentCase, tangentEdgeCase, speedCase, speedEdgeCase,
  budgetCase, routeCase, routeCase
];
const cases = [];
for (let index = 0; index < Number(given.count); index++) cases.push(random.pick(makers)());
const tally = {};
for (const made of cases) tally[made.kind] = (tally[made.kind] || 0) + 1;
tally.touching = cases.filter(made => made.kind === 'touch' && made.hit).length;
write(given, cases, tally);
