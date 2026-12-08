//! A search for a ship's path as the reference makes it, from `find`, `engineFind`, `findOnce` and
//! `looseStartFreesMore` in `pathcore.js`: the goal moved off what takes it, then tries of the search, each coarser
//! and more forgiving than the last, within a budget of states; and where they find nothing, a detour.

use crate::detour::Detour;
use crate::geometry::length;
use crate::path_core::{PathCore, sees};
use crate::route::RoutePoint;
use crate::scene::{Ship, or};
use crate::search::Try;
use crate::sweep::{Leg, Scope};

/// How much wider the start is taken in a second search, where still ships beside the ship hemmed the first in
/// (`LOOSE_START`).
pub const LOOSE_START: f64 = 600.0;
/// The try, counted from 0, from which fields no longer stop a step, and after which each try runs at half the
/// speed (`SOFT_HAZARD_TRY`).
const SOFT_HAZARD_TRY: f64 = 4.0;

/// What a search for a path came to.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    /// Nothing is in the way: the ship may fly straight there (the reference's `null`).
    Straight,
    /// The route there, timed from the scene's time.
    Route(Vec<RoutePoint>),
    /// No try found a way (the reference's `[]`).
    Nothing,
    /// The way round where no try found one, timed from the scene's time; partial where it stops short of the goal
    /// (the reference's route with `detour` and `partial` marked on its last point).
    Detour { route: Vec<RoutePoint>, partial: bool },
}

/// A search's answer and the states it spent (`statesUsed`).
#[derive(Clone, Debug, PartialEq)]
pub struct Searched {
    pub found: Found,
    pub states: f64,
}

impl PathCore {
    /// The states each search may spend over all its tries (`expBudget`); without one, as many as its tries take.
    pub fn set_budget(&mut self, states: f64) {
        self.budget = states;
    }

    /// A ship's path to a goal, arriving on a facing if one is given: the engine's search, and where it finds no way,
    /// a detour, with the states of both (`find`).
    pub fn find(&self, ship: &Ship, goal: [f64; 2], face: Option<f64>) -> Searched {
        let engine = self.engine_find(ship, goal, face);
        if engine.found != Found::Nothing {
            return engine;
        }
        let (detour, states) = self.detour(ship, goal, face);
        let found = match detour {
            Some(Detour { route, partial }) => Found::Detour { route, partial },
            None => Found::Nothing,
        };
        Searched { found, states: or(engine.states, 0.0) + states }
    }

    /// A search for a ship's path to a goal, arriving on a facing if one is given, then, where it finds none and
    /// still ships stand just beyond the ship's reach, again with the start taken wider (`engineFind`).
    pub fn engine_find(&self, ship: &Ship, goal: [f64; 2], face: Option<f64>) -> Searched {
        let first = self.find_once(ship, goal, 0.0, face);
        if first.found != Found::Nothing || !self.loose_start_frees_more(ship) {
            return first;
        }
        let again = self.find_once(ship, goal, LOOSE_START, face);
        Searched { found: again.found, states: first.states + again.states }
    }

    /// Whether a still ship the ship sees stands clear of its reach but within `LOOSE_START` beyond it
    /// (`looseStartFreesMore`).
    pub fn loose_start_frees_more(&self, ship: &Ship) -> bool {
        self.scene.still.iter().any(|still| {
            if !sees(ship, still) {
                return false;
            }
            let reach = or(still.extent.radius, 0.0) + ship.extent.radius;
            let apart = (still.x - ship.x) * (still.x - ship.x) + (still.y - ship.y) * (still.y - ship.y);
            apart >= reach * reach && apart < (reach + LOOSE_START) * (reach + LOOSE_START)
        })
    }

    /// One search: the goal moved to the nearest free place; straight there if nothing is in the way and no facing
    /// is asked; else tries of the search until one finds a route, the tries run out or the budget is spent. From
    /// the third try, each pushes more states and turns and steps more coarsely; from the fourth, it weights its
    /// estimate further while it is not yet past where earlier tries reached; from the fifth, fields no longer stop
    /// it; from the sixth, each runs at half the speed of the last (`findOnce`).
    pub fn find_once(&self, ship: &Ship, goal: [f64; 2], loose: f64, face: Option<f64>) -> Searched {
        self.find_once_within(ship, goal, loose, face, self.budget)
    }

    /// `find_once` within a budget of its own, as a detour's legs are searched.
    pub(crate) fn find_once_within(
        &self,
        ship: &Ship,
        goal: [f64; 2],
        loose: f64,
        face: Option<f64>,
        budget: f64,
    ) -> Searched {
        let goal = self.slot(ship, goal).unwrap_or(goal);
        let avoided = self.fields_avoided_on(ship, goal);
        let speed = js::max(1.0, or(ship.max_speed, 40.0));
        let distance = length(goal[0] - ship.x, goal[1] - ship.y);
        let gathered = self.gather(ship, goal, loose, &avoided);
        let face = face.filter(|face| face.is_finite() && distance >= 40.0);
        let straight = Leg { from: [ship.x, ship.y], to: goal, start: 0.0, end: distance / speed };
        if face.is_none() && self.sweep(ship, &straight, false, Scope::Gathered(&gathered)) == 0 {
            return Searched { found: Found::Straight, states: 0.0 };
        }
        let in_field = avoided.iter().any(|&index| {
            let field = &self.scene.fields[index];
            let inside = |[x, y]: [f64; 2]| {
                (x - field.x) * (x - field.x) + (y - field.y) * (y - field.y) < field.radius * field.radius
            };
            inside([ship.x, ship.y]) || inside(goal)
        });
        let constants = &self.constants;
        let mut given = Try {
            rotation_scale: 1.0,
            forward_scale: 1.0,
            states: constants.max_expansions,
            soft: in_field,
            speed,
            cutoff: 0.0,
            weight: 1.0,
            face,
        };
        let (mut weight_scale, mut progress, mut states) = (1.0, 0.0, 0.0);
        let mut try_number = 0.0;
        while try_number < constants.tries {
            if states >= budget {
                break;
            }
            let this_try = Try {
                states: js::min(given.states, budget - states),
                weight: 1.0 / weight_scale,
                face: if try_number < 2.0 { face } else { None },
                ..given
            };
            let tried = self.search(ship, goal, &gathered, &this_try);
            states += tried.states;
            if let Some(route) = tried.route {
                return Searched { found: Found::Route(route), states };
            }
            progress = js::max(progress, tried.farthest);
            if try_number >= 1.0 {
                given.states = (given.states * constants.expansion_growth).floor();
                given.rotation_scale += constants.rotation_increment;
                given.forward_scale += constants.forward_increment;
            }
            if try_number >= 2.0 {
                given.cutoff = js::max(given.cutoff + constants.cutoff * distance, progress);
                weight_scale *= constants.coefficient;
            }
            if try_number >= SOFT_HAZARD_TRY - 1.0 {
                given.soft = true;
            }
            if try_number >= SOFT_HAZARD_TRY {
                given.speed *= 0.5;
            }
            try_number += 1.0;
        }
        Searched { found: Found::Nothing, states }
    }
}
