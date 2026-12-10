//! Blasts and what goes off with them (`sim.js`'s `areaDamage`, `blastSurface`, `blastHit`, `detonate`,
//! `instantHeal`, `mend`, `delayed`, `ionHit` and `ionStun`): the units about a point hit by a blast, by tiers out from
//! it and some of them late; a projectile set off where it stands, healing its owner's units about it where it does
//! so; and the stun of an ion hit. Until models come with their slice a blast meets a unit at its hit radius, as one
//! without a collision mesh; units in hyperspace come with their slice. Its effects and sounds are the client's.

use tactical::Point;
use xml::{Database, Object};

use crate::damage::Hit;
use crate::hardpoint_aim::hardpoint_place;
use crate::status::{Status, StatusSource};
use crate::unit_type::number_or;
use crate::world::World;

/// A blast (`areaDamage`'s arguments and options): where it goes off, how far it reaches and how much it does, of
/// what damage type, whose it is and from which unit, whether it hurts shields and hull, its projectile, and the unit
/// a shot struck as it went off, with the hardpoint struck, which the blast spares where it can.
#[derive(Debug, Clone, PartialEq)]
pub struct Blast {
    pub at: Point,
    pub radius: f64,
    pub amount: f64,
    pub damage_type: String,
    pub owner: Option<i32>,
    pub shields: bool,
    pub hull: bool,
    pub projectile: Option<usize>,
    pub from: Option<u32>,
    pub spared: Option<(usize, Option<usize>)>,
}

/// What waits its time to happen (`timers`' rows): a blast's late damage to a unit, by its number, or a projectile
/// set off by a player's unit's ability where the unit stood.
#[derive(Debug, Clone, PartialEq)]
pub enum Delayed {
    Damage { unit: u32, amount: f64, damage_type: String },
    Detonate { projectile: usize, owner: i32, at: Point },
}

/// Something waiting, and when it happens.
#[derive(Debug, Clone, PartialEq)]
pub struct Timer {
    pub at: f64,
    pub delayed: Delayed,
}

/// The share of a blast's damage a unit takes at a distance from it (`blastTier`), where it falls off in tiers: the
/// nearest tier whole, each further one a tier less of one more than there are.
fn blast_tier(distance: f64, radius: f64, tiers: f64) -> f64 {
    js::max(0.0, js::min(1.0, 1.0 - (distance * (tiers / radius)).floor() / (tiers + 1.0)))
}

impl World {
    /// Hits the units about a point with a blast (`areaDamage`): each live target in the battle whose edge
    /// it reaches, of a player not on the owner's team, or, where its projectile names a faction immune to it, of any
    /// other faction. A unit whose hardpoints can fall takes it on those within reach that stand, shared among all
    /// within reach, and is spared only on the hardpoint struck; any other takes it whole, but the unit struck. Where
    /// the projectile's blast falls off, each takes the share of its tier by its distance; where its damage comes
    /// late, it comes by the share of the reach it stands at. No more units are hit than its projectile allows.
    pub fn area_damage(&mut self, database: &Database, blast: &Blast) {
        let projectile = blast.projectile.and_then(|projectile| database.types.at(projectile));
        let immune = projectile
            .map_or_else(String::new, |kind| kind.str("Projectile_Blast_Area_Immune_Faction").trim().to_uppercase());
        let tiers = projectile.map_or(0.0, |kind| {
            let falls_off = kind.bool("Projectile_Blast_Area_Dropoff").unwrap_or(false);
            if falls_off { number_or(&kind, "Projectile_Blast_Area_Dropoff_Tiers", 5.0) } else { 0.0 }
        });
        let most =
            projectile.map_or(f64::INFINITY, |kind| number_or(&kind, "Projectile_Blast_Area_Max_Victims", 5000.0));
        let late = projectile.map_or(0.0, |kind| number_or(&kind, "Max_Secs_For_AE_Delayed_Damage", 0.0));
        let owner_team = blast.owner.and_then(|owner| self.player(owner)).map(|owner| owner.team);
        let [x, y, _] = blast.at;
        let radius = blast.radius;
        let mut victims = 0.0;
        for place in 0..self.units.len() {
            let unit = &self.units[place];
            if unit.dead || unit.in_jump() || !unit.targetable_unit {
                continue;
            }
            if immune.is_empty() {
                if unit.player < 0 || (owner_team.is_some() && self.team_of(unit) == owner_team) {
                    continue;
                }
            } else if self.player(unit.player).is_some_and(|player| player.faction_name.to_uppercase() == immune) {
                continue;
            }
            let kind = database.types.at(unit.kind);
            if !kind.is_some_and(|kind| kind.bool("Collidable_By_Projectile_Living").unwrap_or(false)) {
                continue;
            }
            let centre = js::hypot(&[unit.x - x, unit.y - y]);
            if centre - unit.hit_radius > radius {
                continue;
            }
            let split = unit.hardpoints.iter().any(|hardpoint| hardpoint.destroyable);
            let struck = blast.spared.filter(|&(spared, _)| spared == place).map(|(_, hardpoint)| hardpoint);
            if struck.is_some() && !split {
                continue;
            }
            victims += 1.0;
            let (mut share, mut distance) = (1.0, centre);
            if tiers > 0.0 && radius > 0.0 {
                distance = js::max(0.0, centre - unit.hit_radius);
                share = blast_tier(distance, radius, tiers);
            }
            if split {
                self.blast_hardpoints(database, place, share * blast.amount, struck.flatten(), late, blast);
            } else {
                let delay = if late > 0.0 && distance >= 1.0 { distance / radius * late } else { 0.0 };
                self.blast_hit(database, place, share * blast.amount, None, delay, blast);
            }
            if victims >= most {
                return;
            }
        }
    }

    /// A blast's damage to a unit whose hardpoints can fall: shared among those within its reach but the one struck,
    /// standing or not, it hits each standing, late by the share of the reach it is at, until the unit dies.
    fn blast_hardpoints(
        &mut self,
        database: &Database,
        place: usize,
        amount: f64,
        struck: Option<usize>,
        late: f64,
        blast: &Blast,
    ) {
        let [x, y, z] = blast.at;
        let radius = blast.radius;
        let spared = |which: usize| blast.spared.is_some_and(|(spared, _)| spared == place) && Some(which) == struck;
        let unit = &self.units[place];
        let within = |which: usize| {
            let [hx, hy, hz] = hardpoint_place(unit, &unit.hardpoints[which]);
            (x - hx) * (x - hx) + (y - hy) * (y - hy) + (z - hz) * (z - hz) < radius * radius
        };
        let count = (0..unit.hardpoints.len())
            .filter(|&which| unit.hardpoints[which].destroyable && !spared(which) && within(which))
            .count();
        if count == 0 {
            return;
        }
        for which in 0..self.units[place].hardpoints.len() {
            let unit = &self.units[place];
            let hardpoint = &unit.hardpoints[which];
            if !hardpoint.destroyable || spared(which) {
                continue;
            }
            let [hx, hy, hz] = hardpoint_place(unit, hardpoint);
            let distance = js::hypot(&[x - hx, y - hy, z - hz]);
            let within = distance < radius;
            if !within || !hardpoint.alive {
                continue;
            }
            self.blast_hit(database, place, amount / count as f64, Some(which), distance / radius * late, blast);
            if self.units[place].dead {
                break;
            }
        }
    }

    /// A blast's hit on a unit (`blastHit`), on one of its hardpoints where given: at once, as the blast's, else after
    /// a delay, as its projectile's internal damage type (Damage_Normal where none), from nobody, if the unit then
    /// lives.
    fn blast_hit(
        &mut self,
        database: &Database,
        place: usize,
        amount: f64,
        hardpoint: Option<usize>,
        delay: f64,
        blast: &Blast,
    ) {
        let id = self.units[place].id;
        if delay > 0.0 {
            let projectile = blast.projectile.and_then(|projectile| database.types.at(projectile));
            let named = projectile.map_or("", |kind| kind.str("Internal_Damage_Type").trim());
            let damage_type = if named.is_empty() { "Damage_Normal" } else { named }.to_owned();
            self.delay(delay, Delayed::Damage { unit: id, amount, damage_type });
            return;
        }
        let hit = Hit {
            damage_type: blast.damage_type.clone(),
            hardpoint: hardpoint.map(|which| (id, which)),
            attacker: blast.owner,
            from: blast.from,
            projectile: blast.projectile,
            shields: blast.shields,
            hull: blast.hull,
            script: false,
        };
        self.damage(database, id, amount, &hit);
    }

    /// Something to happen so many seconds from now (`delayed`).
    pub(crate) fn delay(&mut self, seconds: f64, delayed: Delayed) {
        self.timers.push(Timer { at: self.time + seconds, delayed });
    }

    /// As a step begins, what waits and is due happens, in the order it was set; what it sets waits on.
    pub fn run_timers(&mut self, database: &Database) {
        if self.timers.is_empty() {
            return;
        }
        let now = self.time;
        let (due, waiting): (Vec<Timer>, Vec<Timer>) =
            std::mem::take(&mut self.timers).into_iter().partition(|timer| timer.at <= now);
        self.timers = waiting;
        for timer in due {
            match timer.delayed {
                Delayed::Damage { unit, amount, damage_type } => {
                    if self.place_of(unit).is_some_and(|place| !self.units[place].dead) {
                        self.damage(database, unit, amount, &Hit { damage_type, ..Hit::default() });
                    }
                }
                Delayed::Detonate { projectile, owner, at } => {
                    if let Some(projectile) = database.types.at(projectile) {
                        self.detonate(database, &projectile, Some(owner), at, 1.0);
                    }
                }
            }
        }
    }

    /// Sets a projectile off at a point (`detonate`), its blast's reach scaled: a blast of its reach (150 where none)
    /// and its blast damage, else its damage (100 where none), as its owner's; and where it heals as it goes off, the
    /// owner's units about it are healed.
    pub fn detonate(
        &mut self,
        database: &Database,
        projectile: &Object<'_>,
        owner: Option<i32>,
        at: Point,
        scale: f64,
    ) {
        let radius = number_or(projectile, "Projectile_Blast_Area_Range", 150.0) * scale;
        let blast_damage = number_or(projectile, "Projectile_Blast_Area_Damage", 0.0);
        let amount = if crate::numbers::truthy(blast_damage) {
            blast_damage
        } else {
            number_or(projectile, "Projectile_Damage", 100.0)
        };
        let blast = Blast {
            at,
            radius,
            amount,
            damage_type: projectile.str("Damage_Type").to_owned(),
            owner,
            shields: projectile.bool("Projectile_Does_Shield_Damage").unwrap_or(true),
            hull: projectile.bool("Projectile_Does_Hitpoint_Damage").unwrap_or(true),
            projectile: Some(projectile.place()),
            from: None,
            spared: None,
        };
        self.area_damage(database, &blast);
        let heals = projectile.bool("Projectile_Instant_Heal_On_Detonation").unwrap_or(false);
        if let Some(owner) = owner.filter(|_| heals) {
            self.instant_heal(database, projectile, owner, at, false);
        }
    }

    /// Heals a player's team's live units out of hyperspace about a point by a projectile (`instantHeal`): those within
    /// its radius (100 where none), of its categories where it names any, each mended by its health increase. Where
    /// `dry`, mends none and tells whether it would mend any; else false.
    pub(crate) fn instant_heal(
        &mut self,
        database: &Database,
        projectile: &Object<'_>,
        owner: i32,
        at: Point,
        dry: bool,
    ) -> bool {
        let radius = number_or(projectile, "Projectile_Instant_Heal_Radius", 100.0);
        let amount = number_or(projectile, "Projectile_Instant_Heal_Health_Increase", 0.0);
        let mask = projectile.str("Projectile_Instant_Heal_Targets_Category_Mask");
        let named: Vec<String> = mask
            .split(|character: char| character == '|' || character == ',' || character.is_whitespace())
            .filter(|name| !name.is_empty())
            .map(str::to_uppercase)
            .collect();
        let team = self.player(owner).map(|player| player.team);
        for place in 0..self.units.len() {
            let unit = &self.units[place];
            let (dx, dy) = (unit.x - at[0], unit.y - at[1]);
            if unit.dead || unit.hyper.is_some() || self.team_of(unit) != team || dx * dx + dy * dy > radius * radius {
                continue;
            }
            if !named.is_empty() {
                let categories =
                    database.types.at(unit.kind).map(|kind| database.categories(&kind)).unwrap_or_default();
                if !named.iter().any(|name| categories.contains(name)) {
                    continue;
                }
            }
            if self.restore(database, place, amount, dry) && dry {
                return true;
            }
        }
        false
    }

    /// Raises a unit's hull and every standing hardpoint that can fall by the same share of their health (`mend`), so
    /// the two stay in step: not where nothing is to raise, the hull being held below whole by the hardpoints it has
    /// lost where it dies with them. Whether it did, or where `dry` would, raising nothing.
    fn restore(&mut self, database: &Database, place: usize, amount: f64, dry: bool) -> bool {
        let gap = number_or(&database.constants(), "Hull_Vs_Hard_Points_Health_Constraint", 0.2);
        let unit = &mut self.units[place];
        let (mut parts, mut left, mut all) = (false, 0.0, 0.0);
        if unit.hardpoints_driven {
            for hardpoint in unit.hardpoints.iter().filter(|hardpoint| hardpoint.destroyable) {
                all += hardpoint.max_health;
                let standing = hardpoint.alive && hardpoint.health > 0.0;
                if !standing {
                    continue;
                }
                left += hardpoint.health;
                if hardpoint.health < hardpoint.max_health {
                    parts = true;
                }
            }
        }
        let cap = if unit.hardpoints_kill && all > 0.0 { js::min(1.0, left / all + gap) } else { 1.0 };
        let (given, whole) = (amount > 0.0, unit.max_health > 0.0);
        let below = unit.health < unit.max_health * cap - 1e-6;
        if !given || !whole || (!parts && !below) {
            return false;
        }
        if dry {
            return true;
        }
        let share = amount / unit.max_health;
        unit.health = js::min(unit.max_health, unit.health + amount);
        if parts {
            for hardpoint in &mut unit.hardpoints {
                if hardpoint.destroyable && hardpoint.alive && hardpoint.health > 0.0 {
                    hardpoint.health = js::min(hardpoint.max_health, hardpoint.health + hardpoint.max_health * share);
                }
            }
        }
        true
    }

    /// The ions of a shot of the world's, by its place among them, that struck a unit at a point (`ionHit`): they stun
    /// the unit, or, where its projectile stuns about it, its owner's enemies within its stun radius, where it lasts.
    pub(crate) fn ion_hit(&mut self, database: &Database, index: usize, place: usize, at: Point) {
        let shot = &self.projectiles[index];
        let Some(projectile) = database.types.at(shot.projectile) else { return };
        let about = number_or(&projectile, "Projectile_Ion_Stun_Radius", 0.0) > 0.0;
        if !about {
            self.ion_stun(database, place, &projectile);
            return;
        }
        let radius = number_or(&projectile, "Projectile_Stun_Radius", 0.0);
        let lasts = crate::numbers::truthy(number_or(&projectile, "Projectile_Stun_Duration_Frames", 0.0));
        let reaches = radius > 0.0;
        if !reaches || !lasts {
            return;
        }
        let owner_team = self.player(shot.owner).map(|owner| owner.team);
        for other in 0..self.units.len() {
            let unit = &self.units[other];
            let (dx, dy) = (unit.x - at[0], unit.y - at[1]);
            if !unit.dead
                && unit.player >= 0
                && self.team_of(unit) != owner_team
                && dx * dx + dy * dy <= radius * radius
            {
                self.ion_stun(database, other, &projectile);
            }
        }
    }

    /// Stuns a live unit out of hyperspace that ions stun with a projectile's ions (`ionStun`): for the projectile's
    /// stun, on from the
    /// stun it is under where stuns stack, it is slowed and fires slower by the shares the projectile takes (at most
    /// 99%), and its shields hold; a defence it has on goes off. What its model shows of it comes with models.
    fn ion_stun(&mut self, database: &Database, place: usize, projectile: &Object<'_>) {
        let unit = &self.units[place];
        let stunned = database
            .types
            .at(unit.kind)
            .is_some_and(|kind| kind.behaviors().iter().any(|behavior| behavior == "ION_STUN_EFFECT"));
        if unit.dead || unit.hyper.is_some() || !stunned {
            return;
        }
        let duration = number_or(projectile, "Projectile_Ion_Stun_Duration", 0.0);
        let lasts = duration > 0.0;
        if !lasts {
            return;
        }
        let stacks = projectile.bool("Projectile_Ion_Stun_Stack_Duration").unwrap_or(false);
        let until = if stacks && unit.ion_until > self.time { unit.ion_until + duration } else { self.time + duration };
        let cut = |key: &str| 1.0 - js::min(0.99, js::max(0.0, number_or(projectile, key, 0.0)));
        let mut status = Status::new("ION", StatusSource::None, until - self.time);
        status.speed = cut("Projectile_Ion_Stun_Speed_Reduction_Percent");
        status.weapon_delay = 1.0 / cut("Projectile_Ion_Stun_Shot_Rate_Reduction_Percent");
        let id = unit.id;
        self.add_status(database, id, status);
        self.units[place].ion_until = until;
        let definitions = crate::status::definitions(database, &self.units[place]);
        let defends = definitions.iter().zip(&self.units[place].abilities);
        if defends.into_iter().any(|(definition, state)| definition.kind == "DEFEND" && state.active) {
            // What it answers goes nowhere: nobody asked.
            let _ = self.use_ability(database, id, "DEFEND", false, None);
        }
    }
}
