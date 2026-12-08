// Random searches through the reference's `engineFind` and `find`, and finds at the detour's edges: what each found,
// its detour mark, its route to the bit and the states it spent. Where the reference never ends it is stopped.
import { Random, encode, encodeAll, options, write } from '../common.mjs';
import { encodeScene, encodeShip, fileScene, freshCore, loadPaths, shipObject, track } from './reference.mjs';

const given = options();
const { worker, core: pathcore } = await loadPaths(given);
const random = new Random(given.seed);
const number = (low, high, edge = 0.005) => random.number(low, high, edge);
const LAYERS = [1, 1, 1, 2, 4, 3, 6, 15];
const PI = Math.PI;
// The order the comparison reads the constants in.
const KEYS = ['maxExp', 'coef', 'minObs', 'xy', 'rots', 'tries', 'expGrow', 'rotInc', 'fwdInc', 'occR', 'staticBonus',
  'waitCost', 'waitDist', 'slowK', 'cutK', 'offMap', 'horizon', 'alignK', 'matchFace', 'pen180'];

// About the game's, and far from them.
const makeConstants = () => ({
  maxExp: random.pick([3500, 3500, random.whole(0, 6000), number(1, 800)]),
  coef: random.pick([0.66, number(0.05, 1.5)]),
  minObs: random.pick([15, number(0, 40)]),
  xy: random.pick([300, number(30, 800)]),
  rots: random.pick([24, random.whole(2, 48)]),
  tries: random.pick([6, random.whole(1, 8), number(0.5, 7)]),
  expGrow: random.pick([1.7, number(0.5, 3)]),
  rotInc: random.pick([0.5, number(0, 2)]),
  fwdInc: random.pick([0.5, number(0, 2)]),
  occR: random.pick([1.2, number(0, 3)]),
  staticBonus: random.pick([0, 0, number(-50, 150)]),
  waitCost: random.pick([0.8, number(0, 2)]),
  waitDist: random.pick([20, number(1, 200)]),
  slowK: random.pick([0.2, number(0.01, 1)]),
  cutK: random.pick([0.25, number(0, 1)]),
  offMap: random.pick([20, number(1, 50)]),
  horizon: random.pick([135, number(10, 300)]),
  alignK: random.pick([0.6, number(0, 2)]),
  matchFace: random.pick([(10 * PI) / 180, number(0.001, 1)]),
  pen180: random.pick([1.5, number(0, 3)])
});

function extent(big) {
  const ax = number(10, big ? 1500 : 300),
    sd = number(10, big ? 1500 : 200);
  return { ax, sd, r: random.chance(0.95) ? Math.max(ax, sd) : Math.max(ax, sd) + number(0, 100) };
}

// Things on and about the way from the ship to its goal, moving ships crossing it, and some clutter.
function makeSearch() {
  const width = random.pick([number(3000, 8000, 0), number(8000, 30000, 0)]),
    height = random.pick([width, number(3000, 30000, 0)]);
  const min = { x: -width / 2, y: -height / 2 },
    max = { x: width / 2, y: height / 2 },
    time = number(0, 300, 0);
  const startX = number(min.x, max.x, 0) * 0.9,
    startY = number(min.y, max.y, 0) * 0.9;
  const direction = number(-PI, PI, 0),
    distance = random.pick([number(30, 400, 0), number(400, 3000, 0), number(3000, 9000, 0)]);
  const goalX = startX + Math.cos(direction) * distance,
    goalY = startY + Math.sin(direction) * distance;
  const along = share => [startX + (goalX - startX) * share, startY + (goalY - startY) * share];
  const anywhere = () => [number(min.x, max.x, 0), number(min.y, max.y, 0)];
  const scatter = size => number(-size, size, 0);
  let id = 1;
  const still = [];
  for (let count = random.whole(0, 10); count > 0; count--) {
    const [x, y] = random.chance(0.8) ? along(number(-0.1, 1.1, 0)) : anywhere();
    const heading = number(-4, 4, 0);
    still.push({
      id: id++, x: x + scatter(400), y: y + scatter(400), dx: Math.cos(heading), dy: Math.sin(heading),
      ext: extent(random.chance(0.15)), layer: random.pick(LAYERS), structure: random.chance(0.3)
    });
  }
  const fields = [];
  for (let count = random.whole(0, 3); count > 0; count--) {
    const [x, y] = random.chance(0.7) ? along(number(0, 1, 0)) : anywhere();
    fields.push({
      x: x + scatter(800), y: y + scatter(800), r: number(100, 1500),
      asteroid: random.chance(0.7), ion: random.chance(0.4), nebula: random.chance(0.2)
    });
  }
  const tracks = [];
  for (let count = random.whole(0, 6); count > 0; count--) {
    const [crossX, crossY] = along(number(0, 1, 0)),
      crossing = number(0, 60, 0),
      speed = number(20, 400, 0),
      heading = number(-PI, PI, 0);
    const length = random.whole(1, 5),
      points = [];
    let at = time + crossing - 40,
      x = crossX - Math.cos(heading) * speed * 40,
      y = crossY - Math.sin(heading) * speed * 40;
    for (let index = 0; index < length; index++) {
      points.push([at, x, y]);
      const step = number(5, 40, 0),
        turn = heading + scatter(0.6);
      at += step;
      x += Math.cos(turn) * speed * step;
      y += Math.sin(turn) * speed * step;
    }
    tracks.push(track(id++, extent(false), random.pick(LAYERS), points, [Math.cos(heading), Math.sin(heading)]));
  }
  const maxSpeed = random.pick([number(40, 400), number(40, 400), 0, NaN]);
  const ship = {
    id: 1000 + random.whole(0, 1e6), x: startX, y: startY, heading: number(-4, 4),
    speed: random.pick([0, number(0, 400), maxSpeed]), maxSpeed, turnRate: random.pick([number(0.1, 2), number(0.1, 2), 0]),
    accel: random.pick([number(5, 100), number(5, 100), 0]), radius: number(10, 300), layer: random.pick(LAYERS),
    ext: extent(random.chance(0.05)), asteroidDamage: random.chance(0.7), shielded: random.chance(0.5)
  };
  if (random.chance(0.1) && still.length) {
    const standing = random.pick(still);
    ship.id = standing.id;
    ship.layer = standing.layer;
  }
  const face = random.chance(0.5) ? undefined : random.chance(0.95) ? number(-4, 4) : NaN;
  const goal = [goalX + (random.chance(0.05) ? scatter(20000) : 0), goalY];
  return { scene: { time, min, max, fields, still, tracks }, ship, goal, face };
}

// Maps tiny, inside out, far wider than the game's (the widest with no moving ships, which the port indexes none on)
// or not a number; things in the way of every reach; few states; a ship or goal not a number or off the map.
function atTheEdges(constants, search, budget) {
  const scene = search.scene;
  constants.maxExp = random.pick([constants.maxExp, random.whole(5, 300), random.whole(5, 300)]);
  const map = random.pick(['kept', 'kept', 'tiny', 'inside out', 'huge', 'not a number', 'wide']);
  if (map === 'tiny') scene.max = { x: scene.min.x + number(0, 2, 0), y: scene.min.y + number(0, 2, 0) };
  if (map === 'inside out') [scene.min, scene.max] = [scene.max, scene.min];
  if (map === 'huge') {
    scene.min = { x: -1e6, y: -1e6 };
    scene.max = { x: 1e6, y: number(-1e6, 1e6, 0) };
    scene.tracks = [];
  }
  if (map === 'not a number') scene.max = { x: NaN, y: scene.max.y };
  if (map === 'wide') {
    scene.min = { x: -2.5e5, y: -2.5e5 };
    scene.max = { x: 2.5e5, y: number(-2.5e5, 2.5e5, 0) };
  }
  for (const entry of scene.still)
    if (random.chance(0.2)) entry.ext = { ...entry.ext, r: random.pick([number(500, 5000, 0), 0, NaN]) };
  for (const field of scene.fields) if (random.chance(0.2)) field.r = random.pick([number(2000, 10000, 0), Infinity, NaN]);
  if (random.chance(0.1)) search.ship.radius = random.pick([NaN, 0, 1000, -50]);
  if (random.chance(0.05)) search.ship.x = NaN;
  if (random.chance(0.05)) search.goal = [NaN, search.goal[1]];
  if (random.chance(0.1)) search.goal = [search.goal[0] + random.pick([-1, 1]) * number(20000, 80000, 0), search.goal[1]];
  if (random.chance(0.1)) search.face = random.pick([NaN, Infinity, 0]);
  return random.pick([budget, number(0, 2000, 0), Infinity]);
}

const encodeRoute = points =>
  points && points.map(point => encodeAll([point.x, point.y, point.speed, point.t, point.h, point.turn, point.close, !!point.arc]));

const cases = [];
const tally = { straight: 0, route: 0, nothing: 0, detour: 0, partial: 0, endless: 0, edges: 0, finds: 0, states: 0 };
for (let made = 0; made < Number(given.count); made++) {
  const constants = makeConstants(),
    ringStep = random.pick([50, number(10, 200, 0)]),
    search = makeSearch(),
    detouring = random.chance(0.5);
  let budget = random.pick([Infinity, pathcore.searchBudget(constants), number(0, 30000, 0)]);
  const edges = detouring && random.chance(0.3);
  if (edges) budget = atTheEdges(constants, search, budget);
  const core = freshCore(worker, constants, ringStep);
  core.expBudget = budget;
  fileScene(worker, search.scene);
  const ship = shipObject(worker, search.ship);
  let points = null,
    threw = null;
  try {
    points = (detouring ? core.find : core.engineFind).call(core, ship, ...search.goal, search.face);
  } catch (error) {
    threw = String(error);
  }
  const end = points && points.length ? points[points.length - 1] : null;
  const answer = { points: encodeRoute(points), detour: !!end?.detour, partial: !!end?.partial, states: encode(core.statesUsed), threw };
  tally[threw ? 'endless' : points === null ? 'straight' : points.length ? 'route' : 'nothing']++;
  tally.detour += answer.detour;
  tally.partial += answer.partial;
  tally.edges += edges;
  tally.finds += detouring;
  tally.states += Number(core.statesUsed) || 0;
  cases.push({
    constants: encodeAll(KEYS.map(key => constants[key])), ringStep: encode(ringStep), budget: encode(budget),
    scene: encodeScene(search.scene), ship: encodeShip(search.ship), goal: encodeAll(search.goal),
    face: search.face === undefined ? null : encode(search.face), find: detouring, answer
  });
}

write(given, cases, tally);
