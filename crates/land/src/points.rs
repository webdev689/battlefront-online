//! Capture points (`land.js`'s `addPoint`, `updatePoints` and `pointLead`): who holds each, who is taking it and how
//! far, and what holding one gives, reinforcing near it, population and sight.
//!
//! How a point is drawn and painted as it changes hands (`showOwner`, `paintPoint`) is the client's. A point's build
//! site or structure (`addCapturePoint`, `pt.ground`) and a garrison holding it come with build sites (slice 17) and
//! garrisons (slice 19); until then a point stands alone.

use xml::Database;

use crate::world::LandWorld;

/// A capture point (`points`' entries): its type, by its place among the database's types; where it stands; the side
/// holding it (-1 for none); the side taking it (`taker`: -1 for none, -2 for the units of no side clearing it) and
/// how far, from 0 to 1.
#[derive(Debug, Clone, PartialEq)]
pub struct CapturePoint {
    pub object_type: usize,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub side: i32,
    pub taker: i32,
    pub progress: f64,
    /// Whether a side holding it may bring reinforcements in near it (`reinforce`), out to `enable`.
    pub reinforce: bool,
    /// How near a unit must stand to take it (`radius`), and how many seconds taking it lasts (`seconds`).
    pub radius: f64,
    pub seconds: f64,
    pub enable: f64,
    /// The population it adds to its holder's cap (`cap`).
    pub cap: f64,
    /// Whether it is held against every side (`hostile`), till taken.
    pub hostile: bool,
    /// Whether a script has locked it (`locked`), so that it does not change hands.
    pub locked: bool,
    /// How far it sees for its holder's team, read from its type when first asked (`sight`).
    pub sight: Option<f64>,
}

/// What happened to a point as the points were updated: a side, or none (-1), began to take it; or it changed hands,
/// from the side given (`onCaptureStart`, `onCapture`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointEvent {
    Taking { point: usize, lead: i32 },
    Taken { point: usize, was: i32 },
}

/// The ASCII letters of a name, in any case, holding a word.
fn names(name: &str, word: &str) -> bool {
    name.as_bytes().windows(word.len()).any(|part| part.eq_ignore_ascii_case(word.as_bytes()))
}

impl LandWorld {
    /// A point of a type at a place, held by a side or none (-1), added to the world (`addPoint`); its number among
    /// the points is given back.
    pub fn add_point(&mut self, database: &Database, object_type: usize, place: [f64; 3], side: i32) -> usize {
        let kind = database.types.at(object_type).expect("a point's type is in the database");
        let reinforce = kind.behaviors().iter().any(|behaviour| behaviour == "REINFORCEMENT_POINT")
            || names(kind.name(), "REINFORCEMENT_POINT");
        self.points.push(CapturePoint {
            object_type,
            x: place[0],
            y: place[1],
            z: place[2],
            side,
            taker: -1,
            progress: 0.0,
            reinforce,
            radius: kind.num("Capture_Point_Radius").unwrap_or(100.0),
            seconds: kind.num("Capture_Point_Transition_Time_Seconds").unwrap_or(10.0),
            enable: kind.num("Reinforcement_Enabling_Radius").unwrap_or(250.0),
            cap: kind.num("Additional_Population_Capacity").unwrap_or(0.0),
            hostile: false,
            locked: false,
            sight: None,
        });
        self.points.len() - 1
    }

    /// Each point, `dt` seconds on (`updatePoints`), but those locked, and those held while the battle's countdown
    /// to capturing (`Land_Capture_Allowed_Countdown_Seconds`) runs: where the side leading it holds it, a taking
    /// begun falls back and ends at 0; else the leader, or none, takes it, starting again where the taker changes,
    /// and holds it once its progress reaches 1.
    pub fn update_points(&mut self, database: &Database, dt: f64) -> Vec<PointEvent> {
        let wait = database.constants().num("Land_Capture_Allowed_Countdown_Seconds").unwrap_or(0.0);
        let mut events = Vec::new();
        for at in 0..self.points.len() {
            let point = &self.points[at];
            if point.locked || (point.side >= 0 && self.time < wait) {
                continue;
            }
            let lead = self.point_lead(database, point);
            let point = &mut self.points[at];
            let rate = dt / js::max(1e-3, point.seconds);
            if lead == point.side {
                if point.taker != -1 {
                    point.progress -= rate;
                    if point.progress <= 0.0 {
                        (point.taker, point.progress) = (-1, 0.0);
                    }
                }
                continue;
            }
            let mark = if lead >= 0 { lead } else { -2 };
            if point.taker != mark {
                (point.taker, point.progress) = (mark, 0.0);
                events.push(PointEvent::Taking { point: at, lead });
            }
            point.progress += rate;
            if point.progress >= 1.0 {
                let was = point.side;
                (point.side, point.hostile, point.taker, point.progress) = (lead, false, -1, 0.0);
                events.push(PointEvent::Taken { point: at, was });
            }
        }
        events
    }

    /// The side leading a point (`pointLead`), from the live units within its radius that take points and are not
    /// inside another: held, its holder while none but its allies are there and one is, or it reinforces or its
    /// type's `Ownership_Sticks`, else none (-1); not held, the first such unit's side while all there are its
    /// allies; none where two sides there are not allies.
    #[must_use]
    pub fn point_lead(&self, database: &Database, point: &CapturePoint) -> i32 {
        let owned = point.side >= 0;
        let (mut lead, mut any) = (-1, false);
        for unit in &self.units {
            let (dx, dy) = (unit.x - point.x, unit.y - point.y);
            if unit.dead || unit.inside || !unit.captures || dx * dx + dy * dy > point.radius * point.radius {
                continue;
            }
            any = true;
            if owned {
                if !self.ally(point.side, unit.side) {
                    return -1;
                }
            } else if lead < 0 {
                lead = unit.side;
            } else if !self.ally(lead, unit.side) {
                return -1;
            }
        }
        if !owned {
            return lead;
        }
        let sticks =
            || database.types.at(point.object_type).is_some_and(|kind| kind.bool("Ownership_Sticks").unwrap_or(false));
        if any || point.reinforce || sticks() { point.side } else { -1 }
    }
}
