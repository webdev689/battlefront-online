//! The fog: planets found by holding them, by routes and range from those, and by fleets watching past the delay;
//! a stealthy starbase hiding its fleets; what is shown of owners, units and fleets in hyperspace.

use std::collections::BTreeMap;

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Leg, Planet, Player, Route, connection_owner, display_owner, set_ability_override,
    step_visibility, unit_visible, visible_transit,
};
use xml::Database;

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    (
        "Data/XML/GameConstants.xml",
        "<GameConstants><MaximumFleetMovementDistance>40</MaximumFleetMovementDistance><Planet_Reveal_Delay_Time>0.5</Planet_Reveal_Delay_Time></GameConstants>",
    ),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Empire\"/><Faction Name=\"Rebel\"><Minimum_Visible_Base_Level>3</Minimum_Visible_Base_Level></Faction><Faction Name=\"Neutral\"><Is_Neutral>yes</Is_Neutral></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><SpaceUnit Name=\"Cruiser\"/><SpaceUnit Name=\"Base\"/><SpaceUnit Name=\"Smuggler\"><Abilities><Galactic_Stealth_Ability/></Abilities></SpaceUnit><SpaceUnit Name=\"Agent\"><Is_Generic_Hero>yes</Is_Generic_Hero><Abilities><Galactic_Stealth_Ability/></Abilities></SpaceUnit><Planet Name=\"Moon\"><Planet_Starbase_Stealth>yes</Planet_Starbase_Stealth><Hyperspace_Fleet_Reveal_Range>50</Hyperspace_Fleet_Reveal_Range></Planet></Units>",
    ),
];

fn setting() -> (Database, Galaxy) {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let planet = |index: usize, x: f64, owner: Option<&str>| Planet {
        index,
        kind: kind("Moon"),
        pos: [x, 0.0, 0.0],
        owner: owner.map(str::to_owned),
        ..Planet::default()
    };
    let mut planets = vec![planet(0, 0.0, Some("Rebel")), planet(1, 30.0, Some("Empire")), planet(2, 60.0, None)];
    planets.push(planet(3, 120.0, Some("Empire")));
    planets[1].station = Some(kind("Base"));
    planets[1].space_level = 2.0;
    planets[3].current_corruption = Some(1);
    let unit = |name: &str| GalacticUnit { kind: kind(name), ..GalacticUnit::default() };
    let fleet = |owner: &str, planet: i64, name: &str| Fleet {
        owner: Some(owner.to_owned()),
        planet,
        units: vec![unit(name)],
        ..Fleet::default()
    };
    let mut fleets = vec![fleet("Rebel", 2, "Cruiser"), fleet("Rebel", 1, "Smuggler"), fleet("Empire", -1, "Cruiser")];
    fleets[2].leg = Some(Leg { a: 1, b: 0, ..Leg::default() });
    fleets[2].pos = Some([10.0, 0.0, 0.0]);
    let routes = vec![Route { kind: 0, a: 0, b: 3 }];
    (database, Galaxy { planets, routes, fleets, ..Galaxy::default() })
}

/// Each planet's discovered, reveal frames, mask, space blocked, owner known and fleet presence; then whether a
/// planet was told found, and whether one waits to be.
type Seen = (Vec<(bool, f64, u32, bool, bool, bool)>, bool, bool);

fn seen(galaxy: &Galaxy) -> Seen {
    let state = galaxy.visibility.as_ref().unwrap();
    let planets = state.planets.iter().map(|intel| {
        let intel = intel.as_ref().unwrap();
        (
            intel.discovered,
            intel.reveal_frames,
            intel.mask,
            intel.space_blocked,
            intel.owner_known,
            intel.fleet_presence,
        )
    });
    (planets.collect(), state.revealed, state.reveal_pending)
}

#[test]
fn planets_are_found_by_holding_by_neighbours_and_by_watching() {
    let (database, mut galaxy) = setting();
    let (all, good) = (0x9fff, 0x11);
    step_visibility(&mut galaxy, &database, "Rebel", 10.0);
    let watching = (false, 10.0, good, false, true, true);
    let first = vec![(true, 0.0, all, false, true, true), (true, 0.0, good, true, true, false), watching];
    let mut expected = (first, true, false);
    expected.0.push((true, 0.0, good, false, false, true));
    assert_eq!(seen(&galaxy), expected);
    step_visibility(&mut galaxy, &database, "Rebel", 10.0);
    expected.0[2] = (true, 16.0, good, false, true, true);
    assert_eq!(seen(&galaxy), expected);
    galaxy.planets[1].owner = Some("Rebel".to_owned());
    step_visibility(&mut galaxy, &database, "Rebel", 0.5);
    let mut held = expected.clone();
    held.0[1] = (true, 0.0, all, false, true, true);
    held.1 = false;
    assert_eq!(seen(&galaxy), held);
    galaxy.planets[1].owner = Some("Empire".to_owned());
    step_visibility(&mut galaxy, &database, "Rebel", 0.5);
    expected.1 = false;
    assert_eq!(seen(&galaxy), expected);
    let empire = Some("Empire".to_owned());
    assert_eq!((display_owner(&galaxy, &database, 1), connection_owner(&galaxy, 1)), (empire.clone(), empire));
    assert_eq!(display_owner(&galaxy, &database, 2), None);
}

#[test]
fn units_and_fleets_in_hyperspace_show_by_the_mask_and_reveal_ranges() {
    let (database, mut galaxy) = setting();
    step_visibility(&mut galaxy, &database, "Rebel", 10.0);
    let transit = &galaxy.fleets[2];
    let seen = [
        visible_transit(&galaxy, &database, transit, Some("Rebel")),
        visible_transit(&galaxy, &database, transit, Some("Hutts")),
    ];
    assert_eq!(seen, [true, false]);
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let agent = GalacticUnit { kind: kind("Agent"), owner: Some("Empire".to_owned()), ..GalacticUnit::default() };
    let cruiser = GalacticUnit { kind: kind("Cruiser"), ..agent.clone() };
    let base = GalacticUnit { kind: kind("Base"), ..agent.clone() };
    let empire = Some("Empire");
    let rebel = Some("Rebel");
    assert!(!unit_visible(&galaxy, &database, (&agent, empire), rebel, (1, false, false)));
    assert!(!unit_visible(&galaxy, &database, (&agent, empire), rebel, (0, false, false)));
    assert!(!unit_visible(&galaxy, &database, (&cruiser, empire), rebel, (1, false, false)));
    assert!(unit_visible(&galaxy, &database, (&base, empire), rebel, (0, false, true)));
}

#[test]
fn switched_cloaks_are_read_for_the_fleet_and_by_place_in_transit() {
    let (database, mut galaxy) = setting();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let smuggler = GalacticUnit { kind: kind("Smuggler"), ..GalacticUnit::default() };
    galaxy.players =
        ["Empire", "Rebel"].map(|faction| Player { faction: faction.to_owned(), ..Player::default() }).to_vec();
    galaxy.fleets[0].units = vec![smuggler.clone()];
    for player in [1, 0] {
        set_ability_override(&mut galaxy, Some(player), "Smuggler", "", true);
    }
    // The Rebels' cloak switched off, their smuggler watches planet 2 until it is found.
    step_visibility(&mut galaxy, &database, "Rebel", 10.0);
    step_visibility(&mut galaxy, &database, "Rebel", 10.0);
    assert!(galaxy.visibility.as_ref().unwrap().planets[2].as_ref().unwrap().discovered);
    // In hyperspace the reference reads each unit's cloak by its place: the Empire's switch is not read.
    let mut transit = Fleet {
        owner: Some("Empire".to_owned()),
        planet: -1,
        leg: Some(Leg { a: 0, b: 1, ..Leg::default() }),
        pos: Some([10.0, 0.0, 0.0]),
        units: vec![smuggler.clone(), smuggler],
        ..Fleet::default()
    };
    let mut seen = vec![visible_transit(&galaxy, &database, &transit, Some("Rebel"))];
    transit.units = vec![GalacticUnit { kind: kind("Cruiser"), ..GalacticUnit::default() }];
    for x in [10.0, 50.0, 49.0] {
        transit.pos = Some([x, 0.0, 0.0]);
        seen.push(visible_transit(&galaxy, &database, &transit, Some("Rebel")));
    }
    assert_eq!(seen, [false, true, false, true]);
}
