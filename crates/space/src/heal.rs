//! Units that heal (`sim.js`'s `updateHeal`), and the shares of health they read (`healthFrac`, `healShare`).

use xml::Database;

use crate::events::Event;
use crate::unit::Unit;
use crate::unit_parts::Heal;
use crate::world::World;

impl Unit {
    /// Its share of its health (`healthFrac`): its hull's, held between 0 and 1, or its destroyable hardpoints'
    /// where less and it dies with the last of them; 0 where its limit is not above 0.
    #[must_use]
    pub fn health_fraction(&self) -> f64 {
        if self.max_health.is_nan() || self.max_health <= 0.0 {
            return 0.0;
        }
        // As the reference's clamp, a share not a number stays one.
        let hull = (self.health / self.max_health).clamp(0.0, 1.0);
        if !self.hardpoints_kill {
            return hull;
        }
        let hardpoints = self.hardpoint_share();
        if hardpoints < hull { hardpoints } else { hull }
    }

    /// Its standing destroyable hardpoints' share of all their health (`hardpointShare`): 0 where none stands.
    #[must_use]
    pub fn hardpoint_share(&self) -> f64 {
        let points = self.hardpoints.iter().filter(|hardpoint| hardpoint.destroyable);
        let (mut health, mut most, mut live) = (0.0, 0.0, 0);
        for hardpoint in points {
            most += hardpoint.max_health;
            if hardpoint.alive && hardpoint.health > 0.0 {
                health += hardpoint.health;
                live += 1;
            }
        }
        if live > 0 && health > 0.0 && most > 0.0 { health / most } else { 0.0 }
    }

    /// How much of it a heal finds standing (`healShare`): its hull's share, at most 1, or its standing destroyable
    /// hardpoints' where it dies with the last of them.
    #[must_use]
    pub fn heal_share(&self) -> f64 {
        if !self.hardpoints_kill {
            return if self.max_health > 0.0 { js::min(1.0, self.health / self.max_health) } else { 0.0 };
        }
        let standing = self
            .hardpoints
            .iter()
            .filter(|hardpoint| hardpoint.destroyable && hardpoint.alive && hardpoint.health > 0.0);
        let (health, most) = standing
            .fold((0.0, 0.0), |(health, most), hardpoint| (health + hardpoint.health, most + hardpoint.max_health));
        if health > 0.0 && most > 0.0 { js::min(1.0, health / most) } else { 0.0 }
    }

    /// Mends it by a heal (`mend`): its weakest standing destroyable hardpoint below its limit, else its hull.
    fn mend(&mut self, heal: &Heal) {
        let (mut worst, mut fraction) = (None, 1.0);
        for (place, hardpoint) in self.hardpoints.iter().enumerate() {
            if hardpoint.destroyable && hardpoint.alive && hardpoint.health > 0.0 {
                let share = hardpoint.health / hardpoint.max_health;
                if share < fraction {
                    fraction = share;
                    worst = Some(place);
                }
            }
        }
        let mended = |health: f64, most: f64| js::min(most, js::max(0.0, health + most * heal.percent + heal.amount));
        match worst {
            Some(place) => {
                let hardpoint = &mut self.hardpoints[place];
                hardpoint.health = mended(hardpoint.health, hardpoint.max_health);
            }
            None => self.health = mended(self.health, self.max_health),
        }
    }
}

impl World {
    /// One of a unit's heals takes its turn (`updateHeal`), once its interval has passed. Without reach it mends the
    /// unit itself, where hurt. With reach it mends the hurt units of its team in reach, but itself, those jumping in
    /// and structures,
    /// that its types and categories allow: each of them, or the one with the least standing, which the room is told
    /// of.
    pub(crate) fn heal(&mut self, database: &Database, place: usize, which: usize, dt: f64) {
        let unit = &mut self.units[place];
        let heal = &mut unit.heals[which];
        heal.timer -= dt;
        if heal.timer > 0.0 {
            return;
        }
        heal.timer = heal.interval;
        let heal = heal.clone();
        if heal.range <= 0.0 {
            if unit.health_fraction() < 1.0 {
                unit.mend(&heal);
            }
            return;
        }
        let (healer, x, y, player) = (unit.id, unit.x, unit.y, unit.player);
        let team = self.player(player).map(|owner| owner.team);
        let (mut best, mut least) = (None, 1.0);
        for target in 0..self.units.len() {
            let other = &self.units[target];
            if other.dead || other.id == healer || other.hyper.is_some() || other.is_structure {
                continue;
            }
            if self.player(other.player).map(|owner| owner.team) != team {
                continue;
            }
            let share = other.heal_share();
            let (dx, dy) = (other.x - x, other.y - y);
            if share >= 1.0 || dx * dx + dy * dy > heal.range * heal.range {
                continue;
            }
            if !allows(database, &heal, other) {
                continue;
            }
            if !heal.single {
                self.units[target].mend(&heal);
                continue;
            }
            if share < least {
                least = share;
                best = Some(target);
            }
        }
        if let Some(target) = best {
            self.units[target].mend(&heal);
            let unit = self.units[target].id;
            self.events.push(Event::Healed { unit, by: healer });
        }
    }
}

/// Whether a heal's types and categories allow a unit: not a type it leaves; a type it names, or of a category it
/// names, any where it names neither. `ALL` is every category, and `HERO` a hero's in space too.
fn allows(database: &Database, heal: &Heal, unit: &Unit) -> bool {
    let Some(kind) = database.types.at(unit.kind) else { return false };
    let name =
        if heal.types.is_empty() && heal.excluded.is_empty() { String::new() } else { kind.name().to_uppercase() };
    if heal.excluded.contains(&name) {
        return false;
    }
    if heal.types.contains(&name) || (heal.categories.is_empty() && heal.types.is_empty()) {
        return true;
    }
    let own = database.categories(&kind);
    let has = |category: &str| own.iter().any(|own| own == category);
    heal.categories
        .iter()
        .any(|category| category == "ALL" || has(category) || (category == "HERO" && (has("SPACEHERO") || has("HERO"))))
}
