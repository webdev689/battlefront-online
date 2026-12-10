//! Invasion: companies embarked and landed at home, a raid's force, and a land battle won, with the defender's
//! survivors taking off.

use std::collections::BTreeMap;

use galaxy::{
    Embark, Fleet, GalacticUnit, Galaxy, InvasionResult, Link, MoveHooks, Planet, Player, apply_invasion_result,
    can_land, embark_ground, invasion_forces, is_raid_force, land_friendly, raid_capable,
};
use xml::{CampaignData, Database};

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    (
        "Data/XML/GameConstants.xml",
        "<GameConstants><Max_Ground_Forces_On_Planet>2</Max_Ground_Forces_On_Planet><Raid_Force_Limited_Object_Category_Mask>Infantry</Raid_Force_Limited_Object_Category_Mask><Raid_Force_Max_Limited_Objects>3</Raid_Force_Max_Limited_Objects></GameConstants>",
    ),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Empire\"><Enemies>Rebel</Enemies></Faction><Faction Name=\"Rebel\"><Enemies>Empire</Enemies></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><GroundCompany Name=\"Troopers\"><Behavior>DUMMY_GROUND_COMPANY</Behavior><Company_Transport_Unit>Transport</Company_Transport_Unit><Company_Units>Man</Company_Units><CategoryMask>Infantry</CategoryMask></GroundCompany><GroundInfantry Name=\"Man\"/><SpaceUnit Name=\"Transport\"/><SpaceUnit Name=\"Cruiser\"/><Planet Name=\"Moon\"/></Units>",
    ),
];

fn setting() -> (Database, Galaxy) {
    setting_with(FILES)
}

/// The files with no constants, a transport that jumps and a cloaked ship.
fn wider() -> (Database, Galaxy) {
    let units = FILES[3].1.replace("<SpaceUnit Name=\"Transport\"/>", "<SpaceUnit Name=\"Transport\"><Hyperspace>yes</Hyperspace></SpaceUnit><SpaceUnit Name=\"Cloaked\"><Abilities><Galactic_Stealth_Ability/></Abilities></SpaceUnit>");
    let units: &'static str = Box::leak(units.into_boxed_str());
    setting_with([
        FILES[0],
        ("Data/XML/GameConstants.xml", "<GameConstants/>"),
        FILES[2],
        ("Data/XML/Units.xml", units),
    ])
}

fn setting_with(files: [(&'static str, &'static str); 4]) -> (Database, Galaxy) {
    let files: BTreeMap<&str, &str> = files.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let company =
        |owner: &str| GalacticUnit { kind: kind("Troopers"), owner: Some(owner.to_owned()), ..GalacticUnit::default() };
    let transport =
        || GalacticUnit { kind: kind("Transport"), carries: Some(kind("Troopers")), ..GalacticUnit::default() };
    let planet = |index: usize, owner: &str, garrison: Vec<GalacticUnit>| Planet {
        index,
        kind: kind("Moon"),
        #[expect(clippy::cast_precision_loss, reason = "a planet's place")]
        pos: [index as f64 * 20.0, 0.0, 0.0],
        owner: Some(owner.to_owned()),
        garrison,
        ..Planet::default()
    };
    let mut planets = vec![
        planet(0, "Empire", vec![company("Empire"), company("Empire"), company("Rebel")]),
        planet(1, "Rebel", vec![company("Rebel"), company("Rebel")]),
    ];
    planets[1].ground_structures = vec![GalacticUnit { kind: kind("Cruiser"), ..company("Rebel") }];
    let fleet = Fleet {
        owner: Some("Empire".to_owned()),
        planet: 1,
        units: vec![transport(), transport(), transport()],
        dest: -1,
        ..Fleet::default()
    };
    let links = vec![vec![Link { to: 1, route: None, cost: 20.0 }], vec![Link { to: 0, route: None, cost: 20.0 }]];
    let players =
        ["Empire", "Rebel"].map(|faction| Player { faction: faction.to_owned(), ..Player::default() }).to_vec();
    (database, Galaxy { planets, links, fleets: vec![fleet], players, time: 5.0, ..Galaxy::default() })
}

fn names(database: &Database, units: &[GalacticUnit]) -> Vec<(String, Option<String>)> {
    let name = |kind: usize| database.types.at(kind).unwrap().name().to_owned();
    units.iter().map(|unit| (name(unit.kind), unit.carries.map(name))).collect()
}

#[test]
fn companies_embark_and_land_at_home_while_the_garrison_has_room() {
    let (database, mut galaxy) = setting();
    let (fleet, entry) = embark_ground(&mut galaxy, &database, (0, Some("Empire")), &Embark::default()).unwrap();
    assert_eq!((fleet, entry.is_some(), galaxy.planets[0].garrison.len()), (1, true, 1));
    let carried = ("Transport".to_owned(), Some("Troopers".to_owned()));
    assert_eq!(names(&database, &galaxy.fleets[1].units), [carried.clone(), carried]);
    assert_eq!(land_friendly(&mut galaxy, &database, (1, 0), None, false), Some(vec![1]));
    let owners: Vec<_> = galaxy.planets[0].garrison.iter().map(|unit| unit.owner.as_deref()).collect();
    assert_eq!(owners, [Some("Rebel"), Some("Empire")]);
    assert_eq!(galaxy.fleets.iter().map(|fleet| fleet.units.len()).collect::<Vec<_>>(), [3, 1]);
    assert!(can_land(&galaxy, &database, 0, 1, false));
    assert!(is_raid_force(&database, &galaxy.fleets[0]));
    assert!(!raid_capable(&galaxy, &database, 0, 0));
}

#[test]
fn a_land_battle_won_takes_the_planet_and_lifts_the_defenders_survivors() {
    let (database, mut galaxy) = setting();
    let gids: Vec<String> =
        invasion_forces(&galaxy, &database, 1, Some("Empire")).into_iter().map(|force| force.gid).collect();
    assert_eq!(gids, ["0:0", "0:1", "0:2"]);
    let ids = |ids: &[&str]| ids.iter().map(|&id| id.to_owned()).collect::<Vec<_>>();
    let result = InvasionResult {
        planet: 1,
        sides: Some(("Empire".to_owned(), Some("Rebel".to_owned()))),
        attacker_won: true,
        participants: Some(ids(&["0:0", "0:1", "0:2"])),
        alive: ids(&["0:0", "0:2", "g:1"]),
        tactical_structures: None,
    };
    let entry = |_: usize, _: usize| true;
    let hooks = MoveHooks { story_entry: &entry, ai: None };
    apply_invasion_result(&mut galaxy, (&database, &CampaignData::default()), &result, &hooks);
    let at = &galaxy.planets[1];
    assert_eq!(at.owner.as_deref(), Some("Empire"));
    let owners: Vec<_> = at.garrison.iter().map(|unit| unit.owner.as_deref()).collect();
    assert_eq!((owners, at.ground_structures.len()), (vec![Some("Empire"), Some("Empire")], 0));
    assert_eq!(galaxy.fleets.len(), 1);
    let fleet = &galaxy.fleets[0];
    assert_eq!((fleet.owner.as_deref(), fleet.planet, fleet.dest), (Some("Rebel"), 1, -1));
    assert_eq!(names(&database, &fleet.units), [("Transport".to_owned(), Some("Troopers".to_owned()))]);
}

#[test]
fn hidden_fleets_do_not_bar_landing_and_unowned_planets_send_their_survivors_away_free() {
    let (database, mut galaxy) = wider();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    galaxy.planets.push(Planet {
        index: 2,
        kind: kind("Moon"),
        pos: [40.0, 0.0, 0.0],
        owner: Some("Rebel".to_owned()),
        ..Planet::default()
    });
    galaxy.links[1].push(Link { to: 2, route: None, cost: 20.0 });
    galaxy.links.push(vec![Link { to: 1, route: None, cost: 20.0 }]);
    let ship = |name: &str| GalacticUnit { kind: kind(name), ..GalacticUnit::default() };
    galaxy.fleets.push(Fleet {
        owner: Some("Rebel".to_owned()),
        planet: 1,
        units: vec![ship("Cloaked")],
        dest: -1,
        ..Fleet::default()
    });
    assert!(can_land(&galaxy, &database, 0, 1, false));
    galaxy.fleets[1].units = vec![ship("Cruiser")];
    assert!(!can_land(&galaxy, &database, 0, 1, false));
    galaxy.fleets.pop();
    let transport = GalacticUnit { carries: Some(kind("Troopers")), ..ship("Transport") };
    galaxy.fleets[0].units.extend(core::iter::repeat_n(transport, 9));
    galaxy.planets[1].owner = None;
    galaxy.planets[2].station = Some(kind("Cruiser"));
    let mut ids: Vec<String> = (0..12).map(|place| format!("0:{place}")).collect();
    let participants = ids.clone();
    ids.push("g:0".to_owned());
    let result = InvasionResult {
        planet: 1,
        sides: Some(("Empire".to_owned(), Some("Rebel".to_owned()))),
        attacker_won: true,
        participants: Some(participants),
        alive: ids,
        tactical_structures: None,
    };
    let entry = |_: usize, _: usize| true;
    let hooks = MoveHooks { story_entry: &entry, ai: None };
    apply_invasion_result(&mut galaxy, (&database, &CampaignData::default()), &result, &hooks);
    assert_eq!(galaxy.planets[1].garrison.len(), 10);
    let fleets: Vec<_> = galaxy
        .fleets
        .iter()
        .map(|fleet| (fleet.owner.as_deref(), fleet.planet, fleet.dest, fleet.human_order, fleet.units.len()))
        .collect();
    assert_eq!(fleets, [(Some("Rebel"), -1, 2, true, 1), (Some("Empire"), 1, -1, false, 2)]);
}
