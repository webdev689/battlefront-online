// Random scenes through the reference's PathCore: each ship's hazards, the fields it avoids, a free slot near a goal,
// and steps swept plainly and as `findOnce` gathers for a search (its start copied here, but for the slot).
import { Random, encode, encodeAll, options, write } from '../common.mjs';
import { encodeScene, encodeShip, fileScene, freshCore, loadPaths, shipObject, track } from './reference.mjs';

const given = options();
const { worker } = await loadPaths(given);
const random = new Random(given.seed);
// Not a number now and then, -0 and 0; never an infinity, where the reference would file or look for ever.
const number = (low, high, edge = 0.01) => random.number(low, high, edge);
const LAYERS = [1, 2, 4, 8, 15, 3, 6, 12, 0];

function extent(big) {
  const ax = number(5, big ? random.pick([300, 3000, 25000]) : 400),
    sd = number(5, big ? 3000 : 200);
  return { ax, sd, r: random.chance(0.9) ? Math.max(ax, sd) : Math.max(ax, sd) + number(0, 200) };
}

function makeScene() {
  const minX = number(-30000, 0, 0),
    minY = number(-30000, 0, 0);
  const width = random.pick([number(500, 3000, 0), number(3000, 40000, 0)]),
    height = random.pick([number(500, 3000, 0), number(3000, 40000, 0)]);
  const time = number(0, 600, 0);
  const somewhere = () => [minX + number(-0.1, 1.1, 0.005) * width, minY + number(-0.1, 1.1, 0.005) * height];
  const fields = [];
  for (let count = random.whole(0, 6); count > 0; count--) {
    const [x, y] = somewhere();
    fields.push({ x, y, r: number(100, 3000), asteroid: random.chance(0.6), ion: random.chance(0.4), nebula: random.chance(0.2) });
  }
  let id = 1;
  const still = [];
  for (let count = random.whole(0, 40); count > 0; count--) {
    const [x, y] = somewhere(),
      heading = number(-4, 4, 0);
    still.push({
      id: id++, x, y, dx: Math.cos(heading), dy: Math.sin(heading), ext: extent(random.chance(0.05)),
      layer: random.pick(LAYERS), structure: random.chance(0.3)
    });
  }
  const tracks = [];
  for (let count = random.whole(0, 25); count > 0; count--) {
    const ext = extent(false),
      length = random.whole(random.chance(0.05) ? 0 : 1, 6),
      points = [];
    let at = time + (random.chance(0.1) ? number(-20, 20) : 0),
      [x, y] = somewhere();
    for (let index = 0; index < length; index++) {
      points.push([at, x, y]);
      at += random.chance(0.1) ? random.pick([0, 0.01, -1]) : number(0.01, 30);
      x += number(-3000, 3000);
      y += number(-3000, 3000);
    }
    const heading = number(-4, 4, 0);
    tracks.push(track(id++, ext, random.pick(LAYERS), points, [Math.cos(heading), Math.sin(heading)]));
  }
  return { time, min: { x: minX, y: minY }, max: { x: minX + width, y: minY + height }, fields, still, tracks, somewhere };
}

// A ship may ask for a path standing or moving: it is then a still entry or a track of its own, in its own layer.
function makeShip(scene) {
  const [x, y] = scene.somewhere();
  const things = [...scene.still, ...scene.tracks];
  const same = random.chance(0.1) && things.length ? random.pick(things) : null;
  return {
    id: same ? same.id : 1000 + random.whole(0, 1e6), x, y, heading: number(-4, 4), speed: number(0, 300),
    maxSpeed: random.number(0, 400, 0.05), turnRate: number(0, 2), accel: number(0, 60), radius: number(0, 600),
    layer: same ? same.layer : random.pick(LAYERS), ext: extent(random.chance(0.03)), asteroidDamage: random.chance(0.6),
    shielded: random.chance(0.5)
  };
}

const cases = [];
const tally = { slotsMoved: 0, plainHits: [0, 0, 0], gatheredHits: [0, 0, 0], sweeps: 0 };
const hits = (got, into) => [1, 2, 4].forEach((bit, index) => (got & bit ? into[index]++ : 0));
for (let made = 0; made < Number(given.count); made++) {
  const constants = { horizon: random.pick([135, random.number(-1, 300, 0.05)]), staticBonus: random.pick([0, 0, number(-50, 150)]) };
  const ringStep = random.pick([50, number(10, 300, 0)]);
  const core = freshCore(worker, constants, ringStep);
  const scene = makeScene();
  fileScene(worker, scene);
  const ships = [];
  for (let count = random.whole(1, 4); count > 0; count--) ships.push(makeShip(scene));
  const queries = [];
  const fieldIndexes = fields => fields.map(field => scene.fields.indexOf(field));
  const near = () => {
    const things = [...scene.still, ...scene.fields];
    if (things.length && random.chance(0.6)) {
      const thing = random.pick(things);
      return [thing.x + number(-400, 400), thing.y + number(-400, 400)];
    }
    return scene.somewhere();
  };
  const leg = (ship, moving) => {
    let fromX, fromY;
    const start = random.chance(0.1) ? 0 : number(0, 40);
    if (moving && moving.ts.length && random.chance(0.7)) {
      const place = core.at(moving, scene.time + start, {});
      [fromX, fromY] = [place.x + number(-500, 500), place.y + number(-500, 500)];
    } else [fromX, fromY] = random.chance(0.3) ? [ship.x, ship.y] : near();
    const still = random.chance(0.1);
    const toX = still ? fromX : fromX + number(-2000, 2000),
      toY = still ? fromY : fromY + number(-2000, 2000);
    return [fromX, fromY, toX, toY, start, start + (random.chance(0.1) ? 0 : number(0, 30))];
  };
  for (let asked = 0; asked < 6; asked++) {
    const index = random.whole(0, ships.length - 1),
      ship = shipObject(worker, ships[index]),
      goal = near();
    queries.push({ kind: 'hazards', ship: index, out: fieldIndexes(core.hazardsFor(ship)) });
    queries.push({ kind: 'avoided', ship: index, goal: encodeAll(goal), out: fieldIndexes(core.fieldsAvoidedOn(ship, ...goal)) });
    const slot = core.slot(ship, ...goal);
    if (slot) tally.slotsMoved++;
    queries.push({ kind: 'slot', ship: index, goal: encodeAll(goal), out: slot && encodeAll([slot.x, slot.y]) });
  }
  for (let asked = 0; asked < 10; asked++) {
    const index = random.whole(0, ships.length - 1),
      ship = shipObject(worker, ships[index]);
    const moving = scene.tracks.length ? random.pick(core.tracks) : null;
    let avoided = null;
    if (random.chance(0.7)) avoided = fieldIndexes(core.fieldsAvoidedOn(ship, ...near()));
    else core.avoidedFor = null;
    const step = leg(ship, moving),
      stillOnly = random.chance(0.3);
    const got = core.sweep(ship, core.ext(ship), ...step, stillOnly);
    hits(got, tally.plainHits);
    tally.sweeps++;
    queries.push({ kind: 'plain', ship: index, avoided, leg: encodeAll(step), still: stillOnly, out: got });
  }
  for (let asked = 0; asked < 3; asked++) queries.push(gathered(core, scene, ships, near, leg));
  cases.push({ constants: encodeAll([constants.horizon, constants.staticBonus]), ringStep: encode(ringStep), scene: encodeScene(scene), ships: ships.map(encodeShip), queries });
}

// findOnce's start without its slot, given the goal it searches to, then steps swept against what it gathered.
function gathered(core, scene, ships, near, leg) {
  const index = random.whole(0, ships.length - 1),
    ship = shipObject(worker, ships[index]),
    goal = near(),
    loose = random.pick([0, 0, 600, number(0, 1000)]);
  core.fieldsAvoidedOn(ship, ...goal);
  const avoided = core.avoidedFields.map(field => scene.fields.indexOf(field));
  const outline = core.ext(ship),
    speed = Math.max(1, ship.maxSpeed || 40),
    distance = Math.hypot(goal[0] - ship.x, goal[1] - ship.y);
  core.candFor = ship;
  core.cand = core.tracking().filter(moving => moving.o !== ship && (moving.layer & ship.layer) === ship.layer);
  core.index(core.cand, Math.min(core.K.horizon, Math.max(30, (4 * distance) / speed)));
  const inside = entry => {
    const reach = (entry.ext?.r || 0) + outline.r;
    return (
      (entry.x - ship.x) ** 2 + (entry.y - ship.y) ** 2 < (reach + loose) ** 2 ||
      (entry.x - goal[0]) ** 2 + (entry.y - goal[1]) ** 2 < reach * reach
    );
  };
  core.sStill = core.still
    .filter(entry => entry.o !== ship && core.sees(ship, entry.o) && !inside(entry))
    .concat(core.avoidedFields.map(field => ({ field: true, x: field.x, y: field.y, ext: { ax: field.r, sd: field.r, r: field.r } })));
  const sweeps = [];
  for (let swept = 0; swept < 12; swept++) {
    const other = random.chance(0.1) ? random.whole(0, ships.length - 1) : index;
    const mover = other === index ? ship : shipObject(worker, ships[other]);
    const moving = core.cand.length && random.chance(0.8) ? random.pick(core.cand) : core.tracks.length ? random.pick(core.tracks) : null;
    const step = leg(mover, moving),
      stillOnly = random.chance(0.2);
    const got = core.sweep(mover, core.ext(mover), ...step, stillOnly);
    if (other === index) hits(got, tally.gatheredHits);
    tally.sweeps++;
    sweeps.push({ ship: other, leg: encodeAll(step), still: stillOnly, out: got });
    if (other !== index) shipObject(worker, ships[index]);
  }
  core.cand = null;
  core.candFor = null;
  return { kind: 'gathered', ship: index, goal: encodeAll(goal), loose: encode(loose), avoided, sweeps };
}

write(given, cases, tally);
