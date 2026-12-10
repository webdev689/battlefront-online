//! What each team sees (`sim.js`'s `updateVisibility`, short of what its page is shown): a unit's own team, the teams
//! its revealed places and its firing show it to, and any team with a unit near enough; a team that lost sight of it
//! keeps it while it stays in its fog cell for the fog's regrow time, and a structure once seen stays seen. With
//! `firedOn`, which shows a unit that fires to the team it fires on.

use xml::Database;

use crate::unit_type::number_or;
use crate::world::World;

/// The side of the cells units are filed in to be seen (`VIS_CELL`).
const SIGHT_CELL: f64 = 512.0;
/// How far a cloaked unit is seen from, and the least reach a unit is looked about.
const CLOAKED_SIGHT: f64 = 160.0;
/// How often the step looks again, in seconds (`fogTimer`).
pub const SIGHT_EVERY: f64 = 0.25;

/// When a team last saw a unit, and in which fog cell (`lastSeen`'s rows): the cell's number as the reference reckons
/// it, its cell across times 65,536 and its cell down, compared only with itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sighting {
    pub team: i32,
    pub cell: f64,
    pub at: f64,
}

/// A team a unit's firing showed it to, about the fog cell it fired from out to a number of cells, until a time
/// (`spotted`'s rows).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spotting {
    pub team: i32,
    pub cell_x: f64,
    pub cell_y: f64,
    pub cells: f64,
    pub until: f64,
}

/// A unit that looks about: its place, its team's bit, and the box of sight cells it may see into.
struct Viewer {
    place: usize,
    bit: i32,
    reach_box: [f64; 4],
}

impl World {
    /// The fog's turn in the step (`updateEnd`): every quarter second, each team's sight is worked out again.
    pub fn look_about(&mut self, database: &Database, dt: f64) {
        self.sight_timer -= dt;
        if self.sight_timer <= 0.0 {
            self.sight_timer = SIGHT_EVERY;
            self.update_sight(database);
        }
    }

    /// Works out which teams see each live unit (`updateVisibility`). Without fog every team sees every unit; the
    /// neutral side's are always seen. Otherwise a unit is seen by its own team; by the teams the fog is lifted for
    /// and whose revealed places it stands in, and those its firing showed it to while in reach, unless it is cloaked;
    /// and by a team with a unit whose sight reaches it: that unit's reveal range and its hit radius, or 160 where it
    /// is cloaked. A team that saw it keeps it while it stays in the fog cell it was last seen in, for the fog's
    /// regrow time, unless cloaked, and a structure stays seen by any team that has seen it.
    pub fn update_sight(&mut self, database: &Database) {
        let all = self.teams.iter().fold(0, |all, team| all | team.bit);
        if !self.fog {
            self.units.iter_mut().filter(|unit| !unit.dead).for_each(|unit| unit.seen_by = all);
            return;
        }
        for unit in self.units.iter_mut().filter(|unit| !unit.dead && unit.player < 0) {
            unit.seen_by = all;
        }
        let mut masks = vec![0_i32; self.units.len()];
        let (mut widest, mut span) = (0.0_f64, None::<[f64; 4]>);
        let mut targets = Vec::new();
        for (place, unit) in self.units.iter().enumerate() {
            if unit.dead || unit.player < 0 {
                continue;
            }
            let mut mask = self.team_and_bit(unit.player).1 | if unit.cloaked { 0 } else { self.fog_lifted };
            for reveal in &self.reveals {
                let (dx, dy) = (unit.x - reveal.x, unit.y - reveal.y);
                if !unit.cloaked && dx * dx + dy * dy < reveal.reach * reveal.reach {
                    mask |= self.team(reveal.team).map_or(0, |team| team.bit);
                }
            }
            if !unit.cloaked && !unit.spotted.is_empty() {
                let fog_cell = number_or(&database.constants(), "DesiredSpaceFOWCellSize", 100.0);
                let (cell_x, cell_y) = ((unit.x / fog_cell).floor(), (unit.y / fog_cell).floor());
                for spot in &unit.spotted {
                    let (dx, dy) = (cell_x - spot.cell_x, cell_y - spot.cell_y);
                    if spot.until > self.time && dx * dx + dy * dy <= spot.cells * spot.cells {
                        mask |= self.team(spot.team).map_or(0, |team| team.bit);
                    }
                }
            }
            masks[place] = mask;
            if unit.hit_radius > widest {
                widest = unit.hit_radius;
            }
            let (cell_x, cell_y) = ((unit.x / SIGHT_CELL).floor(), (unit.y / SIGHT_CELL).floor());
            if cell_x.is_finite() && cell_y.is_finite() {
                span = Some(span.map_or([cell_x, cell_x, cell_y, cell_y], |[x0, x1, y0, y1]| {
                    [js::min(x0, cell_x), js::max(x1, cell_x), js::min(y0, cell_y), js::max(y1, cell_y)]
                }));
                targets.push((place, cell_x, cell_y));
            }
        }
        if let Some(span) = span {
            let viewers = self.viewers(widest, span);
            for (place, cell_x, cell_y) in targets {
                let unit = &self.units[place];
                for viewer in &viewers {
                    let [x0, x1, y0, y1] = viewer.reach_box;
                    let inside = cell_x >= x0 && cell_x <= x1 && cell_y >= y0 && cell_y <= y1;
                    if masks[place] & viewer.bit != 0 || !inside {
                        continue;
                    }
                    let other = &self.units[viewer.place];
                    let reach = if unit.cloaked { CLOAKED_SIGHT } else { other.reveal_range + unit.hit_radius };
                    let (dx, dy) = (unit.x - other.x, unit.y - other.y);
                    if dx * dx + dy * dy <= reach * reach {
                        masks[place] |= viewer.bit;
                    }
                }
            }
        }
        self.remember_sightings(database, &masks);
    }

    /// The live units of players that look about, each with the box of sight cells it may see into: its reveal range
    /// and the widest hit radius, 160 at least, held to the cells holding anyone. One whose reach is not a number
    /// sees nothing.
    fn viewers(&self, widest: f64, span: [f64; 4]) -> Vec<Viewer> {
        let mut viewers = Vec::new();
        for (place, unit) in self.units.iter().enumerate() {
            if unit.dead || unit.player < 0 {
                continue;
            }
            let reach = js::max(unit.reveal_range + widest, CLOAKED_SIGHT);
            if reach.is_nan() || reach < 0.0 {
                continue;
            }
            let reach_box = [
                js::max(span[0], ((unit.x - reach) / SIGHT_CELL).floor()),
                js::min(span[1], ((unit.x + reach) / SIGHT_CELL).floor()),
                js::max(span[2], ((unit.y - reach) / SIGHT_CELL).floor()),
                js::min(span[3], ((unit.y + reach) / SIGHT_CELL).floor()),
            ];
            viewers.push(Viewer { place, bit: self.team_and_bit(unit.player).1, reach_box });
        }
        viewers
    }

    /// Each team that sees a unit not cloaked notes its fog cell and the time; one that does not, but saw it in the
    /// same cell within the regrow time, still sees it. A structure stays seen by every team that has seen it.
    fn remember_sightings(&mut self, database: &Database, masks: &[i32]) {
        let constants = database.constants();
        let fog_cell = number_or(&constants, "DesiredSpaceFOWCellSize", 100.0);
        let regrow = number_or(&constants, "SpaceFOWRegrowTime", 6.0);
        let teams: Vec<(i32, i32)> = self.teams.iter().map(|team| (team.id, team.bit)).collect();
        let now = self.time;
        for (place, &seen) in masks.iter().enumerate() {
            let unit = &self.units[place];
            if unit.dead || unit.player < 0 {
                continue;
            }
            let (Some(own), own_bit) = self.team_and_bit(unit.player) else { continue };
            let unit = &mut self.units[place];
            let mut mask = seen;
            if !unit.cloaked {
                let cell = (unit.x / fog_cell).floor() * 65536.0 + (unit.y / fog_cell).floor();
                for &(team, bit) in &teams {
                    if bit == own_bit || team == own {
                        continue;
                    }
                    let entry = unit.last_seen.iter_mut().find(|sighting| sighting.team == team);
                    if mask & bit != 0 {
                        match entry {
                            Some(sighting) => {
                                sighting.cell = cell;
                                sighting.at = now;
                            }
                            None => unit.last_seen.push(Sighting { team, cell, at: now }),
                        }
                    } else if entry.is_some_and(|sighting| now - sighting.at < regrow && sighting.cell == cell) {
                        mask |= bit;
                    }
                }
            }
            if unit.is_structure {
                mask |= unit.ever_seen_by;
            }
            unit.seen_by = mask;
            unit.ever_seen_by |= mask;
        }
    }

    /// Shows a unit that fired to the team of the player it fired on, under fog (`firedOn`): about the fog cell it
    /// stands in, out to its size in cells, for the fog's regrow time. Its model's size comes with the model's shape:
    /// until then it is 10, as the reference's for a unit without a model.
    pub fn fired_on(&mut self, database: &Database, place: usize, target: usize) {
        let target_player = self.units[target].player;
        let team = self.player(target_player).filter(|player| player.id >= 0).map(|player| player.team);
        let own = self.player(self.units[place].player).map(|player| player.team);
        let Some(team) = team.filter(|&team| self.fog && Some(team) != own) else { return };
        let constants = database.constants();
        let until = self.time + number_or(&constants, "SpaceFOWRegrowTime", 6.0);
        let fog_cell = number_or(&constants, "DesiredSpaceFOWCellSize", 100.0);
        let unit = &mut self.units[place];
        let (cell_x, cell_y) = ((unit.x / fog_cell).floor(), (unit.y / fog_cell).floor());
        let cells = (10.0 / fog_cell + 0.5).floor();
        let spotting = Spotting { team, cell_x, cell_y, cells, until };
        match unit.spotted.iter_mut().find(|spotted| spotted.team == team) {
            Some(spotted) => *spotted = spotting,
            None => unit.spotted.push(spotting),
        }
    }
}
