// What the space world's comparison (`world.mjs`) takes and writes of squadrons and what units keep: the steps that
// order a squadron and tell a unit to launch what it keeps; each squadron; and each fighter's place in its squadron,
// what launched a unit or squadron, and what a unit keeps.
import { encode } from '../common.mjs';

const id = entity => (entity ? entity.id : null);
const encoded = list => list.map(encode);

// Takes a step about squadrons, where it is one: whether it was. `made` makes a step's order as the reference has it.
// A unit told to launch is one of those that keep any, by its place among them; what it answered is kept. A squadron
// is put in a dogfight cell, set upon there or taken out as the dogfight's own calls do it. A fighter killed is one of
// the live ones, by its place among them, counted round.
export function takeSquads(w, step, made, deploys) {
  if (step.squadOrder !== undefined) {
    const squad = w.squads[step.squadOrder];
    if (squad) squad.setOrder(made(step), step.keep);
    if (squad && step.queue) squad.queue = step.queue.map(made);
  } else if (step.deploy !== undefined) {
    const keepers = w.units.filter(u => u.garrison.length);
    if (keepers.length) deploys.push(w.deploySquad(keepers[step.deploy % keepers.length]));
  } else if (step.squadOpportunity !== undefined) {
    if (w.squads[step.squadOpportunity]) w.squads[step.squadOpportunity].noOpportunity = step.held;
  } else if (step.dogJoin !== undefined) {
    if (w.squads[step.dogJoin]) w.dogJoin(w.squads[step.dogJoin], w.dogChoose(step.x, step.y));
  } else if (step.dogAnswer !== undefined) {
    const s = w.squads[step.dogAnswer],
      by = w.squads[step.by];
    if (s && by) w.dogAnswer(s, by);
  } else if (step.dogLeave !== undefined) {
    if (w.squads[step.dogLeave]) w.dogRemove(w.squads[step.dogLeave]);
  } else if (step.lose !== undefined) {
    const fighters = w.units.filter(u => u.squad && !u.dead);
    if (fighters.length) w.kill(fighters[step.lose % fighters.length], null);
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
    : null,
  plan: plan(s, order)
});

const point = p => (p ? encoded([p.x ?? NaN, p.y ?? NaN]) : null);
const hardpointOf = (unit, hp) => (hp ? [unit.id, unit.hardpoints.indexOf(hp)] : null);
// What a squadron is set on after its turn: its mode, what it fires on, its dogfight cell, whether it closes out of
// formation, follows a route, runs in and is held from opening fire, its hunt's wait, cruise and formation error, its
// home and whether it took that under the order it is under, its aim and the hardpoint aimed at, the hardpoint it
// last picked, its goal, the point it keeps about, where that was found from, its chase, its route and whether that
// was set for its order or its chase, its guard, and the order an automatic attack goes back to.
const plan = (s, order) => ({
  mode: s.mode ?? null, fireTarget: id(s.fireTarget), dogKey: encode(s.dogKey),
  flags: [!!s.approach, !!s.routed, !!s.runIn, !!s.noOpportunity],
  numbers: encoded([s.huntTimer ?? 0, s.cruise ?? NaN, s.err ?? NaN, s.travel ?? NaN]),
  home: point(s.home), homeIsOrder: s.homeOf === s.order,
  aim: s.aim ? encoded([s.aim.x, s.aim.y, s.aim.z ?? NaN]) : null, aimHp: s.aimHp ? hardpointOf(s.aimHp.unit, s.aimHp)
    : null,
  pick: s.pickOf ? [s.pickOf.id, s.pickHp ? s.pickOf.hardpoints.indexOf(s.pickHp) : null] : null,
  goal: point(s.goal), about: s.about ? { at: point(s.about), cell: !!s.about.cell } : null,
  idleFrom: point(s.idleFrom),
  chase: s.chase ? { of: id(s.chase.of), at: point(s.chase), lookAt: encode(s.chase.at) } : null,
  route: s.route ? { goal: encoded([s.route.gx, s.route.gy]), from: encoded([s.route.sx, s.route.sy]),
    way: encoded([s.route.dx, s.route.dy]), done: s.route.done, isOrder: s.route.key === s.order,
    isChase: !!s.chase && s.route.key === s.chase } : null,
  guard: [id(s.guardFollow), point(s.guardAt), id(s.guardOf)],
  resume: s.order.auto && s.order.resume ? order(s.order.resume) : null
});

// What a fighter keeps as it flies: whom it tails, whether it attacks, what it fires at, until when it keeps to whom
// it tails, its loop, its steering clear and its turn, and the course it last asked for.
const flightOf = st => ({
  partner: id(st.partner), attacking: st.mode === 'attack', fireAt: id(st.fireAt),
  numbers: encoded([st.lock ?? 0, st.loop ?? NaN, st.avoid ?? NaN, st.yawRate]),
  move: st.move ? { numbers: encoded([st.move.goalX, st.move.goalY, st.move.goalZ ?? NaN, st.move.goalZDefault,
    st.move.want, st.move.wantIfHit, st.move.turnFactor]), flags: [!!st.move.loopAllowed, !!st.move.leader] } : null
});

// A unit's place in its squadron (its slot's missing offsets not numbers), whether a carrier launched it, what
// launched it, and what it keeps, with those it launched still kept, and whether it has set down those it starts with.
export const keeping = u => ({
  wing: u.squad ? { squad: u.squad.id, member: u.member, launched: !!u.launchZ,
    slot: encoded([u.slot.x ?? NaN, u.slot.y ?? NaN, u.slot.z]), flight: flightOf(u.fstate) } : null,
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

// The tally's counts of live squadrons by what they are set on after a turn.
export function tallySquadTurns(tally, w) {
  const live = w.squads.filter(s => !s.dead);
  for (const [key, test] of SQUAD_TALLY) tally[key] = (tally[key] ?? 0) + live.filter(test).length;
}
const SQUAD_TALLY = [['idling', s => s.mode === 'idle'], ['moving', s => s.mode === 'move'],
  ['inCombat', s => s.mode === 'combat'], ['chasing', s => s.chase], ['approaching', s => s.approach],
  ['runningIn', s => s.runIn], ['firingOn', s => s.fireTarget], ['inDogfights', s => s.dogKey >= 0],
  ['autoAttacks', s => s.order.auto], ['resuming', s => s.order.auto && s.order.resume],
  ['aimingAtHardpoints', s => s.aimHp], ['idleCells', s => s.about?.cell], ['squadsGuarding', s => s.guardAt],
  ['homes', s => s.home], ['squadsHunting', s => s.order.hunt], ['routesDone', s => s.route?.done]];

// A case the reference never ends, left out of the comparison: `idleCell` looks for ever for a cell from a point not
// a number where another idle squadron keeps about a cell not a number, as one does once its fighters fly infinitely
// fast. `idleCell`'s lines that find the two are copied; any other call is the reference's own.
export const ENDLESS = Symbol('endless');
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
    if (lost && Number.isNaN(row * cols + col)) throw ENDLESS;
    return look.call(this, s, p);
  };
}
