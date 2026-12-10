//! The wings squadrons moved together travel in (`orders.js`): how a group order makes them (`composeWings`), the
//! pace a wing keeps (`wingSpeed`), a wing letting go of the ship it escorts (`dropEscort`), and wings going the
//! same way joined as they come together (`mergeWings`). The ship a squadron guards once there (`guardAfter`) is
//! here too; how a wing's squadrons keep by the ship they escort is [`crate::escort`]'s.

use xml::Database;

use crate::formation::Mover;
use crate::orders::OrderKind;
use crate::squad::Squad;
use crate::unit_type::number_or;
use crate::world::World;

/// Squadrons moved together (`newWing`): its number from 1 in each world, the squadrons in it by number, in the
/// order they joined (a squadron that left keeps its place until wings are next joined), what they were ordered and
/// where (`kind`, `tx`, `ty`), the unit or squadron they attack, and the ship they escort and the one they last did.
/// When it next looks at its ship (`check`), whether it keeps by the ship (`follow`), for how many looks the ship has
/// stood (`still`), where it waits for the ship while not by it, and whether it has come there (`at`, `reached`);
/// and its pace and when that was worked out (`v`, `vAt`).
#[derive(Debug, Clone, PartialEq)]
pub struct GroupWing {
    pub id: u32,
    pub squads: Vec<u32>,
    pub kind: OrderKind,
    pub to: [f64; 2],
    pub target: Option<u32>,
    pub escort: Option<u32>,
    pub escorted: Option<u32>,
    pub check: f64,
    pub follow: bool,
    pub still: u32,
    pub at: Option<[f64; 2]>,
    pub reached: bool,
    pub speed: f64,
    pub speed_at: f64,
}

impl GroupWing {
    /// Whether two wings go the same way (`wingKey`): the same order to the same point, at the same target, by the
    /// same ship; a point of NaN or -0 counts as the reference's text of it does.
    fn same_way(&self, other: &Self) -> bool {
        let same = |a: f64, b: f64| a == b || (a.is_nan() && b.is_nan());
        self.kind == other.kind
            && same(self.to[0], other.to[0])
            && same(self.to[1], other.to[1])
            && self.target == other.target
            && self.escort == other.escort
    }
}

/// The box about a squadron's live fighters, each counted by its radius (else its hit radius): its middle and half
/// its size each way (`boxOf`); none where no fighter lives, or none stands at a number across.
#[derive(Debug, Clone, Copy)]
struct WingBox {
    centre: [f64; 3],
    extent: [f64; 3],
}

impl World {
    /// The live fighters of a squadron.
    fn live_fighters<'w>(&'w self, squad: &'w Squad) -> impl Iterator<Item = &'w crate::Unit> + 'w {
        squad.fighters.iter().filter_map(|&id| self.unit(id)).filter(|fighter| !fighter.dead)
    }

    fn box_of(&self, squad: &Squad) -> Option<WingBox> {
        let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for fighter in self.live_fighters(squad) {
            let radius = if crate::numbers::truthy(fighter.radius) {
                fighter.radius
            } else {
                crate::numbers::or_zero(fighter.hit_radius)
            };
            for (axis, at) in [fighter.x, fighter.y, crate::numbers::or_zero(fighter.z)].into_iter().enumerate() {
                if at - radius < low[axis] {
                    low[axis] = at - radius;
                }
                if at + radius > high[axis] {
                    high[axis] = at + radius;
                }
            }
        }
        if low[0] == f64::INFINITY {
            return None;
        }
        let centre = [0, 1, 2].map(|axis| f64::midpoint(low[axis], high[axis]));
        Some(WingBox { centre, extent: [0, 1, 2].map(|axis| (high[axis] - low[axis]) / 2.0) })
    }

    /// The top speed of a squadron's slowest live fighter, 0 where none lives (`wingTop`).
    fn wing_top(&self, squad: &Squad) -> f64 {
        let slowest = |top: f64, fighter: &crate::Unit| if fighter.max_speed < top { fighter.max_speed } else { top };
        let top = self.live_fighters(squad).fold(f64::INFINITY, slowest);
        if top == f64::INFINITY { 0.0 } else { top }
    }

    /// The least speed of a squadron's live fighter that must go fastest (`wingLow`), 0 at least.
    fn wing_low(&self, squad: &Squad) -> f64 {
        self.live_fighters(squad)
            .fold(0.0, |low, fighter| if fighter.min_speed > low { fighter.min_speed } else { low })
    }

    /// Makes the wings of the squadrons of those a group order moves to a point (`composeWings`), and the wing
    /// each squadron joins, by its place among those moved. Nearest the point first (by its first fighter, the
    /// target's height counted), a squadron leads a wing of its own; the squadrons yet to join one whose box comes
    /// within twice the leader's box, or a third of its way, each way across, and whose speeds sit with the
    /// leader's, join it, where the leader's fighters have a box and a top speed. Unless the order is `free`, each
    /// wing escorts the live ship of a layer among those moved that is nearest its first squadron, and waits for it
    /// where it stands.
    pub(crate) fn compose_wings(
        &mut self,
        database: &Database,
        movers: &[Mover],
        kind: crate::orders::OrderKind,
        to: [f64; 2],
        target: Option<u32>,
        free: bool,
    ) -> Vec<Option<u32>> {
        let mut joined = vec![None; movers.len()];
        let squads: Vec<usize> = (0..movers.len())
            .filter(|&at| {
                matches!(movers[at], Mover::Squad(place) if !self.squads[place].dead
                && !self.squads[place].fighters.is_empty())
            })
            .collect();
        if squads.is_empty() {
            return joined;
        }
        let ships: Vec<usize> = movers
            .iter()
            .filter_map(|&mover| match mover {
                Mover::Unit(place) if !self.units[place].dead && layered(database, &self.units[place]) => Some(place),
                _ => None,
            })
            .collect();
        let height = target.map_or(0.0, |id| crate::numbers::or_zero(self.position_of(id)[2]));
        let place_of = |at: usize| match movers[at] {
            Mover::Squad(place) => place,
            Mover::Unit(_) => unreachable!("only squadrons are pending"),
        };
        let mut pending = squads;
        let mut wings: Vec<(GroupWing, Vec<usize>)> = Vec::new();
        while !pending.is_empty() {
            let (mut leading, mut nearest) = (0, f64::INFINITY);
            for (index, &at) in pending.iter().enumerate() {
                let [x, y, z] = self.position_of(self.squads[place_of(at)].id);
                let distance = js::hypot(&[to[0] - x, to[1] - y, height - crate::numbers::or_zero(z)]);
                if distance < nearest {
                    (leading, nearest) = (index, distance);
                }
            }
            let leader = pending.remove(leading);
            let wing = self.new_wing(self.squads[place_of(leader)].id, kind, to, target);
            let first = &self.squads[place_of(leader)];
            let (lead_box, top, low) = (self.box_of(first), self.wing_top(first), self.wing_low(first));
            let mut members = vec![leader];
            if let Some(lead_box) = lead_box.filter(|_| top > 0.0) {
                let across = nearest * 0.33;
                let reach = [js::max(lead_box.extent[0] * 2.0, across), js::max(lead_box.extent[1] * 2.0, across)];
                let mut index = 0;
                while index < pending.len() {
                    let other = &self.squads[place_of(pending[index])];
                    let other_top = self.wing_top(other);
                    let near = self.box_of(other).is_some_and(|b| {
                        (0..2)
                            .all(|axis| (b.centre[axis] - lead_box.centre[axis]).abs() <= reach[axis] + b.extent[axis])
                    });
                    if near && other_top != 0.0 && self.wing_low(other) / top <= 0.9 && low / other_top <= 0.9 {
                        members.push(pending.remove(index));
                    } else {
                        index += 1;
                    }
                }
            }
            let mut wing = wing;
            wing.squads = members.iter().map(|&at| self.squads[place_of(at)].id).collect();
            wings.push((wing, members));
        }
        for (mut wing, members) in wings {
            if !ships.is_empty() && !free {
                let [x, y, z] = self.position_of(wing.squads[0]);
                let mut best = f64::INFINITY;
                for &ship in &ships {
                    let unit = &self.units[ship];
                    let (dz, oz) = (crate::numbers::or_zero(unit.z), crate::numbers::or_zero(z));
                    let (dx, dy, dz) = (unit.x - x, unit.y - y, dz - oz);
                    let distance = dx * dx + dy * dy + dz * dz;
                    if distance < best {
                        best = distance;
                        wing.escort = Some(unit.id);
                    }
                }
                if let Some(ship) = wing.escort.and_then(|id| self.unit(id)) {
                    (wing.at, wing.reached) = (Some([ship.x, ship.y]), false);
                }
            }
            for &at in &members {
                joined[at] = Some(wing.id);
            }
            self.wings.push(wing);
        }
        joined
    }

    /// Where what a number names stands, its height too (`posOf`): a unit; a squadron's first fighter, or the
    /// squadron itself where it has none, at no height; nowhere where it names nothing.
    pub(crate) fn position_of(&self, id: u32) -> [f64; 3] {
        let first = self.squad(id).map(|squad| (squad.fighters.first().and_then(|&first| self.unit(first)), squad));
        match (self.unit(id), first) {
            (Some(unit), _) | (None, Some((Some(unit), _))) => [unit.x, unit.y, unit.z],
            (None, Some((None, squad))) => [squad.x, squad.y, f64::NAN],
            (None, None) => [f64::NAN; 3],
        }
    }

    /// A new wing (`newWing`), led by a squadron: it next looks at its ship a second on, and a thirtieth for each
    /// step of its number's place in thirty.
    fn new_wing(&mut self, first: u32, kind: OrderKind, to: [f64; 2], target: Option<u32>) -> GroupWing {
        self.wing_seq += 1;
        let id = self.wing_seq;
        GroupWing {
            id,
            squads: vec![first],
            kind,
            to,
            target,
            escort: None,
            escorted: None,
            check: self.time + 1.0 + f64::from((id % 30) + 1) / 30.0,
            follow: false,
            still: 0,
            at: None,
            reached: false,
            speed: 0.0,
            speed_at: -1.0,
        }
    }

    /// A wing by its number.
    pub(crate) fn wing(&self, id: u32) -> Option<&GroupWing> {
        self.wings.iter().find(|wing| wing.id == id)
    }

    pub(crate) fn wing_mut(&mut self, id: u32) -> Option<&mut GroupWing> {
        self.wings.iter_mut().find(|wing| wing.id == id)
    }

    /// A wing's pace (`wingSpeed`): that of its slowest live squadron still in it, worked out once a time.
    pub(crate) fn wing_speed(&mut self, id: u32) -> f64 {
        let now = self.time;
        let Some(wing) = self.wing(id) else { return f64::INFINITY };
        if wing.speed_at == now {
            return wing.speed;
        }
        let mut speed = f64::INFINITY;
        for squad in wing.squads.iter().filter_map(|&squad| self.squad(squad)) {
            if !squad.dead && squad.order.wing == Some(id) && squad.speed < speed {
                speed = squad.speed;
            }
        }
        let wing = self.wing_mut(id).expect("the wing was just found");
        (wing.speed, wing.speed_at) = (speed, now);
        speed
    }

    /// A wing lets go of the ship it escorts (`dropEscort`), keeping it as the one it last escorted.
    pub(crate) fn drop_escort(&mut self, id: u32) {
        let Some(wing) = self.wing_mut(id) else { return };
        if wing.escort.is_some() {
            wing.escorted = wing.escort;
        }
        (wing.escort, wing.follow, wing.at) = (None, false, None);
    }

    /// Whether a squadron is in a wing (`inWing`): it lives, with fighters, and its order, or the order an automatic
    /// attack goes back to, is the wing's.
    fn in_wing(squad: &Squad, id: u32) -> bool {
        let resumes = squad.order.auto && squad.plan.resume.is_some_and(|resume| resume.wing == Some(id));
        !squad.dead && !squad.fighters.is_empty() && (squad.order.wing == Some(id) || resumes)
    }

    /// Joins wings going the same way as they come together (`mergeWings`). The squadrons no longer in a wing are
    /// dropped from it, and a wing with none left goes. Then each wing, in turn, joins the first before it going
    /// the same way that it can join (`canMergeWings`): neither's first squadron has orders queued, their types'
    /// speeds sit together, and the first squadrons' boxes come within twice their sizes each way. Its squadrons
    /// still in it go over to the other, their orders with them, and it goes.
    pub fn merge_wings(&mut self, database: &Database) {
        let mut wings = std::mem::take(&mut self.wings);
        for wing in &mut wings {
            wing.squads.retain(|&id| self.squad(id).is_some_and(|squad| Self::in_wing(squad, wing.id)));
        }
        wings.retain(|wing| !wing.squads.is_empty());
        if wings.len() < 2 {
            self.wings = wings;
            return;
        }
        let mut chains: Vec<Vec<usize>> = Vec::new();
        let mut gone = vec![false; wings.len()];
        for at in 0..wings.len() {
            let Some(chain) = chains.iter().position(|chain| wings[chain[0]].same_way(&wings[at])) else {
                chains.push(vec![at]);
                continue;
            };
            let into = chains[chain].iter().copied().find(|&other| self.can_merge(database, &wings[other], &wings[at]));
            match into {
                Some(into) => {
                    let squads = std::mem::take(&mut wings[at].squads);
                    let (from, to) = (wings[at].id, wings[into].id);
                    for id in squads {
                        let Some(place) = self.squad_place(id) else { continue };
                        if !Self::in_wing(&self.squads[place], from) {
                            continue;
                        }
                        wings[into].squads.push(id);
                        let squad = &mut self.squads[place];
                        if squad.order.wing == Some(from) {
                            squad.order.wing = Some(to);
                        }
                        if squad.order.auto
                            && let Some(resume) = squad.plan.resume.as_mut().filter(|resume| resume.wing == Some(from))
                        {
                            resume.wing = Some(to);
                        }
                    }
                    wings[into].speed_at = -1.0;
                    gone[at] = true;
                }
                None => chains[chain].push(at),
            }
        }
        self.wings = wings.into_iter().zip(gone).filter_map(|(wing, gone)| (!gone).then_some(wing)).collect();
    }

    /// Whether one wing can join another (`canMergeWings`).
    fn can_merge(&self, database: &Database, into: &GroupWing, from: &GroupWing) -> bool {
        let (Some(first), Some(second)) = (self.squad(into.squads[0]), self.squad(from.squads[0])) else {
            return false;
        };
        if !first.queue.is_empty() || !second.queue.is_empty() {
            return false;
        }
        let ([top, low], [other_top, other_low]) = (type_speeds(database, first), type_speeds(database, second));
        let fits = top >= 0.0001 && other_top >= 0.0001 && other_low / top <= 0.9 && low / other_top <= 0.9;
        if !fits {
            return false;
        }
        let (Some(near), Some(far)) = (self.box_of(first), self.box_of(second)) else { return false };
        (0..3).all(|axis| {
            (far.centre[axis] - near.centre[axis]).abs() <= far.extent[axis] * 2.0 + near.extent[axis] * 2.0
        })
    }

    /// The ship a squadron guards once its move is over (`guardAfter`): the one its order kept, else the one its
    /// wing escorts or last escorted, where that is a live unit of the squadron's team.
    pub(crate) fn guard_after(&self, place: usize) -> Option<u32> {
        let squad = &self.squads[place];
        let (team, _) = self.team_and_bit(squad.player);
        let fits = |id: Option<u32>| {
            id.filter(|&id| self.unit(id).is_some_and(|unit| !unit.dead && self.team_and_bit(unit.player).0 == team))
        };
        fits(squad.order.guard).or_else(|| {
            let wing = squad.order.wing.and_then(|id| self.wing(id))?;
            fits(wing.escort.or(wing.escorted))
        })
    }
}

/// Whether a unit is a ship of a layer (`layered`): no fighter, its type naming a layer.
pub(crate) fn layered(database: &Database, unit: &crate::Unit) -> bool {
    let layer = database.types.at(unit.kind).map_or("", |kind| kind.str("Space_Layer"));
    !unit.is_fighter && !js::trim(layer).is_empty()
}

/// The top speed of a squadron type's slowest member type and the least speed of the one that must go fastest
/// (`typeSpeeds`): 0 where it has none. The reference keeps them on the type, from the first squadron of it asked.
fn type_speeds(database: &Database, squad: &Squad) -> [f64; 2] {
    let (mut top, mut low) = (f64::INFINITY, 0.0);
    for name in &squad.members {
        let Some(kind) = database.types.place(name).and_then(|place| database.types.at(place)) else { continue };
        top = js::min(top, number_or(&kind, "Max_Speed", 0.0));
        low = js::max(low, number_or(&kind, "Min_Speed", 0.0));
    }
    [if top == f64::INFINITY { 0.0 } else { top }, low]
}
