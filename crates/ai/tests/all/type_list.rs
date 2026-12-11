//! What a weighted type list finds at a planet for a player's opponents.

use ai::{Listed, types_present};
use galaxy::{Fleet, Galaxy, Planet};

use crate::{database, kind, unit};

#[test]
fn a_list_finds_enemies_types_and_categories_in_its_order() {
    let database = database(
        "<Faction Name=\"Empire\"><Enemies>Rebel</Enemies></Faction><Faction Name=\"Rebel\"/>",
        "",
        "<SpaceUnit Name=\"Transport\"/><SpaceUnit Name=\"Troops\"><CategoryMask>Infantry</CategoryMask></SpaceUnit>\
         <SpaceUnit Name=\"Station\"/><SpaceUnit Name=\"Wing\"><CategoryMask>Fighter</CategoryMask></SpaceUnit>",
    );
    let (transport, troops, station, wing) =
        (kind(&database, "Transport"), kind(&database, "Troops"), kind(&database, "Station"), kind(&database, "Wing"));
    let carrying = galaxy::GalacticUnit { carries: Some(troops), ..unit(transport, None) };
    let fleet = Fleet { owner: Some("Rebel".to_owned()), units: vec![carrying], ..Fleet::default() };
    let planet = Planet {
        owner: Some("Rebel".to_owned()),
        station: Some(station),
        garrison: vec![unit(wing, Some("Empire"))],
        ..Planet::default()
    };
    let galaxy = Galaxy { planets: vec![planet], fleets: vec![fleet], ..Galaxy::default() };
    let list = [Listed::Type(station), Listed::Type(wing), Listed::Category("INFANTRY".to_owned())];
    assert_eq!(types_present(&database, &galaxy, Some("Empire"), Some(0), &list), [true, false, true]);
    assert_eq!(types_present(&database, &galaxy, Some("Rebel"), Some(0), &list), [false, false, false]);
    assert_eq!(types_present(&database, &galaxy, Some("Empire"), None, &list), [false, false, false]);
}
