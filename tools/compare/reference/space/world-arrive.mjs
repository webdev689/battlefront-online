// Arrivals from hyperspace and reinforcements called in, for the space world's comparison: the steps that wait on a
// reinforcement, call one in, ask why one cannot come, leave a company's bonuses to carry and hold jumps; what the
// answer keeps of them; and the reference's scan-ahead lists with the port's mend, which lists a ship that shows
// while it finishes its jump, as the reference's own scans do.

import { encode } from '../common.mjs';

const encoded = list => list.map(encode);

// A step about arrivals: whether the step was one. What a call-in or an ask answers is kept, a player the world lacks
// answering as the port does.
export function takeArrivals(w, step, byId, db, calls) {
  const typeOf = name => (name === undefined ? null : db.type(name));
  if (step.wait !== undefined) {
    const p = byId(step.wait),
      t = typeOf(step.type);
    if (p && t) p.reinforcements.push(t);
  } else if (step.reinforce !== undefined) {
    const p = byId(step.reinforce);
    calls.push(p ? w.deployReinforcement(p, typeOf(step.type), step.x, step.y, step.heading) : 'Not available');
  } else if (step.cant !== undefined) {
    const p = byId(step.cant);
    if (p) calls.push(w.cantReinforce(p, step.x, step.y, 0, typeOf(step.type), step.heading));
  } else if (step.carry !== undefined) {
    const p = byId(step.carry);
    if (p) w.carryOnArrival(p, typeOf(step.type), typeOf(step.company));
  } else if (step.holdJumps !== undefined) w.holdHyperspace = step.holdJumps;
  else return false;
  return true;
}

// What the answer keeps: what each call-in and ask answered, the bonuses left to carry, each unit's jump and arrival
// vulnerability, each squadron's jump, and each player's reinforcements waiting.
export const arrivalsOf = (w, calls) => ({
  calls,
  carried: (w.carried || []).map(c => [c.owner.id, c.type.name, c.company.name]),
  units: w.units.map(u => [
    u.hyper ? encoded([u.hyper.f, u.hyper.tx, u.hyper.ty, u.hyper.h, u.hyper.shown ? 1 : 0]) : null,
    u.vulnerable ? encoded([u.vulnerable.until, u.vulnerable.factor]) : null
  ]),
  squads: w.squads.map(s => encode(s.hyper ?? 0)),
  waiting: [w.neutral, ...w.players].map(p => p.reinforcements.map(t => t.name))
});

export function tallyArrivals(tally, w, calls) {
  const t = (tally.arrivals ||= { jumping: 0, shown: 0, vulnerable: 0, squadsJumping: 0, called: 0, barred: {},
    carried: 0 });
  t.jumping += w.units.filter(u => u.hyper).length;
  t.shown += w.units.filter(u => u.hyper && u.hyper.shown).length;
  t.vulnerable += w.units.filter(u => u.vulnerable).length;
  t.squadsJumping += w.squads.filter(s => s.hyper).length;
  t.carried += (w.carried || []).length;
  t.mended = (t.mended || 0) + ((w.ahead && w.ahead.mended) || 0);
  t.landed = (t.landed || 0) + (w.landed || 0);
  t.vulnerableHits = (t.vulnerableHits || 0) + (w.vulnerableHits || 0);
  for (const answer of calls) {
    if (answer === null) t.called++;
    else t.barred[answer] = (t.barred[answer] || 0) + 1;
  }
}

// Counts, for the tally, the jumps that land and the hits on units while they are vulnerable.
export function countArrivals(w) {
  const updateHyper = w.updateHyper.bind(w),
    defenseOf = w.defenseOf.bind(w);
  w.updateHyper = (u, dt) => {
    updateHyper(u, dt);
    if (!u.hyper) w.landed = (w.landed || 0) + 1;
  };
  w.defenseOf = u => {
    if (u.vulnerable && w.time < u.vulnerable.until) w.vulnerableHits = (w.vulnerableHits || 0) + 1;
    return defenseOf(u);
  };
}

// The scan-ahead with the port's mend: the reference's job threads pass over a ship that shows while it finishes its
// jump, where its own scans list it. Each list gathered for a scan takes in those that showed as the step began and
// that the job would have listed but for that: of a player, a target, of another team, seen by the scanning unit's
// team, filed in a cell the job walks and within its reach, in the order of their places. A reach short of minus the
// job's padding walks no cell, whatever its square.
export function mendArrivalLists(ahead, cellSize, pad) {
  const prepare = ahead.prepare.bind(ahead),
    take = ahead.take.bind(ahead);
  let shown = [];
  ahead.prepare = (units, dt) => {
    shown = [];
    units.forEach((o, i) => {
      if (!o.dead && o.hyper && o.hyper.shown && o.player.id >= 0 && o.targetableUnit) shown.push(i);
    });
    return prepare(units, dt);
  };
  ahead.take = u => {
    const r = ahead.req.get(u),
      list = take(u);
    if (r === undefined || !list || !shown.length) return list;
    const sh = ahead.sh,
      i = sh.reqs[r],
      r2 = sh.range[i] * sh.range[i],
      out = sh.range[i] + pad,
      [minX, maxX, minY, maxY] = ahead.grid.span,
      walked = (at, of, least, most) => {
        const cell = Math.floor(of / cellSize);
        return (
          cell >= Math.max(least, Math.floor((at - out) / cellSize)) &&
          cell <= Math.min(most, Math.floor((at + out) / cellSize))
        );
      };
    const extra = shown.filter(o => {
      const dx = sh.x[i] - sh.x[o],
        dy = sh.y[i] - sh.y[o];
      const near = walked(sh.x[i], sh.x[o], minX, maxX) && walked(sh.y[i], sh.y[o], minY, maxY);
      return sh.team[o] !== sh.team[i] && sh.seen[o] & sh.bit[i] && near && dx * dx + dy * dy <= r2;
    });
    if (!extra.length) return list;
    ahead.mended = (ahead.mended || 0) + extra.length;
    const units = ahead.units,
      place = new Map(units.map((o, k) => [o, k]));
    return [...list.map(o => place.get(o)), ...extra].sort((a, b) => a - b).map(k => units[k]);
  };
  return ahead;
}
