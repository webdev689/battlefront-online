//! Choosing a foe (`land.js`'s `enemy`, `targetEnemy`, `foesNear`, `edgeOf`, `edgeMost`, `barred`, `nearestFoe`,
//! `pickFoe`, `priorityFor`, `healthShare`, `canFireNow`, `beats` and `headTurns`): who may be shot at, and of those
//! in reach the one taken.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

use js::max;
use xml::{Database, PrioritySet};

use crate::spawn::holds_word;
use crate::unit::LandUnit;
use crate::world::LandWorld;

/// The side of the cells units are filed in to find foes near a place (`FOE_CELL`), and what is added to a reach
/// (`FOE_PAD`).
const FOE_CELL: f64 = 128.0;
const FOE_PAD: f64 = 24.0;
const DEGREE: f64 = PI / 180.0;
/// The rank of a target its set ranks not at all, or that is asked for though excluded.
const UNRANKED: f64 = 1e18;

/// What of a hardpoint's gun its target is chosen by (`hardpointGun`): the kinds it spares (`spare`), whether it is a
/// turret, its cone and the way it faces, and whether it sits on its unit's turret (`onHead`), which only a unit with
/// a turret has.
#[derive(Debug, Clone, PartialEq)]
pub struct GunAim {
    pub spare: BTreeSet<String>,
    pub turret: bool,
    pub cone: f64,
    pub facing: f64,
    pub on_head: bool,
}

/// What a foe is looked for among (`among`): every unit, as targets of opportunity, or those given.
#[derive(Debug, Clone, Copy)]
pub enum Among<'a> {
    All,
    Given(&'a [u32]),
}

/// Units filed by cell as of a moment, by the cell's key (`foeGrid`).
#[derive(Debug, Clone, Default)]
pub(crate) struct FoeGrid {
    at: Option<f64>,
    cells: BTreeMap<u64, Vec<u32>>,
}

/// A cell's key as the reference makes it, a column of 4,096 rows, so that far cells can share one; the same for 0
/// and -0.
fn cell_key(column: f64, row: f64) -> u64 {
    let key = column * 4096.0 + row;
    if key == 0.0 { 0 } else { key.to_bits() }
}

/// A unit's edge for reach: a structure's hit radius, else none (`edgeOf`).
#[must_use]
pub fn edge_of(unit: &LandUnit) -> f64 {
    if unit.structure && unit.hit_radius > 0.0 { unit.hit_radius } else { 0.0 }
}

/// The square of the distance between two units on the ground, as `**2` finds it.
fn distance_squared(from: &LandUnit, to: &LandUnit) -> f64 {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    dx * dx + dy * dy
}

fn upper_ascii_contains(text: &str, word: &str) -> bool {
    text.to_ascii_uppercase().contains(word)
}

impl LandWorld {
    fn native(&self, unit: &LandUnit) -> bool {
        unit.squad.and_then(|id| self.squads.iter().find(|squad| squad.id == id)).is_some_and(|squad| squad.native)
    }

    /// Whether a unit may fight as its side's, off the unplayed side unless the map's own.
    fn fights(&self, unit: &LandUnit) -> bool {
        unit.side != self.wild || self.native(unit)
    }

    /// Whether two units are foes (`enemy`): both of a side, not allies, and neither of the unplayed side unless the
    /// map's own.
    #[must_use]
    pub fn enemy(&self, first: &LandUnit, second: &LandUnit) -> bool {
        first.side >= 0
            && second.side >= 0
            && !self.ally(first.side, second.side)
            && self.fights(first)
            && self.fights(second)
    }

    /// Whether a unit may target another (`targetEnemy`): not one untargetable or kept out by a script, nor one its
    /// side does not see while the fog is on; a foe, or while confused one of its own team.
    #[must_use]
    pub fn target_enemy(&self, database: &Database, shooter: &LandUnit, target: &LandUnit) -> bool {
        if target.untargetable || target.limbo || (self.fog_on && !self.sight_of(database, shooter.side, target)) {
            return false;
        }
        if !self.confused(shooter) {
            return self.enemy(shooter, target);
        }
        self.ally(shooter.side, target.side) && self.fights(shooter) && self.fights(target)
    }

    fn confused(&self, unit: &LandUnit) -> bool {
        unit.confuse_until.is_some_and(|until| until > self.time)
    }

    /// The units near a place, as of this moment (`foesNear`): every unit for a reach past twelve cells; else those
    /// not dead filed in the cells round it, as they stood when first filed at this time.
    #[must_use]
    pub fn foes_near(&self, x: f64, y: f64, reach: f64) -> Vec<u32> {
        let padded = reach + FOE_PAD;
        if padded > FOE_CELL * 12.0 {
            return self.units.iter().map(|unit| unit.id).collect();
        }
        let mut grid = self.foe_grid.borrow_mut();
        if grid.at.is_none_or(|at| at != self.time) {
            grid.at = Some(self.time);
            grid.cells.clear();
            for unit in self.units.iter().filter(|unit| !unit.dead) {
                let key = cell_key(libm::floor(unit.x / FOE_CELL), libm::floor(unit.y / FOE_CELL));
                grid.cells.entry(key).or_default().push(unit.id);
            }
        }
        let bounds = |at: f64| [libm::floor((at - padded) / FOE_CELL), libm::floor((at + padded) / FOE_CELL)];
        let ([first_column, last_column], [first_row, last_row]) = (bounds(x), bounds(y));
        let mut found = Vec::new();
        // A place or reach not finite finds none, where the reference would look without end or not at all.
        if ![first_column, last_column, first_row, last_row].iter().all(|bound| bound.is_finite()) {
            return found;
        }
        let steps =
            |first: f64, last: f64| (0..).map(move |step| first + f64::from(step)).take_while(move |at| *at <= last);
        for column in steps(first_column, last_column) {
            for row in steps(first_row, last_row) {
                if let Some(units) = grid.cells.get(&cell_key(column, row)) {
                    found.extend_from_slice(units);
                }
            }
        }
        found
    }

    /// The widest live structure's hit radius, as of this moment (`edgeMost`).
    #[must_use]
    pub fn edge_most(&self) -> f64 {
        if let Some((at, widest)) = self.widest.get()
            && at == self.time
        {
            return widest;
        }
        let widest = self
            .units
            .iter()
            .filter(|unit| unit.structure && !unit.dead)
            .fold(0.0, |widest, unit| if unit.hit_radius > widest { unit.hit_radius } else { widest });
        self.widest.set(Some((self.time, widest)));
        widest
    }

    /// Whether a unit's type may not attack another's categories (`barred`, `Attack_Category_Restrictions`).
    #[must_use]
    pub fn barred(&self, database: &Database, shooter: &LandUnit, target: &LandUnit) -> bool {
        let Some(kind) = database.types.at(shooter.object_type) else { return false };
        let restricted = kind.str("Attack_Category_Restrictions").to_uppercase();
        let mut barred =
            restricted.split(|character: char| js::is_space(character) || character == ',' || character == '|');
        let Some(target_kind) = database.types.at(target.object_type) else { return false };
        let categories = database.categories(&target_kind);
        barred.any(|category| !category.is_empty() && categories.iter().any(|held| *held == category))
    }

    /// The priority set a unit targets by (`setOf`): the one a script or plan gave it, else its type's.
    #[must_use]
    pub fn set_of(&self, database: &Database, unit: &LandUnit) -> Option<&PrioritySet> {
        if let Some(named) = unit.priority_set.as_deref().and_then(|name| self.priority_sets.named(name)) {
            return Some(named);
        }
        let kind = database.types.at(unit.object_type)?;
        tactical::priority_set(&self.priority_sets, &kind)
    }

    /// A target's rank (`priorityFor`): 1 for a unit of no set; the set's rank, 1e18 where it ranks none.
    #[must_use]
    pub fn priority_for(database: &Database, set: Option<&PrioritySet>, target: &LandUnit) -> f64 {
        let (Some(set), Some(kind)) = (set, database.types.at(target.object_type)) else { return 1.0 };
        let rank = tactical::priority_of(database, set, &kind);
        if rank == f64::INFINITY { UNRANKED } else { rank }
    }

    /// A target's health as a share of its most (`healthShare`): its squad's, where it has more than one member, of
    /// its members' most or the squad's full health; else its own.
    #[must_use]
    pub fn health_share(&self, target: &LandUnit) -> f64 {
        let squad = target.squad.and_then(|id| self.squads.iter().find(|squad| squad.id == id));
        if let Some(squad) = squad.filter(|squad| squad.members.len() > 1) {
            let (mut health, mut most) = (0.0, 0.0);
            for member in squad.members.iter().filter_map(|&id| self.unit(id)) {
                health += max(0.0, member.health);
                most += member.max_health;
            }
            let full = if squad.full.is_nan() { 0.0 } else { squad.full };
            let most = max(most, full);
            return if most > 0.0 { health / most } else { 0.0 };
        }
        if target.max_health > 0.0 { max(0.0, target.health) / target.max_health } else { 0.0 }
    }

    /// Whether a unit could fire on a target now (`canFireNow`): a gun always; else with a weapon, the target inside
    /// its cone (`Turret_Rotate_Extent_Degrees`, all round by default), or its turret's reach and turned to it.
    #[must_use]
    pub fn can_fire_now(database: &Database, shooter: &LandUnit, target: &LandUnit, gun: Option<&GunAim>) -> bool {
        if gun.is_some() {
            return true;
        }
        if !shooter.armed {
            return false;
        }
        let (dx, dy) = (target.x - shooter.x, target.y - shooter.y);
        let extent = database.types.at(shooter.object_type).and_then(|kind| kind.num("Turret_Rotate_Extent_Degrees"));
        let cone = extent.filter(|&extent| extent != 0.0).unwrap_or(360.0) * DEGREE;
        if shooter.turret.is_none() && cone >= PI && !dx.is_nan() && !dy.is_nan() && shooter.heading.is_finite() {
            return true;
        }
        let turned = libm::atan2(dy, dx) - shooter.heading;
        let bearing = libm::atan2(libm::sin(turned), libm::cos(turned));
        if let Some(turret) = shooter.turret {
            let off = bearing - turret.yaw;
            return bearing.abs() <= turret.extent && libm::atan2(libm::sin(off), libm::cos(off)).abs() < 0.12;
        }
        bearing.abs() <= cone
    }

    /// Whether a unit would sooner shoot one target than another (`beats`): the one low on health, then of the
    /// better rank, then one it can fire on now, then the nearer; never one its set excludes.
    #[must_use]
    pub fn beats(
        &self,
        database: &Database,
        shooter: &LandUnit,
        new: &LandUnit,
        current: &LandUnit,
        gun: Option<&GunAim>,
    ) -> bool {
        let low = Self::health_low(database);
        let (new_low, current_low) = (self.health_share(new) <= low, self.health_share(current) <= low);
        if new_low != current_low {
            return new_low;
        }
        let set = self.set_of(database, shooter);
        let (new_rank, current_rank) =
            (Self::priority_for(database, set, new), Self::priority_for(database, set, current));
        if new_rank < 0.0 {
            return false;
        }
        if new_rank != current_rank {
            return current_rank < 0.0 || new_rank < current_rank;
        }
        let (new_fires, current_fires) =
            (Self::can_fire_now(database, shooter, new, gun), Self::can_fire_now(database, shooter, current, gun));
        if new_fires != current_fires {
            return new_fires;
        }
        let squared = |unit: &LandUnit| distance_squared(shooter, unit);
        squared(new) < squared(current)
    }

    /// The share of health below which a target is low (`Health_Low_Percent_Threshold`, 0.33 by default).
    fn health_low(database: &Database) -> f64 {
        database.constants().num("Health_Low_Percent_Threshold").unwrap_or(0.33)
    }

    /// Whether a unit turns its whole body to aim (`headTurns`): one without a weapon, still, not rooted, set up or
    /// flying, that moves and turns.
    #[must_use]
    pub fn head_turns(unit: &LandUnit) -> bool {
        !unit.armed
            && unit.path.is_empty()
            && !unit.rooted
            && !unit.setup
            && !unit.flies
            && unit.speed > 0.0
            && unit.turn > 0.0
    }

    /// Whether a unit may target what flies (`antiAir`), worked out once: one that flies; else by its turret's rank
    /// of the air, or `ANTIAIR` in its categories or `ANTI_AIR` in its type's name, in any case.
    pub fn anti_air(&mut self, database: &Database, unit: u32) -> bool {
        let Some(found) = self.unit(unit) else { return false };
        if let Some(anti_air) = found.anti_air {
            return anti_air;
        }
        let kind = database.types.at(found.object_type);
        let anti_air = found.flies
            || match found.ranks {
                Some(ranks) => ranks.air < 9999.0,
                None => kind.is_some_and(|kind| {
                    let mask: String =
                        kind.str("CategoryMask").chars().filter(|&character| !js::is_space(character)).collect();
                    upper_ascii_contains(&mask, "ANTIAIR") || upper_ascii_contains(kind.name(), "ANTI_AIR")
                }),
            };
        if let Some(found) = self.unit_mut(unit) {
            found.anti_air = Some(anti_air);
        }
        anti_air
    }

    /// The foe a unit takes (`nearestFoe`): none while scripts hold its side or the computer's units, for targets of
    /// opportunity, nor while it retreats; else of those near it, or those given, the one `pick_foe` takes. Whether
    /// the line to it is clear comes with firing.
    pub fn nearest_foe(
        &mut self,
        database: &Database,
        unit: u32,
        among: Among<'_>,
        reach: f64,
        gun: Option<&GunAim>,
    ) -> Option<u32> {
        let found = self.unit(unit)?;
        let auto = matches!(among, Among::All);
        if auto && (self.ai_suspended || self.calm_sides.contains(&found.side)) {
            return None;
        }
        if found.retreating {
            return None;
        }
        let list = match among {
            Among::All => self.foes_near(found.x, found.y, reach + self.edge_most()),
            Among::Given(given) => given.to_vec(),
        };
        self.pick_foe(database, unit, &list, reach, gun, &[], auto)
    }

    /// Of the units given, the foe a unit takes within its reach and a target's edge (`pickFoe`): one low on health
    /// first, then of the better rank by its priority set, then one it can fire on now, then the nearest; the first
    /// found of equals. A foe must be one it may target, not spared by the gun, not of a category barred to it, and
    /// inside a fixed gun's cone. Targets of opportunity are not taken by or from units kept from them, nor those its
    /// set excludes.
    #[expect(clippy::too_many_arguments, reason = "the reference's own arguments")]
    pub fn pick_foe(
        &mut self,
        database: &Database,
        unit: u32,
        among: &[u32],
        reach: f64,
        gun: Option<&GunAim>,
        skip: &[u32],
        auto: bool,
    ) -> Option<u32> {
        if auto && self.unit(unit)?.no_opportunity {
            return None;
        }
        let anti_air = self.anti_air(database, unit);
        let world = &*self;
        let shooter = world.unit(unit)?;
        let set = world.set_of(database, shooter);
        let low = Self::health_low(database);
        let mine = if world.confused(shooter) { None } else { world.team_of(shooter.side) };
        let allowed = |target: &LandUnit| world.allowed(database, shooter, target, gun, skip);
        let mut best: Option<(&LandUnit, f64, bool, f64)> = None;
        for target in among.iter().filter_map(|&id| world.unit(id)) {
            if mine.is_some() && world.team_of(target.side) == mine {
                continue;
            }
            if target.dead
                || target.id == shooter.id
                || target.cloaked
                || target.retreating
                || target.inside
                || (auto && target.no_opportunity)
                || target.side < 0
                || (target.flies && !anti_air && gun.is_none())
            {
                continue;
            }
            let squared = distance_squared(shooter, target);
            let far = reach + edge_of(target);
            if squared >= far * far {
                continue;
            }
            let mut rank = Self::priority_for(database, set, target);
            if rank < 0.0 {
                if auto {
                    continue;
                }
                rank = UNRANKED;
            }
            let is_low = world.health_share(target) <= low;
            let take = match best {
                None => true,
                Some((best, best_rank, best_low, best_squared)) => {
                    if is_low != best_low {
                        is_low
                    } else if rank != best_rank {
                        rank < best_rank
                    } else {
                        let fires = Self::can_fire_now(database, shooter, target, gun);
                        let best_fires = Self::can_fire_now(database, shooter, best, gun);
                        if fires == best_fires { squared < best_squared } else { fires }
                    }
                }
            };
            if take && allowed(target) {
                best = Some((target, rank, is_low, squared));
            }
        }
        best.map(|(target, ..)| target.id)
    }

    /// Whether a unit may take a target at all (`pickFoe`'s `allowed`): one it may target and not skipped, not of a
    /// kind the gun spares nor a category barred to it, and inside a fixed gun's cone, or its turret's reach past
    /// it where the gun is on its turret, unless the unit turns its body to aim.
    fn allowed(
        &self,
        database: &Database,
        shooter: &LandUnit,
        target: &LandUnit,
        gun: Option<&GunAim>,
        skip: &[u32],
    ) -> bool {
        if !self.target_enemy(database, shooter, target) || skip.contains(&target.id) {
            return false;
        }
        if let Some(gun) = gun
            && gun.spare.contains(if target.flies { "AIR" } else { target.kind.name() })
        {
            return false;
        }
        if self.barred(database, shooter, target) {
            return false;
        }
        if let Some(gun) = gun
            && !gun.turret
            && gun.cone < PI * 2.0
        {
            let facing = if gun.facing.is_nan() { 0.0 } else { gun.facing };
            let turned = libm::atan2(target.y - shooter.y, target.x - shooter.x) - shooter.heading - facing;
            let bearing = libm::atan2(libm::sin(turned), libm::cos(turned));
            let past = if gun.on_head { shooter.turret.map_or(0.0, |turret| turret.extent) } else { 0.0 };
            if bearing.abs() > gun.cone / 2.0 + past && !(gun.on_head && Self::head_turns(shooter)) {
                return false;
            }
        }
        true
    }
}

/// Whether a type's behaviours name a word, as `\bWORD\b` in any case finds it.
pub(crate) fn behaves(database: &Database, object_type: usize, word: &str) -> bool {
    database.types.at(object_type).is_some_and(|kind| holds_word(&crate::spawn::behaviour(&kind), word))
}
