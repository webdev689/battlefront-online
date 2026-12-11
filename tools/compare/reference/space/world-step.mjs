// The step's own parts, for the space world's comparison: what `updateBegin` and `updateEnd` (`sim.js`) do about the
// units' and squadrons' turns that a turn here adds, their lines copied: abilities waiting for their targets and used
// by themselves, bonuses and projectiles' mods running out, the losing sides paid, an overrun and the dead dropped. And
// the step that wears a station's hardpoint and has a player repair it; what the answer keeps of them; and the tally.

import { encode } from '../common.mjs';

const encoded = list => list.map(encode);

// Every half second, the abilities waiting for their targets take their turn, then units' automatic ones are used, a
// squadron's by its first fighter (`updateBegin`).
export function useAutomatic(w, dt, aiUseAbilities) {
  if ((w.autoTimer = (w.autoTimer ?? 0.5) - dt) <= 0) {
    w.autoTimer = 0.5;
    for (const u of w.units) if (u.pendingAbility && !u.dead) w.checkPending(u);
    for (const sq of w.squads) if (sq.pendingAbility && !sq.dead) w.checkPending(sq);
    for (const u of w.units) {
      if (u.dead || u.player.id < 0 || u.hyper || !u.abilities.length || !u.abilities.some(a => a.auto)) continue;
      if (!u.squad) aiUseAbilities(w, u, true);
      else if (u.squad.fighters[0] === u) aiUseAbilities(w, u.squad, true);
    }
  }
}

// What `updateEnd` does after the squadrons' turns, the shots aside: bonuses and projectiles' mods run out, special
// weapons and tactical superweapons take their turns; and a skirmish pays the losing sides every half second.
export function endBonuses(w, dt) {
  if (w.bonusHolders.length) w.tickBonuses();
  w.projectileMods.tick(w.time, (u, pm) => {
    if (u.cmods && u.cmods.drop(pm)) u.applyBonuses();
  });
  for (const sw of w.specialWeapons) sw.update();
  w.tacticalSuperweapons?.update();
  if (w.skirmish && (w.bonusTimer = (w.bonusTimer ?? 0.5) - dt) <= 0) {
    w.bonusTimer += 0.5;
    w.losingTeamBonus(0.5);
  }
}

// What `updateEnd` does last: a campaign battle checks for an overrun every 15 steps, and the dead are dropped every 3
// seconds that more than 64 units are held, counted for the tally. A fighter marked dead without being killed (the
// case's `kill`, as only a script's `removeUnit` does in the game) stays in its squadron, which the reference goes on
// reading once it is dropped where the port has let it go; the port marks none so, and the case is left out.
export const KEPT_DEAD = new Error('a dead fighter dropped from the world but kept in its squadron');
// So too a unit a retreat or a cinematic takes out of the battle without a kill, which a squadron chasing it goes on
// reading once it is dropped.
export const KEPT_TARGET = new Error('a dead target dropped from the world but kept by a squadron');
export function endDead(w, dt) {
  const units = w.units;
  if ((w.overrunFrame = (w.overrunFrame || 0) + 1) % 15 === 0) w.checkOverrun();
  if (units.length > 64 && (w._gc = (w._gc || 0) + dt) > 3) {
    if (w.squads.some(s => !s.dead && s.fighters.some(f => f.dead))) throw KEPT_DEAD;
    if (w.squads.some(s => !s.dead && s.target?.dead)) throw KEPT_TARGET;
    w._gc = 0;
    for (const u of units)
      if (u.dead) {
        u.enemies.length = 0;
        u.hurtBy = undefined;
      }
    w.dropped = (w.dropped || 0) + units.filter(u => u.dead).length;
    w.units = units.filter(u => !u.dead);
    // A unit whose target is let go has none, as the port mends: the reference keeps the dead one until its next
    // scan, an idle ship turning to where it died.
    for (const u of w.units) if (u.target && u.target.dead) u.target = null;
    if (w.incomeModUnits) w.incomeModUnits = w.incomeModUnits.filter(u => !u.dead);
    w.squads = w.squads.filter(s => !s.dead);
    w.unitGridN = Infinity;
  }
}

// A step that wears a station's hardpoint and has a player repair it: whether the step was one. The station is by its
// place among the world's stations, counted round; what the repair answers is kept with the uses'.
export function takeRepair(w, step, byId, uses) {
  if (step.repair === undefined) return false;
  const stations = w.units.filter(u => u.isStation),
    u = stations.length ? stations[step.repair % stations.length] : null,
    hp = u ? u.hardpoints[step.hardpoint] : null;
  if (hp) hp.health -= step.wear;
  uses.push(String(w.repairHardpoint(byId(step.player), u, step.hardpoint)));
  return true;
}

// A step that has a unit, or a squadron, use its first ability aimed at a unit on one of its live enemies, closing on
// it where out of reach (`useAbility` with `approach`): whether the step was one. What the use answers is kept.
export function takeClose(w, step, uses) {
  if (step.close === undefined) return false;
  const aims = e => e && e.abilities && e.abilities.find(a => a.def.target === 'unit');
  const users = step.squad ? w.squads.filter(s => !s.dead && aims(s.fighters[0]))
    : w.units.filter(u => !u.dead && aims(u));
  if (!users.length) return true;
  const u = users[step.close % users.length],
    kind = aims(step.squad ? u.fighters[0] : u).def.kind,
    enemies = w.units.filter(o => !o.dead && o.player.id >= 0 && o.player.team !== u.player.team);
  uses.push(w.useAbility(u, kind, true, enemies[step.enemy] ?? null, true) ?? null);
  return true;
}

// The step's own state: its timers, the steps ended, the hardpoints being repaired with who pays, and the abilities
// waiting, units' then squadrons'.
export const stepOf = w => ({
  timers: encoded([w.autoTimer ?? 0.5, w.bonusTimer ?? 0.5, w._gc || 0]),
  overrun: w.overrunFrame || 0,
  sides: (w.overrunSides || []).map(t => t.id),
  repairs: [...(w.repairs || [])].map(hp => [hp.unit.id, hp.unit.hardpoints.indexOf(hp), hp.repairers.map(p => p.id)]),
  pending: [...w.units, ...w.squads].filter(e => e.pendingAbility)
    .map(e => [e.id, e.pendingAbility.kind, e.pendingAbility.target.id, encode(e.pendingAbility.until)])
});

export function tallySteps(tally, w, events, uses) {
  const t = (tally.step ||= { repairs: 0, repaired: 0, pending: 0, overruns: 0, dropped: 0, paid: 0, waits: 0,
    mixedSight: 0 });
  t.repairs += uses.filter(answer => answer === 'true').length;
  t.repaired += (w.repairs || new Set()).size;
  t.pending += [...w.units, ...w.squads].filter(e => e.pendingAbility).length;
  t.overruns += events.filter(e => e.name === 'overrun').length;
  t.dropped += w.dropped || 0;
  t.paid += w.paid || 0;
  t.waits += w.waits || 0;
  t.mixedSight += w.mixedSight || 0;
}

// A squadron whose live fighters belong to more than one team sees fighter by fighter, each for its own team. The
// reference's sight looks through a squadron's fighters together, for its first's team (`updateVisibility`, "A
// squadron's fighters all belong to one player"), so a fighter captured from it showed the other team what its
// squadron saw. The port mends that; this mirrors the mend, parting such fighters from their squadron for the look.
export function mendMixedSight(w) {
  const updateVisibility = w.updateVisibility.bind(w);
  w.updateVisibility = () => {
    const bits = new Map();
    for (const u of w.units)
      if (u.squad && !u.dead && u.player.id >= 0) bits.set(u.squad, (bits.get(u.squad) || new Set()).add(u.player.bit));
    const parted = w.units.filter(u => u.squad && bits.get(u.squad)?.size > 1).map(u => [u, u.squad]);
    for (const [u] of parted) u.squad = null;
    try {
      updateVisibility();
    } finally {
      for (const [u, squad] of parted) u.squad = squad;
    }
    if (parted.length) w.mixedSight = (w.mixedSight || 0) + 1;
  };
}

// Counts, for the tally, the times the losing sides are paid and abilities waiting for their targets check on them.
export function countSteps(w) {
  const losingTeamBonus = w.losingTeamBonus.bind(w);
  w.losingTeamBonus = span => {
    const before = [w.neutral, ...w.players].map(p => p.credits);
    losingTeamBonus(span);
    if ([w.neutral, ...w.players].some((p, index) => !Object.is(p.credits, before[index]))) w.paid = (w.paid || 0) + 1;
  };
  const checkPending = w.checkPending.bind(w);
  w.checkPending = e => {
    w.waits = (w.waits || 0) + 1;
    return checkPending(e);
  };
}
