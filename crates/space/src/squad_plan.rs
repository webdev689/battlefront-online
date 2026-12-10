//! What a squadron is set on as its turn (`sim.js`'s `updateSquad`) leaves it: its mode, what it fires on, where it
//! goes or keeps about, the chase and route it follows, and the dogfight it is in. Its fighters read it as they decide
//! where to fly. The reference keeps these on the squadron itself; they are one record here.

use crate::fighter_decide::SquadronMode;
use crate::orders::Order;

/// Where a squadron's move goes (`goal`): a point; or its chase's point, which moves with the chase while it lasts,
/// the reference holding the chase itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Goal {
    Point([f64; 2]),
    Chase,
}

/// A squadron's chase of a target out of reach (`chase`): the target, the point it goes for, when it next looks
/// where the target is, and its number among the squadron's chases, which tells one chase from another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chase {
    pub of: u32,
    pub at: [f64; 2],
    pub look_at: f64,
    pub number: u64,
}

/// What a squadron's route was set for (`key`): an order, by its number, or a chase, by its.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteKey {
    Order(u64),
    Chase(u64),
}

/// A squadron's straight route to a point (`route`): what it was set for, the point, where its first fighter was
/// when it was set, the way to the point, and whether the fighter has passed the point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SquadRoute {
    pub key: RouteKey,
    pub goal: [f64; 2],
    pub from: [f64; 2],
    pub way: [f64; 2],
    pub done: bool,
}

/// The point a squadron keeps about while idle (`about`), and whether it is a cell of the idle grid's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct About {
    pub at: [f64; 2],
    pub cell: bool,
}

/// What a squadron is set on (`updateSquad`'s state on the squadron).
#[derive(Debug, Clone, PartialEq)]
pub struct SquadPlan {
    /// Its mode; none before its first turn.
    pub mode: Option<SquadronMode>,
    /// What its guns fire on, a unit or squadron by number (`fireTarget`).
    pub fire_target: Option<u32>,
    pub hunt_timer: f64,
    /// Where it idles, and the order, by number, it took that point under (`home`, `homeOf`).
    pub home: Option<[f64; 2]>,
    pub home_of: Option<u64>,
    /// Its cruising speed, NaN where none is set.
    pub cruise: f64,
    /// The point it aims at, and the hardpoint, by its unit's number and its place, where it aims at one (`aim`,
    /// `aimHp`); the hardpoint it last picked of a target and which target that was (`pickHp`, `pickOf`).
    pub aim: Option<[f64; 3]>,
    pub aim_hp: Option<(u32, usize)>,
    pub pick: Option<(u32, Option<usize>)>,
    /// Whether it closes on its target out of formation, follows a route, and runs in at its aim.
    pub approach: bool,
    pub routed: bool,
    pub run_in: bool,
    pub goal: Option<Goal>,
    pub about: Option<About>,
    /// The point its idle cell was found from (`idleFrom`).
    pub idle_from: Option<[f64; 2]>,
    pub chase: Option<Chase>,
    /// How many chases it has set out on.
    pub chases: u64,
    pub route: Option<SquadRoute>,
    /// How far its wingmen are out of formation along its leader's way, the worst; NaN before its first turn (`err`).
    pub error: f64,
    /// The dogfight cell it is in, -1 for none (`dogKey`).
    pub dog_key: f64,
    /// The speed its wingmen keep to in formation, which its first fighter sets when out of formation; NaN before
    /// any (`travel`).
    pub travel: f64,
    /// Whom it follows as it guards, and where the one it guards stood and which that was (`guardFollow`,
    /// `guardAt`, `guardOf`).
    pub guard_follow: Option<u32>,
    pub guard: (Option<[f64; 2]>, Option<u32>),
    /// The order an automatic attack goes back to once over (`resume`), read only while its order is one.
    pub resume: Option<Order>,
}

impl Default for SquadPlan {
    fn default() -> Self {
        Self {
            mode: None,
            fire_target: None,
            hunt_timer: 0.0,
            home: None,
            home_of: None,
            cruise: f64::NAN,
            aim: None,
            aim_hp: None,
            pick: None,
            approach: false,
            routed: false,
            run_in: false,
            goal: None,
            about: None,
            idle_from: None,
            chase: None,
            chases: 0,
            route: None,
            error: f64::NAN,
            dog_key: -1.0,
            travel: f64::NAN,
            guard_follow: None,
            guard: (None, None),
            resume: None,
        }
    }
}

impl SquadPlan {
    /// The point its goal is at now.
    #[must_use]
    pub fn goal_point(&self) -> Option<[f64; 2]> {
        match self.goal? {
            Goal::Point(point) => Some(point),
            Goal::Chase => self.chase.map(|chase| chase.at),
        }
    }

    /// Sets out on a chase, or none: a goal that was the old chase's keeps the point it had, as the reference's
    /// goal keeps the old chase.
    pub fn set_chase(&mut self, chase: Option<Chase>) {
        if self.goal == Some(Goal::Chase) {
            self.goal = self.chase.map(|old| Goal::Point(old.at));
        }
        self.chase = chase;
    }
}
