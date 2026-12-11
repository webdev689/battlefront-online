//! A squadron's turn (`sim.js`'s `updateSquad`): its lost wingmen brought back, its hunt, what it attacks and fires
//! on, where it goes or keeps about (escorting the ship its wing escorts, [`crate::escort`]), and how far its wingmen
//! are out of formation. Its fighters fly by what it sets as they decide (`moveFighters`). Players' direct control
//! and Space Battlefront's pilots come with their slices.

use std::f64::consts::PI;

use xml::Database;

use crate::fighter_decide::SquadronMode;
use crate::hardpoint_aim::{pick_hardpoint, place_on_unit};
use crate::numbers::{or_zero, truthy};
use crate::orders::{Order, OrderKind};
use crate::squad::{Replenish, SQUAD_RADIUS};
use crate::squad_pick::in_cone;
use crate::squad_plan::{Goal, RouteKey};
use crate::unit_type::number_or;
use crate::world::World;

/// The cone a squadron runs in at a unit within (`RUN_CONE`), across and up.
const RUN_CONE: f64 = PI / 4.0;
/// How far from its home an idle squadron keeps about it before it goes back (`IDLE_NEAR`), twice over.
const IDLE_NEAR: f64 = 90.0;
/// How near a squadron guarding keeps to its spot, beyond the guarded one's width.
const GUARD_KEEP: f64 = 150.0;

/// What a squadron's turn settles before it sets where it goes: what it attacks, the wing its order travels in (on
/// a move or attack), and where it goes escorting the wing's ship, where it does.
#[derive(Debug, Clone, Copy)]
struct Turn {
    target: Option<u32>,
    wing: Option<u32>,
    goal: Option<[f64; 3]>,
}

impl World {
    /// A squadron's turn (`updateSquad`): one jumping in counts its jump down and stands at the middle of its fighters
    /// ([`World::center_squad`]). Any other brings back lost wingmen and hunts; it settles what it attacks and
    /// fires on; with a fighter left, it stands where its first fighter does, at its slowest fighter's speed, and
    /// sets where it goes, then how far its wingmen are out of formation; with none, it leaves its dogfight.
    pub fn update_squad(&mut self, database: &Database, place: usize, dt: f64) {
        let squad = &mut self.squads[place];
        if truthy(squad.hyper) {
            squad.hyper -= dt;
            if squad.hyper <= 0.0 {
                squad.hyper = 0.0;
            }
            self.center_squad(place);
            return;
        }
        self.replenish_wingmen(database, place, dt);
        self.update_squad_hunt(database, place, dt);
        let turn = self.squad_target(database, place, dt);
        let Some(lead) = self.squads[place].fighters.first().and_then(|&id| self.place_of(id)) else {
            self.dog_remove(place);
            return;
        };
        let (fighter, squad) = (&self.units[lead], &self.squads[place]);
        let top = squad
            .fighters
            .iter()
            .filter_map(|&id| self.unit(id))
            .fold(f64::INFINITY, |top, other| if other.max_speed < top { other.max_speed } else { top });
        let squad = &mut self.squads[place];
        (squad.x, squad.y, squad.heading, squad.speed) = (fighter.x, fighter.y, fighter.heading, top);
        self.squad_course(database, place, lead, turn);
        self.formation_error(place, lead);
    }

    /// Brings back a squadron's lost wingmen (`replenish`): while its replenishing leader lives and members are
    /// lost, each time its recharge runs out it makes each lost member again about the leader, at the leader's height,
    /// with its own type's abilities, and recounts the players' population; else the recharge waits full.
    fn replenish_wingmen(&mut self, database: &Database, place: usize, dt: f64) {
        let squad = &self.squads[place];
        let Some(replenish) = squad.replenish else { return };
        let leader = self.unit(replenish.leader).filter(|leader| !leader.dead);
        let (Some(leader), true) = (leader, squad.fighters.len() < squad.members.len()) else {
            self.squads[place].replenish = Some(Replenish { timer: replenish.every, ..replenish });
            return;
        };
        let (at, height) = ([leader.x, leader.y, leader.heading], leader.z);
        let timer = replenish.timer - dt;
        let due = timer <= 0.0;
        self.squads[place].replenish =
            Some(Replenish { timer: if due { replenish.every } else { timer }, ..replenish });
        if !due {
            return;
        }
        let squad = &self.squads[place];
        let have: Vec<usize> = squad
            .fighters
            .iter()
            .filter_map(|&id| self.unit(id))
            .filter_map(|unit| unit.wing)
            .map(|wing| wing.member)
            .collect();
        let (id, player, stacked, members) = (squad.id, squad.player, squad.stacked, squad.members.clone());
        let Some(kind) = database.types.at(squad.kind) else { return };
        for (member, name) in members.iter().enumerate().filter(|(member, _)| !have.contains(member)) {
            if let Some(made) = self.launch_member(database, &kind, (id, player, stacked), member, name, at) {
                if let Some(fighter) = self.place_of(made) {
                    self.units[fighter].z = height;
                }
                self.squads[place].fighters.push(made);
            }
        }
        self.recount_pop(database);
    }

    /// What a squadron attacks after its turn's look about, set as its target, and what it fires on; with the wing its
    /// move or attack travels in, and where it goes escorting the wing's ship ([`World::escort_goal`]). A calm team's
    /// squadron keeps only what it was ordered to attack. On an attack, it attacks the order's target while that lives
    /// and is no friend, else an enemy in its dogfight cell, else the attack is over; escorting, it keeps what it took
    /// on for the ship, picks as though guarding it once its wait runs out, and else fires on the order's target. Off
    /// one, an enemy in its dogfight cell takes the place of a target lost, and its scan picks anew once its wait runs
    /// out ([`World::squad_pick`]), after it takes where its first fighter is as home where it idles under a new order.
    /// What it fires on is dropped once dead, or a squadron with no fighters.
    fn squad_target(&mut self, database: &Database, place: usize, dt: f64) -> Turn {
        let (team, _) = self.team_and_bit(self.squads[place].player);
        let calm = team.is_some_and(|team| self.calm_teams.contains(&team));
        let had = self.squads[place].target;
        let mut target = had.filter(|&id| !self.gone(id));
        let squad = &mut self.squads[place];
        let mut order = squad.order;
        squad.scan_timer -= dt;
        if had.is_some() && target.is_none() {
            squad.scan_timer = 0.0;
            squad.plan.home_of = None;
        }
        if order.kind != OrderKind::Attack && calm {
            (target, squad.target, squad.plan.fire_target) = (None, None, None);
        }
        squad.plan.cruise = f64::NAN;
        let player = squad.player;
        let wing =
            order.wing.filter(|_| matches!(order.kind, OrderKind::Move | OrderKind::AttackMove | OrderKind::Attack));
        let escorts = wing.filter(|&id| {
            self.wing(id).is_some_and(|wing| wing.escort.is_some()) && !self.squads[place].fighters.is_empty()
        });
        let goal = escorts.and_then(|id| self.escort_goal(database, place, id));
        let attacking = order.kind == OrderKind::Attack;
        let ordered = order.target.filter(|&id| attacking && !self.gone(id) && !self.friend_of(player, id));
        if order.kind == OrderKind::Attack {
            target = if goal.is_some() {
                target.filter(|&id| Some(id) != order.target && !self.friend_of(player, id))
            } else {
                ordered
            };
        }
        let squad = &self.squads[place];
        if goal.is_none()
            && target.is_none()
            && squad.plan.dog_key >= 0.0
            && (order.kind == OrderKind::Attack || squad.target.is_some())
            && let Some(enemy) = self.dog_enemy(place)
        {
            if order.kind == OrderKind::Attack {
                self.set_squad_order(place, Order { target: Some(enemy), ..order }, true);
            } else {
                self.squads[place].target = Some(enemy);
            }
            (order, target) = (self.squads[place].order, Some(enemy));
        }
        if order.kind == OrderKind::Attack && target.is_none() && goal.is_none() {
            self.attack_over(place);
            order = self.squads[place].order;
        }
        let lead = self.squads[place].fighters.first().and_then(|&id| self.place_of(id));
        if order.kind == OrderKind::Attack && goal.is_none() {
            self.squads[place].plan.fire_target = target;
        } else if order.kind == OrderKind::Attack {
            if let Some(lead) = lead.filter(|_| self.squads[place].scan_timer <= 0.0) {
                self.squads[place].scan_timer = 1.0 + self.random.draw() * 0.5;
                let escorted = escorts.and_then(|id| self.wing(id)).and_then(|wing| wing.escort);
                target = self.squad_pick(database, place, lead, target, escorted);
            }
            let fire_target = self.squads[place].plan.fire_target;
            if target.is_none() && fire_target.is_none_or(|id| self.gone(id)) {
                self.squads[place].plan.fire_target = ordered;
            }
        } else if let Some(lead) = lead.filter(|_| self.squads[place].scan_timer <= 0.0 && !calm) {
            let wait = 1.0 + self.random.draw() * 0.5;
            let (fighter, squad) = (&self.units[lead], &mut self.squads[place]);
            squad.scan_timer = wait;
            if order.kind == OrderKind::Idle && squad.plan.home_of != Some(order.id) {
                (squad.plan.home_of, squad.plan.home) = (Some(order.id), Some([fighter.x, fighter.y]));
            }
            let held = squad.no_opportunity || fighter.no_opportunity;
            target = if held { None } else { self.squad_pick(database, place, lead, target, None) };
        }
        let fire_target = self.squads[place].plan.fire_target;
        let empty = |id: u32| self.squad(id).is_some_and(|other| other.fighters.is_empty());
        if fire_target.is_some_and(|id| self.gone(id) || empty(id)) {
            self.squads[place].plan.fire_target = None;
        }
        self.squads[place].target = target;
        Turn { target, wing, goal }
    }

    /// Where a squadron with a fighter goes (`updateSquad`'s mode). With a target it fights, aiming at it (a squadron's
    /// first fighter, else the hardpoint it picks of a unit whose hardpoints carry its health, else the unit); out of
    /// its first fighter's strafe distance and the target's width, unless both fight in one dogfight cell, it leaves
    /// any dogfight and chases it, else closes out of formation; within that of a unit it runs in where the aim is
    /// within a quarter turn ahead. With none it leaves any dogfight and chase: escorting, by the ship its wing
    /// follows, else on its route to its place, else there, at the escort's pace; moving, on its route at its wing's
    /// pace; guarding, to its spot until within 150 and the guarded one's width, idle once it dies; idling, home until
    /// within 180. Else it keeps about a free idle cell, found anew as it comes to idle or its point moves.
    fn squad_course(&mut self, database: &Database, place: usize, lead: usize, turn: Turn) {
        let Turn { target, wing, goal } = turn;
        let squad = &mut self.squads[place];
        let order = squad.order;
        (squad.plan.approach, squad.plan.routed) = (false, false);
        let mut mode = SquadronMode::Idle;
        let mut about = None;
        if let Some(target) = target {
            let (aim, hardpoint) = self.squad_aim(database, place, lead, target);
            let unit = &self.units[lead];
            let strafe = database.types.at(unit.kind).map_or(0.0, |kind| number_or(&kind, "Strafe_Distance", 0.0));
            let other_squad = self.squad(target);
            let is_squad = other_squad.is_some();
            let width = other_squad
                .map_or_else(|| self.unit(target).map_or(f64::NAN, |other| other.hit_radius), |_| SQUAD_RADIUS);
            let reach = strafe + width;
            let (dx, dy) = (aim[0] - unit.x, aim[1] - unit.y);
            let key = self.squads[place].plan.dog_key;
            let same = other_squad.is_some_and(|other| key >= 0.0 && key == other.plan.dog_key);
            let plan = &mut self.squads[place].plan;
            (plan.aim, plan.aim_hp) = (Some(aim), hardpoint.map(|which| (target, which)));
            mode = SquadronMode::Combat;
            if !same && dx * dx + dy * dy > reach * reach {
                self.dog_remove(place);
                if self.closing(database, place, lead, target) {
                    mode = SquadronMode::Move;
                    let plan = &mut self.squads[place].plan;
                    (plan.goal, plan.routed) = (Some(Goal::Chase), true);
                } else {
                    self.squads[place].plan.approach = true;
                }
            } else if !is_squad {
                self.dog_remove(place);
                let runs = in_cone(&self.units[lead], aim, RUN_CONE, RUN_CONE, reach * reach);
                self.squads[place].plan.run_in = runs;
            }
        } else {
            self.dog_remove(place);
            self.squads[place].plan.set_chase(None);
            let at = [self.units[lead].x, self.units[lead].y];
            let distance = |[x, y]: [f64; 2]| (at[0] - x) * (at[0] - x) + (at[1] - y) * (at[1] - y);
            if let (Some(goal), Some(wing)) = (goal, wing) {
                self.squads[place].plan.cruise = self.escort_speed(place, wing, lead);
                let point = [goal[0], goal[1]];
                if self.wing(wing).is_some_and(|wing| wing.follow) {
                    mode = SquadronMode::Move;
                    self.squads[place].plan.goal = Some(Goal::Escort);
                } else if self.squad_route(place, lead, point, RouteKey::Wing(wing)) {
                    mode = SquadronMode::Move;
                    let plan = &mut self.squads[place].plan;
                    (plan.goal, plan.routed) = (Some(Goal::Escort), true);
                } else {
                    about = Some(point);
                    if let Some(wing) = self.wing_mut(wing) {
                        wing.reached = true;
                    }
                }
            } else if order.is_move() {
                if let Some(wing) = wing {
                    self.squads[place].plan.cruise = self.wing_speed(wing);
                }
                let point = order.point.unwrap_or([f64::NAN; 2]);
                if self.squad_route(place, lead, point, RouteKey::Order(order.id)) {
                    mode = SquadronMode::Move;
                    let plan = &mut self.squads[place].plan;
                    (plan.goal, plan.routed) = (Some(Goal::Point(point)), true);
                } else {
                    about = Some(point);
                    self.squad_arrived(place);
                }
            } else if order.kind == OrderKind::Guard {
                if order.target.is_some_and(|id| self.gone(id)) {
                    self.set_squad_order(place, Order::of(OrderKind::Idle), false);
                    self.squads[place].alone = true;
                } else {
                    let spot = self.squad_guard_spot(database, place, lead).unwrap_or([f64::NAN; 2]);
                    let keep = GUARD_KEEP + order.target.map_or(0.0, |id| self.radius_of(id));
                    if distance(spot) > keep * keep {
                        mode = SquadronMode::Move;
                        self.squads[place].plan.goal = Some(Goal::Point(spot));
                    } else {
                        about = Some(spot);
                    }
                }
            } else if let Some(home) = self.squads[place].plan.home.filter(|_| order.kind == OrderKind::Idle) {
                if distance(home) > IDLE_NEAR * IDLE_NEAR * 4.0 {
                    mode = SquadronMode::Move;
                    self.squads[place].plan.goal = Some(Goal::Point(home));
                } else {
                    about = Some(home);
                }
            }
        }
        if mode == SquadronMode::Idle {
            let plan = &self.squads[place].plan;
            let idle = plan.mode == Some(SquadronMode::Idle);
            let from =
                about.or_else(|| (!idle || plan.about.is_none()).then_some([self.units[lead].x, self.units[lead].y]));
            if let Some(from) = from
                && (!idle || plan.idle_from.is_none_or(|was| was[0] != from[0] || was[1] != from[1]))
            {
                let cell = self.idle_cell(place, from);
                let plan = &mut self.squads[place].plan;
                (plan.idle_from, plan.about) = (Some(from), Some(cell));
            }
        }
        self.squads[place].plan.mode = Some(mode);
    }

    /// Where a squadron aims at its target, and the hardpoint, by its place, where it aims at one of a unit.
    fn squad_aim(&mut self, database: &Database, place: usize, lead: usize, target: u32) -> ([f64; 3], Option<usize>) {
        if let Some(other) = self.squad(target) {
            let first = other.fighters.first().and_then(|&id| self.unit(id));
            return (first.map_or([other.x, other.y, f64::NAN], |first| [first.x, first.y, first.z]), None);
        }
        let Some(aimed) = self.place_of(target) else { return ([f64::NAN; 3], None) };
        let order = self.squads[place].order;
        let mut hardpoint = order
            .hardpoint
            .filter(|_| order.kind == OrderKind::Attack && order.target == Some(target))
            .filter(|&(id, which)| {
                id == target && self.units[aimed].hardpoints.get(which).is_some_and(|hardpoint| hardpoint.alive)
            })
            .map(|(_, which)| which);
        if hardpoint.is_none() && self.units[aimed].hardpoints_driven {
            let other = &self.units[aimed];
            let alive = |which: usize| other.hardpoints.get(which).is_some_and(|hardpoint| hardpoint.alive);
            let kept = self.squads[place].plan.pick.filter(|&(of, picked)| of == target && picked.is_some_and(alive));
            let picked = kept.map_or_else(
                || {
                    let fighter = &self.units[lead];
                    pick_hardpoint(other, [fighter.x, fighter.y], self.set_of(database, fighter))
                },
                |(_, picked)| picked,
            );
            self.squads[place].plan.pick = Some((target, picked));
            hardpoint = picked;
        }
        let other = &self.units[aimed];
        let aim = hardpoint.map_or([other.x, other.y, other.z], |which| {
            place_on_unit(other, other.hardpoints[which].local, other.heading)
        });
        (aim, hardpoint)
    }

    /// How far a squadron's wingmen are out of their slots along its first fighter's way, the worst of them
    /// (`err`): a stacked squadron's slots' heights counted.
    fn formation_error(&mut self, place: usize, lead: usize) {
        let squad = &self.squads[place];
        let fighter = &self.units[lead];
        let lead_slot = fighter.wing.map_or([f64::NAN; 3], |wing| wing.slot);
        let (cosine, sine) = (libm::cos(fighter.heading), libm::sin(fighter.heading));
        let pitch = or_zero(fighter.pitch);
        let (pitch_cosine, pitch_sine) = (libm::cos(pitch), libm::sin(pitch));
        let mut worst: f64 = 0.0;
        for other in squad.fighters.iter().skip(1).filter_map(|&id| self.unit(id)) {
            let slot = other.wing.map_or([f64::NAN; 3], |wing| wing.slot);
            let rise = if squad.stacked { lead_slot[2] - slot[2] } else { 0.0 };
            let along = cosine * (other.x - fighter.x) + sine * (other.y - fighter.y) + lead_slot[0] - slot[0];
            let error = pitch_cosine * along + pitch_sine * (other.z - fighter.z + rise);
            if error.abs() > worst.abs() {
                worst = error;
            }
        }
        self.squads[place].plan.error = worst;
    }
}
