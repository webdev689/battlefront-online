//! Where each fighter decides to fly in the step (`fighterdecisions.js`, and `sim.js`'s `updateFighter`, `dogfight`,
//! `tail` and `flight`): the fighters that came to their decision in their turns are taken a squadron at a time. A
//! squadron whose every fighter came, live and in formation, that does not fight another squadron out of formation,
//! is decided whole by the decision kernel ([`decide_squadron`]); any other one fighter at a time as `updateFighter`
//! does, a dogfight read from the world. Pilots, direct control and Space Battlefront's steering come with their
//! slices.

use std::f64::consts::PI;

use xml::{Database, Object};

use crate::fighter_decide::{
    Decision, Dogfight, Fighter, Fire, Route, SideErrors, Squadron, SquadronMode, decide_fighter, decide_squadron,
};
use crate::fighter_flight::Course;
use crate::numbers::{STEPS_PER_SECOND, or_zero, truthy};
use crate::orders::OrderKind;
use crate::squad_pick::in_cone;
use crate::unit_type::number_or;
use crate::world::World;

/// Degrees in a radian's measure (`DEG`).
const DEGREE: f64 = PI / 180.0;
/// How near a dogfight cell's middle, squared, a fighter fights in it (`DOG_NEAR`).
const DOG_NEAR: f64 = 80_000.0;
/// How long a fighter keeps to the one it tails, in seconds, and the cone it must have that one in to take it up
/// (`PAIR_TIME`, `PAIR_CONE`).
const PAIR_TIME: f64 = 10.0;
const PAIR_CONE: f64 = PI / 2.0;

/// How a fighter's type flies (`World.flight`): how fast it climbs and rolls (5 degrees a step where its type sets
/// no roll), its thrust, how far it banks into a turn, and how near it may come behind the one it tails.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Handling {
    pub lift: f64,
    pub roll: f64,
    pub thrust: f64,
    pub bank: f64,
    pub follow: f64,
}

/// How a type flies (`World.flight`), its turns scaled as the world scales ships' top speeds.
#[must_use]
pub fn handling(database: &Database, kind: &Object<'_>) -> Handling {
    let scale = number_or(&database.constants(), "Object_Max_Speed_Multiplier_Space", 1.0);
    let roll = number_or(kind, "Max_Rate_Of_Roll", 0.0);
    Handling {
        lift: number_or(kind, "Max_Lift", 0.0) * STEPS_PER_SECOND * DEGREE * scale,
        roll: (if truthy(roll) { roll } else { 5.0 }) * STEPS_PER_SECOND * DEGREE * scale,
        thrust: number_or(kind, "Max_Thrust", 0.0) * STEPS_PER_SECOND * STEPS_PER_SECOND,
        bank: number_or(kind, "Bank_Turn_Angle", 0.0) * DEGREE,
        follow: number_or(kind, "Minimum_Follow_Distance", 0.0),
    }
}

/// How far a squadron on a route may stray to the side before it steers back, and the stray it steers back hardest
/// at, as the game's constants set them.
fn side_errors(database: &Database) -> SideErrors {
    let constants = database.constants();
    SideErrors {
        least: number_or(&constants, "FormationMinimumSideError", 0.1),
        most: number_or(&constants, "FormationMaximumSideError", 30.0),
    }
}

impl World {
    /// Decides where each fighter that came to its decision this step flies (`FighterDecisions.run`), and gives the
    /// places of those that asked to fly, in the order they asked: the squadrons decided one fighter at a time first,
    /// then those decided whole. A fighter in no squadron, which the reference fails on, is passed over.
    pub(crate) fn decide_fighters(&mut self, database: &Database) -> Vec<usize> {
        let deciding = std::mem::take(&mut self.deciding);
        let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
        for place in deciding {
            let unit = &self.units[place];
            let Some(squad) = unit.wing.and_then(|wing| self.squad_place(wing.squad)).filter(|_| !unit.dead) else {
                continue;
            };
            match groups.iter_mut().find(|(of, _)| *of == squad) {
                Some((_, group)) => group.push(place),
                None => groups.push((squad, vec![place])),
            }
        }
        let sides = side_errors(database);
        let mut asked = Vec::new();
        let mut whole = Vec::new();
        for (squad, group) in groups {
            if self.fits_kernel(squad, group.len()) {
                whole.push(squad);
            } else {
                for place in group {
                    self.update_fighter(database, place, sides);
                    asked.push(place);
                }
            }
        }
        for squad in whole {
            self.decide_whole(database, squad, sides, &mut asked);
        }
        asked
    }

    /// Whether a squadron is decided whole (`fitsKernel`): every one of its fighters came to its decision, live and
    /// in formation; it does not fight another squadron out of formation; it has its aim where it attacks; and it has
    /// a route or a goal where it moves.
    fn fits_kernel(&self, squad: usize, deciding: usize) -> bool {
        let squad = &self.squads[squad];
        if deciding != squad.fighters.len() {
            return false;
        }
        if squad.fighters.iter().any(|&id| self.unit(id).is_none_or(|unit| unit.dead || unit.wing.is_none())) {
            return false;
        }
        let plan = &squad.plan;
        let mode = plan.mode.unwrap_or(SquadronMode::Idle);
        let target = squad.target.filter(|&target| mode == SquadronMode::Combat && !self.gone(target));
        if target.is_some_and(|target| self.squad(target).is_some()) && !plan.approach {
            return false;
        }
        if target.is_some() && plan.aim.is_none() {
            return false;
        }
        !(mode == SquadronMode::Move && !(plan.routed && plan.route.is_some()) && plan.goal_point().is_none())
    }

    /// A squadron, as its fighters' decisions read it (`pack`); its aim and goal 0 where it has none.
    fn squadron_record(&self, database: &Database, squad: usize) -> Squadron {
        let squad = &self.squads[squad];
        let plan = &squad.plan;
        let mode = plan.mode.unwrap_or(SquadronMode::Idle);
        let order = squad.order;
        let tolerance = database
            .types
            .at(squad.kind)
            .map_or(0.0, |kind| number_or(&kind, "Squadron_Formation_Error_Tolerance", 0.0));
        Squadron {
            mode,
            targeting: mode == SquadronMode::Combat && squad.target.is_some_and(|target| !self.gone(target)),
            approach: plan.approach,
            aim: plan.aim.unwrap_or([0.0; 3]),
            run_in: plan.run_in,
            stacked: squad.stacked,
            route: plan.route.filter(|_| plan.routed).map(|route| Route {
                dx: route.way[0],
                dy: route.way[1],
                from_x: route.from[0],
                from_y: route.from[1],
            }),
            goal: plan.goal_point().unwrap_or([0.0; 2]),
            about: plan.about.map(|about| about.at),
            cruise: plan.cruise,
            pace: order.pace.unwrap_or(1.0),
            travel: plan.travel,
            speed: squad.speed,
            error: or_zero(plan.error),
            tolerance,
            direct: None,
            fire_target_alive: plan.fire_target.is_some_and(|target| !self.gone(target)),
            order_idle: order.kind == OrderKind::Idle,
            guarding_target: order.kind == OrderKind::Guard && order.target.is_some(),
        }
    }

    /// A fighter, as its decision reads it (`pack`); its slot none where it is in no squadron.
    fn fighter_record(&self, database: &Database, place: usize, stacked: bool) -> Fighter {
        let unit = &self.units[place];
        let kind = database.types.at(unit.kind);
        let read = |name: &str| kind.as_ref().map_or(0.0, |kind| number_or(kind, name, 0.0));
        let slot = unit.wing.map_or([f64::NAN; 3], |wing| wing.slot);
        let height = if stacked { slot[2] } else { (f64::from(unit.id) * 37.0) % 50.0 };
        Fighter {
            x: unit.x,
            y: unit.y,
            z: unit.z,
            heading: unit.heading,
            pitch: unit.pitch,
            speed: unit.speed,
            turn_rate: unit.turn_rate,
            min_speed: unit.min_speed,
            max_speed: unit.max_speed,
            speed_factor: unit.bonus.speed * unit.mods.speed * self.pursuit(database, place),
            slot,
            thrust: kind.as_ref().map_or(0.0, |kind| handling(database, kind).thrust),
            acceleration: unit.acceleration,
            type_max_speed: read("Max_Speed"),
            override_deceleration: read("OverrideDeceleration"),
            base_height: read("Layer_Z_Adjust") + 35.0 + height,
            fires_when_idle: kind.is_some_and(|kind| kind.bool("Can_Fighter_Fire_When_Idle").unwrap_or(false)),
        }
    }

    /// Decides a squadron whole (`pack`, `decideSquad`, `unpack`): its first fighter's travel speed kept where it set
    /// one, and each fighter's course asked for.
    fn decide_whole(&mut self, database: &Database, squad: usize, sides: SideErrors, asked: &mut Vec<usize>) {
        let mut squadron = self.squadron_record(database, squad);
        let places: Vec<usize> = self.squads[squad].fighters.iter().filter_map(|&id| self.place_of(id)).collect();
        let stacked = self.squads[squad].stacked;
        let fighters: Vec<Fighter> =
            places.iter().map(|&place| self.fighter_record(database, place, stacked)).collect();
        let mut decisions = Vec::with_capacity(fighters.len());
        decide_squadron(&mut squadron, &fighters, sides, &mut decisions);
        if squadron.travel.is_some() {
            self.squads[squad].plan.travel = squadron.travel;
        }
        for (index, (&place, decision)) in places.iter().zip(&decisions).enumerate() {
            self.take_decision(squad, place, decision, index == 0);
            asked.push(place);
        }
    }

    /// A fighter's decision taken (`unpack`, the end of `updateFighter`): whether it attacks, what it fires at, and
    /// the course it asks for (`FighterMoves.request`).
    fn take_decision(&mut self, squad: usize, place: usize, decision: &Decision, leader: bool) {
        let squad = &self.squads[squad];
        let fire_at = match decision.fire {
            Fire::Target => squad.target,
            Fire::SquadronTarget => squad.plan.fire_target,
            Fire::None | Fire::Direct => None,
        };
        if let Some(wing) = &mut self.units[place].wing {
            let flight = &mut wing.flight;
            flight.attacking = decision.attacking;
            flight.fire_at = fire_at;
            flight.course = Some(Course {
                goal: decision.goal,
                goal_height: decision.goal_height,
                want: decision.want,
                want_if_hit: decision.want_if_hit,
                turn_factor: decision.turn_factor,
                loop_allowed: decision.loop_allowed,
                leader,
            });
        }
    }

    /// A fighter decided on its own (`updateFighter`, short of pilots, direct control and Space Battlefront's
    /// steering): as the kernel decides it, its squadron's first fighter leading, but where its squadron fights
    /// another out of formation, which its dogfight settles; the travel speed its first fighter sets kept.
    fn update_fighter(&mut self, database: &Database, place: usize, sides: SideErrors) {
        let Some(squad) = self.units[place].wing.and_then(|wing| self.squad_place(wing.squad)) else {
            return;
        };
        let lead = self.squads[squad].fighters.first().and_then(|&id| self.place_of(id)).unwrap_or(place);
        let mut squadron = self.squadron_record(database, squad);
        let target = self.squads[squad].target.filter(|_| squadron.targeting);
        let enemy = target.and_then(|target| self.squad_place(target));
        // An enemy squadron with no fighters stands for its own place (`posOf`), which has no height at all, nor
        // then a height to fly at: the course of one closing on it, or of a first fighter flying at it to start a
        // dogfight, has none (NaN).
        let empty =
            enemy.is_some_and(|enemy| self.squads[enemy].fighters.first().and_then(|&id| self.unit(id)).is_none());
        let heightless = empty
            && (squadron.approach
                || (lead == place && enemy.is_some_and(|enemy| self.squads[enemy].plan.dog_key < 0.0)));
        let dogfight = match enemy {
            Some(enemy) if !squadron.approach => Some(self.dogfight(database, place, squad, enemy, lead == place)),
            _ => None,
        };
        let stacked = self.squads[squad].stacked;
        let (fighter, leader) =
            (self.fighter_record(database, place, stacked), self.fighter_record(database, lead, stacked));
        let mut decision = decide_fighter(&mut squadron, &fighter, &leader, lead == place, sides, dogfight);
        if heightless {
            decision.goal_height = f64::NAN;
        }
        self.squads[squad].plan.travel = squadron.travel;
        self.take_decision(squad, place, &decision, lead == place);
    }

    /// Where a fighter flies in its squadron's dogfight with an enemy squadron (`dogfight`). Where the enemy is in no
    /// cell, the first fighter takes its squadron out of its own and sets it on the cell about the enemy, flying at
    /// the enemy at full speed; a wingman keeps its slot. Near its cell's middle a fighter has its squadron fight
    /// there, and the enemy answer it; it tails the one it keeps to while that one lives and is in its cone, else
    /// flies at that one at full speed; once its time with it is up, it takes up the first fighter of another team
    /// in the cell, free of its own, in its cone and reach, and tails that one. Else its squadron joins the cell and
    /// the first fighter flies at the cell's middle at full speed.
    fn dogfight(&mut self, database: &Database, place: usize, squad: usize, enemy: usize, lead: bool) -> Dogfight {
        let unit = &self.units[place];
        let factor = unit.bonus.speed * unit.mods.speed * self.pursuit(database, place);
        let (top, low) = (unit.max_speed * factor, unit.min_speed * factor);
        let key = self.squads[enemy].plan.dog_key;
        if key < 0.0 {
            if !lead {
                return Dogfight::Out;
            }
            self.dog_remove(squad);
            let enemy = &self.squads[enemy];
            let first = enemy.fighters.first().and_then(|&id| self.unit(id));
            let goal = first.map_or([enemy.x, enemy.y, f64::NAN], |first| [first.x, first.y, first.z]);
            self.squads[squad].plan.dog_key = self.dog_choose(goal[0], goal[1]);
            return Dogfight::Toward { goal, want: top };
        }
        let [centre_x, centre_y] = self.dog_centre(key);
        let (dx, dy) = (unit.x - centre_x, unit.y - centre_y);
        if dx * dx + dy * dy <= DOG_NEAR {
            self.dog_join(squad, key);
            let id = self.squads[squad].id;
            self.dog_answer(database, enemy, id);
            if let Some(tail) = self.pair(database, place, squad, key, top, low) {
                return tail;
            }
        } else {
            self.dog_join(squad, key);
        }
        if lead { Dogfight::Toward { goal: [centre_x, centre_y, f64::NAN], want: top } } else { Dogfight::Out }
    }

    /// Whom a fighter in a dogfight cell goes after, if anyone (the pairing of `dogfight`).
    fn pair(
        &mut self,
        database: &Database,
        place: usize,
        squad: usize,
        key: f64,
        top: f64,
        low: f64,
    ) -> Option<Dogfight> {
        let state = self.units[place].wing.map(|wing| wing.flight).unwrap_or_default();
        let mut partner = state.partner;
        if partner.is_some_and(|partner| self.gone(partner)) {
            partner = None;
            self.set_partner(place, None, state.lock);
        }
        let unit = &self.units[place];
        let reach = unit.attack_range * unit.attack_range;
        let lock = or_zero(state.lock);
        if let Some(other) = partner.and_then(|partner| self.place_of(partner)).filter(|_| self.time < lock) {
            let other = &self.units[other];
            if in_cone(unit, [other.x, other.y, other.z], PAIR_CONE, PAIR_CONE, reach) {
                return Some(self.tail(database, place, other.id, low));
            }
            return Some(Dogfight::Toward { goal: [other.x, other.y, other.z], want: top });
        }
        if self.time < lock {
            return None;
        }
        let team = self.player(self.squads[squad].player).map(|player| player.team);
        for enemy in self.dog_cells.in_cell(key).to_vec() {
            let Some(enemy) = self.squad(enemy).filter(|enemy| !enemy.dead) else { continue };
            if self.player(enemy.player).map(|player| player.team) == team {
                continue;
            }
            let found = enemy.fighters.iter().filter_map(|&id| self.unit(id)).find(|other| {
                let other_lock = other.wing.map_or(0.0, |wing| or_zero(wing.flight.lock));
                !other.dead
                    && self.time >= other_lock
                    && in_cone(unit, [other.x, other.y, other.z], PAIR_CONE, PAIR_CONE, reach)
            });
            if let Some(other) = found.map(|other| other.id) {
                let until = self.time + PAIR_TIME;
                self.set_partner(place, Some(other), until);
                if let Some(other_place) = self.place_of(other) {
                    self.set_partner(other_place, None, until);
                }
                return Some(self.tail(database, place, other, low));
            }
        }
        None
    }

    /// Sets whom a fighter keeps to, and until when.
    fn set_partner(&mut self, place: usize, partner: Option<u32>, lock: f64) {
        if let Some(wing) = &mut self.units[place].wing {
            (wing.flight.partner, wing.flight.lock) = (partner, lock);
        }
    }

    /// A fighter on another's tail (`tail`, its smoothing Space Battlefront's): it flies at the other, at its least
    /// speed nearer than its type may follow, else at the other's speed.
    fn tail(&self, database: &Database, place: usize, other: u32, low: f64) -> Dogfight {
        let unit = &self.units[place];
        let Some(other) = self.unit(other) else { return Dogfight::Out };
        let follow = database.types.at(unit.kind).map_or(0.0, |kind| handling(database, &kind).follow);
        let (dx, dy, dz) = (other.x - unit.x, other.y - unit.y, other.z - unit.z);
        let want = if dx * dx + dy * dy + dz * dz < follow * follow { low } else { other.speed };
        Dogfight::Toward { goal: [other.x, other.y, other.z], want }
    }
}
