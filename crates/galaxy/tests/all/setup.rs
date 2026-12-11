//! A space battle's record: each side's ships by their own owners, companies riding the flagship, the defender's
//! station and orbital structures, and the ground's superweapons that fire into space.

use galaxy::{Fleet, GalacticUnit, Galaxy, Planet, space_setup};

use super::{database, kind};

const OBJECTS: &str = "<SpaceUnit Name=\"Cruiser\"/><SpaceUnit Name=\"Transport\"/><SpaceUnit Name=\"Station\"/>\
<GroundCompany Name=\"Troopers\"><Behavior>DUMMY_GROUND_COMPANY</Behavior><Company_Units>Trooper</Company_Units>\
<Company_Transport_Unit>Transport</Company_Transport_Unit></GroundCompany>\
<GroundInfantry Name=\"Trooper\"><Attach_To_Flagship_During_Space_Battle>yes</Attach_To_Flagship_During_Space_Battle></GroundInfantry>\
<GroundStructure Name=\"Cannon\"><Is_Special_Weapon_In_Space>yes</Is_Special_Weapon_In_Space>\
<Special_Weapon_Index>0</Special_Weapon_Index></GroundStructure><Planet Name=\"Moon\"/>";

#[test]
fn each_side_brings_its_own_ships_and_the_defender_its_station() {
    let database = database("<Faction Name=\"Empire\"/><Faction Name=\"Rebel\"/>", OBJECTS);
    let unit = |name: &str| GalacticUnit { kind: kind(&database, name), ..GalacticUnit::default() };
    let transport = GalacticUnit { carries: Some(kind(&database, "Troopers")), ..unit("Transport") };
    let turned = GalacticUnit { owner: Some("Rebel".to_owned()), ..unit("Cruiser") };
    let fleet = Fleet {
        owner: Some("Empire".to_owned()),
        planet: 0,
        dest: -1,
        units: vec![unit("Cruiser"), transport, turned],
        ..Fleet::default()
    };
    let rebel = |name: &str| GalacticUnit { owner: Some("Rebel".to_owned()), ..unit(name) };
    let planet = Planet {
        kind: kind(&database, "Moon"),
        owner: Some("Rebel".to_owned()),
        station: Some(kind(&database, "Station")),
        orbital_structures: vec![
            rebel("Cruiser"),
            GalacticUnit { owner: Some("Empire".to_owned()), ..unit("Cruiser") },
        ],
        ground_structures: vec![rebel("Cannon"), GalacticUnit { dead: true, ..rebel("Cannon") }],
        ..Planet::default()
    };
    let galaxy = Galaxy { planets: vec![planet], links: vec![Vec::new()], fleets: vec![fleet], ..Galaxy::default() };
    let setup = space_setup(&galaxy, &database, 0, (Some("Empire"), Some("Rebel"))).unwrap();
    let ids = |units: &[galaxy::SetupUnit]| units.iter().map(|unit| unit.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&setup.attacker.units), ["0:0", "0:1"]);
    assert_eq!(setup.attacker.units[1].company, Some(kind(&database, "Troopers")));
    assert_eq!(setup.attacker.station, None);
    assert_eq!(ids(&setup.defender.units), ["0:2"]);
    assert_eq!(setup.defender.station, Some(kind(&database, "Station")));
    assert_eq!(ids(&setup.defender.orbital), ["o:0"]);
    assert_eq!(setup.planet_weapons, [kind(&database, "Cannon")]);
    assert!(space_setup(&galaxy, &database, 1, (Some("Empire"), Some("Rebel"))).is_none());
}
