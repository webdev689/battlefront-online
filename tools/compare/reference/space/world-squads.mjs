// What the space world's comparison (`world.mjs`) takes and writes of squadrons and what units keep: the steps that
// order a squadron and tell a unit to launch what it keeps; each squadron; and each fighter's place in its squadron,
// what launched a unit or squadron, and what a unit keeps.
import { encode } from '../common.mjs';

const id = entity => (entity ? entity.id : null);
const encoded = list => list.map(encode);

// Takes a step about squadrons, where it is one: whether it was. `made` makes a step's order as the reference has it.
// A unit told to launch is one of those that keep any, by its place among them; what it answered is kept.
export function takeSquads(w, step, made, deploys) {
  if (step.squadOrder !== undefined) {
    const squad = w.squads[step.squadOrder];
    if (squad) squad.setOrder(made(step), step.keep);
    if (squad && step.queue) squad.queue = step.queue.map(made);
  } else if (step.deploy !== undefined) {
    const keepers = w.units.filter(u => u.garrison.length);
    if (keepers.length) deploys.push(w.deploySquad(keepers[step.deploy % keepers.length]));
  } else return false;
  return true;
}

// A squadron, its order and those queued written as `order` writes them.
export const squadOf = order => s => ({
  id: s.id, type: s.type.name, unitName: s.unitName ?? null, teamOf: s.teamOf ? s.teamOf.name : null,
  teamType: s.teamType ? s.teamType.name : null, player: s.player.id, fighters: s.fighters.map(id),
  members: s.members, order: order(s.order), queue: (s.queue || []).map(order), target: id(s.target),
  carrier: id(s.carrier), sizeClass: s.sizeClass, flags: [s.dead, s.isBomber, s.alone, s.stacked],
  numbers: encoded([s.x, s.y, s.heading, s.scanTimer, s.pop, s.size, s.speed]),
  replenish: s.replenish ? { leader: s.replenish.leader.id, numbers: encoded([s.replenish.every, s.replenish.timer]) }
    : null
});

// A unit's place in its squadron (its slot's missing offsets not numbers), whether a carrier launched it, what
// launched it, and what it keeps, with those it launched still kept, and whether it has set down those it starts with.
export const keeping = u => ({
  wing: u.squad ? { squad: u.squad.id, member: u.member, launched: !!u.launchZ,
    slot: encoded([u.slot.x ?? NaN, u.slot.y ?? NaN, u.slot.z]) } : null,
  carrier: id(u.carrier), placed: u.startingPlaced,
  garrison: u.garrison.map(g => ({ type: g.type.name, want: encode(g.want), remaining: encode(g.remaining),
    spawned: encode(g.spawned || 0), live: g.live.map(id) }))
});

// The tally's counts of squadrons and what units keep.
export function tallySquads(tally, w, deploys) {
  tally.squads += w.squads.length;
  tally.deadSquads += w.squads.filter(s => s.dead).length;
  tally.fighters += w.units.filter(u => u.squad).length;
  tally.carried += [...w.units, ...w.squads].filter(e => e.carrier).length;
  tally.launchedFromBays += w.units.filter(u => u.launchZ).length;
  tally.replenishing += w.squads.filter(s => s.replenish).length;
  tally.stacked += w.squads.filter(s => s.stacked).length;
  tally.deploys += deploys.length;
  tally.deployed += deploys.filter(Boolean).length;
  tally.kept += w.units.reduce((sum, u) => sum + u.garrison.reduce((count, g) => count + g.live.length, 0), 0);
}
