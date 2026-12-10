// Building, for the space world's comparison: the steps that start, ask about, cancel, finish and raise what is built,
// lock pads and types, set a pad's holder and a player's credits, and ask what may be built where; what the answer
// keeps of them; and the tally.

import { encode } from '../common.mjs';

const id = o => (o ? o.id : null);
const encoded = list => list.map(encode);

// A step about building: whether the step was one. Units are by their places among the world's, the type by its name,
// and a player the world lacks is none, for the builder's own. What a step asks is kept with its answer.
export function takeBuilds(w, step, byId, db, answers) {
  // A unit by its place among the world's, or among a player's builders or the pads, counted round, where the step
  // names them.
  const at = index => {
    if (index === undefined) return null;
    const among = step.pads ? w.units.filter(u => u.isPad)
      : step.among !== undefined ? (byId(step.among) ? w.buildersOf(byId(step.among)) : []) : null;
    if (!among) return w.units[index] ?? null;
    return among.length ? among[index % among.length] : null;
  };
  const forPlayer = given => (given === undefined ? null : byId(given) ?? null);
  // The type named, or the one at its place among what the builder offers the player it builds for, counted round.
  const typeAt = (u, p) => {
    if (step.pick === undefined) return step.type === undefined ? null : db.type(step.type);
    const offered = p ? w.buildOptions(u, p) : [];
    return offered.length ? offered[step.pick % offered.length] : null;
  };
  const builds = u => forPlayer(step.player) || (u.isPad ? u.padOwner : u.player);
  const type = step.type === undefined ? null : db.type(step.type);
  const ask = (kind, answer) => answers.push([kind, answer ?? null]);
  if (step.build !== undefined) {
    const u = at(step.build),
      t = u && typeAt(u, builds(u));
    if (t) ask('build', w.startBuild(u, t, forPlayer(step.player)));
  } else if (step.cantBuild !== undefined) {
    const u = at(step.cantBuild),
      t = u && typeAt(u, builds(u));
    if (t) ask('cant', w.cantBuild(u, t, forPlayer(step.player)));
  } else if (step.cancel !== undefined) {
    const u = at(step.cancel);
    if (u) w.cancelBuild(u, [...u.buildQueues.keys()][step.queue] ?? 'none', step.index);
  } else if (step.scriptBuild !== undefined) {
    const u = at(step.scriptBuild);
    if (u) ask('script', w.scriptBuild(u, typeAt(u, u.isPad ? u.padOwner : null), step.check));
  } else if (step.complete !== undefined) {
    const u = at(step.complete),
      t = u && typeAt(u, forPlayer(step.player) || u.player);
    if (t) w.completeBuild(u, t, forPlayer(step.player));
  } else if (step.arrive !== undefined) {
    const p = byId(step.arrive);
    if (p && type && at(step.builder)) ask('arrive', id(w.arrive(p, type, at(step.builder))));
  } else if (step.raise !== undefined) {
    if (byId(step.raise)) w.upgradeStation(byId(step.raise), at(step.at));
  } else if (step.lockPad !== undefined) {
    if (at(step.lockPad)) at(step.lockPad).padLocked = true;
  } else if (step.lockTech !== undefined) {
    if (byId(step.lockTech) && type) (byId(step.lockTech).lockedTech ||= new Set()).add(type);
  } else if (step.padOwner !== undefined) {
    if (at(step.padOwner)) at(step.padOwner).padOwner = forPlayer(step.player);
  } else if (step.credits !== undefined) {
    if (byId(step.credits)) byId(step.credits).credits = step.amount;
  } else if (step.builders !== undefined) {
    if (byId(step.builders)) ask('builders', w.buildersOf(byId(step.builders)).map(u => u.id));
  } else if (step.options !== undefined) {
    const p = byId(step.player);
    if (at(step.options) && p) ask('options', w.buildOptions(at(step.options), p).map(t => t.name));
  } else if (step.owned !== undefined) {
    if (byId(step.owned)) ask('owned', w.ownedCount(byId(step.owned), step.name));
  } else if (step.queued !== undefined) {
    const p = byId(step.queued);
    if (p && type) ask('queued', w.queuedCount(p, type, step.teamWide));
  } else if (step.queuedPop !== undefined) {
    if (byId(step.queuedPop)) ask('pop', encode(w.queuedPop(byId(step.queuedPop))));
  } else return false;
  return true;
}

// What the answer keeps: each unit's queues, its building rising, its pad's and what stands on it, and whether it is
// locked; each player's types ever bought and locked to them; the units holding queues; and finished upgrades' own
// objects.
export const buildsOf = (w, answers) => ({
  answers,
  units: w.units.map(u => ({
    queues: [...u.buildQueues].map(([name, queue]) =>
      [name, queue.map(it => [it.type.name, it.player.id, ...encoded([it.total, it.left])])]),
    construction: u.construction
      ? [u.construction.result ? u.construction.result.name : null, ...encoded([u.construction.left, u.construction.total])]
      : null,
    pad: [id(u.padChild), id(u.padOf), !!u.padLocked]
  })),
  players: [w.neutral, ...w.players].map(p => ({
    everBought: [...(p.everBought || [])].map(([t, n]) => [t.name, encode(n)]),
    lockedTech: [...(p.lockedTech || [])].map(t => t.name)
  })),
  holders: [...(w.queueHolders || [])].map(u => u.id),
  upgradeObjects: (w.upgradeObjects || []).map(o => [o.id, o.type.name, o.player.id, ...encoded([o.x, o.y, o.z, o.heading])])
});

export function tallyBuilds(tally, w, answers) {
  const t = (tally.builds ||= { answers: {}, queued: 0, rising: 0, holders: 0, upgradeObjects: 0, padChildren: 0,
    everBought: 0 });
  for (const [kind, answer] of answers) {
    const key = kind === 'build' || kind === 'cant' ? `${kind}: ${answer}` : kind;
    t.answers[key] = (t.answers[key] || 0) + 1;
  }
  t.queued += w.units.reduce((n, u) => n + [...u.buildQueues.values()].reduce((m, q) => m + q.length, 0), 0);
  t.rising += w.units.filter(u => u.construction).length;
  t.holders += (w.queueHolders || new Set()).size;
  t.upgradeObjects += (w.upgradeObjects || []).length;
  t.padChildren += w.units.filter(u => u.padChild).length;
  t.everBought += [w.neutral, ...w.players].reduce((n, p) => n + (p.everBought ? p.everBought.size : 0), 0);
  t.risen = (t.risen || 0) + (w.risen || 0);
  t.raised = (t.raised || 0) + (w.raised || 0);
  t.completed = (t.completed || 0) + (w.completed || 0);
}

// A station raised to a next level that makes no unit: the reference fails part way, where the port stops (`sim.js`'s
// `upgradeStation`), and the case is left out.
export const RAISE_FAILS = new Error('a station raised to a squadron');
// A pad raising a type that makes nothing: the reference fails setting what it made on the pad (`raiseOnPad`), where
// the port raises nothing, and the case is left out.
export const PAD_FAILS = new Error('a pad raising nothing');

// Counts, for the tally, the buildings that finish rising and the stations raised; and stops a case where a station is
// raised to a squadron or a pad raises nothing.
export function countBuilds(w) {
  const finish = w.finishConstruction.bind(w),
    raise = w.upgradeStation.bind(w),
    complete = w.completeBuild.bind(w),
    rise = w.raiseOnPad.bind(w);
  w.raiseOnPad = (builder, type, p) => {
    try {
      return rise(builder, type, p);
    } catch (error) {
      throw error instanceof TypeError && error.message.includes('padOf') ? PAD_FAILS : error;
    }
  };
  w.finishConstruction = u => {
    w.risen = (w.risen || 0) + 1;
    finish(u);
  };
  w.upgradeStation = (p, at) => {
    w.raised = (w.raised || 0) + 1;
    try {
      raise(p, at);
    } catch (error) {
      throw error instanceof TypeError && error.message.includes('garrison') ? RAISE_FAILS : error;
    }
  };
  w.completeBuild = (builder, type, player) => {
    w.completed = (w.completed || 0) + 1;
    complete(builder, type, player);
  };
}
