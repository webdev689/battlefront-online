//! The bonuses units give each other (`land.js`'s `bonusSource`, `carryBonuses`, `dropCarried`, `giveBonus`,
//! `refreshBonuses` and `syncCombatBonuses`): each source of bonuses a type offers on land
//! ([`tactical::bonus_sources`]) gives its combat modifiers to the live units it fits, while its holder lives.

use tactical::{BonusSource, LAND, bonus_sources};
use xml::{Database, Object};

use crate::combat::ModSource;
use crate::world::LandWorld;

/// A holder of a type's bonus sources (`bonusHolders`' entries).
#[derive(Debug, Clone, PartialEq)]
pub struct BonusHolder {
    /// Its number, which names the modifiers it gives (`keys`).
    pub id: u32,
    /// The type that offers them, by its place, and the side whose they are.
    pub object_type: usize,
    pub side: i32,
    /// The unit that holds them, if one does; and then the units they gave to, in order, a unit given to again
    /// listed again (`hit`).
    pub host: Option<u32>,
    pub given: Option<Vec<u32>>,
    /// Whether a unit carries them for a type it came with (`carried`).
    pub carried: bool,
}

impl BonusHolder {
    fn key(&self, place: usize) -> ModSource {
        ModSource::Bonus { holder: self.id, place }
    }
}

impl LandWorld {
    fn sources<'database>(database: &'database Database, object_type: usize) -> Vec<BonusSource<'database>> {
        database.types.at(object_type).map_or_else(Vec::new, |kind| bonus_sources(&kind, LAND))
    }

    /// Whether a unit is dead, gone or not in the world.
    fn lost(&self, id: u32) -> bool {
        self.unit(id).is_none_or(|unit| unit.dead || unit.gone)
    }

    /// Whether a holder's host is dead or gone; never for one without a host.
    fn host_lost(&self, holder: &BonusHolder) -> bool {
        holder.host.is_some_and(|host| self.lost(host))
    }

    /// The live units, by their numbers.
    fn live(&self) -> Vec<u32> {
        self.units.iter().filter(|unit| !unit.dead).map(|unit| unit.id).collect()
    }

    /// Offers a side the bonus sources of a type, held by a unit or by none (`bonusSource`): a new holder, which
    /// gives to every live unit. Its place among the holders; none for a type that offers none on land.
    pub fn bonus_source(
        &mut self,
        database: &Database,
        kind: &Object<'_>,
        side: i32,
        host: Option<u32>,
    ) -> Option<usize> {
        if bonus_sources(kind, LAND).is_empty() {
            return None;
        }
        self.last_holder += 1;
        let given = host.map(|_| Vec::new());
        let holder = BonusHolder { id: self.last_holder, object_type: kind.place(), side, host, given, carried: false };
        self.bonus_holders.push(holder);
        let at = self.bonus_holders.len() - 1;
        for id in self.live() {
            self.give_bonus(database, at, id);
        }
        Some(at)
    }

    /// Offers the bonuses a company's types offer, carried by a unit or by none (`carryBonuses`): the company's own
    /// and those of its units the database has, but the host's own type and those it made. Nothing for a dead host,
    /// or for no side, which is the host's unless given.
    pub fn carry_bonuses(
        &mut self,
        database: &Database,
        company: &Object<'_>,
        host: Option<u32>,
        made: &[usize],
        side: Option<i32>,
    ) {
        let host_unit = host.and_then(|host| self.unit(host));
        if host_unit.is_some_and(|unit| unit.dead) {
            return;
        }
        let host_type = host_unit.map(|unit| unit.object_type);
        let Some(side) = side.or_else(|| host_unit.map(|unit| unit.side)) else { return };
        let units = company.list("Company_Units").into_iter().filter_map(|name| database.object_type(name));
        for kind in std::iter::once(*company).chain(units) {
            let place = kind.place();
            if Some(place) == host_type || made.contains(&place) || bonus_sources(&kind, LAND).is_empty() {
                continue;
            }
            if let Some(at) = self.bonus_source(database, &kind, side, host) {
                self.bonus_holders[at].carried = true;
            }
        }
    }

    /// Takes away the bonuses carried by any of the hosts given, from the live units they gave to (`dropCarried`).
    pub fn drop_carried(&mut self, database: &Database, hosts: &[u32]) {
        let holders = std::mem::take(&mut self.bonus_holders);
        let mut kept = Vec::with_capacity(holders.len());
        for holder in holders {
            if holder.carried && holder.host.is_some_and(|host| hosts.contains(&host)) {
                self.take_back(database, &holder, holder.given.as_deref().unwrap_or_default());
                continue;
            }
            kept.push(holder);
        }
        self.bonus_holders.extend(kept);
    }

    /// Takes each of a holder's modifiers from those of the units given that are not dead.
    fn take_back(&mut self, database: &Database, holder: &BonusHolder, units: &[u32]) {
        let count = Self::sources(database, holder.object_type).len();
        for &id in units {
            if self.unit(id).is_some_and(|unit| !unit.dead) {
                for place in 0..count {
                    self.drop_combat_mod(id, &holder.key(place));
                }
            }
        }
    }

    /// Gives a unit not dead or gone a holder's bonuses (`giveBonus`), each source's where it fits: not its host's
    /// own unless it applies to itself, switched on by the battle's story powers or its Initially_Enabled, and
    /// fitting the unit's type and side. A modifier the unit holds already at that value is not given again; a
    /// unit given any is listed among those given to.
    fn give_bonus(&mut self, database: &Database, at: usize, id: u32) {
        let Some(unit) = self.unit(id).filter(|unit| !unit.dead && !unit.gone) else { return };
        let holder = &self.bonus_holders[at];
        let (Some(kind), Some(unit_type)) =
            (database.types.at(holder.object_type), database.types.at(unit.object_type))
        else {
            return;
        };
        let faction =
            |side: i32| usize::try_from(side).ok().and_then(|side| self.factions.get(side)).map_or("", String::as_str);
        let owner = faction(holder.side);
        let theirs = if unit.side >= 0 { faction(unit.side) } else { "" };
        let mut given = Vec::new();
        for (place, source) in bonus_sources(&kind, LAND).into_iter().enumerate() {
            if holder.host == Some(id) && !source.on_self {
                continue;
            }
            if !self.powers.on(owner, kind.name(), source.name.unwrap_or(""), source.initially)
                || !source.fits_type(database, &unit_type, "")
                || !source.fits_owner(theirs, self.ally(holder.side, unit.side))
            {
                continue;
            }
            for (made, value) in source.mods {
                given.push((made, source.key, holder.key(place), value));
            }
        }
        let mut hit = false;
        for (made, key, source, value) in given {
            if self.unit(id).is_some_and(|unit| unit.combat_mods.holds(made, key, source.clone(), value)) {
                continue;
            }
            self.add_combat_mod(database, id, made, key, source, value);
            hit = true;
        }
        if hit && let Some(list) = &mut self.bonus_holders[at].given {
            list.push(id);
        }
    }

    /// A story power switched a type's bonuses on or off (`refreshBonuses`): each of its holders takes its bonuses
    /// back, from the units it gave to or, where it keeps no list, from every live unit, and while its host lives
    /// gives to every live unit again.
    pub fn refresh_bonuses(&mut self, database: &Database, object_type: usize) {
        for at in 0..self.bonus_holders.len() {
            let holder = self.bonus_holders[at].clone();
            if holder.object_type != object_type {
                continue;
            }
            let units = holder.given.clone().unwrap_or_else(|| self.live());
            self.take_back(database, &holder, &units);
            if let Some(list) = &mut self.bonus_holders[at].given {
                list.clear();
            }
            if !self.host_lost(&holder) {
                for id in self.live() {
                    self.give_bonus(database, at, id);
                }
            }
        }
    }

    /// Bonuses kept up with the units (`syncCombatBonuses`): each unit come since last time, not dead or gone, holds
    /// its type's sources and takes those of every holder but its own and those whose host is lost; then each holder
    /// whose host is lost takes its bonuses back from the live units it gave to and goes.
    pub fn sync_combat_bonuses(&mut self, database: &Database) {
        while self.bonus_seen < self.units.len() {
            let unit = &self.units[self.bonus_seen];
            self.bonus_seen += 1;
            if unit.dead || unit.gone {
                continue;
            }
            let (id, object_type, side) = (unit.id, unit.object_type, unit.side);
            if let Some(kind) = database.types.at(object_type) {
                self.bonus_source(database, &kind, side, Some(id));
            }
            for at in 0..self.bonus_holders.len() {
                let holder = &self.bonus_holders[at];
                if holder.host != Some(id) && !self.host_lost(holder) {
                    self.give_bonus(database, at, id);
                }
            }
        }
        let holders = std::mem::take(&mut self.bonus_holders);
        let mut kept = Vec::with_capacity(holders.len());
        for mut holder in holders {
            if self.host_lost(&holder) {
                self.take_back(database, &holder, holder.given.as_deref().unwrap_or_default());
                if let Some(list) = &mut holder.given {
                    list.clear();
                }
                continue;
            }
            kept.push(holder);
        }
        self.bonus_holders.extend(kept);
    }
}
