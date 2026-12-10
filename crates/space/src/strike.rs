//! What a shot in flight strikes (`sim.js`'s `makeHitGrid`, `fileEveryHitter`, `fileHitters`, `shotStrike` and
//! `shotStruck`). As the shots take their step the units they can hit are filed by cell, once for each team as what
//! its shots can hit where there are few teams, else once whole; a shot then looks only at those filed where its step
//! passes. Until models come with their slice every unit is struck as a sphere of its hit radius: the hit boxes and
//! collision meshes their models give, and the hardpoint a mesh tells was hit, come with them.

use tactical::{Point, sweep};
use xml::Database;

use crate::blast::Blast;
use crate::damage::Hit;
use crate::hit_grid::{HitGrid, Hitter};
use crate::unit_type::number_or;
use crate::world::World;

/// The size of the cells units are filed in for shots (`HIT_CELL`).
const HIT_CELL: f64 = 256.0;
/// The most teams filed apart (`HIT_TEAMS`); with more, every shot looks through the one whole list.
const HIT_TEAMS: usize = 7;

/// A unit a shot can hit this step, as it stood as the step's shots set off: its place in the world's units, its
/// centre, its hit radius and how far it reaches (its hit radius, where not below 0, until models give the reaches of
/// hit boxes and meshes).
#[derive(Debug, Clone, Copy)]
struct Hittable {
    place: usize,
    centre: Point,
    radius: f64,
    reach: f64,
}

/// The units the step's shots can hit (`_hitters`, `hitNumbers`), the teams among them in the order first met
/// (`hitTeams`), filed by team and whole (`hitByTeam`, `hitEveryone`), and whether they have been filed whole this
/// step (`hitWhole`).
#[derive(Debug, Clone)]
pub struct HitTargets {
    hittable: Vec<Hittable>,
    teams: Vec<i32>,
    by_team: HitGrid,
    everyone: HitGrid,
    whole: bool,
}

impl Default for HitTargets {
    fn default() -> Self {
        Self {
            hittable: Vec::new(),
            teams: Vec::new(),
            by_team: HitGrid::new(HIT_CELL),
            everyone: HitGrid::new(HIT_CELL),
            whole: false,
        }
    }
}

/// What a shot struck on its step: the unit by its place, and how far along the step (0 to 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Struck {
    pub place: usize,
    pub along: f64,
}

impl World {
    /// Whether a unit of the map's would come back once destroyed (`razable`): live, of no squadron, placed by the map
    /// and of a type that respawns.
    pub(crate) fn razable(&self, database: &Database, place: usize) -> bool {
        let unit = &self.units[place];
        let respawns =
            database.types.at(unit.kind).map_or(0.0, |kind| number_or(&kind, "Tactical_Respawn_Time_In_Secs", 0.0));
        !unit.dead && unit.wing.is_none() && unit.map_index.is_some() && respawns > 0.0
    }

    /// Files the units the step's shots can hit (`makeHitGrid`): the live targets in the battle projectiles collide with, of a
    /// player or of the map's that would come back. With one to seven teams among them each team's shots get a list of
    /// their own, and a shot of a team with none filed looks through the whole list, filed only where one does.
    pub(crate) fn make_hit_grid(&mut self, database: &Database) {
        let mut hittable = Vec::new();
        let mut teams = Vec::new();
        for place in 0..self.units.len() {
            let unit = &self.units[place];
            if unit.dead
                || unit.in_jump()
                || !unit.targetable_unit
                || (unit.player < 0 && !self.razable(database, place))
            {
                continue;
            }
            let kind = database.types.at(unit.kind);
            if !kind.is_some_and(|kind| kind.bool("Collidable_By_Projectile_Living").unwrap_or(false)) {
                continue;
            }
            let team = self.team_of(unit).unwrap_or(-1);
            if !teams.contains(&team) {
                teams.push(team);
            }
            hittable.push(Hittable {
                place,
                centre: [unit.x, unit.y, unit.z],
                radius: unit.hit_radius,
                reach: js::max(unit.hit_radius, 0.0),
            });
        }
        let split = !teams.is_empty() && teams.len() <= HIT_TEAMS;
        if split {
            let own = |hittable: &Hittable| {
                let team = self.team_of(&self.units[hittable.place]).unwrap_or(-1);
                teams.iter().position(|&known| known == team)
            };
            let filed: Vec<Hitter> = hittable.iter().map(|hittable| hitter(hittable, own(hittable))).collect();
            let (from, to) = self.hit_area();
            self.hit.by_team.build(filed, teams.len(), from, to);
        }
        let targets = &mut self.hit;
        (targets.hittable, targets.teams, targets.whole) = (hittable, teams, false);
        let targets = &self.hit;
        let unknown =
            |shot: &crate::launch::Shot| !self.shots[shot.row].team.is_some_and(|team| targets.teams.contains(&team));
        if !split || self.projectiles.iter().any(unknown) {
            self.file_every_hitter();
        }
    }

    /// The corners of the cells units are filed in for shots: the battle's space and four cells about it.
    fn hit_area(&self) -> ([f64; 2], [f64; 2]) {
        let edge = HIT_CELL * 4.0;
        ([self.min[0] - edge, self.min[1] - edge], [self.max[0] + edge, self.max[1] + edge])
    }

    /// Files every unit a shot can hit in one list (`fileEveryHitter`), for the shots of a team that has none filed.
    fn file_every_hitter(&mut self) {
        let (from, to) = self.hit_area();
        let targets = &mut self.hit;
        targets.whole = true;
        let filed: Vec<Hitter> = targets.hittable.iter().map(|hittable| hitter(hittable, None)).collect();
        targets.everyone.build(filed, 1, from, to);
    }

    /// The first unit not of its team a shot strikes on its step from one point to another (`shotStrike`), of those
    /// filed where the step passes and within their reach and the step of the step's end: the one met earliest along
    /// it, of equals the first filed.
    pub(crate) fn shot_strike(&mut self, team: Option<i32>, from: Point, to: Point, step: f64) -> Option<Struck> {
        let listed = team.and_then(|team| self.hit.teams.iter().position(|&known| known == team));
        let everyone = listed.is_none() || self.hit.teams.len() > HIT_TEAMS;
        if everyone && !self.hit.whole {
            self.file_every_hitter();
        }
        let targets = &self.hit;
        let (grid, list) = if everyone { (&targets.everyone, 0) } else { (&targets.by_team, listed.unwrap_or(0)) };
        let (mut hit, mut earliest) = (None, 2.0);
        let mut cell_x = grid.cell(js::min(from[0], to[0]));
        let (last_x, first_y) = (grid.cell(js::max(from[0], to[0])), grid.cell(js::min(from[1], to[1])));
        let last_y = grid.cell(js::max(from[1], to[1]));
        while cell_x <= last_x {
            let mut cell_y = first_y;
            while cell_y <= last_y {
                for index in grid.find(cell_x, cell_y, list) {
                    let hittable = &targets.hittable[index];
                    let reach = hittable.reach + step;
                    let (away_x, away_y) = (hittable.centre[0] - to[0], hittable.centre[1] - to[1]);
                    if away_x * away_x + away_y * away_y > reach * reach {
                        continue;
                    }
                    let radius = hittable.radius;
                    let along = sweep(from, to, hittable.centre, 0.0, [radius; 3]);
                    if !(along >= 0.0 && along < earliest) {
                        continue;
                    }
                    let unit = &self.units[hittable.place];
                    if unit.dead || self.team_of(unit) == team {
                        continue;
                    }
                    earliest = along;
                    hit = Some(hittable.place);
                }
                cell_y += 1.0;
            }
            cell_x += 1.0;
        }
        hit.map(|place| Struck { place, along: earliest })
    }

    /// A shot of the world's, by its place among them, strikes what [`World::shot_strike`] found on its step from a
    /// point (`shotStruck`): it hits the unit, at the hardpoint it was aimed at where the unit is its target; stuns
    /// with ions where its projectile does so on hitting; and blasts what is about the point it hit but the unit.
    pub(crate) fn shot_struck(&mut self, database: &Database, index: usize, struck: Struck, from: Point) {
        let shot = &self.projectiles[index];
        let row = &self.shots[shot.row];
        let now = [row.x, row.y, row.z];
        let at = [0, 1, 2].map(|axis| from[axis] + (now[axis] - from[axis]) * struck.along);
        let id = self.units[struck.place].id;
        let hardpoint = shot.target_hardpoint.filter(|_| shot.target == Some(id));
        let hit = Hit {
            damage_type: shot.damage_type.clone(),
            hardpoint: hardpoint.map(|which| (id, which)),
            attacker: Some(shot.owner),
            from: shot.from,
            projectile: Some(shot.projectile),
            shields: shot.shields,
            hull: shot.hull,
            script: false,
        };
        let projectile = database.types.at(shot.projectile);
        let ions = projectile.is_some_and(|kind| kind.bool("Projectile_Ion_Stun_On_Detonation").unwrap_or(false));
        let blast = (shot.blast_range > 0.0 && shot.blast_damage > 0.0).then(|| Blast {
            at,
            radius: shot.blast_range,
            amount: shot.blast_damage * shot.mult,
            damage_type: shot.damage_type.clone(),
            owner: Some(shot.owner),
            shields: shot.shields,
            hull: shot.hull,
            projectile: Some(shot.projectile),
            from: shot.from,
            spared: Some((struck.place, hardpoint)),
        });
        self.damage(database, id, shot.damage, &hit);
        if ions {
            self.ion_hit(database, index, struck.place, at);
        }
        if let Some(blast) = blast {
            self.area_damage(database, &blast);
        }
        self.projectiles[index].hit_done = true;
    }
}

/// A unit filed for shots, in every list but `own`.
fn hitter(hittable: &Hittable, own: Option<usize>) -> Hitter {
    Hitter { x: hittable.centre[0], y: hittable.centre[1], reach: hittable.reach, own }
}
