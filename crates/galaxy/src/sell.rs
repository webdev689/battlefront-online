//! Selling units in the galaxy (`galacticsell.js`, with `abilityslots.js`'s `isHero`): for half their build cost.

use xml::{Database, Object};

use crate::economy::adjust_credits;
use crate::record::{GalacticUnit, Galaxy, UnitPlace};

fn key(name: Option<&str>) -> String {
    name.unwrap_or_default().to_uppercase()
}

/// Whether a unit is a hero (`isHero`): it, or the company it carries, or one of the company's members is a named or
/// generic hero.
#[must_use]
pub fn is_hero(database: &Database, unit: &GalacticUnit) -> bool {
    let Some(object) = database.types.at(unit.carries.unwrap_or(unit.kind)) else { return false };
    let members = object.list("Company_Units").into_iter().filter_map(|name| database.object_type(name));
    let hero = |object: &Object<'_>| {
        object.bool("Is_Named_Hero") == Some(true) || object.bool("Is_Generic_Hero") == Some(true)
    };
    hero(&object) || members.into_iter().any(|member| hero(&member))
}

/// Where a unit is held (`locateRecord`): its fleet's owner and planet (-1 in a jump), or, on a planet, its own owner
/// else the planet's; none where nothing is at the place.
#[must_use]
pub fn locate_record(galaxy: &Galaxy, place: UnitPlace) -> Option<(Option<String>, Option<usize>, i64)> {
    match place {
        UnitPlace::Fleet { fleet, unit } => {
            let at = galaxy.fleets.get(fleet)?;
            at.units.get(unit)?;
            Some((at.owner.clone(), Some(fleet), if at.leg.is_some() { -1 } else { at.planet }))
        }
        UnitPlace::Garrison { planet, unit }
        | UnitPlace::GroundStructure { planet, unit }
        | UnitPlace::OrbitalStructure { planet, unit } => {
            let at = galaxy.planets.get(planet)?;
            let list = match place {
                UnitPlace::Garrison { .. } => &at.garrison,
                UnitPlace::GroundStructure { .. } => &at.ground_structures,
                _ => &at.orbital_structures,
            };
            let record = list.get(unit)?;
            Some((record.owner.clone().or_else(|| at.owner.clone()), None, i64::try_from(planet).ok()?))
        }
    }
}

/// What a unit sells for (`sellPrice`): half the build cost of it, or the company it carries, whole.
#[must_use]
pub fn sell_price(database: &Database, unit: &GalacticUnit) -> f64 {
    let cost = database.types.at(unit.carries.unwrap_or(unit.kind)).and_then(|kind| kind.num("Build_Cost_Credits"));
    (cost.unwrap_or(0.0) / 2.0).trunc()
}

fn super_type(database: &Database, kind: Option<usize>) -> bool {
    kind.and_then(|kind| database.types.at(kind))
        .is_some_and(|object| object.list("CategoryMask").iter().any(|mask| mask.eq_ignore_ascii_case("super")))
}

/// Whether a faction may sell a unit (`canSell`): one alive, its own, at a planet; as its type's Is_Sellable says,
/// else unless it is a hero or a super weapon.
#[must_use]
pub fn can_sell(galaxy: &Galaxy, database: &Database, place: UnitPlace, faction: Option<&str>) -> bool {
    let Some((owner, _, planet)) = locate_record(galaxy, place) else { return false };
    let unit = galaxy.unit(place);
    if unit.dead || planet < 0 || key(owner.as_deref()) != key(faction) {
        return false;
    }
    let rule =
        database.types.at(unit.carries.unwrap_or(unit.kind)).map(|kind| kind.str("Is_Sellable").trim().to_uppercase());
    match rule.as_deref() {
        Some("SELLABLE_NEVER") => false,
        Some("SELLABLE_ALWAYS") => true,
        _ => !is_hero(database, unit) && !super_type(database, Some(unit.kind)) && !super_type(database, unit.carries),
    }
}

/// Sells a unit (`sellRecord`) where its faction may: it goes, its fleet with it if left empty, and the faction is
/// paid its price. What it sold for, at least 1; 0 where it may not be sold.
pub fn sell_record(galaxy: &mut Galaxy, database: &Database, place: UnitPlace, faction: Option<&str>) -> f64 {
    if !can_sell(galaxy, database, place, faction) {
        return 0.0;
    }
    let price = sell_price(database, galaxy.unit(place));
    match place {
        UnitPlace::Fleet { fleet, unit } => {
            galaxy.fleets[fleet].units.remove(unit);
            if galaxy.fleets[fleet].units.is_empty() {
                galaxy.fleets.remove(fleet);
            }
        }
        UnitPlace::Garrison { planet, unit } => drop(galaxy.planets[planet].garrison.remove(unit)),
        UnitPlace::GroundStructure { planet, unit } => drop(galaxy.planets[planet].ground_structures.remove(unit)),
        UnitPlace::OrbitalStructure { planet, unit } => drop(galaxy.planets[planet].orbital_structures.remove(unit)),
    }
    if price > 0.0
        && let Some(faction) = faction
    {
        adjust_credits(galaxy, database, faction, price);
    }
    js::max(1.0, price)
}
