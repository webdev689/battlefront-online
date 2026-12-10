//! What a squadron goes after and fires on (`sim.js`'s `squadPick`), with what it reads: whether a unit's guns bear
//! on another (`canFire`, `inCone`), and whether a squadron or unit has been hurt by another (`hurtBy`).

use std::f64::consts::PI;

use tactical::priority_of;
use xml::{Database, Object};

use crate::numbers::{STEPS_PER_SECOND, or_zero, truthy};
use crate::orders::{Order, OrderKind};
use crate::squad::SQUAD_RADIUS;
use crate::unit::Unit;
use crate::unit_type::number_or;
use crate::world::World;

/// Degrees in a radian's measure (`DEG`).
const DEGREE: f64 = PI / 180.0;

/// Whether a point is within a unit's cone from another point (`inConeFrom`): within the reach (squared), and
/// within the cone's half-widths across and up from the way the unit heads and pitches.
pub(crate) fn in_cone_from(unit: &Unit, from: [f64; 3], to: [f64; 3], yaw: f64, pitch: f64, reach: f64) -> bool {
    let (dx, dy, dz) = (to[0] - from[0], to[1] - from[1], to[2] - from[2]);
    if dx * dx + dy * dy + dz * dz > reach {
        return false;
    }
    let (cosine, sine) = (libm::cos(unit.heading), libm::sin(unit.heading));
    let pitched = or_zero(unit.pitch);
    let (pitch_cosine, pitch_sine) = (libm::cos(pitched), libm::sin(pitched));
    let ahead = cosine * dx + sine * dy;
    let left = cosine * dy - sine * dx;
    let (forward, up) = (ahead * pitch_cosine + dz * pitch_sine, dz * pitch_cosine - ahead * pitch_sine);
    libm::atan2(left, forward).abs() <= yaw && libm::atan2(up, js::hypot(&[forward, left])).abs() <= pitch
}

/// How far across and up from its heading a unit of a type fires its own weapon (`fireConeOf`): its turret's
/// extents, 360 and 180 degrees where unset, and up without limit where its turret turns only across.
pub(crate) fn fire_cone(kind: &Object<'_>) -> [f64; 2] {
    let yaw = number_or(kind, "Turret_Rotate_Extent_Degrees", 360.0) * DEGREE;
    let pitch = if kind.bool("Turret_XY_Only").unwrap_or(false) {
        f64::INFINITY
    } else {
        number_or(kind, "Turret_Elevate_Extent_Degrees", 180.0) * DEGREE
    };
    [yaw, pitch]
}

/// Whether a point is within a unit's cone from where it is (`inCone`).
pub(crate) fn in_cone(unit: &Unit, to: [f64; 3], yaw: f64, pitch: f64, reach: f64) -> bool {
    in_cone_from(unit, [unit.x, unit.y, unit.z], to, yaw, pitch, reach)
}

impl World {
    /// Whether a unit's or squadron's records of who hurt it name a unit, or its squadron (`hurtBy`): a squadron's
    /// are its fighters'.
    pub(crate) fn hurt_by(&self, of: u32, by: &Unit) -> bool {
        let by = by.wing.map_or(by.id, |wing| wing.squad);
        let units = self.squad(of).map_or_else(|| vec![of], |squad| squad.fighters.clone());
        units.iter().filter_map(|&id| self.unit(id)).flat_map(|unit| &unit.hurt_by).any(|record| {
            record.from == by || self.unit(record.from).and_then(|from| from.wing).is_some_and(|wing| wing.squad == by)
        })
    }

    /// Whether a unit's guns bear on another (`canFire`): never on one cloaked of another player; always where its
    /// type fires forward; else where its weapon's shots, at their top speed (20 a step where unset), meet the other
    /// within its turret's extents. The reference's also refuses a meeting at the map's centre, a fault mended.
    pub fn can_fire(&self, database: &Database, place: usize, other: usize) -> bool {
        let (unit, other) = (&self.units[place], &self.units[other]);
        if other.cloaked && other.player != unit.player {
            return false;
        }
        let Some(kind) = database.types.at(unit.kind) else { return false };
        if kind.bool("Fires_Forward").unwrap_or(false) {
            return true;
        }
        let projectile = unit.own_weapon().and_then(|weapon| database.types.at(weapon.projectile));
        let speed =
            projectile.map_or(f64::NAN, |projectile| number_or(&projectile, "Max_Speed", 20.0)) * STEPS_PER_SECOND;
        if speed.is_nan() || speed <= 0.0 {
            return false;
        }
        let from = [unit.x, unit.y, unit.z];
        let Some(meet) = crate::launch::lead_of(from, other, [other.x, other.y, other.z], speed) else { return false };
        let [yaw, pitch] = fire_cone(&kind);
        in_cone(unit, meet, yaw, pitch, f64::INFINITY)
    }

    /// How wide a unit or squadron counts as (`radius`): a squadron 60.
    pub fn radius_of(&self, id: u32) -> f64 {
        self.unit(id).map_or(SQUAD_RADIUS, |unit| or_zero(unit.radius))
    }
}

/// What a squadron's pick reads of it and its order, worked out once.
struct Picking {
    kind: OrderKind,
    /// How far it goes after what comes at it (-1 where it goes after nothing), and how much farther after what
    /// hurt it or what it guards.
    range: f64,
    extension: f64,
    /// Whether it idles parked, answering only what hurt it.
    parked: bool,
    /// The live unit or squadron it guards, the point it keeps about, and the guarded one's width.
    guarded: Option<u32>,
    anchor: [f64; 2],
    hull: f64,
    /// Its first fighter's reach.
    reach: f64,
}

impl World {
    /// What a squadron goes after, and what its guns fire on (`squadPick`), from among live units of a player of
    /// another team, targets in the battle, seen by its team, about its first fighter (`lead`) and the point it keeps about. It
    /// answers what comes within its first fighter's reach of that fighter (its type's longest attack distance, else
    /// its weapons', else 400) while idle or guarding; else, by its type's ranges for idling, guarding or moving to
    /// attack, what comes within that range and its reach of the point it keeps about (its home idling, the one it
    /// guards guarding, its first fighter else), and within the range of the fighter but on an attack move; farther
    /// by its type's extension for what hurt it, or the one it guards. Parked, it answers only what hurt it.
    /// Escorting a ship (`escorted`), it picks as though ordered to guard the ship.
    pub fn squad_pick(
        &mut self,
        database: &Database,
        place: usize,
        lead: usize,
        current: Option<u32>,
        escorted: Option<u32>,
    ) -> Option<u32> {
        let picking = self.picking(database, place, lead, escorted);
        let squad = &self.squads[place];
        let lead_unit = &self.units[lead];
        let lead_kind = database.types.at(lead_unit.kind);
        let reach = picking.reach;
        let distance = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]);
        let from = [lead_unit.x, lead_unit.y];
        let in_weapon = |other: &Unit| {
            distance(from, [other.x, other.y]) <= (reach + other.hit_radius) * (reach + other.hit_radius)
        };
        let respond = |other: &Unit, start: bool| self.responds(&picking, squad.id, from, other, start);
        let set = self.set_of(database, lead_unit);
        let rate = |other: &Unit| {
            set.map_or(1.0, |set| {
                database.types.at(other.kind).map_or(f64::INFINITY, |of| priority_of(database, set, &of))
            })
        };
        let low = number_or(&database.constants(), "Health_Low_Percent_Threshold", 0.33);
        let keep = current.and_then(|id| self.resolve_target(id)).filter(|&kept| respond(&self.units[kept], false));
        let (team, sight) = self.team_and_bit(squad.player);
        let valid = |other: &Unit| {
            !(other.dead
                || self.team_and_bit(other.player).0 == team
                || other.player < 0
                || !other.targetable_unit
                || other.in_jump()
                || other.seen_by & sight == 0)
        };
        let was = squad.plan.fire_target.and_then(|id| self.resolve_target(id)).filter(|&was| valid(&self.units[was]));
        let armed = lead_unit.own_weapon().is_some();
        let (mut best, mut chase) = (None, None);
        if let Some(was) = was {
            let other = &self.units[was];
            if (in_weapon(other) || respond(other, true)) && rate(other) >= 0.0 {
                let left = (other.to_kill() + or_zero(other.shield)) / js::max(1e-6, self.damage_rate(other));
                let sticks = lead_kind.map_or(0.0, |kind| number_or(&kind, "Targeting_Stickiness_Time_Threshold", 0.0));
                if rate(other) == 1.0 || left <= sticks {
                    best = Some(was);
                }
            }
        }
        let sticky = best.is_some();
        let moving = picking.kind == OrderKind::Move;
        if let Some(kept) = best
            && !moving
            && respond(&self.units[kept], true)
        {
            chase = Some(kept);
        }
        if best.is_none() || (chase.is_none() && !moving && picking.range >= 0.0) {
            let around = (picking.range >= 0.0)
                .then_some((picking.anchor, picking.hull + picking.range + picking.extension + reach));
            let accept = |other: &Unit| valid(other) && (in_weapon(other) || respond(other, true));
            let candidates = self.units_around((from, reach), around, accept);
            let better = |other: usize, rank: f64, chosen: usize, chosen_rank: f64| {
                let (low_other, low_chosen) =
                    (self.units[other].health_fraction() <= low, self.units[chosen].health_fraction() <= low);
                if low_other != low_chosen {
                    return low_other;
                }
                if rank != chosen_rank {
                    return rank < chosen_rank;
                }
                if armed {
                    let fires = self.can_fire(database, lead, other);
                    if self.can_fire(database, lead, chosen) != fires {
                        return fires;
                    }
                }
                let at = |place: usize| [self.units[place].x, self.units[place].y];
                distance(from, at(other)) < distance(from, at(chosen))
            };
            let (mut best_rank, mut chase_rank) = (0.0, 0.0);
            for other in candidates {
                let rank = rate(&self.units[other]);
                if rank < 0.0 {
                    continue;
                }
                if !sticky && best.is_none_or(|chosen| better(other, rank, chosen, best_rank)) {
                    (best, best_rank) = (Some(other), rank);
                }
                if !moving
                    && respond(&self.units[other], true)
                    && chase.is_none_or(|chosen| better(other, rank, chosen, chase_rank))
                {
                    (chase, chase_rank) = (Some(other), rank);
                }
            }
        }
        let named = |place: usize| self.units[place].wing.map_or(self.units[place].id, |wing| wing.squad);
        let fire_target = best.map(named);
        let picked = chase.filter(|_| !moving).map(named).or(keep.and(current));
        self.squads[place].plan.fire_target = fire_target;
        picked
    }

    /// What a squadron's pick reads of it and its order: as though guarding the ship it escorts, where it does.
    fn picking(&self, database: &Database, place: usize, lead: usize, escorted: Option<u32>) -> Picking {
        let squad = &self.squads[place];
        let squad_kind = database.types.at(squad.kind);
        let read = |key: &str| squad_kind.map_or(0.0, |kind| number_or(&kind, key, 0.0));
        let order = escorted.map_or(squad.order, |ship| Order { target: Some(ship), ..Order::of(OrderKind::Guard) });
        let kind = order.kind;
        let range = match kind {
            OrderKind::Guard => read("Guard_Chase_Range"),
            OrderKind::AttackMove => read("Attack_Move_Response_Range"),
            OrderKind::Idle => read("Idle_Chase_Range"),
            _ => -1.0,
        };
        let guarded = order.target.filter(|&id| kind == OrderKind::Guard && !self.gone(id));
        let lead_unit = &self.units[lead];
        let anchor = match (kind, squad.plan.home) {
            (OrderKind::Guard, _) => match guarded {
                Some(id) => self.stand_of(id).map_or([f64::NAN; 2], |(stand, _)| stand),
                None => order.point.unwrap_or([f64::NAN; 2]),
            },
            (OrderKind::Idle, Some(home)) => home,
            _ => [lead_unit.x, lead_unit.y],
        };
        let lead_kind = database.types.at(lead_unit.kind);
        let longest = or_zero(lead_kind.map_or(0.0, |kind| number_or(&kind, "Targeting_Max_Attack_Distance", 0.0)));
        let reach = if longest != 0.0 { longest } else { or_zero(lead_unit.max_range) };
        Picking {
            kind,
            range,
            extension: read("Autonomous_Move_Extension_Vs_Attacker"),
            parked: kind == OrderKind::Idle && !squad.alone,
            guarded,
            anchor,
            hull: guarded.map_or(0.0, |id| self.radius_of(id)),
            reach: if reach != 0.0 { reach } else { 400.0 },
        }
    }

    /// Whether a squadron answers a unit (`squadPick`'s `respond`); `start` where it must also be within its range
    /// of the point it keeps about.
    fn responds(&self, picking: &Picking, squad: u32, from: [f64; 2], other: &Unit, start: bool) -> bool {
        if picking.range < 0.0 {
            return false;
        }
        let distance = |a: [f64; 2]| (a[0] - other.x) * (a[0] - other.x) + (a[1] - other.y) * (a[1] - other.y);
        let in_weapon = distance(from) <= (picking.reach + other.hit_radius) * (picking.reach + other.hit_radius);
        if matches!(picking.kind, OrderKind::Idle | OrderKind::Guard) && in_weapon {
            return true;
        }
        let extended = truthy(picking.extension);
        let hurt = (extended || picking.parked) && self.hurt_by(squad, other);
        if picking.parked && !hurt {
            return false;
        }
        let answered = extended && (hurt || picking.guarded.is_some_and(|guarded| self.hurt_by(guarded, other)));
        let far = picking.hull + picking.range + if answered { picking.extension } else { 0.0 };
        let [anchor_x, anchor_y] = picking.anchor;
        let kept = (from[0] - anchor_x) * (from[0] - anchor_x) + (from[1] - anchor_y) * (from[1] - anchor_y);
        if start && picking.kind != OrderKind::AttackMove && kept > far * far {
            return false;
        }
        let reach = far + picking.reach + other.hit_radius;
        distance(picking.anchor) <= reach * reach
    }
}
