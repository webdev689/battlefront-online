//! What a land battle is fought with (`galactic.js`'s `landBattleSetup`, its `campaign` record): the companies the
//! attacker sends down from orbit, the defender's garrison, structures and the structures a battle left on the map,
//! the owners in orbit, the attacker's bombing run, and the upgrades each faction carries. The story's plots and map,
//! the galaxy's snapshot, the view, the players and the rest of the record wait on the story and the battle rooms.

use indexmap::IndexMap;
use xml::Database;

use crate::autoresolve::{BombingRun, orbit_bombing_run};
use crate::battles::Engagement;
use crate::forces::is_human_faction;
use crate::invasion::{InvadingForce, invasion_forces};
use crate::planet_abilities::{Upgrades, battle_upgrades};
use crate::record::{GalacticUnit, Galaxy, TacticalStructure, UnitPlace};

/// A company the attacker sends (`invasionForces`' own), and whether it leads the landing (`lead`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LandingForce {
    pub force: InvadingForce,
    pub lead: bool,
}

/// A unit of the defender's on the planet: its id (`g:` or `s:` and its place), type, the marker it stands at (-1
/// where none was given) and its name where it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroundUnit {
    pub id: String,
    pub kind: usize,
    pub marker: i64,
    pub unit_name: Option<String>,
}

/// The attacker: its side on the map (`side`, 0 where it is the local team), whether it raids, and its companies.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LandAttacker {
    pub side: u8,
    pub raid: bool,
    pub units: Vec<LandingForce>,
}

/// The defender: its side on the map, its garrison, the structures a battle left on the map (every owner's), its
/// technology, and its ground structures.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LandDefender {
    pub side: u8,
    pub units: Vec<GroundUnit>,
    pub tactical_structures: Vec<TacticalStructure>,
    pub tech: f64,
    pub structures: Vec<GroundUnit>,
}

/// The land battle's record (`campaign`): the planet and its type, the owners of the fleets in orbit, the attacker's
/// bombing run, the sides, the upgrades by faction, and each side.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LandSetup {
    pub planet: usize,
    pub planet_kind: usize,
    pub orbit_owners: Vec<Option<String>>,
    pub bombing_run: Option<BombingRun>,
    pub sides: [Option<String>; 2],
    pub upgrades: IndexMap<String, Upgrades>,
    pub attacker: LandAttacker,
    pub defender: LandDefender,
}

fn unit_name(unit: &GalacticUnit) -> Option<String> {
    unit.unit_name.clone().flatten().filter(|name| !name.is_empty())
}

/// The defender's units of a list (`g:` the garrison, `s:` the ground structures).
fn ground_units(units: &[GalacticUnit], prefix: &str, defender: Option<&str>) -> Vec<GroundUnit> {
    units
        .iter()
        .enumerate()
        .filter(|(_, unit)| unit.owner.as_deref() == defender)
        .map(|(index, unit)| GroundUnit {
            id: format!("{prefix}:{index}"),
            kind: unit.kind,
            marker: unit.marker_id.unwrap_or(-1),
            unit_name: unit_name(unit),
        })
        .collect()
}

/// The companies sent (`landBattleSetup`'s attacker): those the attacker could invade with, kept where the battle
/// holds them, else where its ids name them, else all; each leads where the battle's leads hold it.
fn landing_forces(galaxy: &Galaxy, database: &Database, battle: &Engagement) -> Vec<LandingForce> {
    let records = battle.records.as_ref().map(|held| galaxy.held_places(held));
    let leads = battle.leads.as_ref().map(|held| galaxy.held_places(held)).unwrap_or_default();
    invasion_forces(galaxy, database, battle.planet, battle.attacker.as_deref())
        .into_iter()
        .filter_map(|force| {
            let place = force_place(&force.gid)?;
            let sent = match (&records, &battle.invasion_ids) {
                (Some(records), _) => records.contains(&place),
                (None, Some(ids)) => ids.contains(&force.gid),
                (None, None) => true,
            };
            sent.then(|| LandingForce { lead: leads.contains(&place), force })
        })
        .collect()
}

/// The place of a fleet's unit an invading force names (`fleet:unit`).
fn force_place(gid: &str) -> Option<UnitPlace> {
    let (fleet, unit) = gid.split_once(':')?;
    Some(UnitPlace::Fleet { fleet: fleet.parse().ok()?, unit: unit.parse().ok()? })
}

/// The team the local player fights on (`myTeam`): 0 in a game of humans (`net`) where a side is human (the battle's
/// `humans`), else 0 where the turn acts as the attacker as written (`me`), else 1.
#[must_use]
pub fn local_team(
    galaxy: &Galaxy,
    net: bool,
    me: Option<&str>,
    (attacker, defender): (Option<&str>, Option<&str>),
) -> u8 {
    let human = |faction: Option<&str>| is_human_faction(galaxy, faction.unwrap_or_default());
    u8::from(!(net && (human(attacker) || human(defender))) && attacker != me)
}

/// The land battle's record for a battle (`landBattleSetup`'s `campaign`), the attacker on the local team's side
/// (`my_team`, 0 or 1): none where the planet is not in the galaxy.
#[must_use]
pub fn land_setup(galaxy: &Galaxy, database: &Database, battle: &Engagement, my_team: u8) -> Option<LandSetup> {
    let planet = galaxy.planets.get(battle.planet)?;
    let (attacker, defender) = (battle.attacker.as_deref(), battle.defender.as_deref());
    let here = i64::try_from(battle.planet).unwrap_or(-1);
    let mut orbit_owners: Vec<Option<String>> = Vec::new();
    for fleet in &galaxy.fleets {
        if fleet.planet == here
            && fleet.leg.is_none()
            && !fleet.units.is_empty()
            && !orbit_owners.contains(&fleet.owner)
        {
            orbit_owners.push(fleet.owner.clone());
        }
    }
    // the faction's own spelling, and NaN or 0 read as 0 (`|| 0`)
    let tech = galaxy
        .players
        .iter()
        .find(|player| Some(player.faction.as_str()) == defender)
        .map_or(0.0, |player| player.tech);
    let tech = if tech == 0.0 || tech.is_nan() { 0.0 } else { tech };
    let (attacker_side, defender_side) = if my_team == 0 { (0, 1) } else { (1, 0) };
    Some(LandSetup {
        planet: battle.planet,
        planet_kind: planet.kind,
        orbit_owners,
        bombing_run: orbit_bombing_run(galaxy, database, battle.planet, attacker),
        sides: [attacker.map(str::to_owned), defender.map(str::to_owned)],
        upgrades: battle_upgrades(galaxy, database, Some(battle.planet)),
        attacker: LandAttacker {
            side: attacker_side,
            raid: battle.raid,
            units: landing_forces(galaxy, database, battle),
        },
        defender: LandDefender {
            side: defender_side,
            units: ground_units(&planet.garrison, "g", defender),
            tactical_structures: planet.tactical_structures.clone(),
            tech,
            structures: ground_units(&planet.ground_structures, "s", defender),
        },
    })
}
