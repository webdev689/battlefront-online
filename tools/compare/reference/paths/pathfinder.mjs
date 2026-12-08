// Random battles through the reference's own `Pathfinder` (pathfind.js), run as its lockstep mode runs it where there
// is no route thread: each step the battle is filed (`sync`), then each ship asks where to steer (`next`) and moves,
// while ships die, jump, take new orders and look up each other's courses (`trackOf`). Each event is written for the
// port to replay, with what the reference answered. A battle the reference would never end is made again.
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Random, encode, encodeAll, loadChanged, options, useLibm, write } from '../common.mjs';
import { PATHCORE } from './reference.mjs';

const given = options();
useLibm(given.libm);
// pathfind.js loads its WebAssembly search unless the page says not to; Node has no route threads to start.
globalThis.location = { search: '?nowasm' };
const url = file => pathToFileURL(join(given.reference, 'public/js', file)).href;
// pathfind.js copied beside the core with its loop guards, its other imports the reference's own.
const IMPORTS = [
  ["from '../diag.js'", `from '${url('diag.js')}'`],
  ["from '../gamedata.js'", `from '${url('gamedata.js')}'`],
  ["from './desyncreport.js'", `from '${url('game/desyncreport.js')}'`]
];
const [, { Pathfinder }] = await loadChanged(given, 'pathfinder', [
  ['public/js/game/pathcore.js', PATHCORE],
  ['public/js/game/pathfind.js', IMPORTS]
]);
const { ObjType, db } = await import(url('gamedata.js'));
const { World, LOGIC_FPS } = await import(url('game/sim.js'));

const random = new Random(given.seed);
const number = (low, high) => random.number(low, high);
const PI = Math.PI;
const LAYERS = [1, 1, 2, 2, 4, 4, 8, 3, 6, 15];
const THROUGH = [0, 0, 0, 0, 4, 8, 16, 12, 28];
const KEYS = ['maxExp', 'coef', 'minObs', 'xy', 'rots', 'tries', 'expGrow', 'rotInc', 'fwdInc', 'occR', 'staticBonus',
  'waitCost', 'waitDist', 'slowK', 'cutK', 'offMap', 'horizon', 'alignK', 'matchFace', 'pen180'];
const wrap = angle => Math.atan2(Math.sin(angle), Math.cos(angle));

// The game's constants, with the states a try may spend often cut, so that the battles stay quick.
function constants() {
  const values = {
    SpacePathfindMaxExpansions: random.pick([3500, random.whole(100, 1500), random.whole(20, 400), random.whole(5, 60)]),
    SpacePathingTries: random.pick([6, random.whole(1, 6)]),
    MaxRotationsSpace: random.pick([24, random.whole(6, 32)]),
    XYExpansionDistanceSpace: random.pick([300, number(80, 600)]),
    SpaceStaticObstacleAvoidanceBonusDistance: random.pick([0, 0, number(0, 120)]),
    SpaceObjectTrackingInterval: random.pick([90, number(20, 150)]),
    DestinationSearchRadiusIncrementSpace: random.pick([50, number(5, 200)])
  };
  const object = new ObjType('GameConstants', 'GameConstants');
  for (const [key, value] of Object.entries(values)) object.props.set(key.toLowerCase(), [String(value)]);
  return object;
}

function unit(id, kind, min, max) {
  const structure = kind === 'structure',
    standing = kind === 'standing';
  const reach = structure ? number(150, 900) : number(15, 280);
  const long = structure ? reach : reach * number(0.6, 1),
    wide = structure ? reach : reach * number(0.3, 1);
  const type = new ObjType('SpaceUnit', 'Unit' + id);
  // An obstacle offset, which the path finder reads for structures alone.
  if (random.chance(structure ? 0.5 : 0.15))
    type.props.set('space_obstacle_offset', [`${random.whole(-200, 200)}, ${random.whole(-200, 200)}`]);
  // Now and then a top speed of 2, which a ship flies at exactly, the least it counts as moving at.
  const maxSpeed = structure ? 0 : random.chance(0.05) ? 2 : random.pick([number(20, 220), number(20, 220), 0]),
    flies = !structure && !(standing && maxSpeed === 0);
  return {
    id,
    type,
    scale: random.pick([1, 1, 1.5]),
    isStructure: structure,
    x: number(min.x, max.x) * 0.85,
    y: number(min.y, max.y) * 0.85,
    // One that never moves may have no heading.
    heading: flies || random.chance(0.8) ? number(-PI, PI) : undefined,
    speed: structure || standing ? 0 : number(0, 60),
    maxSpeed,
    turnRate: number(0.2, 2),
    accel: number(5, 80),
    radius: random.chance(0.9) ? reach : number(5, 400),
    layer: random.pick(LAYERS),
    pathExt: { ax: long, sd: wide, r: Math.max(long, wide) },
    asteroidDamage: random.chance(0.6),
    maxShield: random.chance(0.6) ? 100 : 0,
    dead: false,
    hyper: null,
    order: null
  };
}

let orders = 0;
// A move to a place, now and then on a facing or to stop there; or after another ship, at a chasing distance. The
// place is often beside a structure, or past one from the ship, where the way is not straight.
function order(ship, units, min, max, group = 1) {
  const target = random.chance(0.25) ? random.pick(units.filter(other => other !== ship && !other.isStructure)) : null,
    structures = units.filter(other => other.isStructure);
  let x = number(min.x, max.x) * 0.95,
    y = number(min.y, max.y) * 0.95;
  const near = random.chance(0.15);
  if (near) {
    // Close by and on a facing, which a small budget may not find a way to, nor a detour within one cell.
    const angle = number(-PI, PI),
      distance = number(20, 200);
    [x, y] = [ship.x + Math.cos(angle) * distance, ship.y + Math.sin(angle) * distance];
  } else if (structures.length && random.chance(0.6)) {
    const by = random.pick(structures),
      reach = by.pathExt.r * number(0.3, 1.6),
      angle = number(-PI, PI);
    [x, y] = random.chance(0.5)
      ? [by.x + Math.cos(angle) * reach, by.y + Math.sin(angle) * reach]
      : [2 * by.x - ship.x + Math.cos(angle) * reach, 2 * by.y - ship.y + Math.sin(angle) * reach];
  }
  return {
    id: ++orders,
    group,
    through: random.pick(THROUGH),
    target,
    x: target ? undefined : Math.max(min.x, Math.min(max.x, x)),
    y: target ? undefined : Math.max(min.y, Math.min(max.y, y)),
    face: !target && (near || random.chance(0.3)) ? number(-PI, PI) : undefined,
    park: !target && random.chance(0.4),
    chase: target && random.chance(0.6) ? number(50, 700) : 0
  };
}

const goalOf = o => (o.target ? { x: o.target.x, y: o.target.y } : { x: o.x, y: o.y });

// The harness's own flight: toward the waypoint (or the goal, where there is none) at its speed, turning and
// changing speed at the ship's rates. The port replays where each ship went, so this need not match anything.
function fly(ship, wp, goal, dt) {
  const to = wp || goal,
    want = Math.atan2(to.y - ship.y, to.x - ship.x),
    most = ship.turnRate * dt,
    turn = Math.max(-most, Math.min(most, wrap(want - ship.heading)));
  ship.heading = wrap(ship.heading + turn);
  const far = (to.x - ship.x) ** 2 + (to.y - ship.y) ** 2 > 40 * 40,
    top = !far && !wp ? 0 : wp && wp.speed !== undefined ? Math.min(ship.maxSpeed, wp.speed) : ship.maxSpeed,
    change = ship.accel * dt;
  ship.speed = Math.max(0, ship.speed + Math.max(-change, Math.min(change, top - ship.speed)));
  ship.x += Math.cos(ship.heading) * ship.speed * dt;
  ship.y += Math.sin(ship.heading) * ship.speed * dt;
}

const encodeExtent = ext => encodeAll([ext.ax, ext.sd, ext.r]);
const encodeOrder = o =>
  o ? { id: o.id, group: o.group, through: o.through, goal: o.target ? null : encodeAll([o.x, o.y]) } : null;
// A unit as the port keeps it: what the path finder reads of it as a solid object and as a ship asking its way.
const encodeUnit = (finder, o) => ({
  at: encodeAll([o.id, o.x, o.y, o.heading, o.speed, o.maxSpeed, o.turnRate, o.accel, o.radius, o.layer]),
  extent: encodeExtent(o.pathExt),
  structure: o.isStructure,
  offset: finder.offsetOf(o) ? encodeAll(finder.offsetOf(o)) : null,
  hazards: [o.asteroidDamage, o.maxShield > 0],
  hyper: !!o.hyper,
  order: encodeOrder(o.order)
});
const encodeField = field => encodeAll([field.x, field.y, field.r, field.asteroid, field.ion, field.nebula]);
function encodeRoute(route) {
  if (!route) return null;
  const points = route.pts,
    last = points && points.length ? points[points.length - 1] : null;
  return {
    goal: encodeAll([route.gx, route.gy]),
    face: route.face === undefined ? null : encode(route.face),
    points: points ? points.length : -1,
    next: route.i,
    partial: !!(last && last.partial),
    last: last ? encodeAll([last.x, last.y, last.t, last.speed, last.h]) : null,
    times: encodeAll([route.ver, route.check, route.again]),
    order: route.order ? route.order.id : null
  };
}

async function battle(steps) {
  const width = number(3000, 12000),
    height = random.chance(0.5) ? width : number(3000, 12000);
  const min = { x: -width / 2, y: -height / 2 },
    max = { x: width / 2, y: height / 2 };
  const field = () => {
    const kind = random.whole(1, 7);
    return { x: number(min.x, max.x) * 0.6, y: number(min.y, max.y) * 0.6, r: number(200, 1500),
      asteroid: !!(kind & 1), ion: !!(kind & 2), nebula: !!(kind & 4) };
  };
  const world = { time: number(0, 100), min, max, fields: Array.from({ length: random.whole(0, 5) }, field), solid: [] };
  world.hazardous = World.prototype.hazardous;
  db.constants = constants();
  const finder = new Pathfinder(world);
  // Its budget of states is set once the WebAssembly it does not load is given up.
  await finder.deterministic();
  // What the battles reach, counted for the tally: searches, routes held, kept and found again.
  for (const [name, counted] of [['find', () => true], ['holdOld', held => held], ['stillGood', kept => kept]]) {
    const own = finder[name].bind(finder);
    finder[name] = (...given) => {
      const answer = own(...given);
      if (counted(answer)) reached[name]++;
      return answer;
    };
  }
  const kinds = [
    ...Array.from({ length: random.whole(2, 24) }, () => 'ship'),
    ...Array.from({ length: random.whole(0, 6) }, () => 'structure'),
    ...Array.from({ length: random.whole(0, 8) }, () => 'standing')
  ];
  const units = kinds.map((kind, index) => unit(index + 1, kind, min, max));
  // Some ships start pressed against a structure or a standing ship, where a way out may not be found at all.
  const blockers = units.filter(u => u.isStructure || u.speed === 0);
  for (const u of units) {
    if (u.isStructure || !blockers.length || !random.chance(0.35)) continue;
    const by = random.pick(blockers.filter(other => other !== u));
    if (!by) continue;
    const angle = number(-PI, PI),
      gap = (by.pathExt.r + u.pathExt.r) * number(0.85, 1.3);
    u.x = by.x + Math.cos(angle) * gap;
    u.y = by.y + Math.sin(angle) * gap;
    u.heading = angle + PI + number(-0.6, 0.6);
  }
  // Now and then a slow ship walled in once it has its route, so that a search fails and it keeps the route it had.
  // One standing ship is in its way from the start, so the route bends; the rest come out of hyperspace: a tight ring
  // that fills the detour's cells round it, and a wider one past where a loose start leaves ships out.
  const ringed = random.chance(0.3) ? units.find(u => !u.isStructure && u.maxSpeed > 0) : null,
    ring = [];
  if (ringed) {
    Object.assign(ringed, { speed: 0, maxSpeed: number(3, 6) });
    const toward = number(-PI, PI),
      inner = ringed.pathExt.r * number(1, 1.5) + 40,
      outer = number(120, 200),
      walls = [
        [inner, (inner + ringed.pathExt.r) * 1.1 + 15, 8],
        [outer, outer + ringed.pathExt.r + 700, 0]
      ];
    walls[1][2] = Math.ceil((2 * PI * walls[1][1]) / (outer * 1.6));
    const far = walls[1][1] * number(1.5, 3);
    ringed.order = Object.assign(order(ringed, units, min, max), {
      target: null,
      x: Math.max(min.x, Math.min(max.x, ringed.x + Math.cos(toward) * far)),
      y: Math.max(min.y, Math.min(max.y, ringed.y + Math.sin(toward) * far)),
      face: undefined,
      park: false,
      chase: 0
    });
    for (const [reach, radius, count] of walls)
      for (let k = 0; k < count; k++) {
        const angle = toward + (k / count) * 2 * PI,
          blocker = unit(units.length + 1, 'standing', min, max);
        Object.assign(blocker, {
          x: ringed.x + Math.cos(angle) * radius,
          y: ringed.y + Math.sin(angle) * radius,
          maxSpeed: 0,
          layer: 15,
          pathExt: { ax: reach, sd: reach, r: reach },
          hyper: ring.length || k ? { shown: false } : null
        });
        units.push(blocker);
        if (blocker.hyper) ring.push(blocker);
      }
  }
  // Once walled in, it may be given a new order to the same goal, of one ship or a group; and the wall may go again,
  // opening the way a search found none on.
  const closeAt = random.whole(1, 3),
    regroupAt = random.chance(0.6) ? closeAt + random.whole(5, 60) : -1,
    openAt = random.chance(0.7) ? Math.max(closeAt, regroupAt) + random.whole(10, 80) : -1;
  const ships = units.filter(u => !u.isStructure && !(u.speed === 0 && u.maxSpeed === 0));
  for (const ship of ships) {
    if (ship === ringed) continue;
    if (random.chance(0.2) && ships.length > 1) {
      const shared = order(ship, units, min, max, random.whole(2, 4));
      ship.order = shared;
      random.pick(ships.filter(other => other !== ringed)).order = shared;
    } else if (random.chance(0.9)) ship.order = order(ship, units, min, max);
  }
  const fullAt = new Set();
  const events = [],
    start = units.map(o => encodeUnit(finder, o)),
    fields = world.fields.map(encodeField);
  const dt = 1 / LOGIC_FPS;
  for (let step = 0; step < steps; step++) {
    // Now and then the clock is set back, which the path finder allows for.
    world.time += random.chance(0.004) ? -number(0.1, 3) : dt;
    if (step === closeAt)
      for (const blocker of ring) {
        blocker.hyper = null;
        events.push({ event: 'hyper', id: blocker.id, on: false });
      }
    if (step === openAt)
      for (const blocker of ring) {
        blocker.hyper = { shown: false };
        events.push({ event: 'hyper', id: blocker.id, on: true });
      }
    if (ringed && step === regroupAt) {
      ringed.order = { ...ringed.order, id: ++orders, group: random.pick([1, 2, 3]) };
      events.push({ event: 'order', id: ringed.id, order: encodeOrder(ringed.order) });
    }
    if (random.chance(0.01)) {
      const added = field();
      world.fields.push(added);
      events.push({ event: 'field', field: encodeField(added) });
    }
    // A structure lost now and then, which sends every ship to look for its way again.
    const standingStructures = units.filter(u => u.isStructure && !u.dead);
    if (standingStructures.length && random.chance(0.015)) {
      const gone = random.pick(standingStructures);
      gone.dead = true;
      events.push({ event: 'dead', id: gone.id });
    }
    world.solid = units.filter(u => !u.dead && !u.hyper);
    finder.sync();
    if (step > 0 && finder.version !== events.findLast(e => e.event === 'sync').out[0]) reached.versions++;
    events.push({ event: 'sync', time: encode(world.time), out: [finder.version, finder.still.length] });
    for (const ship of ships) {
      if (random.chance(0.003)) {
        const gone = random.pick(units);
        gone.dead = true;
        events.push({ event: 'dead', id: gone.id });
      }
      if (random.chance(0.003)) {
        const jumper = random.pick(ships);
        jumper.hyper = jumper.hyper ? null : { shown: false };
        events.push({ event: 'hyper', id: jumper.id, on: !!jumper.hyper });
      }
      if (ship !== ringed && random.chance(0.02)) {
        const was = ship.order;
        // Now and then the same goal on another facing, or none.
        if (was && !was.target && random.chance(0.25))
          ship.order = { ...was, id: ++orders, face: was.face === undefined ? number(-PI, PI) : undefined };
        else ship.order = random.chance(0.85) ? order(ship, units, min, max) : null;
        events.push({ event: 'order', id: ship.id, order: encodeOrder(ship.order) });
      }
      if (random.chance(0.01)) {
        const looked = random.pick(units),
          track = finder.trackOf(looked);
        events.push({
          event: 'track',
          id: looked.id,
          out: track ? { points: track.ts.length, last: encodeAll([track.ts.at(-1), track.xs.at(-1), track.ys.at(-1)]),
            box: encodeAll([track.minx, track.miny, track.maxx, track.maxy]) } : null
        });
      }
      if (ship.dead || ship.hyper || !ship.order) continue;
      const o = ship.order,
        goal = goalOf(o),
        wp = finder.next(ship, goal, o.park, o.face, o.chase);
      const asked = {
        event: 'next',
        id: ship.id,
        goal: encodeAll([goal.x, goal.y]),
        park: o.park,
        face: o.face === undefined ? null : encode(o.face),
        chase: encode(o.chase),
        out: {
          waypoint: wp ? [...encodeAll([wp.x, wp.y]), !!wp.via, wp.speed === undefined ? null : encode(wp.speed)] : null,
          route: encodeRoute(ship.route),
          slot: ship.slotAt ? encodeAll([ship.slotAt.x, ship.slotAt.y]) : null
        }
      };
      if (finder.spent >= 6 && finder.stepAt === world.time && !fullAt.has(world.time)) {
        fullAt.add(world.time);
        reached.fullSteps++;
      }
      if (ship.route && ship.route.check === world.time + 0.05) reached.deferred++;
      fly(ship, wp, goal, dt);
      asked.moved = encodeAll([ship.x, ship.y, ship.heading, ship.speed]);
      events.push(asked);
    }
  }
  return {
    constants: encodeAll(KEYS.map(key => finder.K[key])),
    ringStep: encode(finder.ringStep),
    min: encodeAll([min.x, min.y]),
    max: encodeAll([max.x, max.y]),
    fields,
    units: start,
    events
  };
}

const cases = [];
const reached = { find: 0, holdOld: 0, stillGood: 0, deferred: 0, fullSteps: 0, versions: 0 };
const tally = { battles: 0, endless: 0, nexts: 0, routes: 0, nothing: 0, straight: 0, partial: 0, parked: 0, reached };
while (cases.length < Number(given.count)) {
  let made;
  try {
    made = await battle(random.whole(40, 160));
  } catch (error) {
    if (!/never ends|table full/.test(error.message)) throw error;
    tally.endless++;
    continue;
  }
  cases.push(made);
  tally.battles++;
  for (const event of made.events) {
    if (event.event !== 'next') continue;
    tally.nexts++;
    const route = event.out.route;
    if (route && route.points > 0) tally.routes++;
    if (route && route.points === 0) tally.nothing++;
    if (route && route.points === -1) tally.straight++;
    if (route && route.partial) tally.partial++;
    if (event.out.slot) tally.parked++;
  }
}
write(given, cases, tally);
