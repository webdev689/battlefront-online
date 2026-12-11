// Swarms, for the space world's comparison (`sim.js`'s `spawnSwarm` and `updateSwarm`): steps in which a unit with
// buzz droids uses them near an enemy, then turns; what makes each unit a swarm; and the tally of swarms made, their
// turns, the hits dealt in them and those that fell in them. The counts wrap the world's own `spawnSwarm`,
// `updateSwarm` and `damage`; each call is the reference's own. Every value is drawn from the stream `useSwarmRandom`
// gives.

import { encode } from '../common.mjs';

let random;
export const useSwarmRandom = given => {
  random = given;
};

// A unit with buzz droids, by its place among the live ones that have them, using them now and then at one of its
// live enemies by their place among them, else at a point about it, within their reach as a rule; then turns, as a
// swarm otherwise rarely gets one.
export const swarmStep = () => [
  { buzz: random.whole(0, 5), fit: random.chance(0.3) ? random.whole(0, 3) : -1,
    off: [random.number(-600, 600), random.number(-600, 600)] },
  { turn: random.pick([1 / 30, 0.25, 0.5]), times: random.whole(5, 40) }
];

// Buzz droids used, where the step is one, the answer kept with the uses.
export function takeSwarm(w, step, uses) {
  if (step.buzz === undefined) return false;
  const able = w.units.filter(o => !o.dead && o.abilities.some(a => a.def.kind === 'BUZZ_DROIDS')),
    u = able[step.buzz % Math.max(able.length, 1)];
  if (!u) return true;
  const enemies = w.units.filter(o => !o.dead && o.player.id >= 0 && o.player.team !== u.player.team);
  const at = enemies[step.fit] ?? { x: u.x + step.off[0], y: u.y + step.off[1] };
  uses.push(w.useAbility(u, 'BUZZ_DROIDS', true, at, false) ?? null);
  return true;
}

// What makes a unit a swarm: its reach, damage radius, damages a second and speed; none where it is none.
export const swarmOf = u =>
  u.swarm ? [u.swarm.chase, u.swarm.reach, u.swarm.dps, u.swarm.decay, u.swarm.speed].map(encode) : null;

export function countSwarms(w) {
  const counts = (w.swarmCounts = { made: 0, turns: 0, hits: 0, fell: 0 }),
    { spawnSwarm, updateSwarm, damage } = w;
  let inTurn = false;
  w.spawnSwarm = function (...args) {
    const u = spawnSwarm.apply(this, args);
    if (u && u.swarm) counts.made++;
    return u;
  };
  w.updateSwarm = function (u, dt) {
    counts.turns++;
    inTurn = true;
    try {
      updateSwarm.call(this, u, dt);
    } finally {
      inTurn = false;
    }
    if (u.dead) counts.fell++;
  };
  w.damage = function (...args) {
    if (inTurn) counts.hits++;
    return damage.apply(this, args);
  };
}

// The swarms made, their turns, the hits dealt in them, those that fell in them and those standing at the end.
export function tallySwarms(tally, w) {
  const t = (tally.swarms ||= { made: 0, turns: 0, hits: 0, fell: 0, standing: 0 });
  for (const key of ['made', 'turns', 'hits', 'fell']) t[key] += w.swarmCounts[key];
  t.standing += w.units.filter(u => u.swarm && !u.dead).length;
}
