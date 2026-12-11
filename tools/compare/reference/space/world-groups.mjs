// What the space world's comparison (`world.mjs`) takes and writes of orders given to groups (`orders.js`): the steps
// that move a group of units and squadrons to a point, to points of their own, send them at a unit or squadron, set
// them to guard or stop them; the wings squadrons moved together travel in; a squadron's place beside the ship its wing
// escorts; and the forces sent at a target.
import { encode } from '../common.mjs';

const id = entity => (entity ? entity.id : null);
const encoded = list => list.map(encode);

// The units and squadrons a step names, each by its place among the world's units or squadrons, where there is one.
const named = (w, list) => list.map(o => (o.squad !== undefined ? w.squads[o.squad] : w.units[o.unit])).filter(Boolean);

// Takes a step that orders a group, where it is one: whether it was. How many each order moved is kept.
export function takeGroups(w, step, orders, moved) {
  if (step.groupOrder === undefined) return false;
  const of = named(w, step.of);
  if (step.groupOrder === 'move')
    moved.push(orders.orderMove(of, step.x, step.y, step.attackMove, step.waypoint, step.safe, step.through, step.rush));
  else if (step.groupOrder === 'placed') {
    const placed = step.of.map(o => ({ e: named(w, [o])[0], x: o.x, y: o.y })).filter(p => p.e);
    moved.push(orders.orderPlaced(placed, step.face, step.attackMove));
  } else if (step.groupOrder === 'attack') {
    // A step whose target names nothing in the world gives no order.
    const target = named(w, [step.target])[0];
    if (!target) return true;
    const hp = step.hp === undefined || !target.hardpoints ? null : target.hardpoints[step.hp] || null;
    moved.push(orders.orderAttack(of, target, hp, step.through));
  } else if (step.groupOrder === 'guard') {
    const target = step.target === undefined ? null : named(w, [step.target])[0] ?? null;
    moved.push(orders.orderGuard(of, target, step.x, step.y, step.through));
  } else orders.orderStop(of);
  return true;
}

// A wing: its number, its squadrons, what they were ordered and where, the unit or squadron they attack, the ship
// they escort and the one they last did, where they wait, whether they keep by the ship and have come where they
// wait, when it next looks at its ship, for how many looks the ship has stood, and its pace and when it was worked out.
export const wingOf = g => ({
  id: g.id, squads: g.squads.map(id), kind: g.kind, to: encoded([g.tx, g.ty]), target: id(g.target),
  escort: id(g.escort), escorted: id(g.escorted), at: g.at ? encoded([g.at.x, g.at.y]) : null,
  flags: [g.follow, g.reached], numbers: encoded([g.check, g.still || 0, g.v, g.vAt])
});

// A squadron's place beside the ship its wing escorts: the wing and ship it is for, whether it is fixed, and where
// it then starts and ends off the ship, the ship's goal and how far that was.
export const escortOf = s => {
  const p = s.escortPlace;
  return p ? { wing: id(p.wing), ship: id(p.ship), fixed: p.fixed,
    numbers: p.fixed ? encoded([p.startX, p.startY, p.endX, p.endY, p.goal.x, p.goal.y, p.span]) : null } : null;
};

// A force sent at a target: its number, the unit or squadron it attacks and the hardpoint of that it aims at, the
// fields it may pass through, its ships and squadrons, until when its ships set off, and how many times their spots
// were worked out again.
export const forceOf = (hpOf, f) => ({
  id: f.id, target: id(f.target), hp: hpOf(f.hp), through: f.through || 0, ships: f.ships.map(id),
  squads: f.squads.map(id), numbers: encoded([f.staggerEnd, f.replans || 0])
});

// The wing a squadron's route was set for, where it was set for one.
export const routeWing = s => (s.route && s.route.key && Array.isArray(s.route.key.squads) ? s.route.key.id : null);

// For the tally: the wings made and left, those escorting and following, squadrons guarding a ship after a move.
export function tallyGroups(tally, w, moved) {
  tally.groupOrders += moved.length;
  tally.wings += w.wingSeq || 0;
  tally.wingsLeft += w.wings.length;
  tally.escorting += w.wings.filter(g => g.escort).length;
  tally.following += w.wings.filter(g => g.escort && g.follow).length;
  tally.escortPlaces += w.squads.filter(s => s.escortPlace && s.escortPlace.fixed).length;
  tally.guardingAfter += w.squads.filter(s => s.order.kind === 'guard' && s.order.target && !s.order.target.isSquad)
    .length;
  tally.forces += w.forceSeq || 0;
  tally.forcesLeft += w.forces.length;
  tally.replans += w.forces.reduce((sum, f) => sum + (f.replans || 0), 0);
  tally.attackSlots += w.units.filter(u => !u.dead && u.order.kind === 'attack' && u.order.offset).length;
  tally.aimedOrders += w.units.filter(u => u.targetHp).length + w.squads.filter(s => s.order.hp).length;
}
