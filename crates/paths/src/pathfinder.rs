//! The battle's path finder, from the reference's `Pathfinder` in `pathfind.js`, run as its lockstep mode runs it
//! where there is no route thread (`deterministic`): the still ships it files each step (`sync`), the courses of the
//! moving ones (`tracking`), and each ship's route, searched within the step's budget (`next`, in `steer.rs`).

use std::collections::BTreeMap;

use crate::geometry::{Extent, search_budget};
use crate::path_core::PathCore;
use crate::reading::ring_step;
use crate::route::RoutePoint;
use crate::scene::{Constants, Field, Still, StillCells, Track, TrackPoint, or};
use libm::{cos, sin};
use xml::Object;

/// How long the moving ships' courses are kept before they are worked out again, in seconds (`tracking`).
const TRACKS_KEPT: f64 = 0.33;

/// A solid object of the battle as the path finder reads it (`world.solid`): its place, heading and speeds, the extent
/// and obstacle offset the world keeps for it (the first `path_extent` gives, and the first `obstacle_offset` that is
/// some), its layers, whether it is a structure, gone or in hyperspace, and the goal of its order where it has one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Solid {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub heading: f64,
    pub speed: f64,
    pub max_speed: f64,
    pub extent: Extent,
    pub layer: u32,
    pub structure: bool,
    pub offset: Option<[f64; 2]>,
    pub dead: bool,
    pub hyper: bool,
    pub order_goal: Option<[f64; 2]>,
}

/// The battle's solid objects in the world's order, each read as it is when asked: the moving ships' courses are
/// worked out when a search first needs them, from where the ships are then.
pub trait Solids {
    fn count(&self) -> usize;
    fn solid(&self, index: usize) -> Solid;
}

impl Solids for [Solid] {
    fn count(&self) -> usize {
        self.len()
    }

    fn solid(&self, index: usize) -> Solid {
        self[index]
    }
}

/// The battle as the path finder reads it: its time, the map's corners, its fields and its solid objects.
pub struct Battle<'a, S: Solids + ?Sized> {
    pub time: f64,
    pub min: [f64; 2],
    pub max: [f64; 2],
    pub fields: &'a [Field],
    pub solid: &'a S,
}

impl<S: Solids + ?Sized> core::fmt::Debug for Battle<'_, S> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let solid = self.solid.count();
        let (time, min, max, fields) = (self.time, self.min, self.max, self.fields);
        formatter
            .debug_struct("Battle")
            .field("time", &time)
            .field("min", &min)
            .field("max", &max)
            .field("fields", &fields)
            .field("solid", &solid)
            .finish()
    }
}

/// A ship's route (`u.route`): the goal and facing it was found for, the points to steer through (none where the way
/// is straight, empty where no way was found), whether a detour stops short of the goal, and the point steered for.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub goal: [f64; 2],
    pub face: Option<f64>,
    pub points: Option<Vec<RoutePoint>>,
    pub partial: bool,
    pub next: usize,
    /// The still structures it was found among (`ver`), the order it was found for, and when it is looked at again:
    /// to keep or find again (`check`), and found again where the goal has moved (`again`).
    pub version: u64,
    pub order: Option<u64>,
    pub check: f64,
    pub again: f64,
}

/// Where a ship told to stop at a goal stops (`slotAt`), the goal it was worked out for (`slotX`, `slotY`), and when it
/// is worked out again (`slotCheck`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Parking {
    pub(crate) check: f64,
    pub(crate) goal: Option<[f64; 2]>,
    pub(crate) slot: Option<[f64; 2]>,
}

/// What the path finder keeps of a ship, which the reference keeps on the ship itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Steering {
    pub(crate) route: Option<Route>,
    pub(crate) parking: Parking,
}

/// The path finder: the search's core over the battle as last filed, each ship's route and parking by its id, and
/// what the step has spent.
#[derive(Clone, Debug)]
pub struct Pathfinder {
    pub(crate) core: PathCore,
    pub(crate) steering: BTreeMap<u64, Steering>,
    /// Counts each change of the still structures, which makes every route found among the old ones stale.
    pub(crate) version: u64,
    structures: i32,
    tracks_at: f64,
    /// The time of the step whose searches are counted, how many it has made, and the states they spent.
    pub(crate) step_at: f64,
    pub(crate) spent: f64,
    pub(crate) step_states: f64,
}

impl Pathfinder {
    /// A path finder with the search's constants and ring step, each search's states held to what a whole search
    /// may spend (`deterministic`).
    pub fn new(constants: Constants, ring_step: f64) -> Self {
        let mut core = PathCore::new(constants, ring_step);
        core.set_budget(search_budget(constants.max_expansions, constants.tries, constants.expansion_growth));
        Self {
            core,
            steering: BTreeMap::new(),
            version: 0,
            structures: -1,
            tracks_at: -1.0,
            step_at: f64::NAN,
            spent: 0.0,
            step_states: 0.0,
        }
    }

    /// A path finder with the game's constants (`Pathfinder`'s constructor).
    pub fn read(game: &Object<'_>) -> Self {
        Self::new(Constants::read(game), ring_step(game))
    }

    pub fn core(&self) -> &PathCore {
        &self.core
    }

    /// How many times the still structures have changed (`version`).
    pub fn version(&self) -> u64 {
        self.version
    }

    /// A ship's route, where it has one.
    pub fn route(&self, id: u64) -> Option<&Route> {
        self.steering.get(&id).and_then(|steering| steering.route.as_ref())
    }

    /// Where a ship last told to stop at a goal stops, where the goal was taken (`slotAt`).
    pub fn slot_of(&self, id: u64) -> Option<[f64; 2]> {
        self.steering.get(&id).and_then(|steering| steering.parking.slot)
    }

    /// Puts where a ship stops, as an attack writes its place off its target into the same field (`slotAt`): a move
    /// that parks at the same goal before it next looks again stops there.
    pub fn set_slot(&mut self, id: u64, slot: [f64; 2]) {
        self.steering.entry(id).or_default().parking.slot = Some(slot);
    }

    /// Lets a ship's route and parking go, once it has left the battle for good.
    pub fn forget(&mut self, id: u64) {
        self.steering.remove(&id);
    }

    /// Takes the battle's time, corners and fields, as the reference's core reads them from the world.
    pub(crate) fn see<S: Solids + ?Sized>(&mut self, battle: &Battle<S>) {
        let scene = &mut self.core.scene;
        scene.time = battle.time;
        scene.min = battle.min;
        scene.max = battle.max;
        if scene.fields != battle.fields {
            scene.fields = battle.fields.to_vec();
        }
    }

    /// Files the ships that stand all but still and the structures, a structure where its obstacle stands off its
    /// centre, and counts a change of the structures (`sync`).
    pub fn sync<S: Solids + ?Sized>(&mut self, battle: &Battle<S>) {
        self.see(battle);
        let mut still = Vec::new();
        let mut structures: i32 = 0;
        for index in 0..battle.solid.count() {
            let object = battle.solid.solid(index);
            if object.dead || object.hyper || !(object.structure || object.speed < 2.0) {
                continue;
            }
            if object.structure {
                structures = structures.wrapping_mul(31).wrapping_add(object.id as i32).wrapping_add(1);
            }
            let heading = or(object.heading, 0.0);
            let (cosine, sine) = (cos(heading), sin(heading));
            let (x, y) = match object.offset.filter(|_| object.structure) {
                Some([along, across]) => {
                    (object.x + cosine * along - sine * across, object.y + sine * along + cosine * across)
                }
                None => (object.x, object.y),
            };
            let (extent, layer, structure) = (object.extent, object.layer, object.structure);
            still.push(Still { id: object.id, x, y, facing: [cosine, sine], extent, layer, structure });
        }
        self.core.cells = StillCells::file(&still);
        self.core.scene.still = still;
        if structures != self.structures {
            self.structures = structures;
            self.version += 1;
        }
    }

    /// The moving ships' courses, worked out again where they are more than a third of a second old or from a later
    /// time (`tracking`): from where each is now through the rest of its route, timed by its route or by its speed;
    /// without a route's points, straight to its route's goal, its order's, or ahead over the horizon.
    pub(crate) fn tracking<S: Solids + ?Sized>(&mut self, battle: &Battle<S>) {
        let now = battle.time;
        if now - self.tracks_at <= TRACKS_KEPT && now >= self.tracks_at {
            return;
        }
        self.tracks_at = now;
        let horizon = self.core.constants.horizon;
        let mut tracks = Vec::new();
        for index in 0..battle.solid.count() {
            let object = battle.solid.solid(index);
            if object.structure || object.dead || object.hyper || object.speed < 2.0 {
                continue;
            }
            let speed = js::max(object.speed, or(object.max_speed, 40.0) * 0.5);
            let mut points = vec![TrackPoint { time: now, x: object.x, y: object.y }];
            let route = self.route(object.id);
            if let Some(Route { points: Some(route_points), next, .. }) = route {
                for point in route_points.iter().skip(*next) {
                    let time = js::max(points[points.len() - 1].time + 0.01, point.time);
                    points.push(TrackPoint { time, x: point.x, y: point.y });
                }
            } else {
                let ahead = [
                    object.x + cos(object.heading) * speed * horizon,
                    object.y + sin(object.heading) * speed * horizon,
                ];
                let to = route.map_or(object.order_goal.unwrap_or(ahead), |route| route.goal);
                let time = now + js::hypot(&[to[0] - object.x, to[1] - object.y]) / speed;
                points.push(TrackPoint { time, x: to[0], y: to[1] });
            }
            let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
            for point in &points {
                low = [js::min(low[0], point.x), js::min(low[1], point.y)];
                high = [js::max(high[0], point.x), js::max(high[1], point.y)];
            }
            let reach = object.extent.radius;
            tracks.push(Track {
                id: object.id,
                extent: object.extent,
                layer: object.layer,
                points,
                low: [low[0] - reach, low[1] - reach],
                high: [high[0] + reach, high[1] + reach],
                heading: [cos(object.heading), sin(object.heading)],
            });
        }
        self.core.scene.tracks = tracks;
    }

    /// A moving ship's course, the courses worked out again where they are stale (`trackOf`).
    pub fn track_of<S: Solids + ?Sized>(&mut self, battle: &Battle<S>, id: u64) -> Option<&Track> {
        self.tracks(battle).iter().find(|track| track.id == id)
    }

    /// The moving ships' courses, worked out again where they are stale (`tracking`).
    pub fn tracks<S: Solids + ?Sized>(&mut self, battle: &Battle<S>) -> &[Track] {
        self.see(battle);
        self.tracking(battle);
        &self.core.scene.tracks
    }
}
