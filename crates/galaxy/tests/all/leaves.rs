//! The galaxy's leaves: planets' values, game speeds, owners and story switches of abilities.

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Planet, Player, UnitPlace, ability_enabled, change_galactic_owner,
    planet_credit_value, planet_max_ground_slots, planet_max_starbase, planet_politics, set_ability_override,
    ship_owner, strategic_index_of, strategic_multiplier, yes_unless_no,
};

use crate::{database, kind};

#[test]
fn a_planets_values_are_the_campaigns_else_its_types() {
    let database = database("", "<Planet Name=\"Kuat\"><Planet_Credit_Value>7</Planet_Credit_Value></Planet>");
    let plain = Planet { kind: kind(&database, "Kuat"), ..Planet::default() };
    assert_eq!(planet_credit_value(&database, &plain), 7.0);
    assert_eq!(planet_politics(&database, &plain), 0.0);
    assert_eq!(planet_max_starbase(&database, &plain, 5.0), 5.0);
    assert_eq!(planet_max_ground_slots(&database, &plain, 3.0), 3.0);
    assert_eq!(planet_max_ground_slots(&database, &plain, 1.0), 1.0);
    let set = Planet { stat_credit_value: Some(f64::NAN), stat_max_starbase: Some(2.0), ..plain };
    assert!(planet_credit_value(&database, &set).is_nan());
    assert_eq!(planet_max_starbase(&database, &set, 9.0), 2.0);
}

#[test]
fn speeds_are_steps_of_thirty_frames() {
    let multipliers: Vec<f64> = (0..6).map(strategic_multiplier).collect();
    assert_eq!(&multipliers[..5], &[10.0 / 30.0, 20.0 / 30.0, 1.0, 1.5, 2.0]);
    assert!(multipliers[5].is_nan());
    // Of two steps as near, the earlier; a speed not a number keeps the default.
    let nearest: Vec<usize> = [f64::NAN, 0.0, 0.5, 1.25, 1.75, 1.8, 3.0].into_iter().map(strategic_index_of).collect();
    assert_eq!(nearest, [2, 0, 1, 2, 3, 4, 4]);
}

#[test]
fn a_ship_given_to_its_fleets_faction_takes_the_fleets_owner_again() {
    let rebel = GalacticUnit { owner: Some("Rebel".to_owned()), ..GalacticUnit::default() };
    let fleet =
        Fleet { owner: Some("Empire".to_owned()), units: vec![rebel, GalacticUnit::default()], ..Fleet::default() };
    let mut galaxy = Galaxy { fleets: vec![fleet], ..Galaxy::default() };
    let fleet = &galaxy.fleets[0];
    assert_eq!(ship_owner(&fleet.units[0], fleet), Some("Rebel"));
    assert_eq!(ship_owner(&fleet.units[1], fleet), Some("Empire"));
    assert_eq!(
        ship_owner(&GalacticUnit { owner: Some(String::new()), ..GalacticUnit::default() }, fleet),
        Some("Empire")
    );
    let first = UnitPlace::Fleet { fleet: 0, unit: 0 };
    assert_eq!(change_galactic_owner(&mut galaxy, first, Some("EMPIRE")), Some(0));
    assert_eq!(galaxy.unit(first).owner, None);
    let second = UnitPlace::Fleet { fleet: 0, unit: 1 };
    change_galactic_owner(&mut galaxy, second, Some("Rebel"));
    assert_eq!(galaxy.unit(second).owner.as_deref(), Some("Rebel"));
}

#[test]
fn a_story_switch_overrides_an_abilitys_own_setting() {
    let database = database(
        "",
        "<SpaceUnit Name=\"Ship\"><Abilities><Galactic_Stealth_Ability Name=\"Cloak\">\
         <Initially_Enabled> No </Initially_Enabled></Galactic_Stealth_Ability>\
         <Galactic_Stealth_Ability Name=\"\"><Name>Hide</Name></Galactic_Stealth_Ability></Abilities></SpaceUnit>",
    );
    let ship = database.object_type("Ship").unwrap();
    let abilities: Vec<_> = ship.sub("Abilities").iter().flat_map(|block| &block.children).collect();
    let (cloak, hide) = (abilities[0], abilities[1]);
    let mut galaxy =
        Galaxy { players: vec![Player { faction: "Empire".to_owned(), ..Player::default() }], ..Galaxy::default() };
    assert!(!ability_enabled(&galaxy, Some("EMPIRE"), "Ship", cloak));
    assert!(ability_enabled(&galaxy, Some("Empire"), "Ship", hide));
    assert!(set_ability_override(&mut galaxy, Some(0), "ship", "cloak", false));
    assert!(!set_ability_override(&mut galaxy, Some(0), "Ship", "Cloak", false));
    assert!(!set_ability_override(&mut galaxy, None, "Ship", "Cloak", true));
    assert!(galaxy.ability_overridden);
    assert!(ability_enabled(&galaxy, Some("empire"), "SHIP", cloak));
    assert!(!ability_enabled(&galaxy, Some("Rebel"), "Ship", cloak));
    // A switch keyed by no type is kept, but a type named by nothing reads its ability's own setting.
    set_ability_override(&mut galaxy, Some(0), "", "Cloak", false);
    assert!(!ability_enabled(&galaxy, Some("Empire"), "", cloak));
    let switches: Vec<_> = galaxy.players[0].ability_overrides.as_ref().unwrap().keys().cloned().collect();
    assert_eq!(switches, ["SHIP|CLOAK", "|CLOAK"]);
}

#[test]
fn only_no_false_and_zero_read_as_no() {
    for value in [None, Some(""), Some("yes"), Some("nope"), Some("off"), Some(" 1 ")] {
        assert!(yes_unless_no(value), "{value:?}");
    }
    for value in ["no", " NO ", "False", "0", "\tfalse\n"] {
        assert!(!yes_unless_no(Some(value)), "{value:?}");
    }
}
