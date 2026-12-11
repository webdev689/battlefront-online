//! A company let out round the place it was asked for (`land.js`'s `unloadGrid`): its teams and lone members spread
//! in rows facing the way it faces, each on open ground clear of the others and of units already near.
//!
//! Units walking out of a structure (`from`, `walkOut`) come with orders; squads' boxes, units' paths and units
//! inside others with movement and transports.

use std::f64::consts::PI;

use js::{hypot, max, min};
use xml::Database;

use crate::member::or;
use crate::spawn::holds;
use crate::unit::LandUnit;
use crate::world::LandWorld;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Axis {
    Along,
    Across,
}

impl Axis {
    const fn name(self) -> &'static str {
        match self {
            Self::Along => "Custom_Hard_XExtent",
            Self::Across => "Custom_Hard_YExtent",
        }
    }
}

/// How far a soldier reaches from its middle along an axis (`soldierExtent`): its type's, scaled, else its model's
/// box across the other axis, else 2.
fn soldier_extent(database: &Database, unit: &LandUnit, axis: Axis) -> f64 {
    let Some(kind) = database.types.at(unit.object_type) else { return 2.0 };
    let scale = or(kind.num("Scale_Factor").unwrap_or(1.0), 1.0);
    let given = kind.num(axis.name()).unwrap_or(0.0);
    if given > 0.0 {
        return given * scale;
    }
    let Some([least, most]) = unit.model_box else { return 2.0 };
    let across = if axis == Axis::Across { 0 } else { 1 };
    or(max(most[across].abs(), least[across].abs()) * scale, 2.0)
}

/// How far a unit's body reaches along an axis (`hardExtent`): its type's, scaled, else a soldier's reach or its body.
pub(crate) fn hard_extent(database: &Database, unit: &LandUnit, axis: Axis) -> f64 {
    let Some(kind) = database.types.at(unit.object_type) else { return 10.0 };
    let given = kind.num(axis.name()).unwrap_or(0.0);
    if given > 0.0 {
        given * or(kind.num("Scale_Factor").unwrap_or(1.0), 1.0)
    } else if unit.foot {
        soldier_extent(database, unit, axis)
    } else {
        or(unit.body, 10.0)
    }
}

/// A team or a lone member let out together, and the room it takes along and across.
struct Entry {
    units: Vec<u32>,
    along: f64,
    across: f64,
}

/// A spot taken and how far it keeps others off.
struct Taken {
    x: f64,
    y: f64,
    reach: f64,
}

impl LandWorld {
    fn spacing(&self, database: &Database, unit: &LandUnit) -> f64 {
        database.types.at(unit.object_type).map_or(0.0, |kind| kind.num("FormationSpacing").unwrap_or(0.0)) * 20.0
    }

    fn entries(&self, database: &Database, made: &[u32]) -> Option<Vec<Entry>> {
        let mut entries = Vec::new();
        for id in made {
            let squad = self.squads.iter().find(|squad| squad.id == *id)?;
            if squad.script_position.is_some() {
                return None;
            }
            let members: Vec<&LandUnit> =
                squad.members.iter().filter_map(|&id| self.unit(id)).filter(|unit| !unit.dead).collect();
            let team = members.len() > 1
                && members.iter().all(|unit| {
                    let kind = database.types.at(unit.object_type);
                    let behaviour = kind.map_or("", |kind| kind.str("LandBehavior"));
                    unit.foot && !unit.flies && holds(behaviour, "LAND_TEAM_INFANTRY_LOCOMOTOR")
                });
            if team {
                let (mut x, mut y, mut gap) = (0.0, 0.0, 0.0);
                for unit in &members {
                    x = max(x, soldier_extent(database, unit, Axis::Along));
                    y = max(y, soldier_extent(database, unit, Axis::Across));
                    gap = max(gap, self.spacing(database, unit));
                }
                let columns = (members.len() as f64).sqrt().ceil();
                let rows = (members.len() as f64 / columns).ceil();
                entries.push(Entry {
                    units: members.iter().map(|unit| unit.id).collect(),
                    along: 1.5 * (rows * (2.0 * x + gap) - gap),
                    across: 1.5 * (columns * (2.0 * y + gap) - gap),
                });
            } else {
                for unit in members {
                    let gap = self.spacing(database, unit);
                    entries.push(Entry {
                        units: vec![unit.id],
                        along: 2.0 * soldier_extent(database, unit, Axis::Along) + gap,
                        across: 2.0 * soldier_extent(database, unit, Axis::Across) + gap,
                    });
                }
            }
        }
        Some(entries)
    }

    /// Lets the squads just made out round a place, facing a way (`unloadGrid`, without a structure to walk out of).
    pub(crate) fn unload_grid(&mut self, database: &Database, made: &[u32], x: f64, y: f64, heading: f64) {
        let Some(entries) = self.entries(database, made) else { return };
        if entries.is_empty() {
            return;
        }
        let count = entries.len() as f64;
        let along = entries.iter().fold(f64::NEG_INFINITY, |most, entry| max(most, entry.along));
        let across = entries.iter().fold(f64::NEG_INFINITY, |most, entry| max(most, entry.across));
        let side = max(400.0, count * along * across * 1.8).sqrt();
        let per = max(1.0, (side / across).floor());
        let rows = (count / per).ceil();
        let (cosine, sine) = (libm::cos(heading), libm::sin(heading));
        let mut placed: Vec<Taken> = Vec::new();
        let square = |value: f64| value * value;
        let near = |at_x: f64, at_y: f64| square(at_x - x) + square(at_y - y) <= square(side + 400.0);
        for squad in self.squads.iter().filter(|squad| !made.contains(&squad.id)) {
            for unit in squad.members.iter().filter_map(|&id| self.unit(id)) {
                if unit.dead || unit.flies || !near(unit.x, unit.y) {
                    continue;
                }
                let extent =
                    hypot(&[hard_extent(database, unit, Axis::Along), hard_extent(database, unit, Axis::Across)]);
                let reach = max(max(10.0, or(unit.hit_radius, 0.0)), extent);
                placed.push(Taken { x: unit.x, y: unit.y, reach });
            }
        }
        for (index, entry) in entries.iter().enumerate() {
            let row = (index as f64 / per).floor();
            let in_row = min(per, count - row * per);
            let forward = ((rows - 1.0) / 2.0 - row) * along;
            let sideways = (index as f64 % per - (in_row - 1.0) / 2.0) * (side / in_row);
            let (goal_x, goal_y) = (x + cosine * forward - sine * sideways, y + sine * forward + cosine * sideways);
            let units: Vec<&LandUnit> = entry.units.iter().filter_map(|&id| self.unit(id)).collect();
            let need = units.iter().fold(f64::NEG_INFINITY, |most, unit| max(most, f64::from(unit.need.max(1)))) as u32;
            let room = min(entry.along, entry.across) / 2.0;
            let reach = hypot(&[entry.along, entry.across]) / 2.0;
            let free = |spot_x: f64, spot_y: f64| {
                self.is_open(spot_x, spot_y, need)
                    && !placed
                        .iter()
                        .any(|taken| square(taken.x - spot_x) + square(taken.y - spot_y) < square(taken.reach + reach))
            };
            let mut at = None;
            'rings: for ring in 0..=6 {
                let spots = if ring == 0 { 1 } else { 8 * ring };
                for step in 0..spots {
                    let angle = (f64::from(step) / f64::from(spots)) * PI * 2.0;
                    let ring = f64::from(ring);
                    let spot = [goal_x + libm::cos(angle) * ring * room, goal_y + libm::sin(angle) * ring * room];
                    if free(spot[0], spot[1]) {
                        at = Some(spot);
                        break 'rings;
                    }
                }
            }
            let at = at.or_else(|| self.nearest_open(goal_x, goal_y, need, None)).unwrap_or([goal_x, goal_y]);
            placed.push(Taken { x: at[0], y: at[1], reach });
            let middle_x = units.iter().fold(0.0, |sum, unit| sum + unit.x) / units.len() as f64;
            let middle_y = units.iter().fold(0.0, |sum, unit| sum + unit.y) / units.len() as f64;
            let moved: Vec<(u32, [f64; 2])> = units
                .iter()
                .map(|unit| {
                    let (mut to_x, mut to_y) = (at[0] + unit.x - middle_x, at[1] + unit.y - middle_y);
                    let need = unit.need.max(1);
                    if !self.is_open(to_x, to_y, need) {
                        [to_x, to_y] = self.nearest_open(to_x, to_y, need, None).unwrap_or(at);
                    }
                    (unit.id, [to_x, to_y])
                })
                .collect();
            for (id, [to_x, to_y]) in moved {
                if let Some(unit) = self.unit_mut(id) {
                    (unit.x, unit.y) = (to_x, to_y);
                }
            }
        }
    }
}
