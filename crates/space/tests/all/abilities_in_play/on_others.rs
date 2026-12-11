//! Abilities in play that act on other units: weakenings, a focus of fire, pings, corruptions, buzz droids, tractor
//! beams and leeches, and power drained stopping engines. Every value expected is the reference's, as for the rest.

use super::{at, data, database, normal, point, spawn, state, status, turn, unit, unit_mut, using, world};
use space::{Event, Hit, Jump, Mods, Reveal, Status, StatusSource, Swarm};

#[test]
fn a_weakening_marks_the_enemies_about_its_point_and_an_allys_takes_its_place() {
    let database = database();
    let mut world = world(&database);
    let weakener = spawn(&mut world, &database, "Weakener", 1, 0.0);
    let near = spawn(&mut world, &database, "Frigate", 2, 500.0);
    let edge = spawn(&mut world, &database, "Frigate", 2, 900.0);
    let ally = spawn(&mut world, &database, "Frigate", 3, 550.0);
    let far = spawn(&mut world, &database, "Frigate", 2, 2000.0);
    let second = spawn(&mut world, &database, "Weakener", 3, 100.0);
    assert_eq!(
        using(&mut world, &database, weakener, "WEAKEN_ENEMY", true, None).as_deref(),
        Some("Select a location")
    );
    let out = using(&mut world, &database, weakener, "WEAKEN_ENEMY", true, point(5000.0));
    assert_eq!(out.as_deref(), Some("Out of range"));
    assert_eq!(using(&mut world, &database, weakener, "WEAKEN_ENEMY", true, point(600.0)), None);
    let again = using(&mut world, &database, weakener, "WEAKEN_ENEMY", true, point(600.0));
    assert_eq!(again.as_deref(), Some("Recharging (30s)"));
    let weakened =
        |until| Status { damage_taken: 1.5, damage_dealt: 0.8, ..status("WEAKEN", StatusSource::Team(0), 5.0, until) };
    for id in [near, edge] {
        assert_eq!(unit(&world, id).statuses, vec![weakened(5.0)]);
        assert_eq!(unit(&world, id).mods, Mods { damage_taken: 1.5, damage_dealt: 0.8, ..Mods::default() });
    }
    assert!(unit(&world, ally).statuses.is_empty() && unit(&world, far).statuses.is_empty());
    turn(&mut world, &database, 1.0, 2);
    assert_eq!(using(&mut world, &database, second, "WEAKEN_ENEMY", true, point(700.0)), None);
    assert_eq!(unit(&world, near).statuses, vec![weakened(7.0)]);
    assert_eq!(unit(&world, edge).statuses, vec![weakened(7.0)]);
    turn(&mut world, &database, 1.0, 5);
    assert!(unit(&world, near).statuses.is_empty() && unit(&world, edge).statuses.is_empty());
    assert_eq!(unit(&world, near).mods, Mods::default());
    let target = point(600.0);
    assert_eq!(unit(&world, weakener).abilities[0], state(false, 0.0, 23.0, Some(30.0), data(target, 0.0, false)));
    assert_eq!(unit(&world, second).abilities[0].cooldown, 25.0);
}

#[test]
fn a_weakening_with_nothing_to_read_reaches_300_past_its_targets_edge_for_15_seconds() {
    let database = database();
    let mut world = world(&database);
    let barrager = spawn(&mut world, &database, "Barrager", 1, 0.0);
    let near = spawn(&mut world, &database, "Frigate", 2, 590.0);
    let far = spawn(&mut world, &database, "Frigate", 2, 625.0);
    assert_eq!(using(&mut world, &database, barrager, "WEAKEN_ENEMY", true, point(300.0)), None);
    let weakened = Status { damage_dealt: 0.8, ..status("WEAKEN", StatusSource::Team(0), 15.0, 15.0) };
    assert_eq!(unit(&world, near).statuses, vec![weakened]);
    assert_eq!(unit(&world, near).mods, Mods { damage_dealt: 0.8, ..Mods::default() });
    assert!(unit(&world, far).statuses.is_empty());
}

#[test]
fn a_focus_of_fire_marks_one_enemy_it_may_target_and_a_ping_shows_a_point_to_the_team() {
    let database = database();
    let mut world = world(&database);
    let weakener = spawn(&mut world, &database, "Weakener", 1, 0.0);
    let frigate = spawn(&mut world, &database, "Frigate", 2, 300.0);
    let ally = spawn(&mut world, &database, "Cruiser", 3, 300.0);
    let far = spawn(&mut world, &database, "Carrier", 2, 2000.0);
    let carrier = spawn(&mut world, &database, "Carrier", 2, 300.0);
    let answers: Vec<Option<String>> = [None, at(frigate), at(ally), at(far), at(carrier), at(carrier)]
        .into_iter()
        .map(|target| using(&mut world, &database, weakener, "CONCENTRATE_FIRE", true, target))
        .collect();
    let refused = ["Select an enemy target", "Cannot be used on that target", "Select an enemy target", "Out of range"];
    let expected: Vec<Option<String>> = refused
        .iter()
        .map(|text| Some((*text).to_owned()))
        .chain([None, Some("Recharging (13s)".to_owned())])
        .collect();
    assert_eq!(answers, expected);
    assert_eq!(using(&mut world, &database, weakener, "FOW_REVEAL_PING", true, point(5000.0)), None);
    let marked = Status { damage_taken: 1.25, mark: true, ..status("CONCENTRATE", StatusSource::Team(0), 6.0, 6.0) };
    assert_eq!(unit(&world, carrier).statuses, vec![marked]);
    assert_eq!(unit(&world, carrier).mods, Mods { damage_taken: 1.25, ..Mods::default() });
    let focus = state(false, 6.0, 12.5, Some(12.5), data(at(carrier), 0.0, false));
    assert_eq!(unit(&world, weakener).abilities[1], focus);
    assert_eq!(world.reveals, vec![Reveal { team: 0, x: 5000.0, y: 0.0, reach: 800.0, until: 15.0 }]);
    assert_eq!(unit(&world, weakener).abilities[2].cooldown, 5.0);
    turn(&mut world, &database, 1.0, 7);
    assert!(unit(&world, carrier).statuses.is_empty());
    assert_eq!(unit(&world, weakener).abilities[1].cooldown, 5.5);
}

#[test]
fn reach_counts_both_hit_radii_and_its_very_edge_and_a_barrage_reaches_past_its_guns() {
    let database = database();
    let mut world = world(&database);
    let weakener = spawn(&mut world, &database, "Weakener", 1, 0.0);
    let edge = spawn(&mut world, &database, "Carrier", 2, 840.0);
    let past = spawn(&mut world, &database, "Carrier", 2, 841.0);
    let beyond = using(&mut world, &database, weakener, "CONCENTRATE_FIRE", true, at(past));
    assert_eq!(beyond.as_deref(), Some("Out of range"));
    assert_eq!(using(&mut world, &database, weakener, "CONCENTRATE_FIRE", true, at(edge)), None);
    assert_eq!(unit(&world, edge).statuses.len(), 1);
    let mut world = self::world(&database);
    let weakener = spawn(&mut world, &database, "Weakener", 1, 0.0);
    let edge = spawn(&mut world, &database, "Frigate", 2, 920.0);
    let past = spawn(&mut world, &database, "Frigate", 2, 921.0);
    assert_eq!(using(&mut world, &database, weakener, "WEAKEN_ENEMY", true, point(600.0)), None);
    assert_eq!((unit(&world, edge).statuses.len(), unit(&world, past).statuses.len()), (1, 0));
    let mut world = self::world(&database);
    let barrager = spawn(&mut world, &database, "Barrager", 1, 0.0);
    let beyond = using(&mut world, &database, barrager, "BARRAGE", true, point(1151.0));
    assert_eq!(beyond.as_deref(), Some("Out of range"));
    assert_eq!(using(&mut world, &database, barrager, "BARRAGE", true, point(1150.0)), None);
    assert_eq!(unit(&world, barrager).abilities[0], state(true, 5.0, 0.0, None, data(point(1150.0), 0.0, false)));
}

#[test]
fn a_corruption_drains_shields_until_its_source_dies_and_ends_a_stealth() {
    let database = database();
    let mut world = world(&database);
    let corrupter = spawn(&mut world, &database, "Corrupter", 1, 0.0);
    let carrier = spawn(&mut world, &database, "Carrier", 2, 300.0);
    let frigate = spawn(&mut world, &database, "Frigate", 2, 300.0);
    assert_eq!(using(&mut world, &database, corrupter, "STEALTH", true, None), None);
    turn(&mut world, &database, 1.0, 1);
    assert!(unit(&world, corrupter).cloaked);
    let excluded = using(&mut world, &database, corrupter, "CORRUPT_SYSTEMS", true, at(frigate));
    assert_eq!(excluded.as_deref(), Some("Cannot be used on that target"));
    assert_eq!(using(&mut world, &database, corrupter, "CORRUPT_SYSTEMS", true, at(carrier)), None);
    assert!(!unit(&world, corrupter).cloaked);
    assert_eq!(unit(&world, corrupter).abilities[0], state(false, 19.0, 3.0, Some(3.0), None));
    let source = StatusSource::Unit(corrupter);
    let corrupted = Status { shield_drain: 50.0, damage_dealt: 0.6, ..status("CORRUPT", source, 4.0, 5.0) };
    assert_eq!(unit(&world, carrier).statuses, vec![corrupted]);
    turn(&mut world, &database, 1.0, 2);
    assert_eq!(unit(&world, carrier).shield, 200.0);
    unit_mut(&mut world, corrupter).dead = true;
    turn(&mut world, &database, 1.0, 1);
    assert!(unit(&world, carrier).statuses.is_empty());
    assert_eq!((unit(&world, carrier).shield, unit(&world, carrier).mods), (200.0, Mods::default()));
}

#[test]
fn corruptions_from_two_units_drain_together_and_each_ends_with_its_own_source() {
    let database = database();
    let mut world = world(&database);
    let first = spawn(&mut world, &database, "Corrupter", 1, 0.0);
    let second = spawn(&mut world, &database, "Corrupter", 3, 100.0);
    let carrier = spawn(&mut world, &database, "Carrier", 2, 300.0);
    for corrupter in [first, second] {
        assert_eq!(using(&mut world, &database, corrupter, "CORRUPT_SYSTEMS", true, at(carrier)), None);
    }
    turn(&mut world, &database, 1.0, 1);
    let corrupted = |source| Status {
        shield_drain: 50.0,
        damage_dealt: 0.6,
        ..status("CORRUPT", StatusSource::Unit(source), 4.0, 4.0)
    };
    assert_eq!(unit(&world, carrier).statuses, vec![corrupted(first), corrupted(second)]);
    assert_eq!(unit(&world, carrier).shield, 200.0);
    assert_eq!(unit(&world, carrier).mods.damage_dealt, 0.36);
    unit_mut(&mut world, first).dead = true;
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(unit(&world, carrier).statuses, vec![corrupted(second)]);
    assert_eq!((unit(&world, carrier).shield, unit(&world, carrier).mods.damage_dealt), (150.0, 0.6));
}

#[test]
fn buzz_droids_go_to_the_nearest_enemy_about_their_point_and_hurt_it_throwing_sparks() {
    let database = database();
    let mut world = world(&database);
    let corrupter = spawn(&mut world, &database, "Corrupter", 1, 0.0);
    let first = spawn(&mut world, &database, "Frigate", 2, 400.0);
    let nearest = spawn(&mut world, &database, "Frigate", 2, 450.0);
    let far = using(&mut world, &database, corrupter, "BUZZ_DROIDS", true, point(800.0));
    assert_eq!(far.as_deref(), Some("Out of range"));
    assert_eq!(using(&mut world, &database, corrupter, "BUZZ_DROIDS", true, point(440.0)), None);
    let buzzing = Status {
        damage_per_second: 12.0,
        sparks: true,
        owner: Some(1),
        ..status("BUZZ", StatusSource::Unit(corrupter), 20.0, 20.0)
    };
    assert_eq!(unit(&world, nearest).statuses, vec![buzzing]);
    assert!(unit(&world, first).statuses.is_empty());
    assert_eq!(world.random.draws(), 3);
    turn(&mut world, &database, 0.5, 4);
    assert_eq!(unit(&world, nearest).health, 376.0);
    assert_eq!(world.random.draws(), 15);
}

#[test]
fn buzz_droids_take_the_first_nearest_they_may_target_but_a_swarm_goes_in_their_place() {
    let database = database();
    let mut world = world(&database);
    let one = spawn(&mut world, &database, "Corrupter", 1, 0.0);
    let other = spawn(&mut world, &database, "Corrupter", 1, -100.0);
    let first = spawn(&mut world, &database, "Frigate", 2, 400.0);
    let second = spawn(&mut world, &database, "Frigate", 2, 450.0);
    // One in a jump is passed over, however near.
    let jumping = spawn(&mut world, &database, "Frigate", 2, 425.0);
    unit_mut(&mut world, jumping).hyper = Some(Jump { frame: 0.0, to: [425.0, 0.0], heading: 0.0, shown: false });
    assert_eq!(using(&mut world, &database, one, "BUZZ_DROIDS", true, point(425.0)), None);
    assert!(unit(&world, jumping).statuses.is_empty());
    unit_mut(&mut world, first).targetable_unit = false;
    assert_eq!(using(&mut world, &database, other, "BUZZ_DROIDS", true, point(405.0)), None);
    let buzzing = |source| Status {
        damage_per_second: 12.0,
        sparks: true,
        owner: Some(1),
        ..status("BUZZ", StatusSource::Unit(source), 20.0, 20.0)
    };
    let barrager = spawn(&mut world, &database, "Barrager", 1, 0.0);
    assert_eq!(using(&mut world, &database, barrager, "BUZZ_DROIDS", true, point(450.0)), None);
    assert_eq!(unit(&world, first).statuses, vec![buzzing(one)]);
    assert_eq!(unit(&world, second).statuses, vec![buzzing(other)]);
    let swarm = world.units.last().unwrap();
    let made = Swarm { chase: 0.0, reach: 0.0, enemy_damage: 0.0, own_damage: 0.0, speed: 30.0 };
    assert_eq!((swarm.player, swarm.x, swarm.y, swarm.swarm), (1, 450.0, 0.0, Some(made)));
}

#[test]
fn buzz_droids_hurt_the_hull_past_shields_for_their_owner_and_a_corruption_drains_shields_to_none() {
    let database = database();
    let mut world = world(&database);
    let corrupter = spawn(&mut world, &database, "Corrupter", 1, 0.0);
    let carrier = spawn(&mut world, &database, "Carrier", 2, 400.0);
    assert_eq!(using(&mut world, &database, corrupter, "BUZZ_DROIDS", true, point(400.0)), None);
    turn(&mut world, &database, 1.0 / 30.0, 30);
    assert_eq!((unit(&world, carrier).health, unit(&world, carrier).shield), (988.000_000_000_000_7, 300.0));
    assert_eq!(world.random.draws(), 42);
    unit_mut(&mut world, carrier).health = 5.0;
    turn(&mut world, &database, 0.5, 1);
    assert_eq!(world.events, vec![Event::Killed { unit: carrier, killer: Some(1) }, Event::Died { unit: carrier }]);
    let mut world = self::world(&database);
    let corrupter = spawn(&mut world, &database, "Corrupter", 1, 0.0);
    let carrier = spawn(&mut world, &database, "Carrier", 2, 300.0);
    unit_mut(&mut world, carrier).shield = 30.0;
    assert_eq!(using(&mut world, &database, corrupter, "CORRUPT_SYSTEMS", true, at(carrier)), None);
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(unit(&world, carrier).shield, 0.0);
}

#[test]
fn a_tractor_beam_slows_its_target_takes_a_new_one_and_lets_go_out_of_reach() {
    let database = database();
    let mut world = world(&database);
    let tractor = spawn(&mut world, &database, "Tractor", 1, 0.0);
    let first = spawn(&mut world, &database, "Carrier", 2, 400.0);
    let second = spawn(&mut world, &database, "Carrier", 2, 450.0);
    assert_eq!(using(&mut world, &database, tractor, "TRACTOR_BEAM", true, at(first)), None);
    turn(&mut world, &database, 1.0, 1);
    let held = |until| Status { speed: 0.6, ..status("TRACTOR", StatusSource::Unit(tractor), 999.0, until) };
    assert_eq!(unit(&world, first).statuses, vec![held(1000.0)]);
    assert_eq!(unit(&world, first).mods, Mods { speed: 0.6, ..Mods::default() });
    assert_eq!(unit(&world, tractor).abilities[0], state(true, 19.0, 0.0, None, data(at(first), 1.0, false)));
    assert_eq!(using(&mut world, &database, tractor, "TRACTOR_BEAM", true, at(second)), None);
    assert_eq!(unit(&world, tractor).abilities[0].data, data(at(second), 1.0, false));
    assert_eq!(unit(&world, tractor).target, Some(second));
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(unit(&world, second).statuses, vec![held(1001.0)]);
    assert_eq!(unit(&world, first).statuses, vec![held(1000.0)]);
    unit_mut(&mut world, second).x = 1000.0;
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(unit(&world, tractor).abilities[0], state(false, 18.0, 8.0, Some(8.0), None));
    assert!(unit(&world, second).statuses.is_empty());
    assert_eq!(unit(&world, first).statuses, vec![held(1000.0)]);
}

#[test]
fn a_spec_allows_the_categories_and_types_it_names_or_all() {
    let database = database();
    let mut world = world(&database);
    let tractor = spawn(&mut world, &database, "Tractor", 1, 0.0);
    let frigate = spawn(&mut world, &database, "Frigate", 2, 300.0);
    let cruiser = spawn(&mut world, &database, "Cruiser", 2, 300.0);
    let carrier = spawn(&mut world, &database, "Carrier", 2, 300.0);
    let refused = using(&mut world, &database, tractor, "TRACTOR_BEAM", true, at(cruiser));
    assert_eq!(refused.as_deref(), Some("Cannot be used on that target"));
    assert_eq!(using(&mut world, &database, tractor, "TRACTOR_BEAM", true, at(frigate)), None);
    assert_eq!(using(&mut world, &database, tractor, "TRACTOR_BEAM", true, at(carrier)), None);
    assert_eq!(unit(&world, tractor).abilities[0], state(true, 20.0, 0.0, None, data(at(carrier), 0.0, false)));
    assert_eq!(using(&mut world, &database, tractor, "LEECH_SHIELDS", true, at(frigate)), None);
    assert_eq!(unit(&world, tractor).abilities[1], state(true, 3.0, 0.0, None, data(at(frigate), 0.0, false)));
    assert_eq!(unit(&world, tractor).target, Some(frigate));
}

#[test]
fn a_leech_takes_shields_up_to_its_owners_most_and_ends_on_time() {
    let database = database();
    let mut world = world(&database);
    let tractor = spawn(&mut world, &database, "Tractor", 1, 0.0);
    let carrier = spawn(&mut world, &database, "Carrier", 2, 400.0);
    unit_mut(&mut world, tractor).shield = 20.0;
    unit_mut(&mut world, carrier).shield = 50.0;
    assert_eq!(using(&mut world, &database, tractor, "LEECH_SHIELDS", true, at(carrier)), None);
    turn(&mut world, &database, 1.0, 4);
    assert_eq!((unit(&world, tractor).shield, unit(&world, carrier).shield), (70.0, 0.0));
    assert_eq!(unit(&world, tractor).abilities[1], state(false, 0.0, 8.0, Some(9.0), None));
    assert_eq!(unit(&world, tractor).target, Some(carrier));
}

#[test]
fn draining_a_units_power_stops_its_engines_for_a_while_where_it_drains_and_says_how_long() {
    let database = database();
    let mut world = world(&database);
    let cruiser = spawn(&mut world, &database, "Cruiser", 1, 0.0);
    let projectile = database.object_type("Drain_Shot").map(|kind| kind.place());
    world.damage(&database, cruiser, 50.0, &Hit { attacker: Some(2), projectile, ..normal(true) });
    assert_eq!(unit(&world, cruiser).energy.unwrap().value, 350.0);
    let stopped = Status { speed: 0.0, ..status("ENGINES_OFF", StatusSource::None, 3.0, 3.0) };
    assert_eq!(unit(&world, cruiser).statuses, vec![stopped]);
    assert_eq!(unit(&world, cruiser).mods, Mods { speed: 0.0, ..Mods::default() });
    turn(&mut world, &database, 1.0, 2);
    assert_eq!(unit(&world, cruiser).statuses, vec![stopped]);
    turn(&mut world, &database, 1.0, 1);
    assert!(unit(&world, cruiser).statuses.is_empty());
    assert_eq!(unit(&world, cruiser).mods, Mods::default());
    let mut world = self::world(&database);
    let cruiser = spawn(&mut world, &database, "Cruiser", 1, 0.0);
    let timeless = database.object_type("Weak_Drain").map(|kind| kind.place());
    world.damage(&database, cruiser, 50.0, &Hit { attacker: Some(2), projectile: timeless, ..normal(true) });
    unit_mut(&mut world, cruiser).energy.as_mut().unwrap().value = 0.0;
    world.damage(&database, cruiser, 50.0, &Hit { attacker: Some(2), projectile, ..normal(true) });
    assert_eq!(unit(&world, cruiser).health, 950.0);
    assert!(unit(&world, cruiser).statuses.is_empty());
    let cruiser = spawn(&mut world, &database, "Cruiser", 1, 0.0);
    let back = Hit { damage_type: "Damage_Drain".to_owned(), attacker: Some(2), projectile, ..Hit::default() };
    world.damage(&database, cruiser, 50.0, &back);
    assert_eq!((unit(&world, cruiser).energy.unwrap().value, unit(&world, cruiser).health), (450.0, 1000.0));
    assert!(unit(&world, cruiser).statuses.is_empty());
}

#[test]
fn a_tractor_beam_holds_a_little_past_its_reach_a_leech_less_far_and_neither_holds_the_dead() {
    let database = database();
    let mut world = world(&database);
    let tractor = spawn(&mut world, &database, "Tractor", 1, 0.0);
    let carrier = spawn(&mut world, &database, "Carrier", 2, 400.0);
    assert_eq!(using(&mut world, &database, tractor, "TRACTOR_BEAM", true, at(carrier)), None);
    turn(&mut world, &database, 1.0, 1);
    unit_mut(&mut world, carrier).x = 600.0;
    turn(&mut world, &database, 1.0, 1);
    assert!(unit(&world, tractor).abilities[0].active);
    unit_mut(&mut world, carrier).dead = true;
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(unit(&world, tractor).abilities[0], state(false, 18.0, 8.0, Some(8.0), None));
    let mut world = self::world(&database);
    let tractor = spawn(&mut world, &database, "Tractor", 1, 0.0);
    let carrier = spawn(&mut world, &database, "Carrier", 2, 400.0);
    assert_eq!(using(&mut world, &database, tractor, "LEECH_SHIELDS", true, at(carrier)), None);
    turn(&mut world, &database, 1.0, 1);
    unit_mut(&mut world, carrier).x = 690.0;
    turn(&mut world, &database, 1.0, 1);
    assert!(unit(&world, tractor).abilities[1].active);
    unit_mut(&mut world, carrier).x = 715.0;
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(unit(&world, tractor).abilities[1], state(false, 1.0, 9.0, Some(9.0), None));
    assert_eq!(unit(&world, carrier).shield, 220.0);
}

#[test]
fn a_leech_with_no_spec_takes_100_a_second() {
    let database = database();
    let mut world = world(&database);
    let barrager = spawn(&mut world, &database, "Barrager", 1, 0.0);
    let carrier = spawn(&mut world, &database, "Carrier", 2, 400.0);
    assert_eq!(using(&mut world, &database, barrager, "LEECH_SHIELDS", true, at(carrier)), None);
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(unit(&world, carrier).shield, 200.0);
}
