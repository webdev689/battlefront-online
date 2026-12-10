//! Fighters' flight in the step (`sim.js`'s `moveFighters` and the obstacles `updateBegin` files, and
//! `fightermoves.js`): as the step begins, the units fighters steer round are filed by the map cells their reach
//! touches; once the units' turns are over, each fighter that came to its decision decides where to fly
//! ([`World::decide_fighters`]), every fighter keeps where it was, and those that asked fly together, each round
//! what is ahead of it ([`move_fighter`]). A fighter's firing comes with its slice, and with models, the boxes and
//! meshes fighters look ahead at: until then, as the reference without models, they look at none.

use xml::Database;

use crate::fighter_flight::{Airspace, Flight, Obstacle, PROBE_CELL, move_fighter};
use crate::fighter_turn::handling;
use crate::numbers::{or_zero, truthy};
use crate::unit_type::is_field_type;
use crate::world::World;

/// How far past a unit's reach it is filed (`PROBE_PAD`).
const PROBE_PAD: f64 = 80.0;

/// The space layers fighters look ahead at (`LOOK_LAYERS`).
const LOOK_LAYERS: [&str; 5] = ["CAPITAL", "FRIGATE", "CORVETTE", "STATICOBJECT", "SUPERCAPITAL"];

/// Whether fighters steer round a type (`inLookTree`): no field, of a layer they look ahead at.
fn in_look_tree(kind: &xml::Object<'_>) -> bool {
    let layers = kind.str("Space_Layer").to_uppercase();
    !is_field_type(kind)
        && layers
            .split(|character: char| matches!(character, '|' | ',') || js::is_space(character))
            .any(|layer| LOOK_LAYERS.contains(&layer))
}

impl World {
    /// Files the units fighters steer round as the step begins (`updateBegin`): each live one out of hyperspace of a
    /// type they look
    /// ahead at, in every probe cell within its reach and 80 past, its reach its radius or its hit radius, the
    /// greater; one of no reach is passed over. With models, the reach of its collision mesh and its box on the map.
    pub(crate) fn file_obstacles(&mut self, database: &Database) {
        self.obstacles.clear();
        self.probe_grid.clear();
        for (place, unit) in self.units.iter().enumerate() {
            if !unit.dead
                && unit.hyper.is_none()
                && database.types.at(unit.kind).is_some_and(|kind| in_look_tree(&kind))
            {
                self.obstacles.push(place);
            }
        }
        for (index, &place) in self.obstacles.iter().enumerate() {
            let unit = &self.units[place];
            let reach = js::max(js::max(or_zero(unit.radius), or_zero(unit.hit_radius)), 0.0) + PROBE_PAD;
            if reach <= PROBE_PAD {
                continue;
            }
            let first_x = ((unit.x - reach) / PROBE_CELL).floor();
            let last_x = ((unit.x + reach) / PROBE_CELL).floor();
            let first_y = ((unit.y - reach) / PROBE_CELL).floor();
            let last_y = ((unit.y + reach) / PROBE_CELL).floor();
            let mut cell_x = first_x;
            while cell_x <= last_x {
                let mut cell_y = first_y;
                while cell_y <= last_y {
                    self.probe_grid.file(cell_x, cell_y, index);
                    cell_y += 1.0;
                }
                cell_x += 1.0;
            }
        }
    }

    /// The fighters' part of the step's end (`moveFighters`, Space Battlefront's keeping out still to come): each
    /// that came to its decision decides ([`World::decide_fighters`]); every live fighter out of hyperspace that has
    /// taken a turn keeps where it was before it moves (`shiftHistory`); each live one that asked flies, then fires.
    pub(crate) fn move_fighters(&mut self, database: &Database, dt: f64) {
        let asked = self.decide_fighters(database);
        for unit in &mut self.units {
            if unit.is_fighter
                && !unit.dead
                && unit.hyper.is_none()
                && let Some([last, _]) = unit.history
            {
                unit.history = Some([[unit.x, unit.y, unit.z], last]);
            }
        }
        self.fly_fighters(database, &asked, dt);
        self.fire_fighters(database, &asked, dt);
    }

    /// Flies each live fighter that asked, in the order asked (`FighterMoves.run`), round the obstacles filed as
    /// they stand now, within the map; what it keeps of its loop, its steering clear and its turn kept. A pitch
    /// that comes out not a number is none, which reads as 0.
    fn fly_fighters(&mut self, database: &Database, asked: &[usize], dt: f64) {
        let obstacles: Vec<Obstacle> = self
            .obstacles
            .iter()
            .map(|&place| {
                let unit = &self.units[place];
                Obstacle {
                    id: u64::from(unit.id),
                    x: unit.x,
                    y: unit.y,
                    z: unit.z,
                    heading: or_zero(unit.heading),
                    pitch: or_zero(unit.pitch),
                    roll: or_zero(unit.roll),
                    scale: if truthy(unit.scale) { unit.scale } else { 1.0 },
                    cull: None,
                    look_box: None,
                    mesh: None,
                }
            })
            .collect();
        let airspace =
            Airspace { min: self.min, max: self.max, step: dt, obstacles: &obstacles, grid: &self.probe_grid };
        for &place in asked {
            let unit = &mut self.units[place];
            let (Some(wing), false) = (&mut unit.wing, unit.dead) else { continue };
            let Some(course) = wing.flight.course else { continue };
            let Some(kind) = database.types.at(unit.kind) else { continue };
            let handles = handling(database, &kind);
            let state = &mut wing.flight;
            let mut flight = Flight {
                id: u64::from(unit.id),
                x: unit.x,
                y: unit.y,
                z: unit.z,
                heading: unit.heading,
                pitch: unit.pitch,
                roll: unit.roll,
                speed: unit.speed,
                turn_rate: unit.turn_rate,
                acceleration: unit.acceleration,
                thrust: handles.thrust,
                lift: handles.lift,
                roll_rate: handles.roll,
                bank: handles.bank,
                looping: state.looping,
                avoiding: state.avoiding,
                flipped: false,
                spin: 0.0,
                yaw_rate: state.yaw_rate,
            };
            move_fighter(&airspace, &mut flight, &course);
            (state.looping, state.avoiding, state.yaw_rate) = (flight.looping, flight.avoiding, flight.yaw_rate);
            (unit.x, unit.y, unit.z, unit.heading) = (flight.x, flight.y, flight.z, flight.heading);
            unit.pitch = if flight.pitch.is_nan() { 0.0 } else { flight.pitch };
            (unit.roll, unit.speed) = (flight.roll, flight.speed);
        }
    }
}
