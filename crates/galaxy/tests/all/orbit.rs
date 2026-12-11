//! Who a viewer sees in orbit: a standing station holds the orbit, else the first fleet not stealthed; a starbase that
//! hides fleets hides them from those not allied to it, unless a super unit shows.

use galaxy::{Fleet, GalacticUnit, Galaxy, Planet, fleets_visible_at, orbit_controller};

use crate::database;

#[test]
fn a_hiding_starbase_hides_fleets_but_not_a_super_unit() {
    let database = database(
        "<Faction Name=\"Empire\"/><Faction Name=\"Rebel\"><Enemies>Empire</Enemies></Faction>",
        "<SpaceUnit Name=\"Star\"><CategoryMask>Super</CategoryMask></SpaceUnit>\
         <SpaceUnit Name=\"Ghost\"><Abilities><Galactic_Stealth_Ability/></Abilities></SpaceUnit>\
         <Planet Name=\"Moon\"><Planet_Starbase_Stealth>yes</Planet_Starbase_Stealth></Planet>",
    );
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let fleet = |owner: &str, type_name: &str| Fleet {
        owner: Some(owner.to_owned()),
        units: vec![GalacticUnit { kind: kind(type_name), ..GalacticUnit::default() }],
        ..Fleet::default()
    };
    let mut galaxy = Galaxy {
        planets: vec![Planet { kind: kind("Moon"), owner: Some("Empire".to_owned()), ..Planet::default() }],
        fleets: vec![fleet("Rebel", "Ghost"), fleet("Empire", "Star")],
        ..Galaxy::default()
    };
    assert_eq!(orbit_controller(&galaxy, &database, 0, &[0, 1]), Some("Empire"));
    galaxy.planets[0].station = Some(kind("Star"));
    galaxy.planets[0].space_level = 1.0;
    assert!(!fleets_visible_at(&galaxy, &database, (0, "Rebel"), &[0]));
    assert!(fleets_visible_at(&galaxy, &database, (0, "Empire"), &[1]));
    galaxy.planets[0].owner = None;
    assert!(fleets_visible_at(&galaxy, &database, (0, "Rebel"), &[1]));
}
