//! A fighter's steering decision for one step (`fighterdecide.js`): where to fly, how fast, whether it may loop, and
//! what it fires at. A squadron that is not dogfighting reads only itself and its fighters, so each is decided on its
//! own, leader first, then its wingmen. The reference packs these records into columns of numbers to share them with
//! job threads; a room has none. Where a number may be none it is NaN, as the reference keeps it.

use crate::numbers::{STEPS_PER_SECOND, clamp, or_zero, sign, truthy};
use libm::{cos, sin};

/// What a squadron is doing (`MODE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SquadronMode {
    Idle,
    Move,
    Combat,
}

/// What a fighter fires at (`FIRE`): nothing, its squadron's target, the target its squadron fires on, or the target
/// its pilot aims at in direct control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fire {
    None,
    Target,
    SquadronTarget,
    Direct,
}

/// A squadron's route: the way it goes, and a point it goes through.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Route {
    pub dx: f64,
    pub dy: f64,
    pub from_x: f64,
    pub from_y: f64,
}

/// A squadron flown by a player: how hard they turn (-1 to 1), their throttle (above 0 full, below 0 least), and
/// whether they fire at a live target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Direct {
    pub turn: f64,
    pub throttle: f64,
    pub firing: bool,
}

/// A squadron, as its decision reads it (a row of `DS`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Squadron {
    pub mode: SquadronMode,
    /// Whether it has a live target to attack, in combat.
    pub targeting: bool,
    /// Whether it closes on its target out of formation.
    pub approach: bool,
    pub aim: [f64; 3],
    /// Whether, attacking, it runs in at its aim rather than going on as it heads.
    pub run_in: bool,
    /// Whether its fighters keep their slots' heights.
    pub stacked: bool,
    pub route: Option<Route>,
    pub goal: [f64; 2],
    /// The point it keeps about while idle, where it has one.
    pub about: Option<[f64; 2]>,
    /// Its cruising speed; NaN where it has none.
    pub cruise: f64,
    /// Its order's share of that speed.
    pub pace: f64,
    /// The speed its wingmen keep to, which its leader sets when out of formation; none where none is set, their top
    /// speed then. Decided whole, one not a number is none ([`decide_squadron`]); decided one fighter at a time, it is
    /// kept (`updateFighter`'s `travel ?? top`).
    pub travel: Option<f64>,
    /// Its speed when moving.
    pub speed: f64,
    /// How far its formation is out, and how far it may be.
    pub error: f64,
    pub tolerance: f64,
    pub direct: Option<Direct>,
    /// Whether the target it fires on is alive.
    pub fire_target_alive: bool,
    /// Whether its order is to idle, or to guard a target.
    pub order_idle: bool,
    pub guarding_target: bool,
}

/// A fighter, as its decision reads it (a row of `DF`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fighter {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub heading: f64,
    pub pitch: f64,
    pub speed: f64,
    pub turn_rate: f64,
    pub min_speed: f64,
    pub max_speed: f64,
    /// What its speeds are multiplied by: its bonuses, mods and pursuit.
    pub speed_factor: f64,
    /// Its slot in the formation.
    pub slot: [f64; 3],
    pub thrust: f64,
    pub acceleration: f64,
    /// Its type's Max_Speed and OverrideDeceleration.
    pub type_max_speed: f64,
    pub override_deceleration: f64,
    /// The height it flies at where nothing sets one.
    pub base_height: f64,
    /// Whether it may fire on its squadron's target while idle.
    pub fires_when_idle: bool,
}

/// How far a squadron on a route may stray to the side before it steers back, and the stray it steers back hardest
/// at (FormationMinimumSideError, FormationMaximumSideError).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SideErrors {
    pub least: f64,
    pub most: f64,
}

impl Default for SideErrors {
    fn default() -> Self {
        Self { least: 0.1, most: 30.0 }
    }
}

/// A fighter's decision: where to fly (its height NaN where it decides none, and the height to fly at then), the
/// speed it wants and the speed it wants once hit (NaN where it has no least speed), how much harder than its type it
/// may turn, whether it may loop, what it fires at, and whether it is attacking.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decision {
    pub goal: [f64; 3],
    pub goal_height: f64,
    pub want: f64,
    pub want_if_hit: f64,
    pub turn_factor: f64,
    pub loop_allowed: bool,
    pub fire: Fire,
    pub attacking: bool,
}

/// What its dogfight asks of a fighter whose squadron fights another out of formation (`World.dogfight`): nothing,
/// for a wingman not yet at the fight, which keeps its slot; or where to fly and how fast.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Dogfight {
    Out,
    Toward { goal: [f64; 3], want: f64 },
}

/// Decides each fighter of a squadron, leader first (`decideSquad`), adding each decision to `decisions`. A travel
/// speed not a number, handed in or set by its leader, is none, its wingmen's top speed, as the kernel reads it.
pub fn decide_squadron(
    squadron: &mut Squadron,
    fighters: &[Fighter],
    sides: SideErrors,
    decisions: &mut Vec<Decision>,
) {
    let Some(lead) = fighters.first() else {
        return;
    };
    for (index, fighter) in fighters.iter().enumerate() {
        squadron.travel = squadron.travel.filter(|travel| !travel.is_nan());
        decisions.push(decide_fighter(squadron, fighter, lead, index == 0, sides, None));
    }
    squadron.travel = squadron.travel.filter(|travel| !travel.is_nan());
}

/// How far to the side of its route a fighter is, as a share of the most (`sideError`); 0 within the least.
fn side_error(route: &Route, x: f64, y: f64, sides: SideErrors) -> f64 {
    let error = -(route.dx * (y - route.from_y) - route.dy * (x - route.from_x));
    if error.abs() > sides.least { (error - sign(error) * sides.least) / sides.most } else { 0.0 }
}

/// The speed along the route that still lets a fighter off to the side brake to it in time (`sideCruise`).
fn side_cruise(fighter: &Fighter, side: f64, speed: f64, top: f64, sides: SideErrors) -> f64 {
    let deceleration = if truthy(fighter.type_max_speed) {
        top / STEPS_PER_SECOND / fighter.type_max_speed * fighter.override_deceleration
    } else {
        fighter.override_deceleration
    };
    let braking = (deceleration * 2.0 * (side * sides.most).abs()).sqrt() * STEPS_PER_SECOND;
    let cap = js::min(braking + speed, top);
    let inverse = 1.0 / (side * side + 1.0).sqrt();
    let across = inverse * side;
    let mut speed = speed / inverse;
    if across > 0.0 && cap / across <= speed {
        speed = cap / across;
    }
    clamp(speed, 0.0, top)
}

/// A wingman's speed to close on its slot behind or ahead of its leader (`matchSpeed`), between `low` and `high`.
fn match_speed(squadron: &Squadron, fighter: &Fighter, lead: &Fighter, speed: f64, low: f64, high: f64) -> f64 {
    let tolerance = squadron.tolerance;
    if squadron.error.abs() <= tolerance {
        return speed;
    }
    let least = js::min(low, high);
    let most = js::max(least, high);
    let pitch = or_zero(lead.pitch);
    let (cosine, sine) = (cos(lead.heading), sin(lead.heading));
    let rise = if squadron.stacked { lead.slot[2] - fighter.slot[2] } else { 0.0 };
    let along = cos(pitch)
        * (cosine * (fighter.x - lead.x) + sine * (fighter.y - lead.y) + lead.slot[0] - fighter.slot[0])
        + sin(pitch) * (fighter.z - lead.z + rise);
    let thrust = if truthy(fighter.thrust) { fighter.thrust } else { fighter.acceleration };
    if along > tolerance {
        let from = js::min(least, fighter.speed);
        let braking = (speed * speed - from * from) / (2.0 * thrust);
        if braking <= 0.0 {
            return least;
        }
        let share = clamp(along / braking, 0.0, 1.0);
        return (1.0 - share) * lead.speed + share * least;
    }
    if along < -tolerance {
        let to = js::max(most, fighter.speed);
        let speeding = (to * to - speed * speed) / (2.0 * thrust);
        if speeding <= 0.0 {
            return most;
        }
        let share = clamp(-along / speeding, 0.0, 1.0);
        return (1.0 - share) * lead.speed + share * most;
    }
    speed
}

/// Where a wingman's slot is now: the leader's place, the slot turned to the leader's heading.
fn slot_place(fighter: &Fighter, lead: &Fighter) -> (f64, f64) {
    let (cosine, sine) = (cos(lead.heading), sin(lead.heading));
    let (x, y) = (fighter.slot[0] - lead.slot[0], fighter.slot[1] - lead.slot[1]);
    (lead.x + cosine * x - sine * y, lead.y + sine * x + cosine * y)
}

/// A fighter's decision (`decideFighter`, and `World.updateFighter` short of pilots, direct control and Space
/// Battlefront's steering), in their order; with what its dogfight asks, where its squadron fights another squadron
/// out of formation, which the reference decides only in `updateFighter`.
pub fn decide_fighter(
    squadron: &mut Squadron,
    fighter: &Fighter,
    lead: &Fighter,
    is_lead: bool,
    sides: SideErrors,
    dogfight: Option<Dogfight>,
) -> Decision {
    let mode = squadron.mode;
    let factor = fighter.speed_factor;
    let top = (if mode == SquadronMode::Move { squadron.speed } else { fighter.max_speed }) * factor;
    let low = fighter.min_speed * factor;
    let targeting = mode == SquadronMode::Combat && squadron.targeting;
    let (x, y, heading, speed, turn_rate) = (fighter.x, fighter.y, fighter.heading, fighter.speed, fighter.turn_rate);
    let (mut goal_x, mut goal_y, mut goal_z) = (0.0, 0.0, f64::NAN);
    let (mut want, mut turn_factor, mut form, mut fire) = (top, 1.0, !is_lead, Fire::None);
    let turning = js::max(0.1, turn_rate);
    if targeting && squadron.approach {
        form = false;
        [goal_x, goal_y, goal_z] = squadron.aim;
        fire = Fire::Target;
    } else if let Some(dogfight) = dogfight.filter(|_| targeting) {
        fire = Fire::Target;
        if let Dogfight::Toward { goal, want: speed } = dogfight {
            form = false;
            [goal_x, goal_y, goal_z] = goal;
            want = speed;
        }
    } else if targeting {
        fire = Fire::Target;
        let rise = if !is_lead && squadron.stacked { fighter.slot[2] - lead.slot[2] } else { 0.0 };
        goal_z = squadron.aim[2] + rise;
        if !form {
            if squadron.run_in {
                [goal_x, goal_y] = [squadron.aim[0], squadron.aim[1]];
            } else {
                let ahead = speed / turning;
                goal_x = x + cos(heading) * ahead;
                goal_y = y + sin(heading) * ahead;
            }
        }
    } else if mode == SquadronMode::Move && !form {
        let cruise = squadron.cruise;
        want = (if cruise < top { cruise } else { top }) * squadron.pace;
        if let Some(route) = squadron.route {
            let side = side_error(&route, x, y, sides);
            if truthy(side) {
                want = side_cruise(fighter, side, want, top, sides);
            }
            let ahead = js::max(want, speed) / turning;
            goal_x = x + route.dx * ahead - side * route.dy;
            goal_y = y + route.dy * ahead + side * route.dx;
        } else {
            [goal_x, goal_y] = squadron.goal;
        }
    }
    // Idle, a squadron has no target, and here every fighter's goal and speed are decided anew: the reference's
    // first choice for an idle leader, before this, never stands.
    if mode == SquadronMode::Idle && !targeting {
        let [about_x, about_y] = squadron.about.unwrap_or([lead.x, lead.y]);
        let lead_away = js::max(1.0, js::hypot(&[lead.x - about_x, lead.y - about_y]));
        if !is_lead {
            form = false;
            let (cosine, sine) = (cos(lead.heading), sin(lead.heading));
            let (slot_x, slot_y) = (fighter.slot[0] - lead.slot[0], fighter.slot[1] - lead.slot[1]);
            let ahead = lead.speed * cos(or_zero(lead.pitch)) / STEPS_PER_SECOND * 40.0;
            goal_x = lead.x + cosine * ahead + 0.75 * (cosine * slot_x - sine * slot_y);
            goal_y = lead.y + sine * ahead + 0.75 * (sine * slot_x + cosine * slot_y);
        }
        // The orbit of World.updateFighter: the least speed on the tightest circle the fighter can turn.
        let orbit = if low > 0.0 { js::max(60.0, 1.2 * low / turning) } else { 60.0 };
        if lead_away < orbit + 30.0 {
            form = false;
            let (mut away_x, away_y) = (x - about_x, y - about_y);
            if !truthy(away_x) && !truthy(away_y) {
                away_x = 1.0;
            }
            let away = js::hypot(&[away_x, away_y]);
            if is_lead {
                let angle = js::max(10.0 / away, 0.5);
                let (out_x, out_y) = (away_x / away, away_y / away);
                goal_x = about_x + orbit * (cos(angle) * out_x - sin(angle) * out_y);
                goal_y = about_y + orbit * (sin(angle) * out_x + cos(angle) * out_y);
            }
            want = if low > 0.0 { low } else { away / lead_away * 0.5 * STEPS_PER_SECOND };
        } else if !is_lead {
            want = if low > 0.0 { low } else { top };
        } else {
            (goal_x, goal_y) = (about_x, about_y);
            want = if low > 0.0 { low } else { top };
        }
    }
    if form {
        let (cosine, sine) = (cos(lead.heading), sin(lead.heading));
        let travel = squadron.travel.unwrap_or(top);
        let matched = match_speed(squadron, fighter, lead, travel, travel * 0.5, travel * 1.5);
        want = matched;
        if matched > top && top > 0.0 {
            turn_factor = matched / top;
        }
        let (slot_x, slot_y) = slot_place(fighter, lead);
        let ahead = js::max(matched, speed) / turning;
        goal_x = slot_x + cosine * ahead;
        goal_y = slot_y + sine * ahead;
    } else if is_lead {
        squadron.travel = Some(want);
    }
    if let Some(direct) = squadron.direct {
        let pace = if direct.throttle > 0.0 {
            top
        } else if direct.throttle < 0.0 {
            low
        } else {
            (top + low) / 2.0
        };
        let toward = lead.heading - clamp(direct.turn, -1.0, 1.0) * 1.2;
        if form {
            let (cosine, sine) = (cos(lead.heading), sin(lead.heading));
            let (slot_x, slot_y) = slot_place(fighter, lead);
            let behind = (slot_x - x) * cosine + (slot_y - y) * sine;
            goal_x = slot_x + cos(toward) * 400.0;
            goal_y = slot_y + sin(toward) * 400.0;
            want = pace * (1.0 + 0.5 * clamp(behind / 60.0, -1.0, 1.0));
        } else {
            goal_x = x + cos(toward) * 400.0;
            goal_y = y + sin(toward) * 400.0;
            want = pace;
        }
        fire = if direct.firing { Fire::Direct } else { Fire::None };
    } else if fire == Fire::None
        && squadron.fire_target_alive
        && (mode != SquadronMode::Idle || !squadron.order_idle || fighter.fires_when_idle)
    {
        fire = Fire::SquadronTarget;
    }
    if low > 0.0 && want < low {
        want = low;
    }
    let want_if_hit =
        if low > 0.0 { if squadron.guarding_target { js::min(low, top * 0.5) } else { low } } else { f64::NAN };
    Decision {
        goal: [goal_x, goal_y, goal_z],
        goal_height: if goal_z.is_nan() { fighter.base_height } else { goal_z },
        want,
        want_if_hit,
        turn_factor,
        loop_allowed: !(mode == SquadronMode::Idle && !targeting),
        fire,
        attacking: targeting,
    }
}
