//! The strategic weights: types' categories, power and spawns, factions' own lists and orbits held.

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Planet, Spawn, StrategicCache, faction_related, orbit_blockaded, starting_spawns,
    strategic_categories, strategic_power, tactical_power,
};

use crate::{database, kind};

#[test]
fn a_types_power_is_its_members_else_its_own() {
    let database = database(
        "",
        "<SpaceUnit Name=\"Wing\"><Squadron_Units>Fighter, Fighter, Missing</Squadron_Units>\
         <Company_Units>Frigate</Company_Units><AI_Combat_Power>999</AI_Combat_Power></SpaceUnit>\
         <SpaceUnit Name=\"Fighter\"><AI_Combat_Power>2.5</AI_Combat_Power></SpaceUnit>\
         <SpaceUnit Name=\"Frigate\"><AI_Combat_Power>40</AI_Combat_Power></SpaceUnit>\
         <SpaceUnit Name=\"Wreck\"><AI_Combat_Power>-7</AI_Combat_Power></SpaceUnit>",
    );
    let cache = StrategicCache::default();
    assert_eq!(strategic_power(&database, &cache, kind(&database, "Wing")), 5.0);
    assert_eq!(strategic_power(&database, &cache, kind(&database, "Frigate")), 40.0);
    assert_eq!(strategic_power(&database, &cache, kind(&database, "Wreck")), 0.0);
}

#[test]
fn a_type_among_its_own_members_counts_for_nothing_and_the_first_asked_decides() {
    let database = database(
        "",
        "<SpaceUnit Name=\"A\"><Company_Units>B, C</Company_Units></SpaceUnit>\
         <SpaceUnit Name=\"B\"><Company_Units>A</Company_Units></SpaceUnit>\
         <SpaceUnit Name=\"C\"><AI_Combat_Power>3</AI_Combat_Power><CategoryMask>Corvette</CategoryMask></SpaceUnit>",
    );
    let (a, b) = (kind(&database, "A"), kind(&database, "B"));
    let first_a = StrategicCache::default();
    assert_eq!(strategic_power(&database, &first_a, a), 3.0);
    assert_eq!(strategic_power(&database, &first_a, b), 0.0);
    let first_b = StrategicCache::default();
    assert_eq!(strategic_power(&database, &first_b, b), 3.0);
    assert!(strategic_categories(&database, &first_a, a).contains("CORVETTE"));
    assert!(strategic_categories(&database, &first_a, b).is_empty());
    assert!(strategic_categories(&database, &first_b, b).contains("CORVETTE"));
}

#[test]
fn a_teams_tactical_power_is_the_share_its_squad_fields() {
    let database = database(
        "",
        "<SpaceUnit Name=\"Team\"><Company_Units>Trooper, Trooper, Trooper, Trooper</Company_Units>\
         <Max_Squad_Size>2.9</Max_Squad_Size></SpaceUnit>\
         <SpaceUnit Name=\"Trooper\"><Create_Team>yes</Create_Team><AI_Combat_Power>10</AI_Combat_Power></SpaceUnit>",
    );
    let cache = StrategicCache::default();
    let team = kind(&database, "Team");
    assert_eq!(strategic_power(&database, &cache, team), 40.0);
    assert_eq!(tactical_power(&database, &cache, team), 20.0);
}

#[test]
fn spawns_fall_back_to_lower_levels_unless_exact() {
    let database = database(
        "",
        "<SpaceUnit Name=\"Base\"><Starting_Spawned_Units_Tech_1>Fighter, 3, Missing, 2, Fighter, x\
         </Starting_Spawned_Units_Tech_1></SpaceUnit><SpaceUnit Name=\"Fighter\"/>",
    );
    let (base, fighter) = (kind(&database, "Base"), kind(&database, "Fighter"));
    let spawns = [Spawn { kind: fighter, count: 3.0 }, Spawn { kind: fighter, count: 0.0 }];
    assert_eq!(starting_spawns(&database, base, 9.0, false), spawns);
    assert!(starting_spawns(&database, base, 3.0, true).is_empty());
    assert!(starting_spawns(&database, base, 0.0, false).is_empty());
    assert!(starting_spawns(&database, base, f64::NAN, false).is_empty());
}

#[test]
fn a_faction_is_allied_with_the_owner_it_was_first_asked_for() {
    let database = database(
        "<Faction Name=\"Empire\"><Allies>Pirates</Allies><Enemies>rebel</Enemies></Faction><Faction Name=\"Rebel\"/>",
        "",
    );
    let cache = StrategicCache::default();
    assert!(faction_related(&database, &cache, Some(" Empire"), Some("PIRATES"), true));
    assert!(faction_related(&database, &cache, Some("Empire"), Some("Rebel"), false));
    assert!(faction_related(&database, &cache, Some("Empire"), Some(" EMPIRE"), true));
    assert!(!faction_related(&database, &cache, Some("Empire"), Some("Empire"), true));
    assert!(!faction_related(&database, &cache, Some(""), Some(""), true));
    assert!(!faction_related(&database, &cache, Some("Nobody"), Some("Nobody"), true));
}

#[test]
fn the_first_live_fleet_in_orbit_decides_a_blockade() {
    let database = database("<Faction Name=\"Empire\"/><Faction Name=\"Rebel\"/>", "");
    let fleet = |owner: &str, dead: bool, jumping: bool| Fleet {
        owner: Some(owner.to_owned()),
        units: vec![GalacticUnit { dead, ..GalacticUnit::default() }],
        planet: 0,
        leg: jumping.then(Default::default),
        ..Fleet::default()
    };
    let planet = Planet { owner: Some("Empire".to_owned()), ..Planet::default() };
    let mut galaxy = Galaxy { planets: vec![planet], ..Galaxy::default() };
    assert!(!orbit_blockaded(&database, &galaxy, 0));
    galaxy.fleets = vec![fleet("Rebel", true, false), fleet("Rebel", false, true), fleet("Empire", false, false)];
    assert!(!orbit_blockaded(&database, &galaxy, 0));
    galaxy.fleets.push(fleet("Rebel", false, false));
    assert!(!orbit_blockaded(&database, &galaxy, 0));
    galaxy.fleets.remove(2);
    assert!(orbit_blockaded(&database, &galaxy, 0));
}
