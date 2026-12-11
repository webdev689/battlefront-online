//! Attacks given to a group (`orders.js`'s `orderAttack`) and the forces they send at their target, which the step
//! looks at again (`recheckForces`, `recheckLayer`). The ships of an attack go to their spots off the target
//! ([`crate::attack_slots`]); its squadrons fly in wings, as a move's do ([`crate::wings`]).

use xml::Database;

use crate::formation::Mover;
use crate::hardpoint_aim::{hardpoint_place, pick_hardpoint};
use crate::numbers::or_zero;
use crate::orders::{Order, OrderKind};
use crate::unit_type::number_or;
use crate::world::World;

/// A force sent at a target (`force`): its number, the unit or squadron it attacks and the hardpoint of that it aims
/// at, by its unit's number and place, the fields it may pass through as bits, its ships and squadrons by number (as
/// many times as named), until when its ships set off, and how many times their spots were worked out again.
#[derive(Debug, Clone, PartialEq)]
pub struct Force {
    pub id: u32,
    pub target: u32,
    pub hardpoint: Option<(u32, usize)>,
    pub through: u32,
    pub ships: Vec<u32>,
    pub squads: Vec<u32>,
    pub stagger_end: f64,
    pub replans: u32,
}

impl World {
    /// Whether a unit's hardpoint lives, by its unit's number and place.
    fn hardpoint_lives(&self, (id, which): (u32, usize)) -> bool {
        self.unit(id).and_then(|unit| unit.hardpoints.get(which)).is_some_and(|hardpoint| hardpoint.alive)
    }

    /// Sends the units and squadrons numbered at a unit or squadron (`orderAttack`), aiming at the hardpoint of it
    /// given where it has that one, through the fields given as bits. Its ships (units with weapons that move) go to
    /// their spots off the target, setting off in turn; its squadrons fly in wings; and where it has ships they go as
    /// a force, which the step looks at again. Units with weapons that do not move attack where they stand; those
    /// without weapons are not ordered. How many it orders.
    pub fn order_attack(
        &mut self,
        database: &Database,
        ids: &[u32],
        target: u32,
        hardpoint: Option<usize>,
        through: u32,
    ) -> usize {
        let entities: Vec<Mover> = ids.iter().filter_map(|&id| self.mover(id)).collect();
        let hardpoint = hardpoint
            .filter(|&which| self.unit(target).is_some_and(|unit| which < unit.hardpoints.len()))
            .map(|which| (target, which));
        let armed = |world: &Self, mover: Mover| match mover {
            Mover::Unit(place) => world.units[place].has_weapons && world.units[place].is_mobile,
            Mover::Squad(_) => false,
        };
        let ships: Vec<usize> = entities
            .iter()
            .filter_map(|&mover| match mover {
                Mover::Unit(place) if armed(self, mover) => Some(place),
                _ => None,
            })
            .collect();
        let slots = self.attack_slots(database, &ships, target, through, None);
        let mark = self.mark(target);
        let movers: Vec<Mover> =
            entities.iter().copied().filter(|&mover| matches!(mover, Mover::Squad(_)) || armed(self, mover)).collect();
        let joined = self.compose_wings(database, &movers, OrderKind::Attack, [mark.x, mark.y], Some(target), false);
        // The reference keeps each squadron's wing in a map: one named twice takes the last wing it joined.
        let wing_of = |place: usize| {
            movers.iter().zip(&joined).filter(|&(&mover, _)| mover == Mover::Squad(place)).filter_map(|(_, &w)| w).max()
        };
        let force = (!ships.is_empty()).then(|| {
            let mut layers: Vec<(u32, usize)> = Vec::new();
            for &place in &ships {
                let layer = self.units[place].layer;
                match layers.iter_mut().find(|(at, _)| *at == layer) {
                    Some((_, count)) => *count += 1,
                    None => layers.push((layer, 1)),
                }
            }
            let most = layers.iter().map(|&(_, count)| count).max().unwrap_or(0) as f64;
            let delay = number_or(&database.constants(), "SpacePathfindFrameDelayDelta", 2.0);
            self.force_seq += 1;
            let squads = entities.iter().filter_map(|&mover| match mover {
                Mover::Squad(place) => Some(self.squads[place].id),
                Mover::Unit(_) => None,
            });
            let force = Force {
                id: self.force_seq,
                target,
                hardpoint,
                through,
                ships: ships.iter().map(|&place| self.units[place].id).collect(),
                squads: squads.collect(),
                stagger_end: self.time + (most * delay) / 30.0,
                replans: 0,
            };
            self.forces.push(force);
            self.force_seq
        });
        let first_fighter = self.squad(target).map(|squad| squad.fighters.first().copied());
        let mut count = 0;
        for &mover in &entities {
            match mover {
                Mover::Squad(place) => {
                    let wing = wing_of(place);
                    let order =
                        Order { target: Some(target), hardpoint, through, wing, force, ..Order::of(OrderKind::Attack) };
                    self.set_squad_order(place, order, false);
                    count += 1;
                }
                Mover::Unit(place) if self.units[place].has_weapons => {
                    let mut order = Order { target: Some(target), through, ..Order::of(OrderKind::Attack) };
                    if let Some(&(_, slot)) = slots.iter().find(|(at, _)| *at == place) {
                        (order.offset, order.pace) = (Some(slot.offset), slot.pace);
                        (order.meet_at, order.start_at) = (Some(slot.meet_at), Some(slot.start_at));
                    }
                    if self.units[place].is_mobile {
                        order.force = force;
                    }
                    self.set_order(place, order, false);
                    let unit = &mut self.units[place];
                    unit.target_hp = hardpoint;
                    unit.target = first_fighter.unwrap_or(Some(target));
                    count += 1;
                }
                Mover::Unit(_) => {}
            }
        }
        count
    }

    /// Looks again at the forces sent at targets (`recheckForces`), each every MovementReevaluationFrameCount
    /// frames (10), by its number: those of its ships and squadrons dead or ordered otherwise leave it, and a force
    /// with none left goes. Once its ships have all set off, while its target lives: a unit's hardpoint lost is
    /// picked again from where its first ship stands, for all of it; and each layer's ships with spots are looked at
    /// again ([`World::recheck_layer`]).
    pub fn recheck_forces(&mut self, database: &Database) {
        if self.forces.is_empty() {
            return;
        }
        let every = number_or(&database.constants(), "MovementReevaluationFrameCount", 10.0);
        if every <= 0.0 || every.is_nan() {
            return;
        }
        let frame = js::round(self.time * 30.0);
        let forces = std::mem::take(&mut self.forces);
        let mut kept = Vec::with_capacity(forces.len());
        for mut force in forces {
            if f64::from(force.id) % every != frame % every {
                kept.push(force);
                continue;
            }
            let id = force.id;
            force.ships.retain(|&ship| self.unit(ship).is_some_and(|unit| !unit.dead && unit.order.force == Some(id)));
            force.squads.retain(|&squad| self.squad(squad).is_some_and(|it| !it.dead && it.order.force == Some(id)));
            if force.ships.is_empty() && force.squads.is_empty() {
                continue;
            }
            if force.stagger_end <= self.time + 1e-6 || force.stagger_end.is_nan() {
                self.recheck_force(database, &mut force);
            }
            kept.push(force);
        }
        self.forces = kept;
    }

    /// A force looked at again, its ships all set off: see [`World::recheck_forces`].
    fn recheck_force(&mut self, database: &Database, force: &mut Force) {
        let Some(&first) = force.ships.first() else { return };
        let squad = self.squad(force.target).map(|squad| (squad.dead, squad.fighters.first().copied()));
        let aimed = match squad {
            Some((true, _)) => return,
            Some((false, fighter)) => fighter.map(|fighter| self.place_of(fighter)),
            None => Some(self.place_of(force.target)),
        };
        // A target the world has dropped died; a squadron without fighters stands for itself.
        let aimed = match aimed {
            Some(None) => return,
            Some(Some(place)) if self.units[place].dead => return,
            Some(place) => place,
            None => None,
        };
        if squad.is_none()
            && let Some(target) = aimed
            && force.hardpoint.is_none_or(|hardpoint| !self.hardpoint_lives(hardpoint))
            && let Some(lead) = self.place_of(first)
        {
            let from = [self.units[lead].x, self.units[lead].y];
            let picked = pick_hardpoint(&self.units[target], from, self.set_of(database, &self.units[lead]));
            if let Some(which) = picked {
                let hardpoint = Some((force.target, which));
                force.hardpoint = hardpoint;
                for &ship in &force.ships {
                    if let Some(place) = self.place_of(ship) {
                        self.units[place].target_hp = hardpoint;
                    }
                }
                for &squad in &force.squads {
                    if let Some(place) = self.squad_place(squad) {
                        self.squads[place].order.hardpoint = hardpoint;
                    }
                }
            }
        }
        for layer in [1, 2, 4, 8] {
            let list: Vec<usize> = force
                .ships
                .iter()
                .filter_map(|&ship| self.place_of(ship))
                .filter(|&place| self.units[place].layer == layer && self.units[place].order.offset.is_some())
                .collect();
            if !list.is_empty() {
                self.recheck_layer(database, force, &list, aimed);
            }
        }
    }

    /// Looks again at a layer of a force's ships (`recheckLayer`): unless a ship's team no longer sees the target, or
    /// the target is a squadron set on the force, where any ship would no longer come within reach of the target
    /// (or the hardpoint aimed at) from the end of its way, or of where the target will be, or now stands nearer it
    /// than it attacks from, the layer's spots are worked out again, at the pace of its first ship, and the force
    /// waits for them to set off.
    fn recheck_layer(&mut self, database: &Database, force: &mut Force, list: &[usize], aimed: Option<usize>) {
        let now = self.time;
        let seen = aimed.map_or(0, |aimed| self.units[aimed].seen_by);
        let mark = self.mark(force.target);
        let edge = or_zero(mark.hit_radius);
        let mut ok = true;
        for &place in list {
            let unit = &self.units[place];
            if self.fog && seen & self.team_and_bit(unit.player).1 == 0 {
                return;
            }
            if self.squad(force.target).is_some_and(|squad| squad.target.is_some_and(|x| self.set_on(x, force.id))) {
                return;
            }
            let hardpoint = force
                .hardpoint
                .filter(|&hardpoint| self.hardpoint_lives(hardpoint))
                .filter(|&(id, _)| aimed.is_some_and(|aimed| self.units[aimed].id == id));
            let aim = match (hardpoint, aimed) {
                (Some((_, which)), Some(aimed)) => {
                    let [x, y, _] = hardpoint_place(&self.units[aimed], &self.units[aimed].hardpoints[which]);
                    [x, y]
                }
                _ => [mark.x, mark.y],
            };
            let kind = database.types.at(unit.kind);
            let number = |key: &str| kind.as_ref().map_or(0.0, |kind| number_or(kind, key, 0.0));
            let longest = number("Targeting_Max_Attack_Distance");
            let longest = if crate::numbers::truthy(longest) { longest } else { or_zero(unit.max_range) };
            let (reach, near) = (longest + edge, number("Targeting_Min_Attack_Distance") + edge);
            let id = u64::from(unit.id);
            let end = self.paths.route(id).and_then(|route| route.points.as_ref()).and_then(|points| points.last());
            let end =
                end.map(|point| [point.x, point.y]).or_else(|| self.paths.slot_of(id)).unwrap_or([unit.x, unit.y]);
            let (at, meet_at) = ([unit.x, unit.y], unit.order.meet_at.unwrap_or(now));
            let lead = self.lead_of(force.target, js::max(0.0, meet_at - now));
            let to_lead = js::hypot(&[lead[0] - end[0], lead[1] - end[1]]);
            let to_aim = js::hypot(&[aim[0] - at[0], aim[1] - at[1]]);
            if !(to_lead <= reach || to_aim <= reach) || to_aim < near {
                ok = false;
            }
        }
        if ok {
            return;
        }
        let first = &self.units[list[0]];
        let pace = first.max_speed * first.order.pace.unwrap_or(1.0) / 900.0;
        let slots = self.attack_slots(database, list, force.target, force.through, Some(pace));
        let mut moved = 0;
        for &place in list {
            let Some(&(_, slot)) = slots.iter().find(|(at, _)| *at == place) else { continue };
            let order = &mut self.units[place].order;
            (order.offset, order.reached, order.meet_at) = (Some(slot.offset), false, Some(slot.meet_at));
            (order.start_at, order.pace) = (Some(slot.start_at), slot.pace);
            moved += 1;
        }
        let delay = number_or(&database.constants(), "SpacePathfindFrameDelayDelta", 2.0);
        force.stagger_end = js::max(force.stagger_end, now + (f64::from(moved) * delay) / 30.0);
        force.replans += 1;
    }

    /// Whether what a squadron attacks is set on a force (`X.order.force`, `X.squad.order.force`): a live unit whose
    /// order or whose squadron's order is of the force, or a live squadron whose order is.
    fn set_on(&self, id: u32, force: u32) -> bool {
        if let Some(unit) = self.unit(id) {
            let squad = unit.wing.and_then(|wing| self.squad(wing.squad));
            return !unit.dead
                && (unit.order.force == Some(force) || squad.is_some_and(|squad| squad.order.force == Some(force)));
        }
        self.squad(id).is_some_and(|squad| !squad.dead && squad.order.force == Some(force))
    }
}
