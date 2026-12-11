//! What a player is shown (`land.js`'s `updateSight`, `markViewCells` and `viewFogged`): which units, and which fog
//! cells were seen and when. The reference works this out for its one local player; the room keeps a view for each
//! player, with what that player saw last and which structures it has seen (Claude's call; the land note, Sight).
//!
//! Whether a shot is hidden (`shotHidden`) comes with shots (slice 14).

use std::collections::{BTreeMap, BTreeSet};

use js::{max, min};
use maps::{Ground, Terrain};
use xml::Database;

use crate::sight::{ABOVE_ALL, Eye, EyeGrid, Glimpse, counting, eyes_see, fog_cell_of};
use crate::world::LandWorld;

/// The fog's cells over the play area and a cell round it, each with when it was last seen (`viewCells`); `all`
/// where the side sees everything.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewCells {
    pub column: f64,
    pub row: f64,
    pub columns: f64,
    pub rows: f64,
    pub seen_at: Vec<f64>,
    pub all: bool,
}

/// A player's view of the battle: its side, its eyes' places and reaches (none where it sees everything), the fog's
/// cells, whether each unit is shown, by number, and what it saw last of each and the structures it has seen.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub side: i32,
    pub eyes: Option<Vec<[f64; 3]>>,
    pub cells: Option<ViewCells>,
    pub seen: BTreeMap<u32, bool>,
    last_seen: BTreeMap<u32, Glimpse>,
    ever_seen: BTreeSet<u32>,
}

impl View {
    #[must_use]
    pub const fn new(side: i32) -> Self {
        Self {
            side,
            eyes: None,
            cells: None,
            seen: BTreeMap::new(),
            last_seen: BTreeMap::new(),
            ever_seen: BTreeSet::new(),
        }
    }
}

/// The place in a grid's values of a number reckoned as the reference reckons it, where there is one.
fn slot(at: f64, length: usize) -> Option<usize> {
    (at >= 0.0 && at < length as f64 && at.fract() == 0.0).then_some(at as usize)
}

impl LandWorld {
    /// Works out a player's view (`updateSight`): its eyes are its allies' live units, their points, their pings and
    /// the reveals made to its team, a reveal of a million or more, or the battle's revealing all, showing everything;
    /// reveals that ended or whose script lapsed are dropped. An ally's unit is shown; another, not cloaked, where its
    /// firing showed it to an ally or an eye sees it, or where it was seen and stays in its fog cell for the fog's
    /// regrow time; a structure once seen stays shown. Then the fog's cells are marked.
    pub fn update_sight(&mut self, database: &Database, terrain: &Terrain, raised: &Ground, view: &mut View) {
        self.note_sight(database);
        let (side, now) = (view.side, self.time);
        let mut eyes: Vec<Eye> = self
            .units
            .iter()
            .filter(|unit| !unit.dead && self.ally(unit.side, side))
            .map(|unit| self.eye_of(database, unit))
            .collect();
        let points = self.points.iter().filter(|point| point.side >= 0 && self.ally(point.side, side));
        eyes.extend(points.map(Self::point_eye));
        eyes.extend(self.pings.iter().filter(|ping| self.ally(ping.side, side)).map(|ping| Eye {
            x: ping.x,
            y: ping.y,
            reach_squared: ping.radius * ping.radius,
            height: ABOVE_ALL,
        }));
        let mut all =
            usize::try_from(side).ok().and_then(|side| self.reveal_until.get(side)).is_some_and(|&until| until > now);
        if !self.reveals.is_empty() {
            self.reveals.retain(|reveal| reveal.until > now && !reveal.lapsed);
            for reveal in self.reveals.iter().filter(|reveal| Some(reveal.team) == self.team_of(side)) {
                if reveal.radius >= 1e6 {
                    all = true;
                } else {
                    let reach_squared = reveal.radius * reveal.radius;
                    eyes.push(Eye { x: reveal.x, y: reveal.y, reach_squared, height: ABOVE_ALL });
                }
            }
        }
        view.eyes = (!all).then(|| eyes.iter().map(|eye| [eye.x, eye.y, eye.reach_squared.sqrt()]).collect());
        let grid = EyeGrid::new(if all { &[] } else { &eyes });
        let (fog_cell, regrow) = (Self::fog_cell(database), Self::fog_regrow(database));
        for unit in &self.units {
            if self.ally(unit.side, side) {
                view.seen.insert(unit.id, true);
                continue;
            }
            let mut seen = all;
            if !seen && !unit.cloaked {
                let (column, row) = ((unit.x / fog_cell).floor(), (unit.y / fog_cell).floor());
                seen = unit.spotted.iter().any(|spot| {
                    let (dx, dy) = (column - spot.cell_x, row - spot.cell_y);
                    spot.until > now && self.ally(spot.side, side) && dx * dx + dy * dy <= spot.cells * spot.cells
                });
            }
            if !seen && !unit.cloaked {
                seen = eyes_see(terrain, raised, &grid, unit);
            }
            if !unit.cloaked {
                let cell = fog_cell_of(unit.x, unit.y, fog_cell);
                if seen {
                    view.last_seen.insert(unit.id, Glimpse { at: now, cell });
                } else if view.last_seen.get(&unit.id).is_some_and(|last| now - last.at < regrow && last.cell == cell) {
                    seen = true;
                }
            }
            if seen && unit.structure {
                view.ever_seen.insert(unit.id);
            }
            let shown = (seen && !unit.cloaked) || (unit.structure && view.ever_seen.contains(&unit.id));
            view.seen.insert(unit.id, shown);
        }
        self.mark_view_cells(database, view);
    }

    /// Marks the fog's cells each eye sees, out to its reach and half a cell, and those round units whose firing
    /// showed them to the player's allies, as seen now (`markViewCells`). The grid is made anew where the play area's
    /// cells changed; a map with no play area has none.
    fn mark_view_cells(&self, database: &Database, view: &mut View) {
        let (Some(least), Some(most)) = (self.ground.play_min, self.ground.play_max) else { return };
        let fog_cell = Self::fog_cell(database);
        let column = (least[0] / fog_cell).floor() - 1.0;
        let row = (least[1] / fog_cell).floor() - 1.0;
        let columns = (most[0] / fog_cell).floor() + 2.0 - column;
        let rows = (most[1] / fog_cell).floor() + 2.0 - row;
        let same = view.cells.as_ref().is_some_and(|cells| {
            cells.column == column && cells.row == row && cells.columns == columns && cells.rows == rows
        });
        if !same {
            let count = columns * rows;
            let length = if count >= 0.0 && count.is_finite() { count as usize } else { 0 };
            let seen_at = vec![f64::NEG_INFINITY; length];
            view.cells = Some(ViewCells { column, row, columns, rows, seen_at, all: false });
        }
        let Some(cells) = view.cells.as_mut() else { return };
        cells.all = view.eyes.is_none();
        let Some(eyes) = &view.eyes else { return };
        let (now, length) = (self.time, cells.seen_at.len());
        for &[x, y, reach] in eyes {
            let reach_cells = (reach / fog_cell).ceil();
            let (across, down) = ((x / fog_cell).floor() - column, (y / fog_cell).floor() - row);
            let within = reach / fog_cell + 0.5;
            let within = within * within;
            let (first, last) = (max(-reach_cells, -across), min(reach_cells, columns - 1.0 - across));
            for j in counting(max(-reach_cells, -down), min(reach_cells, rows - 1.0 - down)) {
                let start = (down + j) * columns + across;
                for i in counting(first, last).filter(|&i| i * i + j * j <= within) {
                    if let Some(at) = slot(start + i, length) {
                        cells.seen_at[at] = now;
                    }
                }
            }
        }
        for unit in self.units.iter().filter(|unit| !unit.dead) {
            for spot in unit.spotted.iter().filter(|spot| spot.until > now && self.ally(spot.side, view.side)) {
                for j in counting(-spot.cells, spot.cells) {
                    for i in counting(-spot.cells, spot.cells) {
                        let (across, down) = (spot.cell_x + i - column, spot.cell_y + j - row);
                        let inside = across >= 0.0 && down >= 0.0 && across < columns && down < rows;
                        if i * i + j * j <= spot.cells * spot.cells
                            && inside
                            && let Some(at) = slot(down * columns + across, length)
                        {
                            cells.seen_at[at] = now;
                        }
                    }
                }
            }
        }
    }

    /// Whether a place is in the fog for a player (`viewFogged`): not before its view is worked out or where it sees
    /// everything; off the grid always; else where its cell was last seen the fog's regrow time ago or more.
    #[must_use]
    pub fn view_fogged(&self, database: &Database, view: &View, x: f64, y: f64) -> bool {
        let Some(cells) = view.cells.as_ref().filter(|cells| !cells.all) else { return false };
        let fog_cell = Self::fog_cell(database);
        let (across, down) = ((x / fog_cell).floor() - cells.column, (y / fog_cell).floor() - cells.row);
        if across < 0.0 || down < 0.0 || across >= cells.columns || down >= cells.rows {
            return true;
        }
        let seen_at = slot(down * cells.columns + across, cells.seen_at.len()).map_or(f64::NAN, |at| cells.seen_at[at]);
        self.time - seen_at >= Self::fog_regrow(database)
    }
}
