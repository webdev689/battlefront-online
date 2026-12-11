// Special weapons, for the space world's comparison (`superweapon.js`): the map's objects that they fire from
// (`specialWeaponSource`), placed as a skirmish places them (`placeSpecialWeapons`), and now and then outside one; the
// steps that fire one and that give a team an upgrade; what the answer keeps of them; and the tally.

import { encode } from '../common.mjs';

const encoded = list => list.map(encode);

// Where the map's objects have special weapons fire from, of those named by type (a name the database lacks naming
// none), and the weapons placed: in a skirmish, as its battle thread places them after the players, and outside one
// where the case asks, as a campaign's battle places its own.
export function placeSpecials(w, m, db, superweapon) {
  const objects = (m.sources || []).map(o => ({ type: db.type(o.type), pos: [o.x, o.y, o.z] }));
  w.specialWeaponSource = superweapon.specialWeaponSource(objects);
  if (w.skirmish || m.placeSpecials) superweapon.placeSpecialWeapons(w, objects);
}

// A step about special weapons: whether the step was one. A weapon fires, by its place among the world's counted round,
// at a unit or squadron by its place among the world's, or at a live unit that is no pad, of another team than its
// player's, by its place among them counted round (none where there is none), what it answers kept with the uses'; or a team is given
// an upgrade by name, as buying one gives it.
export function takeSpecials(w, step, byId, uses) {
  if (step.special !== undefined) {
    const weapons = w.specialWeapons;
    if (!weapons.length) return true;
    const weapon = weapons[step.special % weapons.length],
      others = w.units.filter(u => !u.dead && !u.isPad && u.player.team !== weapon.player.team);
    const target = step.squad !== undefined ? w.squads[step.squad]
      : step.enemy !== undefined ? others[step.enemy % Math.max(others.length, 1)] : w.units[step.target];
    const answer = weapon.fire(target ?? null);
    uses.push(answer);
    (w.specialAnswers ??= []).push(answer);
  } else if (step.grant !== undefined) {
    const p = byId(step.grant);
    if (p) p.upgrades.add(step.upgrade);
  } else return false;
  return true;
}

// What the answer keeps of a special weapon: its type, its player, its numbers, what it fires at and with, and the
// categories it may be fired at. The seconds between its pulses are none until it fires, as 0 in the port.
export const specialOf = sw => ({
  type: sw.type.name,
  player: sw.player.id,
  numbers: encoded([sw.x, sw.y, sw.z, sw.heading, sw.firedAt, sw.readyAt, sw.left, sw.nextAt, sw.delay ?? 0, sw.index,
    sw.action]),
  target: sw.target ? sw.target.id : null,
  proj: sw.proj ? sw.proj.name : null,
  valid: sw.valid
});

// The tally: special weapons placed and where they fire from, fired and refused (by why), pulses launched, and
// weapons charged again.
export function tallySpecials(tally, w, events) {
  tally.specials += w.specialWeapons.length;
  tally.sourced += w.specialWeaponSource ? 1 : 0;
  tally.specialFired += events.filter(e => e.name === 'specialWeaponFired').length;
  tally.specialOnline += events.filter(e => e.name === 'specialWeaponOnline').length;
  tally.specialPulsing += w.specialWeapons.filter(sw => sw.left > 0).length;
  for (const answer of w.specialAnswers || [])
    if (answer !== null) tally.specialRefused[answer] = (tally.specialRefused[answer] || 0) + 1;
}
