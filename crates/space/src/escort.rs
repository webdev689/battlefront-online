//! How a wing's squadrons keep by the ship they escort (`sim.js`'s `escortGoal`, `escortOffset` and `escortSpeed`):
//! where each goes, its place beside the ship, and the pace it keeps. The wings themselves are [`crate::wings`]'s.

use xml::Database;

use crate::numbers::{clamp, or_zero, truthy};
use crate::squad_plan::EscortPlace;
use crate::unit_type::number_or;
use crate::world::World;

/// How far apart a wing's squadrons line up beside the ship (`ESCORT_SPACING`), how far from its goal a ship counts
/// as still under way (`ESCORT_KEEP`), and over how far ahead of its place a squadron eases off (`ESCORT_EASE`).
const ESCORT_SPACING: f64 = 140.0;
const ESCORT_KEEP: f64 = 400.0;
const ESCORT_EASE: f64 = 200.0;

impl World {
    /// Where a squadron of a wing goes as it escorts the wing's ship (`escortGoal`); none, the wing letting the ship
    /// go ([`World::drop_escort`]), once the ship is dead or jumping. Each time the wing looks at its ship (every
    /// second), it lets go of a ship that has stopped short of its goal (no longer going, or standing still for three
    /// looks) or has come within reach on an attack; else it keeps by the ship (`follow`) where the first squadron
    /// still in it is within half its first fighter's reach of its place, 750 at most; else it waits where the ship
    /// stood, until the ship, a second on at its speed, is out of the fighter's reach from its place again. Following,
    /// the squadron goes to its place beside where the ship goes; else beside where the wing waits.
    pub(crate) fn escort_goal(&mut self, database: &Database, place: usize, wing: u32) -> Option<[f64; 3]> {
        let escorting = self.wing(wing).and_then(|wing| wing.escort)?;
        let Some(ship) =
            self.place_of(escorting).filter(|&ship| !self.units[ship].dead && self.units[ship].hyper.is_none())
        else {
            self.drop_escort(wing);
            return None;
        };
        let now = self.time;
        if now >= self.wing(wing).map_or(f64::NAN, |wing| wing.check) {
            let unit = &self.units[ship];
            let order = unit.order;
            let keep = ESCORT_KEEP + or_zero(unit.radius);
            let underway = order.is_move()
                && order
                    .point
                    .is_some_and(|[x, y]| (unit.x - x) * (unit.x - x) + (unit.y - y) * (unit.y - y) > keep * keep);
            let still = unit.going && unit.speed < 1.0;
            let (going, reached) = (unit.going, order.kind == crate::OrderKind::Attack && order.reached);
            let entry = self.wing_mut(wing).expect("the wing was just found");
            entry.check = now + 1.0;
            entry.still = if still { entry.still + 1 } else { 0 };
            if (!underway && (!going || entry.still >= 3)) || reached {
                self.drop_escort(wing);
                return None;
            }
            let leader = self.wing(wing).and_then(|entry| {
                entry.squads.iter().filter_map(|&id| self.squad_place(id)).find(|&at| {
                    let squad = &self.squads[at];
                    !squad.dead && !squad.fighters.is_empty() && squad.order.wing == Some(wing)
                })
            });
            let leader = leader.unwrap_or(place);
            let first = self.squads[leader].fighters.first().and_then(|&id| self.place_of(id));
            let offset = self.escort_offset(leader, wing, ship);
            let first = first.map_or_else(Fighter::none, |first| Fighter::of(database, &self.units[first]));
            let guard = number_or(&database.constants(), "Space_Guard_Range", 750.0);
            let near = js::min(first.reach / 2.0, guard);
            let unit = &self.units[ship];
            let (dx, dy) = (first.at[0] - unit.x - offset[0], first.at[1] - unit.y - offset[1]);
            let dz = or_zero(first.at[2]) - or_zero(unit.z);
            let follow = dx * dx + dy * dy + dz * dz < near * near;
            let ahead = [
                unit.x + offset[0] + libm::cos(unit.heading) * unit.speed,
                unit.y + offset[1] + libm::sin(unit.heading) * unit.speed,
            ];
            let (stood, hull) = ([unit.x, unit.y], or_zero(unit.hit_radius));
            let entry = self.wing_mut(wing).expect("the wing was just found");
            entry.follow = follow;
            if !follow {
                entry.at.get_or_insert(stood);
                if entry.reached {
                    let reach = first.reach + hull;
                    let (ax, ay) = (first.at[0] - ahead[0], first.at[1] - ahead[1]);
                    if ax * ax + ay * ay > reach * reach {
                        (entry.at, entry.reached) = (Some(stood), false);
                    }
                }
            }
        }
        let unit = &self.units[ship];
        let order = unit.order;
        let entry = self.wing(wing).expect("the wing lives while it escorts");
        let slot = self.paths.slot_of(u64::from(unit.id)).filter(|_| order.kind == crate::OrderKind::Attack);
        let base = if !entry.follow {
            entry.at.unwrap_or([f64::NAN; 2])
        } else if let Some(slot) = slot.filter(|_| order.offset.is_some()) {
            slot
        } else if order.is_move()
            && let Some(point) = order.point
        {
            point
        } else {
            [unit.x, unit.y]
        };
        let height = unit.z;
        let offset = self.escort_offset(place, wing, ship);
        let at = [base[0] + offset[0], base[1] + offset[1]];
        self.squads[place].plan.escort_at = at;
        Some([at[0], at[1], height])
    }

    /// A squadron's place beside the ship its wing escorts, from the ship (`escortOffset`), kept with the squadron
    /// for that wing and ship. Where the squadron's order and the ship's are moves to points (and it has a fighter),
    /// the place is fixed: it goes from where its first fighter stood off the ship when first asked to where its own
    /// point stands off the ship's, as the ship covers its way to its point. Else it lines up beside the ship and
    /// half the ship's radius behind, by its place among the wing's squadrons still in it, 140 apart.
    pub(crate) fn escort_offset(&mut self, place: usize, wing: u32, ship: usize) -> [f64; 2] {
        let unit = &self.units[ship];
        let squad = &self.squads[place];
        let fresh = squad.plan.escort_place.is_none_or(|kept| kept.wing != wing || kept.ship != unit.id);
        if fresh {
            let (own, theirs) = (squad.order, unit.order);
            let lead = squad.fighters.first().and_then(|&id| self.unit(id));
            let mut kept = EscortPlace { wing, ship: unit.id, ..EscortPlace::default() };
            if let (Some(lead), Some(own), true, Some(theirs)) = (lead, own.point, theirs.is_move(), theirs.point) {
                kept.fixed = true;
                kept.start = [lead.x - unit.x, lead.y - unit.y];
                kept.end = [own[0] - theirs[0], own[1] - theirs[1]];
                kept.goal = theirs;
                kept.span = js::hypot(&[theirs[0] - unit.x, theirs[1] - unit.y]);
            }
            self.squads[place].plan.escort_place = Some(kept);
        }
        let kept = self.squads[place].plan.escort_place.expect("the place was just kept");
        if kept.fixed {
            let left = if kept.span > 1.0 {
                js::hypot(&[kept.goal[0] - unit.x, kept.goal[1] - unit.y]) / kept.span
            } else {
                0.0
            };
            let done = clamp(1.0 - left, 0.0, 1.0);
            return [0, 1].map(|axis| kept.start[axis] + (kept.end[axis] - kept.start[axis]) * done);
        }
        let (mut index, mut count) = (0.0, 0.0);
        let id = self.squads[place].id;
        for other in self.wing(wing).map_or(&[][..], |entry| &entry.squads[..]) {
            if self.squad(*other).is_some_and(|squad| !squad.dead && squad.order.wing == Some(wing)) {
                if *other == id {
                    index = count;
                }
                count += 1.0;
            }
        }
        let side = (index - (count - 1.0) / 2.0) * ESCORT_SPACING;
        let back = -or_zero(unit.radius) * 0.5;
        let (cosine, sine) = (libm::cos(unit.heading), libm::sin(unit.heading));
        [cosine * back - sine * side, sine * back + cosine * side]
    }

    /// The pace a squadron escorting keeps (`escortSpeed`): its wing's; following the ship, the ship's (its cruise,
    /// else its top speed) eased by how far ahead of its place the squadron's first fighter is, from twice the
    /// ship's at 200 behind to half at 100 ahead, the wing's at most.
    pub(crate) fn escort_speed(&mut self, place: usize, wing: u32, lead: usize) -> f64 {
        let group = self.wing_speed(wing);
        let Some(entry) = self.wing(wing).filter(|entry| entry.follow) else { return group };
        let Some(ship) = entry.escort.and_then(|id| self.place_of(id)) else { return group };
        let offset = self.escort_offset(place, wing, ship);
        let (unit, fighter) = (&self.units[ship], &self.units[lead]);
        let pace = if truthy(unit.cruise) { unit.cruise } else { or_zero(unit.max_speed) };
        let ahead = (fighter.x - unit.x - offset[0]) * libm::cos(unit.heading)
            + (fighter.y - unit.y - offset[1]) * libm::sin(unit.heading);
        js::min(group, pace * clamp(1.0 - ahead / ESCORT_EASE, 0.5, 2.0))
    }
}

/// What an escort's look at its ship reads of the first fighter of the wing's first squadron: where it is, and its
/// reach (its type's longest attack distance, else its weapons' reach).
struct Fighter {
    at: [f64; 3],
    reach: f64,
}

impl Fighter {
    fn of(database: &Database, unit: &crate::Unit) -> Self {
        let longest =
            database.types.at(unit.kind).map_or(0.0, |kind| number_or(&kind, "Targeting_Max_Attack_Distance", 0.0));
        let reach = if truthy(longest) { longest } else { or_zero(unit.max_range) };
        Self { at: [unit.x, unit.y, unit.z], reach }
    }

    fn none() -> Self {
        Self { at: [f64::NAN; 3], reach: 0.0 }
    }
}
