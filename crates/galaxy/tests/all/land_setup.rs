//! A land battle's record: the companies sent down from orbit, held or named, leading or not; the defender's
//! garrison, structures and technology; the owners in orbit; and the local team.

use galaxy::{
    Engagement, Fleet, GalacticUnit, Galaxy, Planet, Player, TacticalStructure, UnitPlace, land_setup, local_team,
};

use super::{database, kind};

const OBJECTS: &str = "<SpaceUnit Name=\"Transport\"/><SpaceUnit Name=\"Cruiser\"/>\
<GroundCompany Name=\"Troopers\"><Behavior>DUMMY_GROUND_COMPANY</Behavior>\
<Company_Transport_Unit>Transport</Company_Transport_Unit></GroundCompany>\
<GroundStructure Name=\"Turret\"/><Planet Name=\"Moon\"/>";

fn world() -> (xml::Database, Galaxy) {
    let database = database("<Faction Name=\"Empire\"/><Faction Name=\"Rebel\"/>", OBJECTS);
    let unit = |name: &str| GalacticUnit { kind: kind(&database, name), ..GalacticUnit::default() };
    let transport = || GalacticUnit { carries: Some(kind(&database, "Troopers")), ..unit("Transport") };
    let empire = Fleet {
        owner: Some("Empire".to_owned()),
        planet: 0,
        dest: -1,
        units: vec![transport(), unit("Cruiser"), GalacticUnit { pathfinder: true, ..transport() }],
        ..Fleet::default()
    };
    let rebel =
        Fleet { owner: Some("Rebel".to_owned()), planet: 0, dest: -1, units: vec![transport()], ..Fleet::default() };
    let rebels = |name: &str, marker: Option<i64>| GalacticUnit {
        owner: Some("Rebel".to_owned()),
        marker_id: marker,
        ..unit(name)
    };
    let planet = Planet {
        kind: kind(&database, "Moon"),
        owner: Some("Rebel".to_owned()),
        garrison: vec![
            rebels("Troopers", Some(3)),
            GalacticUnit { owner: Some("Empire".to_owned()), ..unit("Troopers") },
        ],
        ground_structures: vec![rebels("Turret", None)],
        tactical_structures: vec![TacticalStructure {
            kind: kind(&database, "Turret"),
            owner: Some("Empire".to_owned()),
            position: vec![4.0, 5.0],
        }],
        ..Planet::default()
    };
    let players = vec![
        Player { faction: "Empire".to_owned(), tech: 2.0, ..Player::default() },
        Player { faction: "Rebel".to_owned(), tech: 3.0, ..Player::default() },
    ];
    let galaxy = Galaxy {
        planets: vec![planet],
        links: vec![Vec::new()],
        fleets: vec![empire, rebel],
        players,
        ..Galaxy::default()
    };
    (database, galaxy)
}

fn battle() -> Engagement {
    Engagement {
        planet: 0,
        attacker: Some("Empire".to_owned()),
        defender: Some("Rebel".to_owned()),
        land: true,
        ..Engagement::default()
    }
}

#[test]
fn the_attacker_sends_its_companies_and_the_defender_holds_the_ground() {
    let (database, galaxy) = world();
    let setup = land_setup(&galaxy, &database, &battle(), 1).unwrap();
    let sent: Vec<_> = setup.attacker.units.iter().map(|unit| unit.force.gid.as_str()).collect();
    assert_eq!(sent, ["0:0", "0:2"]);
    assert!(setup.attacker.units[1].force.pathfinder);
    assert_eq!((setup.attacker.side, setup.defender.side), (1, 0));
    let garrison: Vec<_> = setup.defender.units.iter().map(|unit| (unit.id.as_str(), unit.marker)).collect();
    assert_eq!(garrison, [("g:0", 3)]);
    assert_eq!(setup.defender.structures[0].marker, -1);
    assert_eq!(setup.defender.tactical_structures.len(), 1);
    assert_eq!(setup.defender.tech, 3.0);
    assert_eq!(setup.orbit_owners, [Some("Empire".to_owned()), Some("Rebel".to_owned())]);
    assert!(land_setup(&galaxy, &database, &Engagement { planet: 1, ..battle() }, 0).is_none());
}

#[test]
fn only_the_companies_held_or_named_go_and_the_leads_lead() {
    let (database, mut galaxy) = world();
    let records = galaxy.hold_all(&[UnitPlace::Fleet { fleet: 0, unit: 2 }, UnitPlace::Fleet { fleet: 1, unit: 0 }]);
    let leads = Some(records[..1].to_vec());
    let held = Engagement { records: Some(records), leads, ..battle() };
    let setup = land_setup(&galaxy, &database, &held, 0).unwrap();
    let sent: Vec<_> = setup.attacker.units.iter().map(|unit| (unit.force.gid.as_str(), unit.lead)).collect();
    assert_eq!(sent, [("0:2", true)]);
    let named = Engagement { invasion_ids: Some(vec!["0:0".to_owned()]), ..battle() };
    let setup = land_setup(&galaxy, &database, &named, 0).unwrap();
    assert_eq!(setup.attacker.units.len(), 1);
    assert_eq!(setup.attacker.units[0].force.gid, "0:0");
}

#[test]
fn the_defender_s_technology_is_its_player_s_as_written() {
    let (database, galaxy) = world();
    let spelled = Engagement { defender: Some("REBEL".to_owned()), ..battle() };
    assert_eq!(land_setup(&galaxy, &database, &spelled, 0).unwrap().defender.tech, 0.0);
}

#[test]
fn a_game_of_humans_puts_the_attacker_first_where_a_side_is_human() {
    let (_, mut galaxy) = world();
    galaxy.humans = Some(vec!["REBEL".to_owned()]);
    let sides = (Some("Empire"), Some("Rebel"));
    assert_eq!(local_team(&galaxy, true, Some("Rebel"), sides), 0);
    assert_eq!(local_team(&galaxy, false, Some("Rebel"), sides), 1);
    assert_eq!(local_team(&galaxy, false, Some("Empire"), sides), 0);
    galaxy.humans = Some(Vec::new());
    assert_eq!(local_team(&galaxy, true, Some("Rebel"), sides), 1);
}
