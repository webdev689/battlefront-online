//! The units a unit keeps and launches (`sim.js`'s `updateGarrison`, `deploySquad`, `placeStartingSpawns`,
//! `bayFlyoutSpot` and `freeSpot`): those it starts with are set down by it, its squadrons launched from its fighter
//! bays as they come back, and a unit that deploys its squadrons by hand launches them when told. Where a bay sits
//! and faces, a bone a squadron is set down at and a model's extents come with models: until then a bay is at its
//! unit's centre facing ahead, and a type's extents are its custom hard ones.

use core::f64::consts::PI;

use xml::{Database, Object};

use crate::hardpoint_aim::hardpoint_place;
use crate::numbers::{clamp, rand};
use crate::orders::{Order, OrderKind};
use crate::unit::Unit;
use crate::unit_type::{is_squadron_type, number_or};
use crate::world::World;

/// How many units the world launches from bays in a step, past those launched by hand (`LAUNCHES_PER_STEP`).
pub(crate) const LAUNCHES_PER_STEP: u32 = 2;

/// The hardpoint a squadron launches from.
const FIGHTER_BAY: &str = "HARD_POINT_FIGHTER_BAY";

/// Half a type's extents on the plane (`boxHalfOf`, `hardExtentsOf`), until models its custom hard extents where above
/// 0, scaled by its scale factor (1 where none), else 0.
pub(crate) fn box_half(kind: &Object<'_>) -> [f64; 2] {
    let scale = number_or(kind, "Scale_Factor", 1.0);
    let scale = if crate::numbers::truthy(scale) { scale } else { 1.0 };
    let across = number_or(kind, "Custom_Hard_XExtent", 0.0);
    let down = number_or(kind, "Custom_Hard_YExtent", 0.0);
    [if across > 0.0 { across * scale } else { 0.0 }, if down > 0.0 { down * scale } else { 0.0 }]
}

/// Whether a type flies as a squadron: a squadron's, or a fighter's.
fn flies(kind: &Object<'_>) -> bool {
    is_squadron_type(kind) || kind.behaviors().iter().any(|behavior| behavior == "FIGHTER_LOCOMOTOR")
}

impl World {
    /// Whether a unit stands in the way of a box about a point: live, out of hyperspace, no fighter, in no squadron
    /// and not of the supercapital layer alone, its own box on the plane touching it.
    fn stands_in(&self, database: &Database, other: &Unit, at: [f64; 2], half: [f64; 2]) -> bool {
        if other.dead || other.is_fighter || other.hyper.is_some() || other.wing.is_some() || other.layer == 8 {
            return false;
        }
        let other_half = database.types.at(other.kind).map_or([0.0; 2], |kind| box_half(&kind));
        (other.x - at[0]).abs() <= other_half[0] + half[0] && (other.y - at[1]).abs() <= other_half[1] + half[1]
    }

    /// A clear place for a type near a point (`freeSpot`): none where the point is clear, or where the type is a
    /// squadron, of the supercapital layer alone, names no layer, is an obstacle, or has no extents; else the first
    /// clear point out from it on rings its size and a fifth apart, each from a bearing round, out to 2,500.
    fn free_spot(&self, database: &Database, kind: &Object<'_>, at: [f64; 2], start: f64) -> Option<[f64; 2]> {
        let layer = paths::layer_mask(kind);
        let obstacle = kind.behaviors().iter().any(|behavior| behavior == "SPACE_OBSTACLE");
        if kind.has("Squadron_Units") || layer == 8 || js::trim(kind.str("Space_Layer")).is_empty() || obstacle {
            return None;
        }
        let half = box_half(kind);
        let step = js::max(half[0], half[1]) * 2.0 * 1.2;
        if step.is_nan() || step <= 0.0 {
            return None;
        }
        let blocked = |point: [f64; 2]| self.units.iter().any(|other| self.stands_in(database, other, point, half));
        if !blocked(at) {
            return None;
        }
        let mut reach = step;
        while reach < 2500.0 {
            let mut degrees = start;
            while degrees <= start + 360.0 {
                let angle = degrees * PI / 180.0;
                let point = [at[0] + libm::cos(angle) * reach, at[1] + libm::sin(angle) * reach];
                if !blocked(point) {
                    return Some(point);
                }
                degrees += 22.5;
            }
            reach += step;
        }
        None
    }

    /// Where a ship launched from a bay is set down, and its heading (`bayFlyoutSpot`): its bay's flyout distance ahead
    /// of the bay, where clear; else the first clear point on rings 200 apart out to 800, each from ahead round by
    /// eighths; none where none is clear.
    fn bay_flyout_spot(&self, database: &Database, place: usize, bay: usize, kind: &Object<'_>) -> Option<[f64; 3]> {
        let unit = &self.units[place];
        let hardpoint = &unit.hardpoints[bay];
        let [x, y, _] = hardpoint_place(unit, hardpoint);
        let heading = unit.heading;
        let definition = database.hardpoints.at(hardpoint.definition);
        let flyout = definition.map_or(0.0, |definition| number_or(&definition, "Fighter_Bay_Flyout_Distance", 0.0));
        let at = [x + libm::cos(heading) * flyout, y + libm::sin(heading) * flyout];
        let half = box_half(kind);
        let open = |point: [f64; 2]| !self.units.iter().any(|other| self.stands_in(database, other, point, half));
        if open(at) {
            return Some([at[0], at[1], heading]);
        }
        let mut reach = 200.0;
        while reach < 1000.0 {
            let mut degrees = 0.0;
            while degrees < 360.0 {
                let angle = heading + degrees * PI / 180.0;
                let point = [at[0] + libm::cos(angle) * reach, at[1] + libm::sin(angle) * reach];
                if open(point) {
                    return Some([point[0], point[1], heading]);
                }
                degrees += 45.0;
            }
            reach += 200.0;
        }
        None
    }

    /// A unit that deploys its squadrons by hand launches one now (`deploySquad`): whether any launched.
    pub fn deploy_squad(&mut self, database: &Database, place: usize) -> bool {
        if self.units[place].garrison.is_empty() {
            return false;
        }
        let launched = |unit: &Unit| unit.garrison.iter().map(|kept| kept.spawned).sum::<f64>();
        let before = launched(&self.units[place]);
        self.units[place].spawn_timer = 0.0;
        self.update_garrison(database, place, 0.0, true);
        launched(&self.units[place]) > before
    }

    /// A unit's turn for what it keeps (`updateGarrison`), but by hand where it deploys its squadrons by hand. Those it
    /// starts with are set down first. What it keeps forgets the dead; where one was full and loses one, it waits its
    /// delay before launching again, as long as those before it were full. With a fighter bay up, its wait runs down,
    /// and then, within the step's launches but by hand, it launches one of a kind it is short of and has left, from
    /// a kind drawn round: from a bay drawn among those up, a squadron at the bay facing its way, a ship where the bay
    /// sets it down clear, or none where it is not, waiting again. A squadron launched guards a mobile unit, or else
    /// moves out its flyout distance ahead of the bay (else its unit's radius), held within the map, rising from the
    /// unit's height. It then waits its delay.
    pub fn update_garrison(&mut self, database: &Database, place: usize, dt: f64, by_hand: bool) {
        if !by_hand && self.deploys_by_hand(database, place) {
            return;
        }
        if !self.units[place].garrison_placed {
            self.units[place].garrison_placed = true;
            self.place_starting_spawns(database, place);
        }
        let mut full = true;
        for which in 0..self.units[place].garrison.len() {
            let kept = &self.units[place].garrison[which];
            let (count, was) = (kept.live.len(), kept.live.len() as f64 >= kept.want);
            let live: Vec<u32> = kept.live.iter().copied().filter(|&id| !self.gone(id)).collect();
            let lost = live.len() < count;
            let unit = &mut self.units[place];
            unit.garrison[which].live = live;
            if lost && full && was {
                unit.spawn_timer = unit.spawn_delay.unwrap_or(f64::NAN);
            }
            full = full && was && !lost;
        }
        let unit = &self.units[place];
        let bays_up =
            unit.hardpoints.iter().filter(|hardpoint| hardpoint.kind == FIGHTER_BAY && hardpoint.alive).count();
        if bays_up == 0 {
            return;
        }
        let unit = &mut self.units[place];
        unit.spawn_timer -= dt;
        if unit.spawn_timer > 0.0 || (!by_hand && self.launches >= LAUNCHES_PER_STEP) {
            return;
        }
        self.launch_kept(database, place, bays_up);
    }

    /// Whether a unit deploys its squadrons by hand (`handDeploy`).
    fn deploys_by_hand(&self, database: &Database, place: usize) -> bool {
        crate::status::definitions(database, &self.units[place]).iter().any(|ability| ability.kind == "DEPLOY_SQUAD")
    }

    /// A unit launches one of what it keeps, as [`World::update_garrison`] says.
    fn launch_kept(&mut self, database: &Database, place: usize, bays_up: usize) {
        let count = self.units[place].garrison.len();
        let drawn = rand(&mut self.random, 0.0, count as f64).floor();
        let first = js::min((count as f64) - 1.0, drawn) as usize;
        for turn in 0..count {
            let which = (first + turn) % count;
            let kept = &mut self.units[place].garrison[which];
            if kept.live.len() as f64 >= kept.want || kept.remaining == 0.0 {
                continue;
            }
            if kept.remaining > 0.0 {
                kept.remaining -= 1.0;
            }
            kept.spawned += 1.0;
            let kind = kept.kind;
            let pick = if bays_up > 1 { (self.random.draw() * bays_up as f64).floor() as usize } else { 0 };
            let unit = &self.units[place];
            let mut bays = unit.hardpoints.iter().enumerate().filter(|(_, bay)| bay.kind == FIGHTER_BAY && bay.alive);
            let Some((bay, _)) = bays.nth(pick) else { return };
            let Some(kind) = database.types.at(kind) else { return };
            let unit = &self.units[place];
            let [x, y, _] = hardpoint_place(unit, &unit.hardpoints[bay]);
            let (heading, owner, delay) = (unit.heading, unit.player, unit.spawn_delay.unwrap_or(f64::NAN));
            let from = if flies(&kind) {
                [x, y, heading]
            } else if let Some(spot) = self.bay_flyout_spot(database, place, bay, &kind) {
                spot
            } else {
                self.units[place].spawn_timer = delay;
                return;
            };
            if let Some(made) = self.spawn(database, &kind, owner, from) {
                self.launched(database, place, which, made, [x, y]);
            }
            self.units[place].spawn_timer = delay;
            return;
        }
    }

    /// What a unit launched from a bay at a point joins what it keeps, as [`World::update_garrison`] says.
    fn launched(&mut self, database: &Database, place: usize, which: usize, made: u32, at: [f64; 2]) {
        let carrier = &self.units[place];
        let (carrier_id, z, mobile, heading) = (carrier.id, carrier.z, carrier.is_mobile, carrier.heading);
        let kind = database.types.at(carrier.kind);
        let flyout = kind.and_then(|kind| kind.list("Spawned_Squadron_Location_Flyout_Distances").first().copied());
        let flyout = flyout.map_or(f64::NAN, js::parse_float);
        let flyout = if crate::numbers::truthy(flyout) { flyout } else { carrier.radius };
        self.set_carrier(made, carrier_id);
        self.recount_pop(database);
        self.units[place].garrison[which].live.push(made);
        self.launches += 1;
        let Some(squad) = self.squad_place(made) else { return };
        for fighter in self.squads[squad].fighters.clone() {
            if let Some(fighter) = self.place_of(fighter) {
                self.units[fighter].z = z;
                if let Some(wing) = &mut self.units[fighter].wing {
                    wing.launched = true;
                }
            }
        }
        let order = if mobile {
            Order { target: Some(carrier_id), ..Order::of(OrderKind::Guard) }
        } else {
            let x = clamp(at[0] + libm::cos(heading) * flyout, self.min[0], self.max[0]);
            let y = clamp(at[1] + libm::sin(heading) * flyout, self.min[1], self.max[1]);
            Order { point: Some([x, y]), ..Order::of(OrderKind::Move) }
        };
        self.set_squad_order(squad, order, false);
    }

    /// Sets the unit or squadron a number names as launched by a carrier.
    fn set_carrier(&mut self, id: u32, carrier: u32) {
        if let Some(place) = self.place_of(id) {
            self.units[place].carrier = Some(carrier);
        } else if let Some(squad) = self.squad_place(id) {
            self.squads[squad].carrier = Some(carrier);
        }
    }

    /// Sets down the units a unit starts with (`placeStartingSpawns`), where it is to keep any: out ahead of it by
    /// half its extents' diagonal, or the flyout distance of a bone drawn among those it names; each where clear about
    /// that point, searching from 45 degrees before its heading, facing its way. Squadrons wait for its bays, where
    /// it has one up.
    fn place_starting_spawns(&mut self, database: &Database, place: usize) {
        if !self.units[place].garrison.iter().any(|kept| kept.want > 0.0) {
            return;
        }
        let Some(kind) = database.types.at(self.units[place].kind) else { return };
        let bones = kind.list("Spawned_Squadron_Location_Bones");
        let flyouts: Vec<f64> =
            kind.list("Spawned_Squadron_Location_Flyout_Distances").iter().map(|text| js::parse_float(text)).collect();
        let half = box_half(&kind);
        let unit = &self.units[place];
        let (x, y, heading, owner) = (unit.x, unit.y, unit.heading, unit.player);
        let mut distance = js::hypot(&half);
        if !bones.is_empty() {
            let count = bones.len() as f64;
            let index = js::min(count - 1.0, (self.random.draw() * count).floor()) as usize;
            if let Some(&flyout) = flyouts.get(index).filter(|flyout| flyout.is_finite()) {
                distance = flyout;
            }
        }
        let target = [x + libm::cos(heading) * distance, y + libm::sin(heading) * distance];
        let start = heading * 180.0 / PI - 45.0;
        let bays =
            self.units[place].hardpoints.iter().any(|hardpoint| hardpoint.kind == FIGHTER_BAY && hardpoint.alive);
        let carrier = self.units[place].id;
        for which in 0..self.units[place].garrison.len() {
            let Some(kind) = database.types.at(self.units[place].garrison[which].kind) else { continue };
            if bays && flies(&kind) {
                continue;
            }
            let mut made = 0.0;
            while made < self.units[place].garrison[which].want {
                made += 1.0;
                if self.units[place].garrison[which].remaining == 0.0 {
                    break;
                }
                let spot = self.free_spot(database, &kind, target, start).unwrap_or(target);
                let Some(spawned) = self.spawn(database, &kind, owner, [spot[0], spot[1], heading]) else { continue };
                let kept = &mut self.units[place].garrison[which];
                if kept.remaining > 0.0 {
                    kept.remaining -= 1.0;
                }
                kept.spawned += 1.0;
                kept.live.push(spawned);
                self.set_carrier(spawned, carrier);
            }
        }
        self.recount_pop(database);
    }
}
