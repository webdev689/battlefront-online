//! Stealth and relations: types' effects, units stealthed as stories switch abilities, and factions met at planets.

use galaxy::{
    ALLIED, ENEMIES, Fleet, GalacticUnit, Galaxy, NEUTRAL, Planet, Player, conflict_at, diplomacy, relation,
    set_ability_override, set_relation, spy_mask, strategic_stealth,
};
use xml::Database;

use crate::{database, kind};

const FACTIONS: &str = "<Faction Name=\"Empire\"><Enemies>rebel</Enemies></Faction>\
    <Faction Name=\"Rebel\"><Allies>Empire</Allies></Faction>\
    <Faction Name=\"Neutral\"><Is_Neutral>Yes</Is_Neutral></Faction><Faction Name=\"Pirates\"/>";

fn units() -> String {
    let chain: String = (0..11)
        .map(|index| {
            let inner = if index < 10 {
                format!("<Squadron_Units>C{}</Squadron_Units>", index + 1)
            } else {
                "<Is_Stealth_Company>yes</Is_Stealth_Company>".to_owned()
            };
            format!("<SpaceUnit Name=\"C{index}\">{inner}</SpaceUnit>")
        })
        .collect();
    chain
        + "<SpaceUnit Name=\"Scout\"><Abilities><Galactic_Stealth_Ability Name=\"Cloak\"/></Abilities></SpaceUnit>\
           <SpaceUnit Name=\"Wing\"><Squadron_Units>Scout, Scout</Squadron_Units></SpaceUnit>\
           <SpaceUnit Name=\"Plain\"/>"
}

fn unit(database: &Database, name: &str) -> GalacticUnit {
    GalacticUnit { kind: kind(database, name), ..GalacticUnit::default() }
}

fn players() -> Vec<Player> {
    ["Empire", "Rebel"].map(|faction| Player { faction: faction.to_owned(), ..Player::default() }).to_vec()
}

#[test]
fn a_squadron_of_stealthed_members_is_stealthed() {
    let database = database(FACTIONS, &units());
    let galaxy = Galaxy::default();
    let stealthed = |held: &GalacticUnit| strategic_stealth(&galaxy, &database, held, None);
    assert!(stealthed(&unit(&database, "Wing")));
    assert!(stealthed(&unit(&database, "Scout")));
    assert!(!stealthed(&unit(&database, "Plain")));
    assert!(stealthed(&GalacticUnit { carries: Some(kind(&database, "Scout")), ..unit(&database, "Plain") }));
    assert!(!stealthed(&GalacticUnit { stealth: Some(false), ..unit(&database, "Scout") }));
}

#[test]
fn members_are_followed_eight_deep_from_the_type_first_asked_for() {
    // C0 to C10 each name the next as a member, and only C10 is a stealth company.
    let database = database(FACTIONS, &units());
    let first = Galaxy::default();
    assert!(!strategic_stealth(&first, &database, &unit(&database, "C0"), None));
    assert!(!strategic_stealth(&first, &database, &unit(&database, "C2"), None));
    let second = Galaxy::default();
    assert!(strategic_stealth(&second, &database, &unit(&database, "C2"), None));
    assert!(strategic_stealth(&second, &database, &unit(&database, "C0"), None));
}

#[test]
fn a_story_switch_uncovers_a_cloak_for_its_faction_alone() {
    let database = database(FACTIONS, &units());
    let mut galaxy = Galaxy { players: players(), ..Galaxy::default() };
    set_ability_override(&mut galaxy, Some(0), "Scout", "Cloak", true);
    let wing = unit(&database, "Wing");
    assert!(!strategic_stealth(&galaxy, &database, &wing, Some("Empire")));
    assert!(strategic_stealth(&galaxy, &database, &wing, Some("Rebel")));
    assert!(strategic_stealth(&galaxy, &database, &wing, Some("")));
    assert!(strategic_stealth(&galaxy, &database, &unit(&database, "C10"), Some("Empire")));
}

#[test]
fn factions_hold_each_other_as_their_files_or_a_story_say() {
    let database = database(FACTIONS, "");
    let mut galaxy = Galaxy::default();
    assert_eq!(relation(&galaxy, &database, Some("Empire"), Some("REBEL ")), Some(ENEMIES));
    assert_eq!(relation(&galaxy, &database, Some("Rebel"), Some("Empire")), Some(ALLIED));
    assert_eq!(relation(&galaxy, &database, Some("Empire"), Some("Neutral")), Some(NEUTRAL));
    assert_eq!(relation(&galaxy, &database, Some("Pirates"), Some("Empire")), None);
    assert_eq!(relation(&galaxy, &database, Some("Empire"), Some(" empire")), Some(ALLIED));
    assert_eq!(relation(&galaxy, &database, None, Some("Rebel")), Some(ALLIED));
    set_relation(&mut galaxy, Some("Empire"), Some("Rebel"), ALLIED);
    set_relation(&mut galaxy, Some("Rebel"), Some("rebel"), ENEMIES);
    assert_eq!(relation(&galaxy, &database, Some("Empire"), Some("Rebel")), Some(ALLIED));
    assert_eq!(diplomacy(&galaxy, Some("EMPIRE"), Some("rebel")), Some(ALLIED));
    assert_eq!(galaxy.diplomacy.keys().collect::<Vec<_>>(), ["EMPIRE|REBEL"]);
}

#[test]
fn a_faction_meets_enemies_that_are_not_hidden() {
    let database = database(FACTIONS, &units());
    let fleet = |owner: &str, held: &str| Fleet {
        owner: Some(owner.to_owned()),
        planet: 1,
        units: vec![unit(&database, held)],
        ..Fleet::default()
    };
    let station = Planet {
        station: Some(kind(&database, "Plain")),
        space_level: 1.0,
        owner: Some("Rebel".to_owned()),
        station_owner: Some(String::new()),
        ..Planet::default()
    };
    let mut galaxy = Galaxy {
        players: players(),
        planets: vec![station, Planet { index: 1, owner: Some("Rebel".to_owned()), ..Planet::default() }],
        fleets: vec![fleet("Rebel", "Plain"), fleet("Empire", "Scout")],
        ..Galaxy::default()
    };
    // The station's empty owner reads as the planet's: the Rebels, who hold the Empire allied.
    assert!(!conflict_at(&galaxy, &database, 0, Some("Empire"), None));
    assert!(conflict_at(&galaxy, &database, 1, Some("Empire"), None));
    assert!(!conflict_at(&galaxy, &database, 1, Some("Empire"), Some(1)));
    set_ability_override(&mut galaxy, Some(0), "Scout", "Cloak", true);
    assert!(conflict_at(&galaxy, &database, 1, Some("Empire"), Some(1)));
    assert!(!conflict_at(&galaxy, &database, 1, Some("Rebel"), None));
}

#[test]
fn seeing_one_thing_sees_what_it_needs() {
    let database = database(
        "",
        "<SpaceUnit Name=\"Spy\"><Abilities><System_Spy_Ability><See_Fleet_Contents> TRUE </See_Fleet_Contents>\
         <See_Credit_Income>oui</See_Credit_Income></System_Spy_Ability></Abilities></SpaceUnit>",
    );
    let spy = database.object_type("Spy").unwrap();
    let ability = &spy.sub("Abilities")[0].children[0];
    assert_eq!(spy_mask(ability), 0x70);
}
