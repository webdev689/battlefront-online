// The reference's path files as the comparisons run them, and what the scene and search comparisons share: a core
// made and its scene filed by the route thread's own code (pathworker.js), ships as the battle thread has them.
import { encode, encodeAll, loadChanged, useLibm } from '../common.mjs';

// pathcore.js's two endless loops made to throw, so a comparison ends where the reference never would.
export const PATHCORE = [
  // A detour's way back from a start that is not a number.
  [
    'for (let index = end; index !== start; index = parent[index])',
    'for (let index = end, steps = 0; index !== start; index = parent[index]) ' +
      'if (!(++steps <= count + 2)) throw new Error("detour way never ends"); else'
  ],
  // The search's table full.
  [
    'while (HGEN[i] === gen && HKEY[i] !== key) i = (i + 1) & HMASK;',
    'let spins = 0; while (HGEN[i] === gen && HKEY[i] !== key) ' +
      '{ i = (i + 1) & HMASK; if (++spins > 1e7) throw new Error("table full"); }'
  ]
];

// pathworker.js run outside a worker: it posts nothing, and gives out its message handler, objects and core.
const PATHWORKER = [
  ['let send = m => postMessage(m);', 'let send = () => {};'],
  [
    'onmessage = ({ data: m }) => {',
    'export { handle, stub, objs };\nexport const pathCore = () => core;\nglobalThis.onmessage = ({ data: m }) => {'
  ]
];

export async function loadPaths(given) {
  useLibm(given.libm);
  const [worker, core] = await loadChanged(given, 'paths', [
    ['public/js/game/pathworker.js', PATHWORKER],
    ['public/js/game/pathcore.js', PATHCORE]
  ]);
  return { worker, core };
}

// A fresh core, made as the route thread makes one, its objects forgotten.
export function freshCore(worker, constants, ringStep) {
  worker.objs.clear();
  worker.handle({ kind: 'init', K: constants, ringStep, noWasm: true });
  return worker.pathCore();
}

// A scene filed as the route thread files the world it is sent.
export function fileScene(worker, scene) {
  worker.handle({ kind: 'world', scell: 512, ...scene });
}

// A ship as the battle thread hands it to the core: its shields' strength set, which the route thread's lacks.
export function shipObject(worker, ship) {
  const object = worker.stub(ship.id);
  Object.assign(object, ship);
  object.pathExt = ship.ext;
  object.maxShield = ship.shielded ? 1 : 0;
  return object;
}

// A moving ship's track, with the box round its points that the snapshot sends.
export function track(id, ext, layer, points, heading) {
  const ts = points.map(point => point[0]),
    xs = points.map(point => point[1]),
    ys = points.map(point => point[2]);
  const reach = ext.r;
  return {
    id,
    ext,
    layer,
    ts,
    xs,
    ys,
    minx: Math.min(...xs) - reach,
    maxx: Math.max(...xs) + reach,
    miny: Math.min(...ys) - reach,
    maxy: Math.max(...ys) + reach,
    hx: heading[0],
    hy: heading[1]
  };
}

export const encodeScene = scene => ({
  time: encode(scene.time),
  min: encodeAll([scene.min.x, scene.min.y]),
  max: encodeAll([scene.max.x, scene.max.y]),
  fields: scene.fields.map(field => encodeAll([field.x, field.y, field.r, field.asteroid, field.ion, field.nebula])),
  still: scene.still.map(entry =>
    encodeAll([entry.id, entry.x, entry.y, entry.dx, entry.dy, entry.ext.ax, entry.ext.sd, entry.ext.r, entry.layer, entry.structure])
  ),
  tracks: scene.tracks.map(moving => ({
    id: moving.id,
    ext: encodeAll([moving.ext.ax, moving.ext.sd, moving.ext.r]),
    layer: moving.layer,
    points: moving.ts.map((time, index) => encodeAll([time, moving.xs[index], moving.ys[index]])),
    box: encodeAll([moving.minx, moving.miny, moving.maxx, moving.maxy]),
    heading: encodeAll([moving.hx, moving.hy])
  }))
});

export const encodeShip = ship =>
  encodeAll([
    ship.id, ship.x, ship.y, ship.heading, ship.speed, ship.maxSpeed, ship.turnRate, ship.accel, ship.radius,
    ship.layer, ship.ext.ax, ship.ext.sd, ship.ext.r, ship.asteroidDamage, ship.shielded
  ]);
