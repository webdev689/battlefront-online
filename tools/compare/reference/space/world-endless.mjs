// Cases the reference never ends, left out of the comparison (`ENDLESS` thrown where one is found).
export const ENDLESS = Symbol('endless');
// The kind of the last case left out, counted by kind.
export let endedBy = null;

// `idleCell` looks for ever for a cell from a point not a number where another idle squadron keeps about a cell not a
// number, as one does once its fighters fly infinitely fast. `idleCell`'s lines that find the two are copied; any
// other call is the reference's own.
const IDLE_CELL = 120;
const clamp = (v, a, b) => (v < a ? a : v > b ? b : v);
export function endIdleCells(w) {
  const look = w.idleCell;
  w.idleCell = function (s, p) {
    const C = IDLE_CELL,
      mn = this.map.playMin,
      mx = this.map.playMax,
      ox = mn[0],
      oy = mn[1];
    const cols = Math.max(1, Math.floor((mx[0] - ox) / C)),
      rows = Math.max(1, Math.floor((mx[1] - oy) / C));
    const lost = this.squads.some(q => {
      if (q === s || q.dead || q.mode !== 'idle' || !q.about || !q.about.cell) return false;
      const r = Math.round((q.about.y - oy - C / 2) / C);
      return Number.isNaN(r * cols + Math.round((q.about.x - ox - C / 2 - (r & 1 ? C / 2 : 0)) / C));
    });
    const r0 = Math.floor((p.y - oy) / C),
      row = clamp(r0, 0, rows - 1);
    const col = clamp(Math.floor((Math.max(p.x - (r0 & 1 ? C / 2 : 0), ox) - ox) / C), 0, cols - 1);
    if (lost && Number.isNaN(row * cols + col)) {
      endedBy = 'idleCells';
      throw ENDLESS;
    }
    return look.call(this, s, p);
  };
}

// A step whose units' turns never end: a unit blasts in its turn and kills one whose survivors include such a unit,
// which takes its turn in the same `updateSome` and does the same; or a shot's blast kills one whose survivors stand in
// it, and they in turn. Found where more than `SPAWN_LOOP` units are spawned in one `updateSome` or one
// `updateProjectiles`; the most spawned in one, short of that, is counted.
const SPAWN_LOOP = 1000;
export function endSpawnLoops(w, tally) {
  const spawn = w.spawn;
  let spawned = -1;
  w.spawn = function (...args) {
    if (spawned >= 0 && ++spawned > SPAWN_LOOP) {
      endedBy = 'spawnLoops';
      throw ENDLESS;
    }
    return spawn.apply(this, args);
  };
  for (const name of ['updateSome', 'updateProjectiles']) {
    const run = w[name];
    w[name] = function (...args) {
      spawned = 0;
      try {
        return run.apply(this, args);
      } finally {
        if (spawned <= SPAWN_LOOP) tally.mostSpawnedInATurn = Math.max(tally.mostSpawnedInATurn, spawned);
        spawned = -1;
      }
    };
  }
}

// A world that grows without end, a step at a time: units whose destruction leaves thousands of survivors, which launch
// squadrons and are destroyed in turn, each step slower than the last until memory runs out. Found where a unit's turns
// begin with more than `CROWD` units; the most they began with, short of that, is counted.
const CROWD = 3000;
export function endCrowds(w, tally) {
  const turns = w.updateSome;
  w.updateSome = function (...args) {
    if (this.units.length > CROWD) {
      endedBy = 'crowds';
      throw ENDLESS;
    }
    tally.mostUnits = Math.max(tally.mostUnits, this.units.length);
    return turns.apply(this, args);
  };
}

// A sweep of the path finder over its grid's cells (`sweep`, its lines that find the cells copied) that would take
// minutes or more: one from a ship to a route point far off the map, as one routed at a huge speed is given. Found
// where it would look through more than `SWEEP_CELLS` cells; the most of one, short of that, is counted.
const SCELL = 512,
  SWEEP_CELLS = 1e8;
export function endWideSweeps(w, tally) {
  const P = w.paths,
    sweep = P.sweep;
  P.sweep = function (u, q, ax, ay, bx, by, ...rest) {
    if (!(this.cand && this.candFor === u)) {
      const pad = Math.max(q.r, this.stillQ(q).r),
        across = Math.floor((Math.max(ax, bx) + pad) / SCELL) - Math.floor((Math.min(ax, bx) - pad) / SCELL) + 1,
        up = Math.floor((Math.max(ay, by) + pad) / SCELL) - Math.floor((Math.min(ay, by) - pad) / SCELL) + 1;
      if (across * up > SWEEP_CELLS) {
        endedBy = 'wideSweeps';
        throw ENDLESS;
      }
      if (across * up > tally.widestSweep) tally.widestSweep = across * up;
    }
    return sweep.call(this, u, q, ax, ay, bx, by, ...rest);
  };
}
