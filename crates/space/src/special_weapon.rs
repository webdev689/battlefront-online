//! Special weapons fired from off the map (`superweapon.js`'s `SpecialWeapon`, `useUpgrades`, `specialWeaponSource`
//! and `placeSpecialWeapons`): an ion cannon or a hypervelocity gun a player fires at a target, in pulses, and waits
//! to charge again. In a skirmish each is placed for every player whose faction names one, and firing it takes the
//! upgrades that enable it. What a player finds to fire it with (`playerSpecial`, `specialTargets`) comes with the
//! players' commands, and placing a campaign's (`placeCampaignSpecialWeapons`) with a campaign's battle; the sounds
//! announcing it firing and ready are the client's.

use xml::{Database, Object};

use crate::events::Event;
use crate::launch::{Firing, Gun, Shooter};
use crate::numbers::or_zero;
use crate::unit_type::number_or;
use crate::world::World;

/// A special weapon (`SpecialWeapon`).
#[derive(Debug, Clone, PartialEq)]
pub struct SpecialWeapon {
    /// Its type, by its place among the database's types, and the player it is for.
    pub kind: usize,
    pub player: i32,
    /// Where it fires from, and the way it heads (always 0).
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub heading: f64,
    /// When it last fired and when it is charged again, 0 once it is (`firedAt`, `readyAt`).
    pub fired_at: f64,
    pub ready_at: f64,
    /// The pulses left to fire, when the next is due and the seconds between them (`left`, `nextAt`, `delay`).
    pub left: f64,
    pub next_at: f64,
    pub delay: f64,
    /// What it fires at, by number (a unit or squadron), and the projectile it fires, by its place among the
    /// database's types (`target`, `proj`).
    pub target: Option<u32>,
    pub projectile: Option<usize>,
    /// Its index among a faction's special weapons, and the place of its announcements among a faction's
    /// (`Special_Weapon_Index`, `Special_Weapon_Target_Action_Index`).
    pub index: f64,
    pub action: f64,
    /// The categories it may be fired at, in capitals; any where none (`Special_Weapon_Valid_Targets`).
    pub valid: Vec<String>,
}

impl SpecialWeapon {
    /// A special weapon of a type for a player, at a place, uncharged by nothing: ready at once.
    #[must_use]
    pub fn new(kind: &Object<'_>, player: i32, [x, y, z]: [f64; 3]) -> Self {
        let valid = kind.str("Special_Weapon_Valid_Targets").split('|').map(|name| js::trim(name).to_uppercase());
        Self {
            kind: kind.place(),
            player,
            x,
            y,
            z,
            heading: 0.0,
            fired_at: 0.0,
            ready_at: 0.0,
            left: 0.0,
            next_at: 0.0,
            delay: 0.0,
            target: None,
            projectile: None,
            index: number_or(kind, "Special_Weapon_Index", 0.0),
            action: number_or(kind, "Special_Weapon_Target_Action_Index", 0.0),
            valid: valid.filter(|name| !name.is_empty()).collect(),
        }
    }

    /// How charged it is at a time, from 0 to 1 (`charge`): fully where it is ready.
    #[must_use]
    pub fn charge(&self, time: f64) -> f64 {
        if self.ready_at == 0.0 {
            return 1.0;
        }
        let share = (time - self.fired_at) / js::max(1e-6, self.ready_at - self.fired_at);
        js::max(0.0, js::min(1.0, share))
    }
}

/// The upgrades a player's team holds that let special weapons fire in a skirmish (`useUpgrades`): those of types
/// that are skirmish superweapons or enable special weapons, in the order held.
#[must_use]
pub fn enabling_upgrades<'u>(database: &Database, upgrades: impl IntoIterator<Item = &'u String>) -> Vec<&'u String> {
    let enables = |kind: &Object<'_>| {
        kind.bool("Is_Skirmish_Tactical_Super_Weapon").unwrap_or(false)
            || kind.bool("Enable_Special_Weapons").unwrap_or(false)
    };
    upgrades.into_iter().filter(|name| database.object_type(name).is_some_and(|kind| enables(&kind))).collect()
}

/// Where a map has special weapons fire from (`specialWeaponSource`): its first object of a type that is a special
/// weapon's source, of those given by type (its place among the database's types) and place, its height 0 where it
/// is none.
#[must_use]
pub fn special_weapon_source(
    database: &Database,
    objects: impl IntoIterator<Item = (usize, [f64; 3])>,
) -> Option<[f64; 3]> {
    let source = |kind: usize| {
        database
            .types
            .at(kind)
            .is_some_and(|kind| kind.behaviors().iter().any(|name| name == "DUMMY_SPECIAL_WEAPON_SOURCE"))
    };
    objects.into_iter().find(|&(kind, _)| source(kind)).map(|(_, [x, y, z])| [x, y, or_zero(z)])
}

impl World {
    /// Places each player's special weapons, as a skirmish does (`placeSpecialWeapons`): for every player of a
    /// faction, the special weapons in space its faction names first and second, at the map's source, else the
    /// middle; those already placed are let go.
    pub fn place_special_weapons(&mut self, database: &Database) {
        let at = self.special_weapon_source.unwrap_or([0.0; 3]);
        self.special_weapons.clear();
        for player in &self.players {
            let Some(faction) = database.factions.at(player.faction).filter(|_| player.id >= 0) else { continue };
            for key in ["Standalone_Space_Maps_Special_Weapon_A", "Standalone_Space_Maps_Special_Weapon_B"] {
                let kind = database.object_type(js::trim(faction.str(key)));
                if let Some(kind) = kind.filter(|kind| kind.bool("Is_Special_Weapon_In_Space").unwrap_or(false)) {
                    self.special_weapons.push(SpecialWeapon::new(&kind, player.id, at));
                }
            }
        }
    }

    /// Whether a special weapon may fire (`enabled`): always but in a skirmish, where its player's team must hold an
    /// upgrade that lets it.
    #[must_use]
    pub fn special_enabled(&self, database: &Database, weapon: usize) -> bool {
        !self.skirmish || !self.special_upgrades(database, weapon).is_empty()
    }

    /// The upgrades a special weapon's player's team holds that let it fire in a skirmish (`useUpgrades`).
    fn special_upgrades(&self, database: &Database, weapon: usize) -> Vec<String> {
        let team = self.player(self.special_weapons[weapon].player).map(|player| player.team);
        let held = team.and_then(|team| self.team(team)).map(|team| &team.upgrades).into_iter().flatten();
        enabling_upgrades(database, held).into_iter().cloned().collect()
    }

    /// Whether a special weapon may be fired at a unit or squadron, by number (`canTarget`): one that lives, is no
    /// build pad, and is of no other player of its player's team, of a category it may be fired at where it names
    /// any (a squadron's, its first fighter's; none where it has none).
    #[must_use]
    pub fn special_can_target(&self, database: &Database, weapon: usize, target: u32) -> bool {
        let weapon = &self.special_weapons[weapon];
        let (player, kind) = if let Some(unit) = self.unit(target) {
            if unit.dead || unit.is_pad {
                return false;
            }
            (unit.player, Some(unit.kind))
        } else if let Some(squad) = self.squad(target) {
            if squad.dead {
                return false;
            }
            (squad.player, squad.fighters.first().and_then(|&fighter| self.unit(fighter)).map(|unit| unit.kind))
        } else {
            return false;
        };
        let team = |id: i32| self.player(id).map(|player| player.team);
        if player >= 0 && team(player) == team(weapon.player) {
            return false;
        }
        let categories = kind.and_then(|kind| database.types.at(kind)).map(|kind| database.categories(&kind));
        let categories = categories.unwrap_or_default();
        weapon.valid.is_empty() || weapon.valid.iter().any(|name| categories.contains(name))
    }

    /// Fires a special weapon at a unit or squadron, by number (`fire`): what stops it, else nothing. It must be
    /// charged (to 0.99), enabled, able to be fired at the target, and of a type naming a projectile. It then fires
    /// its pulses (at least one) from now, the seconds between them apart, and is charged again its recharge (30 at
    /// first, 0.1 at the least) from now; in a skirmish firing takes the upgrades that let it fire.
    pub fn fire_special(&mut self, database: &Database, weapon: usize, target: u32) -> Option<&'static str> {
        let held = &self.special_weapons[weapon];
        if held.charge(self.time) < 0.99 {
            return Some("Not ready");
        }
        if !self.special_enabled(database, weapon) {
            return Some("Purchase a special weapon upgrade");
        }
        if !self.special_can_target(database, weapon, target) {
            return Some("Not a valid target");
        }
        let kind = database.types.at(self.special_weapons[weapon].kind);
        let first = kind.as_ref().and_then(|kind| kind.list("Projectile_Types").first().copied()).unwrap_or("");
        let (Some(kind), Some(projectile)) = (kind, database.object_type(first)) else { return Some("No projectile") };
        let time = self.time;
        let held = &mut self.special_weapons[weapon];
        held.projectile = Some(projectile.place());
        held.target = Some(target);
        held.left = js::max(1.0, number_or(&kind, "Projectile_Fire_Pulse_Count", 1.0));
        held.delay = number_or(&kind, "Projectile_Fire_Pulse_Delay_Seconds", 0.0);
        (held.next_at, held.fired_at) = (time, time);
        held.ready_at = time + js::max(0.1, number_or(&kind, "Projectile_Fire_Recharge_Seconds", 30.0));
        if self.skirmish {
            let used = self.special_upgrades(database, weapon);
            let team = self.player(self.special_weapons[weapon].player).map(|player| player.team);
            if let Some(team) = team.and_then(|team| self.team_mut(team)) {
                for name in &used {
                    team.upgrades.shift_remove(name);
                }
            }
        }
        self.special_pulse(database, weapon);
        self.events.push(Event::SpecialWeaponFired { weapon, target });
        None
    }

    /// Fires a special weapon's pulses that are due (`pulse`), each at its target (a squadron's first fighter), until
    /// none is left or the next is not yet due; none is left once the target is dead, or a squadron with no fighters.
    fn special_pulse(&mut self, database: &Database, weapon: usize) {
        loop {
            let held = &self.special_weapons[weapon];
            if !(held.left > 0.0 && self.time >= held.next_at) {
                return;
            }
            let aim = held.target.and_then(|id| match self.squad(id) {
                Some(squad) if !squad.dead => squad.fighters.first().and_then(|&fighter| self.place_of(fighter)),
                Some(_) => None,
                None => self.place_of(id).filter(|&place| !self.units[place].dead),
            });
            let projectile = held.projectile.and_then(|projectile| database.types.at(projectile));
            let (Some(aim), Some(projectile)) = (aim, projectile) else {
                self.special_weapons[weapon].left = 0.0;
                return;
            };
            let from = [held.x, held.y, held.z];
            self.launch(database, &projectile, Shooter::Special(weapon), aim, Firing::new(Gun::Ability, from));
            let held = &mut self.special_weapons[weapon];
            held.left -= 1.0;
            held.next_at += held.delay;
        }
    }

    /// A special weapon's turn (`update`): it fires the pulses due; once charged again and enabled, it is ready.
    pub fn update_special(&mut self, database: &Database, weapon: usize) {
        if self.special_weapons[weapon].left > 0.0 {
            self.special_pulse(database, weapon);
        }
        let ready_at = self.special_weapons[weapon].ready_at;
        if ready_at != 0.0 && self.time >= ready_at && self.special_enabled(database, weapon) {
            self.special_weapons[weapon].ready_at = 0.0;
            self.events.push(Event::SpecialWeaponOnline { weapon });
        }
    }
}
