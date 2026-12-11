//! What a space battle is fought with (`galactic.js`'s `battleSetup`, its `campaign` record): each side's ships in
//! orbit, the defender's station and orbital structures, the upgrades each faction carries, the planet's owner and the
//! superweapons its ground fires into space. The story's plots and map, the galaxy's snapshot, the view, the players
//! and the rest of the record wait on the story and the battle rooms. A land battle's is `land_setup`'s.

use indexmap::IndexMap;
use xml::Database;

use crate::fleet_management::ai_pathfinder;
use crate::invasion::{carried_company, company_space_form, space_battle_type};
use crate::land_setup::{LandSetup, land_setup, local_team};
use crate::owner::ship_owner;
use crate::planet_abilities::{Upgrades, battle_upgrades};
use crate::record::{GalacticUnit, Galaxy};

/// A unit a side brings: its id (`fleet:unit`, `o:structure`), the type it fights as, its name where it has one
/// (`unitNameField`), the company it carries where that company fights as this ship or rides the flagship, and whether
/// it leads its side's fleets (`pathfinder`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetupUnit {
    pub id: String,
    pub kind: usize,
    pub unit_name: Option<String>,
    pub company: Option<usize>,
    pub pathfinder: bool,
}

/// A side: its team (the attacker's 0, the defender's 1), its ships, and for the defender its station where it holds
/// it and its orbital structures.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetupSide {
    pub team: u8,
    pub units: Vec<SetupUnit>,
    pub station: Option<usize>,
    pub orbital: Vec<SetupUnit>,
}

/// The space battle's record (`campaign`): the planet and its type, the upgrades by faction, the sides, the planet's
/// owner, its ground's superweapons that fire into space, and each side.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpaceSetup {
    pub planet: usize,
    pub planet_kind: usize,
    pub upgrades: IndexMap<String, Upgrades>,
    pub sides: [Option<String>; 2],
    pub planet_owner: Option<String>,
    pub planet_weapons: Vec<usize>,
    pub attacker: SetupSide,
    pub defender: SetupSide,
}

/// Whether a company's member rides the flagship in a space battle (`flagshipRider`): it says so, and is no ship of
/// its own nor has a model in space.
fn flagship_rider(database: &Database, name: &str) -> bool {
    database.object_type(name).is_some_and(|member| {
        member.bool("Attach_To_Flagship_During_Space_Battle") == Some(true)
            && member.str("Unique_Space_Unit").is_empty()
            && !member.has("Space_Model_Name")
    })
}

/// Whether a company rides its fleet's flagship (`ridesFlagship`, `campaignbattle.js`'s): it has members, and every
/// one does.
#[must_use]
pub fn rides_flagship(database: &Database, company: usize) -> bool {
    let Some(kind) = database.types.at(company) else { return false };
    let members = kind.list("Company_Units");
    !members.is_empty() && members.into_iter().all(|name| flagship_rider(database, name))
}

/// A unit's name, where it has one (`unitNameField`).
fn unit_name(unit: &GalacticUnit) -> Option<String> {
    unit.unit_name.clone().flatten().filter(|name| !name.is_empty())
}

/// A side's ships (`battleSetup`'s `units`): those of the fleets in orbit, not in a jump, that are the owner's, by
/// their own owners else their fleets', in the fleets' order; the AI's pathfinder among them leads.
fn side_units(galaxy: &Galaxy, database: &Database, planet: usize, owner: Option<&str>) -> Vec<SetupUnit> {
    let here = i64::try_from(planet).unwrap_or(-1);
    let mine: Vec<(usize, usize)> = galaxy
        .fleets
        .iter()
        .enumerate()
        .filter(|(_, fleet)| fleet.planet == here && fleet.leg.is_none())
        .flat_map(|(at, fleet)| {
            let owned = fleet.units.iter().enumerate().filter(move |(_, unit)| ship_owner(unit, fleet) == owner);
            owned.map(move |(unit, _)| (at, unit))
        })
        .collect();
    let records: Vec<GalacticUnit> =
        mine.iter().map(|&(fleet, unit)| galaxy.fleets[fleet].units[unit].clone()).collect();
    let lead = ai_pathfinder(galaxy, database, owner, &records);
    mine.iter()
        .zip(&records)
        .enumerate()
        .map(|(at, (&(fleet, unit), record))| {
            let kind = space_battle_type(database, record);
            let company = carried_company(database, record).filter(|&company| {
                company_space_form(database, Some(company)) == Some(kind) || rides_flagship(database, company)
            });
            SetupUnit {
                id: format!("{fleet}:{unit}"),
                kind,
                unit_name: unit_name(record),
                company,
                pathfinder: record.pathfinder || lead == Some(at),
            }
        })
        .collect()
}

/// The space battle's record for a battle at a planet between two sides (`battleSetup`, its space part's
/// `campaign`): none where the planet is not in the galaxy.
#[must_use]
pub fn space_setup(
    galaxy: &Galaxy,
    database: &Database,
    planet: usize,
    (attacker, defender): (Option<&str>, Option<&str>),
) -> Option<SpaceSetup> {
    let at = galaxy.planets.get(planet)?;
    let station_owner = at.station_owner.as_deref().filter(|owner| !owner.is_empty()).or(at.owner.as_deref());
    let station = at.station.filter(|_| station_owner == defender);
    let orbital = at
        .orbital_structures
        .iter()
        .enumerate()
        .filter(|(_, unit)| unit.owner.as_deref() == defender)
        .map(|(index, unit)| SetupUnit {
            id: format!("o:{index}"),
            kind: unit.kind,
            unit_name: unit_name(unit),
            ..SetupUnit::default()
        })
        .collect();
    let planet_weapons = at
        .ground_structures
        .iter()
        .filter(|unit| {
            !unit.dead
                && database.types.at(unit.kind).is_some_and(|kind| {
                    kind.bool("Is_Special_Weapon_In_Space") == Some(true)
                        && kind.num("Special_Weapon_Index").unwrap_or(-1.0) >= 0.0
                })
        })
        .map(|unit| unit.kind)
        .collect();
    Some(SpaceSetup {
        planet,
        planet_kind: at.kind,
        upgrades: battle_upgrades(galaxy, database, Some(planet)),
        sides: [attacker.map(str::to_owned), defender.map(str::to_owned)],
        planet_owner: at.owner.clone(),
        planet_weapons,
        attacker: SetupSide { team: 0, units: side_units(galaxy, database, planet, attacker), ..SetupSide::default() },
        defender: SetupSide { team: 1, units: side_units(galaxy, database, planet, defender), station, orbital },
    })
}

/// The record a battle is fought with (`battleSetup`): a space battle's, or a land battle's (`landBattleSetup`).
#[derive(Debug, Clone, PartialEq)]
pub enum BattleSetup {
    Space(SpaceSetup),
    Land(LandSetup),
}

impl crate::game::Game {
    /// The team the local player fights on (`myTeam`): 0 in a game of humans where a side is human, else 0 where the
    /// turn acts as the attacker as written, else 1.
    #[must_use]
    pub fn my_team(&self, attacker: Option<&str>, defender: Option<&str>) -> u8 {
        local_team(&self.galaxy, self.setup.net, self.me.as_deref(), (attacker, defender))
    }

    /// The record the battle under way is fought with (`battleSetup`, `landBattleSetup`): none where no battle is
    /// under way or its planet is not in the galaxy.
    #[must_use]
    pub fn battle_setup(&self, database: &Database) -> Option<BattleSetup> {
        let battle = self.battle.as_ref()?;
        let (attacker, defender) = (battle.attacker.as_deref(), battle.defender.as_deref());
        if battle.land {
            let my_team = self.my_team(attacker, defender);
            return land_setup(&self.galaxy, database, battle, my_team).map(BattleSetup::Land);
        }
        space_setup(&self.galaxy, database, battle.planet, (attacker, defender)).map(BattleSetup::Space)
    }
}
