// A player's commands, for the space world's comparison (`commands.js`): the steps that send one, by a player the
// world may lack, its units, squadrons, targets and builders by their places among the world's or the player's own or
// enemies' (a place the world lacks, or a number given, naming what it names, often nothing); what each answers, with what the player fires at will
// (`playerSpecial`) and whether that may be fired at the command's target (`specialTargets`); the beacons standing;
// and the tally.
import { encode } from '../common.mjs';

const encoded = list => list.map(encode);

// The number a step names something by: a unit's or squadron's by its place among the world's, or among the live
// units or squadrons of the player sending it, the live units that offer it something to build, the live stations of
// its team, or the live units of other players' teams in the world's order or nearest first, counted round (0 where there is none),
// else the number given.
const among = (list, at) => (list.length ? list[at % list.length].id : 0);
const enemies = (w, p) => w.units.filter(u => !u.dead && u.player.id >= 0 && u.player.team !== p.team);
// The live units of other players' teams, nearest first to the first live station of the player's team, else to their first
// live unit, else to the middle; the nearer of two as far placed first.
function closest(w, p) {
  const from = w.units.find(u => !u.dead && u.isStation && u.player.team === p.team)
    ?? w.units.find(u => !u.dead && u.player === p) ?? { x: 0, y: 0 };
  const far = u => (u.x - from.x) * (u.x - from.x) + (u.y - from.y) * (u.y - from.y);
  return enemies(w, p).map((u, at) => [far(u), at, u]).sort((a, b) => a[0] - b[0] || a[1] - b[1]).map(row => row[2]);
}
const numberOf = (w, p, named) =>
  named === undefined || named === null ? named
    : named.unit !== undefined ? w.units[named.unit]?.id ?? 0
      : named.squad !== undefined ? w.squads[named.squad]?.id ?? 0
        : named.own !== undefined ? among(w.units.filter(u => !u.dead && u.player === p), named.own)
          : named.ownSquad !== undefined ? among(w.squads.filter(s => !s.dead && s.player === p), named.ownSquad)
            : named.ownBuilder !== undefined
              ? among(w.units.filter(u => !u.dead && w.buildOptions(u, p).length), named.ownBuilder)
            : named.enemy !== undefined ? among(enemies(w, p), named.enemy)
              : named.closest !== undefined ? among(closest(w, p), named.closest)
                : named.station !== undefined
                  ? among(w.units.filter(u => !u.dead && u.isStation && u.player.team === p.team), named.station)
                  : named.id;

// A name a step gives as it is, or one picked, counted round: of the kinds of the abilities of the player's live units
// ('NOPE' where none), of the types the builder offers the player, its queues and what they hold, or of the types the
// player waits on ('Missing' or 'none' where none).
function nameOf(w, p, cmd, given) {
  if (given === null || typeof given !== 'object') return given;
  const pick = (names, at, none) => (names.length ? names[at % names.length] : none),
    b = w.units.find(u => u.id === cmd.b),
    queues = b && b.buildQueues ? [...b.buildQueues] : [];
  if (given.held !== undefined)
    return pick(w.units.filter(u => !u.dead && u.player === p).flatMap(u => u.abilities.map(a => a.def.kind)),
      given.held, 'NOPE');
  if (given.offered !== undefined) return pick(b ? w.buildOptions(b, p).map(t => t.name) : [], given.offered, 'Missing');
  if (given.queue !== undefined) return pick(queues.map(([name]) => name), given.queue, 'none');
  if (given.queued !== undefined)
    return pick(queues.flatMap(([, items]) => items.map(item => item.type.name)), given.queued, 'Missing');
  return pick(p.reinforcements.map(t => t.name), given.waiting, 'Missing');
}

// The command a step sends, its things by number and its names given or picked, as a client sends it.
function commandOf(w, p, step) {
  const cmd = { ...step.cmd },
    named = value => numberOf(w, p, value);
  if (cmd.u !== undefined) cmd.u = cmd.u.map(named);
  if (cmd.p !== undefined) cmd.p = cmd.p.map(([at, x, y]) => [named(at), x, y]);
  for (const key of ['t', 'b']) if (cmd[key] !== undefined) cmd[key] = named(cmd[key]);
  for (const key of ['kind', 'type', 'q']) if (cmd[key] !== undefined) cmd[key] = nameOf(w, p, cmd, cmd[key]);
  return cmd;
}

// What a command may change, to tell whether it did: units' and squadrons' orders and queues, abilities, hardpoints
// set and repaired, players' credits and settings, build queues, beacons and events.
const orderOf = o => o && [o.kind, o.target?.id, o.x, o.y, o.face, o.id];
const stateOf = w => JSON.stringify([
  w.units.map(u => [orderOf(u.order), u.queue?.length, u.abilities.map(a => [a.active, a.auto]), u.pendingAbility?.kind,
    u.hardpoints.map(h => [h.manual?.id, h.repairers?.length]), [...(u.buildQueues || [])].map(([, q]) => q.length)]),
  w.squads.map(o => [orderOf(o.order), o.queue?.length]), w.players.map(o => [o.credits, o.autofire, o.left]),
  w.beacons?.list.length, w.events?.length
]);

// What the player fires at will, as the answer keeps it: the weapon by its place among the world's, or the station by
// number and its hardpoint by place, with its charge; and whether it may be fired at the command's target.
function specialOf(w, superweapon, p, target) {
  const sp = superweapon.playerSpecial(w, p);
  if (!sp) return null;
  const found = target ? [...w.units, ...w.squads].find(o => o.id === target) ?? null : null;
  return { weapon: sp.weapon ? w.specialWeapons.indexOf(sp.weapon) : null, station: sp.station ? sp.station.id : null,
    hp: sp.hp ? sp.station.hardpoints.indexOf(sp.hp) : null, charge: encode(sp.charge),
    targets: found ? !!superweapon.specialTargets(w, sp, found) : null };
}

// Takes a step that sends a command, where it is one: whether it was. A player the world lacks sends nothing. What
// it answers is kept: nothing, an ability used, or why not. A repair may first wear the hardpoint it names.
export function takeCommand(w, step, execute, superweapon) {
  if (step.command === undefined) return false;
  const p = w.players.find(o => o.id === step.command);
  if (!p) return true;
  const cmd = commandOf(w, p, step);
  // A repair now and then follows wear on the hardpoint it names, so that there is something to repair.
  const worn = step.wear === undefined ? null : w.units.find(u => u.id === cmd.t)?.hardpoints?.[cmd.hp];
  if (worn) worn.health -= step.wear;
  const before = stateOf(w),
    reply = execute(w, p, cmd);
  const answer = reply.why !== undefined ? reply.why : reply.ok ? 'used' : 'nothing';
  (w.commandAnswers ??= []).push({ c: cmd.c, answer, special: specialOf(w, superweapon, p, cmd.t) });
  (w.commandsActed ??= []).push(stateOf(w) !== before ? cmd.c : null);
  return true;
}

// The beacons standing: whose, of what type, where and until when.
export const beaconsOf = w => (w.beacons ? w.beacons.list.filter(b => b.until > w.time) : [])
  .map(b => ({ owner: b.owner.id, type: b.type.name, numbers: encoded([b.x, b.y, b.z, b.until]) }));

// For the tally: commands sent, by kind and answer; abilities used by command; what players fire at will and may fire
// at; hardpoints set by hand; beacons placed; players who left; and those whose abilities fire by themselves.
export function tallyCommands(tally, w, events) {
  const answers = w.commandAnswers || [];
  tally.commands ??= {};
  for (const { c, answer } of answers) {
    const kind = (tally.commands[c] ??= {});
    kind[answer] = (kind[answer] || 0) + 1;
  }
  tally.commandsActed ??= {};
  for (const c of w.commandsActed || []) if (c) tally.commandsActed[c] = (tally.commandsActed[c] || 0) + 1;
  tally.playerSpecials = (tally.playerSpecials || 0) + answers.filter(a => a.special).length;
  tally.stationSpecials = (tally.stationSpecials || 0) + answers.filter(a => a.special && a.special.station).length;
  tally.stationHardpoints = (tally.stationHardpoints || 0)
    + answers.filter(a => a.special && a.special.hp !== null).length;
  tally.specialTargets = (tally.specialTargets || 0) + answers.filter(a => a.special && a.special.targets).length;
  tally.setByHand = (tally.setByHand || 0)
    + w.units.reduce((sum, u) => sum + u.hardpoints.filter(h => h.manual).length, 0);
  tally.manualWaits = (tally.manualWaits || 0) + w.players.filter(p => p.manualSpan > 0).length;
  tally.beacons = (tally.beacons || 0) + events.filter(e => e.name === 'beacon').length;
  tally.left = (tally.left || 0) + w.players.filter(p => p.left).length;
}
