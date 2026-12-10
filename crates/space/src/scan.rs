//! A unit's scan (`sim.js`'s `scan` and `holdScan`): the enemies it lists and the one it targets. The lists the step's
//! scans read are gathered as the step begins (`scanjobs.js`'s `ScanAhead`), from where the units stand then and what
//! they were seen by: the reference gathers them on its job threads, and a scan reads them in place of looking itself.

use tactical::{priority_of, priority_set};
use xml::Database;

use crate::orders::OrderKind;
use crate::unit::Unit;
use crate::unit_grid::{UNIT_PAD, UnitGrid};
use crate::unit_type::number_or;
use crate::world::World;

/// Beyond how many units, and how many scans in a step, the step gathers no more ahead (`CAP_UNITS`, `CAP_REQS`).
const MOST_UNITS: usize = 1 << 15;
const MOST_SCANS: usize = 1 << 15;
/// How much beyond its longest reach a unit lists enemies.
const SCAN_BEYOND: f64 = 250.0;

/// The enemies gathered as the step began for each unit due to scan, by the unit's place (`ScanAhead`'s results).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScanAhead {
    lists: Vec<(usize, Vec<usize>)>,
}

impl ScanAhead {
    /// Gathers, for each unit due to scan in a step of `dt` seconds (live, out of hyperspace, of a player, with weapons
    /// or in a squadron, not a fighter, its scan's timer running out), the units it may list as the unit grid filed
    /// them: live, in the battle, of a player, a target, of another team, seen by its team and within its reach and
    /// 250 more on the plane, in their order. None past 32,768 units, and at most 32,768 scans. The reference passes
    /// over a ship that shows while it finishes its jump, which its scans list; that fault is mended.
    #[must_use]
    pub fn gather(world: &World, grid: &UnitGrid, dt: f64) -> Self {
        let units = &world.units;
        let mut lists = Vec::new();
        if units.len() > MOST_UNITS {
            return Self { lists };
        }
        let due = |unit: &Unit| {
            let armed = unit.has_weapons || unit.wing.is_some();
            let waits = unit.dead || unit.hyper.is_some();
            !waits && unit.player >= 0 && armed && !unit.is_fighter && unit.scan_timer - dt <= 0.0
        };
        for (place, unit) in units.iter().enumerate().filter(|(_, unit)| due(unit)).take(MOST_SCANS) {
            let (team, bit) = world.team_and_bit(unit.player);
            let reach = unit.max_range + SCAN_BEYOND;
            let mut list = Vec::new();
            for [cell_x, cell_y] in grid.cells_near(unit.x, unit.y, reach + UNIT_PAD) {
                for &other_place in grid.filed(cell_x, cell_y) {
                    let other = &units[other_place];
                    let (other_team, _) = world.team_and_bit(other.player);
                    let out = other.player < 0 || !other.targetable_unit || other.in_jump();
                    if out || other_team == team || other.seen_by & bit == 0 {
                        continue;
                    }
                    let (dx, dy) = (unit.x - other.x, unit.y - other.y);
                    if dx * dx + dy * dy <= reach * reach {
                        list.push(other_place);
                    }
                }
            }
            list.sort_unstable();
            lists.push((place, list));
        }
        Self { lists }
    }

    /// The list gathered for a unit, once.
    pub fn take(&mut self, place: usize) -> Option<Vec<usize>> {
        let found = self.lists.iter().position(|(asking, _)| *asking == place)?;
        Some(self.lists.swap_remove(found).1)
    }
}

impl Unit {
    /// The health left to take before it dies (`toKill`): its hull's, or its destroyable hardpoints' standing where
    /// they carry its health.
    #[must_use]
    pub fn to_kill(&self) -> f64 {
        if !self.hardpoints_driven {
            return self.health;
        }
        let standing = self.hardpoints.iter().filter(|hardpoint| hardpoint.destroyable && hardpoint.health > 0.0);
        standing.fold(0.0, |sum, hardpoint| sum + hardpoint.health)
    }
}

impl World {
    /// What the step does for its units' turns as it begins (`updateBegin`), as far as ported: its launches are counted
    /// from none, the units fighters steer round are filed ([`World::file_obstacles`]), the live units are filed by
    /// cell, the enemies of the scans due are gathered, what waits and is due happens, the places abilities revealed
    /// whose time is up go, and the units that stand in ships' way are filed for the path finder
    /// ([`World::file_solids`]).
    pub fn begin_turns(&mut self, database: &Database, dt: f64) {
        self.launches = 0;
        self.file_obstacles(database);
        self.file_units();
        if let Some(grid) = &self.unit_grid {
            self.scan_ahead = ScanAhead::gather(self, grid, dt);
        }
        self.run_timers(database);
        let now = self.time;
        self.reveals.retain(|reveal| reveal.until > now);
        self.file_solids(database);
    }

    /// What the step does once its units' turns are over (`updateEnd`), as far as ported: the fighters decide and fly
    /// ([`World::move_fighters`]), the gathered enemies no scan read are dropped, each live squadron takes its turn
    /// ([`World::update_squad`]), the shots in flight take their step ([`World::update_projectiles`]), and every
    /// quarter second each team's sight is worked out again.
    pub fn end_turns(&mut self, database: &Database, dt: f64) {
        self.move_fighters(database, dt);
        self.scan_ahead = ScanAhead::default();
        for place in 0..self.squads.len() {
            if !self.squads[place].dead {
                self.update_squad(database, place, dt);
            }
        }
        self.update_projectiles(database, dt);
        self.look_about(database, dt);
    }

    /// A player's team and its bit: none and 0 for a player the world lacks.
    pub(crate) fn team_and_bit(&self, player: i32) -> (Option<i32>, i32) {
        let team = self.player(player).map(|player| player.team);
        (team, team.and_then(|team| self.team(team)).map_or(0, |team| team.bit))
    }

    /// The damage a unit is taking by the second now (`damageRate`): what it took when last hit, fading by e every
    /// 2 seconds.
    #[must_use]
    pub fn damage_rate(&self, unit: &Unit) -> f64 {
        if crate::numbers::truthy(unit.loss_rate) {
            unit.loss_rate * libm::exp(-(self.time - unit.loss_at) / 2.0)
        } else {
            0.0
        }
    }

    /// The unit an attack order is on where it lives (`resolveTarget`: a live squadron's first fighter, even one
    /// dead), and the unit or squadron the order names.
    pub(crate) fn ordered_target(&self, place: usize) -> Option<(usize, u32)> {
        let order = self.units[place].order;
        let id = order.target.filter(|_| order.kind == OrderKind::Attack)?;
        Some((self.resolve_target(id)?, id))
    }

    /// Whether the unit or squadron a number names is a unit's friend (`befriended`): live, of a player on the
    /// unit's team.
    pub(crate) fn befriended(&self, place: usize, id: u32) -> bool {
        self.friend_of(self.units[place].player, id)
    }

    /// Whether the unit or squadron a number names is a player's friend (`befriended`): live, of a player on the
    /// player's team.
    pub(crate) fn friend_of(&self, player: i32, id: u32) -> bool {
        let (live, theirs) = match (self.unit(id), self.squad(id)) {
            (Some(other), _) => (!other.dead, other.player),
            (None, Some(squad)) => (!squad.dead, squad.player),
            (None, None) => return false,
        };
        let (own, _) = self.team_and_bit(player);
        live && theirs >= 0 && self.team_and_bit(theirs).0 == own
    }

    /// What a unit's scan targets of what it is ordered to attack: that where it lives and the unit or squadron the
    /// order names is no friend (`scan` and `holdScan` judge a squadron, not its first fighter).
    fn ordered_foe(&self, place: usize) -> Option<u32> {
        let (target, named) = self.ordered_target(place)?;
        (!self.befriended(place, named)).then_some(self.units[target].id)
    }

    /// A unit's scan (`scan`). A unit of a team held calm lists no enemies and targets only what it is ordered to
    /// attack. Otherwise it lists the enemies it may fire on: as gathered when the step began, those since dead left
    /// out, else those filed near it, live, of a player, of another team, targets, in the battle, open to fire and seen
    /// by its team, within its reach and 250 more on the plane; then those made since. A unit in a squadron does no
    /// more: its squadron picks for it, and a calm team's targets nothing. Otherwise it targets what it is ordered to
    /// attack, where that lives and is no friend; else nothing, where it may not open fire; else what it picks
    /// ([`World::pick_target`]).
    pub fn scan(&mut self, database: &Database, place: usize) {
        let (own, bit) = self.team_and_bit(self.units[place].player);
        if own.is_some_and(|team| self.calm_teams.contains(&team)) {
            self.units[place].enemies.clear();
            if self.units[place].wing.is_some() {
                return;
            }
            self.units[place].target = self.ordered_foe(place);
            return;
        }
        let enemies = self.enemies_of(place, own, bit);
        self.units[place].enemies = enemies.iter().map(|&enemy| self.units[enemy].id).collect();
        if self.units[place].wing.is_some() {
            return;
        }
        if let Some(target) = self.ordered_foe(place) {
            self.units[place].target = Some(target);
            return;
        }
        if self.units[place].no_opportunity {
            self.units[place].target = None;
            return;
        }
        let picked = self.pick_target(database, place, bit, &enemies);
        self.units[place].target = picked.map(|target| self.units[target].id);
    }

    /// The enemies a unit lists as it scans: those gathered as the step began, or else those filed near it, then
    /// those made since; every unit where none is filed.
    fn enemies_of(&mut self, place: usize, own: Option<i32>, bit: i32) -> Vec<usize> {
        let unit = &self.units[place];
        let reach = unit.max_range + SCAN_BEYOND;
        let (x, y) = (unit.x, unit.y);
        let lists = |world: &Self, other: &Unit| {
            let (dx, dy) = (x - other.x, y - other.y);
            !(other.dead
                || world.team_and_bit(other.player).0 == own
                || other.player < 0
                || !other.targetable_unit
                || other.in_jump()
                || other.limbo
                || other.no_opportunity
                || other.seen_by & bit == 0)
                && dx * dx + dy * dy <= reach * reach
        };
        let gathered = self.scan_ahead.take(place);
        let Some(grid) = &self.unit_grid else {
            return (0..self.units.len()).filter(|&other| lists(self, &self.units[other])).collect();
        };
        let mut enemies: Vec<usize> = match gathered {
            Some(gathered) => {
                gathered.into_iter().filter(|&other| !self.units[other].dead && !self.units[other].in_jump()).collect()
            }
            None => {
                let mut near = Vec::new();
                for [cell_x, cell_y] in grid.cells_near(x, y, reach + UNIT_PAD) {
                    let filed = grid.filed(cell_x, cell_y).iter().copied();
                    near.extend(filed.filter(|&other| lists(self, &self.units[other])));
                }
                near.sort_unstable();
                near
            }
        };
        enemies.extend((grid.count..self.units.len()).filter(|&other| lists(self, &self.units[other])));
        enemies
    }

    /// The target a unit picks from the enemies it lists (`scan`'s pick), and when it may next pick: it keeps its
    /// target where that ranks first or would fall within the time its type sticks; else it waits until it may pick
    /// again, then picks after a second and up to half more: of those within its reach to their edge, not excluded,
    /// first the low on health, then the higher ranked, then the nearer.
    fn pick_target(&mut self, database: &Database, place: usize, bit: i32, enemies: &[usize]) -> Option<usize> {
        let unit = &self.units[place];
        let kind = database.types.at(unit.kind)?;
        let reach = crate::numbers::or_zero(number_or(&kind, "Targeting_Max_Attack_Distance", 0.0));
        let reach = if reach == 0.0 { unit.max_range } else { reach };
        let set = priority_set(&self.priority_sets, &kind);
        let distance = |other: &Unit| (unit.x - other.x) * (unit.x - other.x) + (unit.y - other.y) * (unit.y - other.y);
        let in_reach = |other: &Unit| distance(other) <= (reach + other.hit_radius) * (reach + other.hit_radius);
        let rate = |other: &Unit| {
            set.map_or(1.0, |set| {
                database.types.at(other.kind).map_or(f64::INFINITY, |of| priority_of(database, set, &of))
            })
        };
        let current = unit.target.and_then(|id| self.place_of(id)).filter(|&target| {
            let other = &self.units[target];
            !other.dead && !other.in_jump() && other.targetable_unit && other.seen_by & bit != 0 && in_reach(other)
        });
        if let Some(current) = current {
            let other = &self.units[current];
            let shield = crate::numbers::or_zero(other.shield);
            let left = (other.to_kill() + shield) / js::max(1e-6, self.damage_rate(other));
            if rate(other) == 1.0 || left <= number_or(&kind, "Targeting_Stickiness_Time_Threshold", 0.0) {
                return Some(current);
            }
        }
        if self.time < crate::numbers::or_zero(unit.pick_at.unwrap_or(0.0)) {
            return current;
        }
        let low = number_or(&database.constants(), "Health_Low_Percent_Threshold", 0.33);
        let (mut best, mut best_rank) = (current, current.map_or(0.0, |current| rate(&self.units[current])));
        let mut best_is_low = None;
        for &enemy in enemies {
            let other = &self.units[enemy];
            if Some(enemy) == current || !in_reach(other) {
                continue;
            }
            let rank = rate(other);
            if rank < 0.0 {
                continue;
            }
            let Some(chosen) = best else {
                (best, best_rank) = (Some(enemy), rank);
                continue;
            };
            let is_low = other.health_fraction() <= low;
            let chosen_is_low = *best_is_low.get_or_insert_with(|| self.units[chosen].health_fraction() <= low);
            let better = if is_low != chosen_is_low {
                is_low
            } else if rank != best_rank {
                rank < best_rank
            } else {
                distance(other) < distance(&self.units[chosen])
            };
            if better {
                (best, best_rank, best_is_low) = (Some(enemy), rank, Some(is_low));
            }
        }
        let pick_at = self.time + 1.0 + self.random.draw() * 0.5;
        self.units[place].pick_at = Some(pick_at);
        best
    }
}
