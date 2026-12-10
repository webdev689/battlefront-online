//! Building's edges on the building tests' database: what counts as an upgrade and towards a company, a limit or the
//! population, whose queues are whose, cancelling the last item, a script building on what is no pad, an item that
//! never finishes, an upgrade's object for a unit with no height or heading, two raising upgrades in one turn, a pad
//! freed but kept, and a capture point changing hands. Every value expected is the reference's own: its `World`'s
//! `companyCount`, `ownedCount`, `queuesOf`, `cantBuild`, `queuedPop`, `queuedCount`, `startBuild`, `cancelBuild`,
//! `scriptBuild`, `completeBuild` and `kill`, `sim.js`'s `isUpgradeType`, and `updateUnit`'s turn, on the same files
//! and steps.

use space::{Adjust, Event, Unbuildable, World, is_upgrade_type};

use crate::building::{database, kind, queues, turns, unit, world};
use crate::building_pads::bought;

#[test]
fn a_type_is_an_upgrade_by_its_tag_in_any_case_and_a_company_counts_each_of_its_space_units_owned() {
    let database = database();
    let mut world = world(&database, false);
    assert!(is_upgrade_type(&database.object_type("Loud_Tech").unwrap()));
    unit(&mut world, &database, "Frigate", 1, [0.0; 3]);
    unit(&mut world, &database, "Frigate", 1, [0.0, 500.0, 0.0]);
    let squadron = |name: &str| database.object_type(name).unwrap();
    world.spawn(&database, &squadron("Wing_Squadron"), 1, [0.0, 1000.0, 0.0]);
    let ace = world.spawn(&database, &squadron("Ace_Squadron"), 1, [0.0, 2000.0, 0.0]);
    let companies = ["Mixed_Company", "Ferry", "Escort_Company"]
        .map(|name| world.company_count(&database, 1, &database.object_type(name).unwrap()));
    assert_eq!(companies, [3, 0, 2]);
    // A squadron counts by the name of the unit leading it too.
    let owned = ["ace", "Ace_Squadron", "Wing", "Wing_Squadron"].map(|name| world.owned_count(&database, 1, name));
    assert_eq!((owned, ace), ([1, 1, 0, 1], Some(5)));
}

#[test]
fn a_builder_s_queues_for_a_player_are_those_named_for_them_and_no_other() {
    let database = database();
    let mut world = world(&database, false);
    let yard1 = unit(&mut world, &database, "Yard", 1, [0.0; 3]);
    for name in ["1:Tactical_Units", "11:Tactical_Units", "2:Small_Ships", "1:Small_Ships"] {
        world.units[yard1].building.queues.insert(name.to_owned(), Vec::new());
    }
    let named: Vec<&str> = world.queues_of(yard1, 1).iter().map(|(name, _)| *name).collect();
    assert_eq!(named, ["1:Tactical_Units", "1:Small_Ships"]);
}

#[test]
fn an_upgrade_s_population_is_neither_held_to_the_cap_nor_queued_and_a_unit_fits_exactly_at_the_cap() {
    let database = database();
    let mut world = world(&database, false);
    world.player_mut(1).unwrap().pop_cap_fixed = 2.0;
    world.recount_pop(&database);
    let works = unit(&mut world, &database, "Works", 1, [0.0; 3]);
    let owner = world.player(1).unwrap();
    assert_eq!((owner.pop, owner.pop_cap), (0.0, 2.0));
    let why = |world: &mut World, name: &str| world.cant_build(&database, works, kind(&database, name), None);
    assert_eq!(why(&mut world, "Crew_Tech"), None);
    assert_eq!(world.start_build(&database, works, kind(&database, "Crew_Tech"), None), None);
    let queued = world.queued_pop(&database, 1);
    assert_eq!((queued, why(&mut world, "Frigate"), why(&mut world, "Loud_Tech")), (0.0, None, None));
    assert_eq!(world.start_build(&database, works, kind(&database, "Frigate"), None), None);
    let queued = world.queued_pop(&database, 1);
    assert_eq!((queued, why(&mut world, "Frigate")), (2.0, Some(Unbuildable::PopulationCap)));
}

#[test]
fn what_waits_to_come_in_counts_to_a_limit_and_an_ally_s_queue_not_to_the_player_s_own() {
    let database = database();
    let mut world = world(&database, true);
    let yard1 = unit(&mut world, &database, "Yard", 1, [0.0; 3]);
    let yard3 = unit(&mut world, &database, "Yard", 3, [1000.0, 0.0, 0.0]);
    unit(&mut world, &database, "Frigate", 1, [0.0, 500.0, 0.0]);
    unit(&mut world, &database, "Frigate", 3, [1000.0, 500.0, 0.0]);
    let cruiser = kind(&database, "Cruiser");
    assert_eq!(world.start_build(&database, yard3, cruiser, None), None);
    let limit = Some(Unbuildable::LimitReached);
    let answers =
        [world.cant_build(&database, yard1, cruiser, None), world.cant_build(&database, yard3, cruiser, None)];
    assert_eq!(answers, [None, limit.clone()]);
    world.player_mut(1).unwrap().reinforcements.push(cruiser);
    assert_eq!(world.cant_build(&database, yard1, cruiser, None), limit);
}

#[test]
fn items_left_at_a_builder_that_changed_sides_no_longer_count_for_their_player() {
    let database = database();
    let mut world = world(&database, false);
    let yard1 = unit(&mut world, &database, "Yard", 1, [0.0; 3]);
    let corvette = kind(&database, "Corvette");
    assert_eq!(world.start_build(&database, yard1, corvette, None), None);
    assert_eq!((world.queued_pop(&database, 1), world.queued_count(1, corvette, false)), (1.0, 1));
    // As a script's `Change_Owner` hands a unit over, its queues kept.
    world.units[yard1].player = 2;
    let counted = (
        world.queued_pop(&database, 1),
        world.queued_count(1, corvette, false),
        world.queued_pop(&database, 2),
        world.queued_count(2, corvette, true),
    );
    assert_eq!(counted, (0.0, 0, 0.0, 1));
}

#[test]
fn cancelling_the_last_item_refunds_its_price_for_the_faction_and_a_count_bought_at_none_stays_at_none() {
    let database = database();
    let mut world = world(&database, false);
    let yard1 = unit(&mut world, &database, "Yard", 1, [0.0; 3]);
    let (frigate, gunship) = (kind(&database, "Frigate"), kind(&database, "Gunship"));
    for kind in [frigate, gunship] {
        assert_eq!(world.start_build(&database, yard1, kind, None), None);
    }
    assert_eq!(bought(&world, 1), (5250.0, vec![(frigate, 1.0), (gunship, 1.0)]));
    world.player_mut(1).unwrap().ever_bought.insert(gunship, 0.0);
    world.cancel_build(&database, yard1, "1:Tactical_Units", 1);
    assert_eq!(queues(&world, yard1, &database), "1:Tactical_Units=[Frigate 3.0 3.0 1]");
    assert_eq!(bought(&world, 1), (5500.0, vec![(frigate, 1.0), (gunship, 0.0)]));
}

#[test]
fn a_script_builds_only_on_a_pad_not_on_a_unit_merely_held_as_one() {
    // A capture point that is no pad is held so once taken.
    let database = database();
    let mut world = world(&database, false);
    let yard1 = unit(&mut world, &database, "Yard", 1, [0.0; 3]);
    world.units[yard1].pad_owner = Some(1);
    assert!(!world.script_build(&database, yard1, Some(kind(&database, "Frigate")), false));
    let state = (bought(&world, 1), world.units.len(), world.units[yard1].building.pad_child);
    assert_eq!(state, ((6000.0, vec![]), 1, None));
}

#[test]
fn an_item_whose_time_is_not_a_number_never_finishes() {
    // As a difficulty's malformed build time multiplier makes it.
    let database = database();
    let mut world = world(&database, false);
    let adjust = Adjust { health: 1.0, shield: 1.0, damage: 1.0, credit: 1.0, build_space: f64::NAN };
    world.player_mut(1).unwrap().adjust = Some(adjust);
    let works = unit(&mut world, &database, "Works", 1, [0.0; 3]);
    assert_eq!(world.start_build(&database, works, kind(&database, "Frigate"), None), None);
    turns(&mut world, &database, 3, 1.0);
    assert_eq!(queues(&world, works, &database), "1:Tactical_Units=[Frigate NaN NaN 1]");
    assert_eq!((world.units.len(), world.player(1).unwrap().stats.built), (1, 0.0));
}

#[test]
fn an_upgrade_s_object_stands_at_no_height_and_faces_no_way_where_its_builder_has_neither() {
    let database = database();
    let mut world = world(&database, false);
    let yard1 = unit(&mut world, &database, "Yard", 1, [300.0, 200.0, 0.0]);
    (world.units[yard1].z, world.units[yard1].heading) = (f64::NAN, f64::NAN);
    world.complete_build(&database, yard1, kind(&database, "Shield_Tech"), None);
    let object = &world.upgrade_objects[0];
    assert_eq!((object.id, object.place, object.heading), (2, [300.0, 200.0, 0.0], 0.0));
}

#[test]
fn two_raising_upgrades_done_in_one_turn_raise_the_station_once() {
    // The second is done at the station the first raised away, gone by then.
    let database = database();
    let mut world = world(&database, false);
    let tier = unit(&mut world, &database, "Tier_1", 1, [0.0, 0.0, 0.25]);
    world.team_mut(0).unwrap().station = Some(world.units[tier].id);
    let (raise, rise) = (kind(&database, "Station_Upgrade"), kind(&database, "Rise_Tech"));
    let started = [world.start_build(&database, tier, raise, None), world.start_build(&database, tier, rise, None)];
    assert_eq!(started, [None, None]);
    let mut seen = Vec::new();
    for _ in 0..3 {
        turns(&mut world, &database, 1, 1.0);
        let main = world.place_of(world.teams[0].station.unwrap()).unwrap();
        let live: Vec<_> = world.units.iter().filter(|unit| !unit.dead).map(|unit| (unit.id, unit.kind)).collect();
        seen.push((world.units[main].id, queues(&world, main, &database), live));
    }
    let first = "1:Tactical_Units=[Station_Upgrade 2.0 1.0 1] 1:Upgrades=[Rise_Tech 2.0 1.0 1]";
    let raised = (2, "1:Tactical_Units=[] 1:Upgrades=[]".to_owned(), vec![(2, kind(&database, "Tier_2"))]);
    let expected = [(1, first.to_owned(), vec![(1, kind(&database, "Tier_1"))]), raised.clone(), raised];
    assert_eq!(seen, expected);
    assert_eq!(
        world.events,
        [
            Event::StationUpgraded { player: 1, station: 2, old: 1 },
            Event::Upgrade { player: 1, kind: raise },
            Event::Upgrade { player: 1, kind: rise },
        ]
    );
    assert_eq!(world.player(1).unwrap().stats.built, 2.0);
}

#[test]
fn a_pad_that_does_not_go_with_its_child_is_freed_and_kept() {
    let database = database();
    let mut world = world(&database, false);
    let pad = unit(&mut world, &database, "Plain_Pad", -1, [0.0; 3]);
    world.units[pad].pad_owner = Some(1);
    world.units[pad].map_index = Some(4);
    assert_eq!(world.start_build(&database, pad, kind(&database, "Mine_Frame"), None), None);
    assert_eq!(world.units[pad].building.pad_child, Some(2));
    world.kill(&database, 2, None);
    let freed = &world.units[pad];
    assert_eq!((freed.dead, freed.building.pad_child, freed.pad_owner, world.respawns.len()), (false, None, None, 0));
    assert_eq!(world.events, [Event::Killed { unit: 2, killer: None }, Event::Died { unit: 2 }]);
}

#[test]
fn a_capture_point_that_is_no_pad_drops_its_queues_when_it_changes_hands() {
    let database = database();
    let mut world = world(&database, false);
    let post = unit(&mut world, &database, "Outpost", 1, [0.0; 3]);
    assert_eq!(world.start_build(&database, post, kind(&database, "Frigate"), None), None);
    assert_eq!(queues(&world, post, &database), "1:Tactical_Units=[Frigate 3.0 3.0 1]");
    assert_eq!((world.units[post].is_pad, world.units[post].capture.is_some()), (false, true));
    unit(&mut world, &database, "Frigate", 2, [100.0, 0.0, 0.0]);
    world.time = 30.0;
    turns(&mut world, &database, 1, 1.0);
    let unit = &world.units[post];
    assert_eq!((unit.player, unit.build_list.len(), unit.building.queues.len()), (-1, 0, 0));
    assert_eq!(world.events, [Event::Neutralised { pad: 1, player: 1 }]);
}
