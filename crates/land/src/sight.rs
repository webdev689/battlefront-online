//! What each team sees, for the rules (`land.js`'s `teamSight`, `sightOf`, `eyesSee`, `gridEyes`, `sightLine` and
//! `firedOn`): every quarter second each team's eyes (its units, its pings and the places revealed to it) are looked
//! through, and each unit of another team they see notes when and in which fog cell that team saw it last.
//!
//! What a unit's eyes see is not yet changed by the weather or combat modifiers (`sightMod`, slice 11).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use js::{hypot, max, min};
use maps::{Ground, Terrain, height_at};
use xml::Database;

use crate::points::CapturePoint;
use crate::spawn::{behaviour, holds_word};
use crate::unit::LandUnit;
use crate::world::LandWorld;

/// The side of the cells eyes are filed in, so a unit asks only the eyes of its own cell (`EYE_CELL`).
const EYE_CELL: f64 = 256.0;
/// How often each team looks again, in seconds.
const SIGHT_EVERY: f64 = 0.25;
/// An eye this high sees over any ground: pings' and reveals'.
pub(crate) const ABOVE_ALL: f64 = 1e6;

/// When a team last saw a unit, and the fog cell it stood in then, its column times 65,536 and its row (`vis`'s
/// entries, and `lastSeen`'s).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glimpse {
    pub at: f64,
    pub cell: f64,
}

/// A side a unit's firing showed it to: round the fog cell it fired from, out to a count of cells, until a time
/// (`spotted`'s entries).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub side: i32,
    pub cell_x: f64,
    pub cell_y: f64,
    pub cells: f64,
    pub until: f64,
}

/// A place an ability shows a side, out to a radius, until a time (`pings`' entries).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ping {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub side: i32,
    pub until: f64,
}

/// A place a script reveals to a team, out to a radius, until a time (`reveals`' entries); a radius of a million or
/// more reveals everything to the side looking. `lapsed` is whether the script that made it is over or has begun
/// again (`by`'s `state` and `env`), which the script host marks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reveal {
    pub team: i32,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub until: f64,
    pub lapsed: bool,
}

/// An eye: its place, how far it sees, squared, and how high it looks from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Eye {
    pub x: f64,
    pub y: f64,
    pub reach_squared: f64,
    pub height: f64,
}

/// Eyes filed by the cells their sight overlaps, and those that see too far to file (`gridEyes`).
pub(crate) struct EyeGrid {
    cells: BTreeMap<u64, Vec<Eye>>,
    far: Vec<Eye>,
}

/// A cell's key as the reference reckons it (`eyeKey`).
fn eye_key(column: f64, row: f64) -> u64 {
    ((column + 32768.0) * 65536.0 + row + 32768.0 + 0.0).to_bits()
}

/// The whole numbers from one to another, as a loop counting up by one reaches them; none past where adding one no
/// longer changes the count, where the reference's loop never ends.
pub(crate) fn counting(from: f64, to: f64) -> impl Iterator<Item = f64> {
    std::iter::successors(Some(from), |&at| (at + 1.0 > at).then_some(at + 1.0)).take_while(move |&at| at <= to)
}

impl EyeGrid {
    pub(crate) fn new(eyes: &[Eye]) -> Self {
        let mut grid = Self { cells: BTreeMap::new(), far: Vec::new() };
        for &eye in eyes {
            let reach = eye.reach_squared.sqrt() + 1.0;
            if reach.partial_cmp(&(EYE_CELL * 4.0)).is_none_or(Ordering::is_gt) {
                grid.far.push(eye);
                continue;
            }
            let columns = ((eye.x - reach) / EYE_CELL).floor()..=((eye.x + reach) / EYE_CELL).floor();
            let rows = ((eye.y - reach) / EYE_CELL).floor()..=((eye.y + reach) / EYE_CELL).floor();
            for column in counting(*columns.start(), *columns.end()) {
                for row in counting(*rows.start(), *rows.end()) {
                    grid.cells.entry(eye_key(column, row)).or_default().push(eye);
                }
            }
        }
        grid
    }
}

/// Whether nothing stands between an eye and a unit (`sightLine`): near, or from an eye above all, always; else the
/// ground at up to seven points along the line may not rise more than 4 above it, the unit seen at its aim's height
/// (8 where it has none) times 1.2, 8 at least.
fn sight_line(terrain: &Terrain, raised: &Ground, eye: &Eye, unit: &LandUnit) -> bool {
    let aim = if unit.aim_z.is_nan() || unit.aim_z == 0.0 { 8.0 } else { unit.aim_z };
    let target = unit.z + max(8.0, aim * 1.2);
    let distance = hypot(&[unit.x - eye.x, unit.y - eye.y]);
    if distance < 60.0 || eye.height > 1e5 {
        return true;
    }
    let steps = min(8.0, (distance / 45.0).ceil());
    counting(1.0, steps).take_while(|&step| step < steps).all(|step| {
        let share = step / steps;
        let ground = height_at(terrain, raised, eye.x + (unit.x - eye.x) * share, eye.y + (unit.y - eye.y) * share);
        ground.partial_cmp(&(eye.height + (target - eye.height) * share + 4.0)) != Some(Ordering::Greater)
    })
}

/// Whether any eye sees a unit (`eyesSee`): within its reach, and in a clear line unless the unit flies.
pub(crate) fn eyes_see(terrain: &Terrain, raised: &Ground, grid: &EyeGrid, unit: &LandUnit) -> bool {
    let key = eye_key((unit.x / EYE_CELL).floor(), (unit.y / EYE_CELL).floor());
    let near = grid.cells.get(&key).map_or(&[][..], Vec::as_slice);
    near.iter().chain(&grid.far).any(|eye| {
        let (dx, dy) = (unit.x - eye.x, unit.y - eye.y);
        dx * dx + dy * dy <= eye.reach_squared && (unit.flies || sight_line(terrain, raised, eye, unit))
    })
}

/// A place's fog cell, its column times 65,536 and its row.
pub(crate) fn fog_cell_of(x: f64, y: f64, fog_cell: f64) -> f64 {
    (x / fog_cell).floor() * 65536.0 + (y / fog_cell).floor()
}

/// Whether a type is hidden by the fog (`HIDE_WHEN_FOGGED` or `TEAM` among its behaviours, as words).
fn fogged(database: &Database, unit: &LandUnit) -> bool {
    database.types.at(unit.object_type).is_some_and(|kind| {
        let behaviours = behaviour(&kind);
        holds_word(&behaviours, "HIDE_WHEN_FOGGED") || holds_word(&behaviours, "TEAM")
    })
}

impl LandWorld {
    /// Whether two sides are one or on one team (`ally`).
    #[must_use]
    pub fn ally(&self, first: i32, second: i32) -> bool {
        first == second || self.team_of(first).is_some_and(|team| self.team_of(second) == Some(team))
    }

    /// A side's team; none for a side out of the list.
    #[must_use]
    pub fn team_of(&self, side: i32) -> Option<i32> {
        usize::try_from(side).ok().and_then(|side| self.team.get(side)).copied()
    }

    /// The side of the fog's cells (`DesiredLandFOWCellSize`, 15 by default).
    pub(crate) fn fog_cell(database: &Database) -> f64 {
        database.constants().num("DesiredLandFOWCellSize").unwrap_or(15.0)
    }

    /// How long a place stays seen once no eye sees it (`LandFOWRegrowTime`, 6 by default).
    pub(crate) fn fog_regrow(database: &Database) -> f64 {
        database.constants().num("LandFOWRegrowTime").unwrap_or(6.0)
    }

    /// Each unit's reveal range, read once from its type (`Land_FOW_Reveal_Range`, 150 by default).
    pub(crate) fn note_sight(&mut self, database: &Database) {
        for unit in &mut self.units {
            if unit.sight.is_none() {
                let kind = database.types.at(unit.object_type);
                unit.sight = Some(kind.and_then(|kind| kind.num("Land_FOW_Reveal_Range")).unwrap_or(150.0));
            }
        }
        for point in &mut self.points {
            if point.sight.is_none() {
                let kind = database.types.at(point.object_type);
                point.sight = Some(kind.and_then(|kind| kind.num("Land_FOW_Reveal_Range")).unwrap_or(250.0));
            }
        }
    }

    /// A held point's eye: its reveal range (250 by default), from 30 above it.
    pub(crate) fn point_eye(point: &CapturePoint) -> Eye {
        let reach = point.sight.unwrap_or(250.0);
        Eye { x: point.x, y: point.y, reach_squared: reach * reach, height: point.z + 30.0 }
    }

    /// A unit's eye: its reveal range by what its sight is multiplied by (a structure's unchanged), from its aim's
    /// height times 1.5, 8 at least.
    pub(crate) fn eye_of(&self, database: &Database, unit: &LandUnit) -> Eye {
        let by = if unit.structure { 1.0 } else { self.sight_mod(database, unit) };
        let reach = unit.sight.unwrap_or(150.0) * by;
        Eye { x: unit.x, y: unit.y, reach_squared: reach * reach, height: unit.z + max(8.0, unit.aim_z * 1.5) }
    }

    /// Whether a side sees a unit (`sightOf`): its own team's, the unplayed's, and those of types the fog does not
    /// hide always; else one its team saw, a structure once seen, any other within 0.3 seconds or while it stays in
    /// the fog cell it was seen in, for the fog's regrow time.
    #[must_use]
    pub fn sight_of(&self, database: &Database, side: i32, unit: &LandUnit) -> bool {
        let Some(team) = self.team_of(side) else { return true };
        if unit.side < 0 || self.team_of(unit.side) == Some(team) || !fogged(database, unit) {
            return true;
        }
        let Some(glimpse) = unit.vis.get(&team) else { return false };
        if unit.structure || self.time - glimpse.at <= 0.3 {
            return true;
        }
        self.time - glimpse.at < Self::fog_regrow(database)
            && glimpse.cell == fog_cell_of(unit.x, unit.y, Self::fog_cell(database))
    }

    /// Each team's look about, every quarter second while the fog is on (`teamSight`): a team the battle reveals all to
    /// sees every live unit; else its eyes are its live units, its points, its pings and the reveals made to it, and
    /// each live unit of another team, not cloaked, is seen where its firing showed it to the team or an eye sees it.
    pub fn team_sight(&mut self, database: &Database, terrain: &Terrain, raised: &Ground) {
        let next = if self.sight_at.is_nan() { 0.0 } else { self.sight_at };
        if !self.fog_on || self.time < next {
            return;
        }
        self.sight_at = self.time + SIGHT_EVERY;
        self.note_sight(database);
        let fog_cell = Self::fog_cell(database);
        let mut done = Vec::new();
        for side in 0..self.team.len() {
            let team = self.team[side];
            if done.contains(&team) {
                continue;
            }
            done.push(team);
            let now = self.time;
            if self.reveal_until.get(side).is_some_and(|&until| until > now) {
                for unit in self.units.iter_mut().filter(|unit| !unit.dead) {
                    unit.vis.insert(team, Glimpse { at: now, cell: fog_cell_of(unit.x, unit.y, fog_cell) });
                }
                continue;
            }
            let grid = EyeGrid::new(&self.team_eyes(database, team));
            let seen: Vec<usize> = (0..self.units.len())
                .filter(|&place| {
                    let unit = &self.units[place];
                    if unit.dead || self.team_of(unit.side) == Some(team) || unit.cloaked {
                        return false;
                    }
                    let spotted = unit.spotted.iter().any(|spot| {
                        let (column, row) = ((unit.x / fog_cell).floor(), (unit.y / fog_cell).floor());
                        let (dx, dy) = (column - spot.cell_x, row - spot.cell_y);
                        spot.until > now
                            && self.team_of(spot.side) == Some(team)
                            && dx * dx + dy * dy <= spot.cells * spot.cells
                    });
                    spotted || eyes_see(terrain, raised, &grid, unit)
                })
                .collect();
            for place in seen {
                let unit = &mut self.units[place];
                unit.vis.insert(team, Glimpse { at: now, cell: fog_cell_of(unit.x, unit.y, fog_cell) });
            }
        }
    }

    /// A team's eyes: its live units', its points', its pings' and those of the reveals made to it that last.
    fn team_eyes(&self, database: &Database, team: i32) -> Vec<Eye> {
        let ours = |side: i32| self.team_of(side) == Some(team);
        let units =
            self.units.iter().filter(|unit| !unit.dead && ours(unit.side)).map(|unit| self.eye_of(database, unit));
        let points = self.points.iter().filter(|point| point.side >= 0 && ours(point.side)).map(Self::point_eye);
        let pings = self.pings.iter().filter(|ping| ours(ping.side)).map(|ping| Eye {
            x: ping.x,
            y: ping.y,
            reach_squared: ping.radius * ping.radius,
            height: ABOVE_ALL,
        });
        let reveals =
            self.reveals.iter().filter(|reveal| reveal.until > self.time && reveal.team == team).map(|reveal| Eye {
                x: reveal.x,
                y: reveal.y,
                reach_squared: reveal.radius * reveal.radius,
                height: ABOVE_ALL,
            });
        units.chain(points).chain(pings).chain(reveals).collect()
    }

    /// Shows a unit that fired to the side it fired on, where that side is not its ally (`firedOn`): round the fog
    /// cell it fired from, out to its model's radius (half its box's widest across, by its scale; 10 for none) in
    /// cells, for the fog's regrow time.
    pub fn fired_on(&mut self, database: &Database, shooter: u32, target: u32) {
        let (Some(shooter_side), Some(target_side)) =
            (self.unit(shooter).map(|unit| unit.side), self.unit(target).map(|unit| unit.side))
        else {
            return;
        };
        if target_side < 0 || self.ally(target_side, shooter_side) {
            return;
        }
        let until = self.time + Self::fog_regrow(database);
        let fog_cell = Self::fog_cell(database);
        let Some(unit) = self.unit_mut(shooter) else { return };
        let radius = unit.model_box.map_or(0.0, |[least, most]| max(most[0] - least[0], most[1] - least[1]) / 2.0);
        let size = if radius.is_nan() || radius == 0.0 { 10.0 } else { radius * unit.scale };
        let spot = Spot {
            side: target_side,
            cell_x: (unit.x / fog_cell).floor(),
            cell_y: (unit.y / fog_cell).floor(),
            cells: (size / fog_cell + 0.5).floor(),
            until,
        };
        match unit.spotted.iter_mut().find(|spotted| spotted.side == target_side) {
            Some(spotted) => *spotted = spot,
            None => unit.spotted.push(spot),
        }
    }
}
