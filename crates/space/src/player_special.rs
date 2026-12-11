//! What a player fires at will (`superweapon.js`'s `factionWeaponIndex`, `playerSpecial` and `specialTargets`): their
//! faction's special weapon, else, for a faction that gains from corruption, the hardpoint of their team's station that
//! fires only where a player sets it (`sim.js`'s `assignManual`); and their `special` command.

use xml::{Database, Object};

use crate::commands::{Answer, Why};
use crate::hardpoint::FireRules;
use crate::hardpoint_aim::{can_bear, restricted};
use crate::unit_type::number_or;
use crate::world::World;

/// What a player fires at will (`playerSpecial`): a special weapon, by its place among the world's, or a station and
/// the hardpoint of it fired by hand, by places, where it has one; with how charged it is, 1 when ready.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlayerSpecial {
    Weapon { weapon: usize, charge: f64 },
    Station { station: usize, hardpoint: Option<usize>, charge: f64 },
}

/// The index among its faction's special weapons of the one a faction fires in a skirmish (`factionWeaponIndex`):
/// its first's (`Special_Weapon_Index`), -1 where it names none known.
#[must_use]
pub fn faction_weapon_index(database: &Database, faction: &Object<'_>) -> f64 {
    let kind = database.object_type(js::trim(faction.str("Standalone_Space_Maps_Special_Weapon_A")));
    kind.map_or(-1.0, |kind| number_or(&kind, "Special_Weapon_Index", -1.0))
}

/// Whether a hardpoint fires only where a player sets it (`Requires_Manual_Target_Assignment`).
fn fired_by_hand(database: &Database, definition: usize) -> bool {
    database.hardpoints.at(definition).is_some_and(|it| it.bool("Requires_Manual_Target_Assignment").unwrap_or(false))
}

impl World {
    /// What a player fires at will (`playerSpecial`): where their faction names a special weapon of an index, theirs of
    /// that index, else none; else, for a faction that gains from corruption, the first live station of their team and
    /// its first hardpoint fired by hand. That hardpoint is charged by the time since one they set last fired, of the
    /// wait it then took (1 with none, 0 with no hardpoint or one destroyed).
    #[must_use]
    pub fn player_special(&self, database: &Database, player: i32) -> Option<PlayerSpecial> {
        let owner = self.player(player)?;
        let faction = database.factions.at(owner.faction)?;
        let index = faction_weapon_index(database, &faction);
        if index >= 0.0 {
            let found = self.special_weapons.iter().position(|weapon| weapon.player == player && weapon.index == index);
            return found.map(|weapon| PlayerSpecial::Weapon {
                weapon,
                charge: self.special_weapons[weapon].charge(self.time),
            });
        }
        if !faction.bool("Benefits_From_Corruption").unwrap_or(false) {
            return None;
        }
        let ours = |unit: &crate::unit::Unit| self.team_of_player(unit.player) == Some(owner.team);
        let station = self.units.iter().position(|unit| unit.is_station && !unit.dead && ours(unit))?;
        let hardpoints = &self.units[station].hardpoints;
        let hardpoint = hardpoints.iter().position(|it| fired_by_hand(database, it.definition));
        let charge = match hardpoint.map(|at| &hardpoints[at]) {
            Some(it) if !(it.destroyable && it.health <= 0.0) => {
                let since = self.time - owner.manual_start;
                if owner.manual_span > 0.0 && since < owner.manual_span { since / owner.manual_span } else { 1.0 }
            }
            _ => 0.0,
        };
        Some(PlayerSpecial::Station { station, hardpoint, charge })
    }

    /// Whether what a player fires at will may be fired at a unit or squadron, by number (`specialTargets`): a special
    /// weapon's as it may ([`World::special_can_target`]); a station's hardpoint's at a live unit (a squadron's first
    /// fighter) of no other player of the station's team, no build pad, that the hardpoint is not barred from.
    #[must_use]
    pub fn special_targets(&self, database: &Database, special: &PlayerSpecial, target: u32) -> bool {
        let (station, which) = match *special {
            PlayerSpecial::Weapon { weapon, .. } => return self.special_can_target(database, weapon, target),
            PlayerSpecial::Station { station, hardpoint, .. } => (station, hardpoint),
        };
        let Some(which) = which else { return false };
        let Some(at) = self.first_unit(target) else { return false };
        let other = &self.units[at];
        let team = self.team_of_player(self.units[station].player);
        if other.dead || other.is_pad || other.player < 0 || self.team_of_player(other.player) == team {
            return false;
        }
        !restricted(database, &self.units[station].hardpoints[which], other)
    }

    /// A unit by number, by place, or a squadron's first fighter.
    fn first_unit(&self, id: u32) -> Option<usize> {
        let first = self.squad(id).map(|squad| squad.fighters.first().copied());
        first.unwrap_or(Some(id)).and_then(|id| self.place_of(id))
    }

    /// A player sets a hardpoint fired by hand on a unit or squadron, by number (`assignManual`): one of a live unit,
    /// itself live and not already set, at a live enemy unit (a squadron's first fighter) of a player, that the
    /// unit's player sees and the hardpoint bears on. Whether it was set.
    pub fn assign_manual(&mut self, database: &Database, place: usize, which: usize, target: u32, player: i32) -> bool {
        let unit = &self.units[place];
        let Some(hardpoint) = unit.hardpoints.get(which) else { return false };
        let by_hand = fired_by_hand(database, hardpoint.definition);
        if unit.dead || !hardpoint.alive || hardpoint.manual.is_some() || !by_hand {
            return false;
        }
        let Some(at) = self.first_unit(target) else { return false };
        let other = &self.units[at];
        let enemy = self.team_of_player(other.player) != self.team_of_player(unit.player);
        if other.dead || other.player < 0 || !enemy {
            return false;
        }
        if !self.can_see(unit.player, at) || !can_bear(database, unit, hardpoint, other) {
            return false;
        }
        let id = other.id;
        let definition = database.hardpoints.at(hardpoint.definition);
        let hardpoint = &mut self.units[place].hardpoints[which];
        if hardpoint.rules.is_none() {
            hardpoint.rules = definition.map(|definition| FireRules::of(&definition));
        }
        (hardpoint.manual, hardpoint.manual_by) = (Some(id), Some(player));
        true
    }

    /// A player's `special` command: with nothing to fire at will, nothing; a station's hardpoint is set on the unit
    /// or squadron named ([`World::assign_manual`]); a special weapon fires at it, where it may be fired at it.
    pub(crate) fn special_by_command(&mut self, database: &Database, player: i32, target: u32) -> Answer {
        let aimed = self.find_live(target);
        let Some(special) = self.player_special(database, player) else { return Answer::Nothing };
        let refused = Answer::Refused(Why::NotAValidTarget);
        match special {
            PlayerSpecial::Station { station, hardpoint, .. } => {
                let set = hardpoint
                    .zip(aimed)
                    .is_some_and(|(which, aimed)| self.assign_manual(database, station, which, aimed, player));
                if set { Answer::Nothing } else { refused }
            }
            PlayerSpecial::Weapon { weapon, .. } => {
                let Some(aimed) = aimed.filter(|&aimed| self.special_can_target(database, weapon, aimed)) else {
                    return refused;
                };
                self.fire_special(database, weapon, aimed)
                    .map_or(Answer::Nothing, |why| Answer::Refused(Why::Special(why)))
            }
        }
    }
}
