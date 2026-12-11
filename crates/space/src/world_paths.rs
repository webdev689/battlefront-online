//! The world as its path finder reads it (`sim.js`'s `solid` and `paths`): the units that stand in ships' way, filed
//! as the step begins and read as they are when asked, and each ship's way to its goal (`paths.next`).

use paths::{Battle, Body, RoutePoint, Ship, Solid, Solids, Steered, Track, Waypoint};
use xml::Database;

use crate::unit::Unit;
use crate::world::World;

/// A unit that stands in ships' way as the step began (`world.solid`): at its place, or, once let go dead at the
/// step's end, as it was then, for the reference keeps the unit itself until the next step files them again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Standing {
    At(usize),
    Gone(Solid),
}

/// The units that stand in ships' way (`world.solid`), each read as it is now.
pub(crate) struct SolidUnits<'a> {
    pub units: &'a [Unit],
    pub places: &'a [Standing],
}

impl Solids for SolidUnits<'_> {
    fn count(&self) -> usize {
        self.places.len()
    }

    fn solid(&self, index: usize) -> Solid {
        match self.places[index] {
            Standing::At(place) => solid_of(&self.units[place]),
            Standing::Gone(solid) => solid,
        }
    }
}

/// A unit as the path finder reads it.
pub(crate) fn solid_of(unit: &Unit) -> Solid {
    Solid {
        id: u64::from(unit.id),
        x: unit.x,
        y: unit.y,
        heading: unit.heading,
        speed: unit.speed,
        max_speed: unit.max_speed,
        extent: unit.path_extent.unwrap_or_default(),
        layer: unit.layer,
        structure: unit.is_structure,
        offset: unit.path_offset,
        dead: unit.dead,
        hyper: unit.hyper.is_some(),
        order_goal: unit.order.point,
    }
}

/// How far a unit reaches for the search (`ext`), and where a structure's obstacle stands off its centre
/// (`offsetOf`), as worked out the first time they are asked and kept. Models come with their slice: until then a
/// ship reaches its hard extents, else 0, and a structure its footprint, else its radius.
fn keep_body(database: &Database, unit: &mut Unit) {
    if unit.path_extent.is_some() {
        return;
    }
    let Some(kind) = database.types.at(unit.kind) else { return };
    let body = Body {
        structure: unit.is_structure,
        scale: unit.scale,
        model_box: None,
        collision_half: None,
        radius: unit.radius,
    };
    unit.path_extent = Some(paths::path_extent(&body, &kind));
    unit.path_offset = if unit.is_structure { paths::obstacle_offset(&kind, unit.scale) } else { None };
}

impl World {
    /// As the dead are let go (`updateEnd`), those that stood in ships' way stay there as they are now, and the rest
    /// keep their new places: the reference's list holds the units themselves until the next step files them.
    pub(crate) fn hold_dropped_solids(&mut self) {
        let mut kept = 0;
        let places: Vec<Option<usize>> = self
            .units
            .iter()
            .map(|unit| {
                (!unit.dead).then(|| {
                    kept += 1;
                    kept - 1
                })
            })
            .collect();
        for standing in &mut self.solid {
            if let Standing::At(place) = *standing {
                *standing = places[place].map_or_else(|| Standing::Gone(solid_of(&self.units[place])), Standing::At);
            }
        }
    }

    /// The units that stand in ships' way as the step begins (`updateBegin`'s `solid`): live, out of hyperspace,
    /// neither fighters nor build pads, and not flown through; the path finder files those that stand still
    /// ([`paths::Pathfinder::sync`]).
    pub fn file_solids(&mut self, database: &Database) {
        self.solid.clear();
        for (place, unit) in self.units.iter_mut().enumerate() {
            if unit.dead
                || unit.hyper.is_some()
                || unit.is_fighter
                || (unit.is_pad && !unit.is_station)
                || unit.flown_through
            {
                continue;
            }
            keep_body(database, unit);
            self.solid.push(Standing::At(place));
        }
        let Self { paths, units, solid, time, min, max, fields, .. } = self;
        let solid = SolidUnits { units, places: solid };
        paths.sync(&Battle { time: *time, min: *min, max: *max, fields, solid: &solid });
    }

    /// Where a ship steers next on its way to a goal (`paths.next`), parking where told and arriving on a facing
    /// where given one, round the fields that harm it but those its order lets it through.
    pub(crate) fn next_waypoint(
        &mut self,
        database: &Database,
        place: usize,
        goal: [f64; 2],
        park: bool,
        face: Option<f64>,
        chase: f64,
    ) -> Option<Waypoint> {
        keep_body(database, &mut self.units[place]);
        let unit = &self.units[place];
        let through = unit.order.through;
        let ship = Ship {
            id: u64::from(unit.id),
            x: unit.x,
            y: unit.y,
            heading: unit.heading,
            speed: unit.speed,
            max_speed: unit.max_speed,
            turn_rate: unit.turn_rate,
            acceleration: unit.acceleration,
            radius: unit.radius,
            layer: unit.layer,
            extent: unit.path_extent.unwrap_or_default(),
            asteroid_damage: unit.asteroid_damage && through & 4 == 0,
            shielded: unit.max_shield > 0.0 && through & 8 == 0,
            through,
        };
        let order = Some(paths::Order { id: unit.order.id, group: unit.order.group });
        let Self { paths, units, solid, time, min, max, fields, .. } = self;
        let solid = SolidUnits { units, places: solid };
        let battle = Battle { time: *time, min: *min, max: *max, fields, solid: &solid };
        paths.next(&battle, &Steered { ship, order }, goal, park, face, chase)
    }

    /// A moving unit's course as the path finder works it out (`paths.trackOf`).
    pub(crate) fn course_of(&mut self, place: usize) -> Option<Track> {
        let id = u64::from(self.units[place].id);
        let Self { paths, units, solid, time, min, max, fields, .. } = self;
        let solid = SolidUnits { units, places: solid };
        let battle = Battle { time: *time, min: *min, max: *max, fields, solid: &solid };
        paths.track_of(&battle, id).cloned()
    }

    /// The moving ships' courses as the path finder works them out (`paths.tracking`).
    pub(crate) fn courses(&mut self) -> Vec<Track> {
        let Self { paths, units, solid, time, min, max, fields, .. } = self;
        let solid = SolidUnits { units, places: solid };
        let battle = Battle { time: *time, min: *min, max: *max, fields, solid: &solid };
        paths.tracks(&battle).to_vec()
    }

    /// The last point of a ship's route, where the route arrives on this facing and the ship steers for that point.
    pub(crate) fn last_route_point(&self, place: usize, face: f64) -> Option<RoutePoint> {
        let route = self.paths.route(u64::from(self.units[place].id))?;
        let points = route.points.as_ref().filter(|_| route.face == Some(face))?;
        let last = points.last()?;
        (route.next + 1 >= points.len()).then_some(*last)
    }
}
