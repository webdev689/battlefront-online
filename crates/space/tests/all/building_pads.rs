//! Pads and stations on the building tests' database: what rises on a pad and what it rises into, what its death
//! leaves of the pad, scripts' building, and an upgrade raising a station. Every value expected is the reference's
//! own: its `World`'s `startBuild`, `raiseOnPad`, `scriptBuild`, `finishConstruction`, `kill`, `applyUpgrade` and
//! `upgradeStation`, and `updateUnit`'s turn, on the same files and steps; where the port departs on purpose, the
//! test says so.

use space::{Adjust, Construction, Event, Unbuildable, World};

use crate::building::{database, kind, queues, turns, unit, world};

/// A player's credits and the count of each type they ever bought.
pub(super) fn bought(world: &World, player: i32) -> (f64, Vec<(usize, f64)>) {
    let owner = world.player(player).unwrap();
    (owner.credits, owner.ever_bought.iter().map(|(&kind, &count)| (kind, count)).collect())
}

#[test]
fn a_pad_raises_what_is_built_on_it_which_rises_into_its_type_and_its_death_frees_and_razes_the_pad() {
    let database = database();
    let mut world = world(&database, false);
    let adjust = Adjust { health: 1.0, shield: 1.0, damage: 1.0, credit: 1.0, build_space: 2.0 };
    world.player_mut(1).unwrap().adjust = Some(adjust);
    let pad = unit(&mut world, &database, "Mine_Pad", -1, [5000.0, 100.0, 0.3]);
    world.units[pad].pad_owner = Some(1);
    world.units[pad].map_index = Some(4);
    let (frame, mine) = (kind(&database, "Mine_Frame"), kind(&database, "Mine"));
    assert_eq!(world.start_build(&database, pad, frame, None), None);
    assert_eq!(bought(&world, 1), (5850.0, vec![(frame, 1.0)]));
    assert_eq!(world.units[pad].building.pad_child, Some(2));
    let rising = world.place_of(2).unwrap();
    let unit = &world.units[rising];
    assert_eq!(
        (unit.kind, [unit.x, unit.y, unit.heading], unit.building.pad_of),
        (frame, [5000.0, 100.0, 0.3], Some(1))
    );
    let construction = Some(Construction { left: 0.5, total: 0.5, result: Some(mine) });
    assert_eq!(unit.building.construction, construction);
    assert!(world.build_options(&database, pad, 1).is_empty() && world.builders_of(&database, 1).is_empty());
    assert!(world.units[pad].building.queues.is_empty() && world.queue_holders.is_empty());
    turns(&mut world, &database, 1, 0.25);
    let construction = world.units[rising].building.construction.map(|construction| construction.left);
    assert_eq!((construction, world.units[rising].dead), (Some(0.25), false));
    turns(&mut world, &database, 1, 0.25);
    assert_eq!((world.units[rising].dead, world.units[pad].building.pad_child), (true, Some(3)));
    let risen = &world.units[world.place_of(3).unwrap()];
    let state = (risen.kind, [risen.x, risen.y, risen.heading], risen.building.pad_of, risen.building.construction);
    assert_eq!(state, (mine, [5000.0, 100.0, 0.3], Some(1), None));
    world.units[pad].capture.as_mut().unwrap().progress = 1.5;
    world.kill(&database, 3, None);
    let unit = &world.units[pad];
    let freed = (unit.building.pad_child, unit.pad_owner, unit.capture.unwrap().progress, unit.dead);
    assert_eq!(freed, (None, None, 0.0, true));
    let respawns: Vec<_> = world.respawns.iter().map(|respawn| (respawn.at, respawn.kind, respawn.map_index)).collect();
    assert_eq!(world.map_gone.iter().copied().collect::<Vec<_>>(), [4]);
    assert_eq!(respawns, [(20.5, kind(&database, "Mine_Pad"), 4)]);
    assert_eq!(
        world.events,
        [
            Event::Built { player: 1, kind: mine, unit: Some(3), unit_kind: Some(mine), replaced: Some(2) },
            Event::Killed { unit: 3, killer: None },
            Event::Died { unit: 3 },
            Event::Died { unit: 1 },
        ]
    );
}

#[test]
fn scripts_raise_on_a_held_live_pad_with_nothing_on_it_free_where_it_offers_the_type_and_it_may_be_built() {
    let database = database();
    let mut world = world(&database, false);
    let pad = unit(&mut world, &database, "Mine_Pad", -1, [0.0; 3]);
    let (frame, frigate) = (kind(&database, "Mine_Frame"), kind(&database, "Frigate"));
    assert!(!world.script_build(&database, pad, Some(frame), false));
    world.units[pad].pad_owner = Some(1);
    world.player_mut(1).unwrap().credits = 100.0;
    let checked = [
        world.script_build(&database, pad, Some(frigate), true),
        world.script_build(&database, pad, Some(frame), true),
        world.script_build(&database, pad, None, false),
    ];
    assert_eq!(checked, [false; 3]);
    assert!(world.script_build(&database, pad, Some(frame), false));
    assert_eq!((bought(&world, 1), world.units[pad].building.pad_child), ((100.0, vec![(frame, 1.0)]), Some(2)));
    assert!(!world.script_build(&database, pad, Some(frame), false));
    // A pad that does not come back is freed, not razed.
    world.kill(&database, 2, None);
    let freed = &world.units[pad];
    assert_eq!((freed.dead, freed.building.pad_child, freed.pad_owner, world.respawns.len()), (false, None, None, 0));
    assert_eq!(world.events, [Event::Killed { unit: 2, killer: None }, Event::Died { unit: 2 }]);
    world.units[pad].pad_owner = Some(1);
    world.units[pad].dead = true;
    assert!(!world.script_build(&database, pad, Some(frame), false));
    let other = unit(&mut world, &database, "Mine_Pad", -1, [3000.0, 0.0, 0.0]);
    world.units[other].pad_owner = Some(1);
    world.player_mut(1).unwrap().credits = 6000.0;
    assert!(world.script_build(&database, other, Some(frame), true));
    assert_eq!((world.player(1).unwrap().credits, world.units[other].building.pad_child), (6000.0, Some(4)));
}

#[test]
fn a_squadron_raised_on_a_pad_stands_on_it() {
    // The reference also gives the squadron the pad and a building's rising, which nothing reads: Claude's call.
    let database = database();
    let mut world = world(&database, false);
    let pad = unit(&mut world, &database, "Mine_Pad", -1, [0.0, 0.0, 0.5]);
    world.units[pad].pad_owner = Some(1);
    assert_eq!(world.start_build(&database, pad, kind(&database, "Wing_Squadron"), None), None);
    assert_eq!((world.units[pad].building.pad_child, world.squads.len()), (Some(2), 1));
    assert_eq!((world.player(1).unwrap().credits, world.squads[0].fighters.as_slice()), (5950.0, &[3][..]));
    assert!(world.events.is_empty());
}

#[test]
fn an_upgrade_raises_the_station_it_was_built_at_which_hands_on_its_queues_pad_garrison_and_share_of_health() {
    let database = database();
    let mut world = world(&database, false);
    let pad = unit(&mut world, &database, "Mine_Pad", -1, [0.0; 3]);
    let station = unit(&mut world, &database, "Station", 1, [0.0, 0.0, 0.4]);
    world.team_mut(0).unwrap().station = Some(2);
    world.units[station].building.pad_of = Some(1);
    world.units[pad].building.pad_child = Some(2);
    world.units[pad].pad_owner = Some(1);
    world.units[station].health = 250.0;
    let squadron = database.object_type("Wing_Squadron").unwrap();
    assert_eq!(world.spawn(&database, &squadron, 1, [500.0, 0.0, 0.0]), Some(3));
    let frigate = unit(&mut world, &database, "Frigate", 1, [600.0, 0.0, 0.0]);
    let lost = unit(&mut world, &database, "Frigate", 1, [700.0, 0.0, 0.0]);
    world.units[lost].dead = true;
    world.units[station].garrison[0].live.push(3);
    world.units[station].garrison[1].live.extend([5, 6]);
    let kept: Vec<_> =
        world.units[station].garrison.iter().map(|kept| (kept.kind, kept.want, kept.live.len())).collect();
    let (wings, frigates) = (squadron.place(), kind(&database, "Frigate"));
    assert_eq!(
        (kept, world.units[frigate].id, world.units[lost].id),
        (vec![(wings, 1.0, 1), (frigates, 1.0, 2)], 5, 6)
    );
    let raise = kind(&database, "Station_Upgrade");
    assert_eq!(
        [world.start_build(&database, station, raise, None), world.start_build(&database, station, frigates, None)],
        [None, None]
    );
    let queued = "1:Tactical_Units=[Station_Upgrade 2.0 2.0 1; Frigate 3.0 3.0 1]";
    assert_eq!((queues(&world, station, &database), world.player(1).unwrap().credits), (queued.to_owned(), 5400.0));
    let mut seen = Vec::new();
    for _ in 0..5 {
        turns(&mut world, &database, 1, 1.0);
        let main = world.place_of(world.teams[0].station.unwrap()).unwrap();
        let unit = &world.units[main];
        let name = database.types.at(unit.kind).unwrap().name().to_owned();
        let hardpoints: Vec<_> =
            unit.hardpoints.iter().map(|hardpoint| (hardpoint.health, hardpoint.max_health)).collect();
        let holders: Vec<u32> = world.queue_holders.iter().copied().collect();
        let state =
            (unit.id, name, queues(&world, main, &database), unit.health, hardpoints, world.units.len(), holders);
        seen.push((world.units[station].dead, state));
    }
    let station_2 = |queued: &str, units| {
        (true, (10, "Station_2".to_owned(), queued.to_owned(), 1000.0, vec![(50.0, 100.0)], units, vec![2, 10]))
    };
    let before = "1:Tactical_Units=[Station_Upgrade 2.0 1.0 1; Frigate 3.0 3.0 1]";
    let expected = [
        (false, (2, "Station".to_owned(), before.to_owned(), 250.0, vec![], 7, vec![2])),
        station_2("1:Tactical_Units=[Frigate 3.0 2.0 1]", 10),
        station_2("1:Tactical_Units=[Frigate 3.0 1.0 1]", 10),
        station_2("1:Tactical_Units=[]", 11),
        station_2("1:Tactical_Units=[]", 11),
    ];
    assert_eq!(seen, expected);
    let raised = &world.units[world.place_of(10).unwrap()];
    assert_eq!(
        (raised.building.pad_of, world.units[pad].building.pad_child, world.units[pad].pad_owner),
        (Some(1), Some(10), Some(1))
    );
    assert_eq!([raised.x, raised.y, raised.heading], [0.0, 0.0, 0.4]);
    let kept: Vec<_> =
        raised.garrison.iter().map(|kept| (kept.kind, kept.want, kept.spawned, kept.live.clone())).collect();
    assert_eq!(kept, [(frigates, 2.0, 4.0, vec![5, 9, 3, 7, 11, 12])]);
    let carriers = (world.squads[0].carrier, world.units[frigate].carrier, world.units[lost].carrier);
    assert_eq!(carriers, (Some(10), Some(10), None));
    let multipliers: Vec<f64> = world.teams[0].income_mods.iter().map(|made| made.multiplier).collect();
    assert_eq!((world.teams[0].upgrades.len(), multipliers), (0, vec![3.0]));
    let owner = world.player(1).unwrap();
    assert_eq!((owner.pop, owner.stats.built), (10.0, 2.0));
    let made: Vec<_> = world.units[6..].iter().map(|unit| (unit.id, unit.kind)).collect();
    let next = kind(&database, "Station_2");
    assert_eq!(made, [(9, frigates), (10, next), (11, frigates), (12, frigates), (13, frigates)]);
    let jump = world.unit(13).unwrap().hyper.map(|jump| (jump.to, jump.heading));
    assert_eq!(jump, Some(([249.881_511_181_592_94, -44.554_861_858_487_13], 0.4)));
    assert_eq!(
        world.events,
        [
            Event::StationUpgraded { player: 1, station: 10, old: 2 },
            Event::Upgrade { player: 1, kind: raise },
            Event::Built { player: 1, kind: frigates, unit: Some(13), unit_kind: Some(frigates), replaced: None },
        ]
    );
}

#[test]
fn an_upgrade_at_a_unit_that_is_no_station_raises_the_main_one_and_one_given_raises_its_own_player_s() {
    let database = database();
    let mut world = world(&database, false);
    let yard = unit(&mut world, &database, "Yard", 1, [0.0; 3]);
    let raise = database.object_type("Station_Upgrade").unwrap();
    let yard_id = world.units[yard].id;
    assert!(world.apply_upgrade(&database, 1, &raise, Some(yard_id)));
    let multipliers: Vec<f64> = world.teams[0].income_mods.iter().map(|made| made.multiplier).collect();
    assert_eq!((world.units.len(), world.teams[0].upgrades.len(), multipliers), (1, 0, vec![3.0]));
    let station = unit(&mut world, &database, "Station", 1, [1000.0, 0.0, 0.2]);
    world.team_mut(0).unwrap().station = Some(2);
    assert!(world.apply_upgrade(&database, 1, &raise, Some(yard_id)));
    let main = world.unit(3).unwrap();
    let next = kind(&database, "Station_2");
    assert_eq!(
        (world.units[station].dead, world.teams[0].station, main.kind, main.health),
        (true, Some(3), next, 2000.0)
    );
    let ally = unit(&mut world, &database, "Station", 3, [2000.0, 0.0, 0.0]);
    world.upgrade_station(&database, 1, Some(4));
    let last = world.units.last().unwrap();
    assert_eq!((world.units[ally].dead, last.id, last.kind, last.player), (true, 5, next, 3));
    assert_eq!(world.teams[0].station, Some(3));
    world.upgrade_station(&database, 1, Some(3));
    assert_eq!((world.unit(3).unwrap().dead, world.units.len()), (false, 5));
}

#[test]
fn a_next_level_that_makes_no_unit_stands_where_it_is_made_and_takes_nothing() {
    // The reference fails part way, a squadron having no garrison to hand on to: Claude's call.
    let database = database();
    let mut world = world(&database, false);
    let station = unit(&mut world, &database, "Squad_Station", 1, [0.0; 3]);
    world.team_mut(0).unwrap().station = Some(1);
    world.upgrade_station(&database, 1, None);
    assert_eq!((world.units[station].dead, world.squads.len(), world.teams[0].station), (true, 1, Some(1)));
    assert!(world.events.is_empty());
}

#[test]
fn a_pad_asked_to_raise_a_company_that_makes_no_space_unit_charges_and_counts_it_and_raises_nothing() {
    // The reference throws in `raiseOnPad` here (`uc.padOf` on null), after charging and counting; the port raises
    // nothing and leaves the pad free, Claude's call. What comes before the throw is the reference's.
    let database = database();
    let company = kind(&database, "Hollow_Company");
    for script in [false, true] {
        let mut world = world(&database, false);
        let pad = unit(&mut world, &database, "Hollow_Pad", -1, [300.0, 200.0, 0.5]);
        world.units[pad].pad_owner = Some(1);
        assert_eq!(world.build_options(&database, pad, 1), [company]);
        assert_eq!(world.cant_build(&database, pad, company, None), None);
        if script {
            assert!(world.script_build(&database, pad, Some(company), true));
        } else {
            assert_eq!(world.start_build(&database, pad, company, None), None);
        }
        let credits = if script { 6000.0 } else { 5930.0 };
        assert_eq!(bought(&world, 1), (credits, vec![(company, 1.0)]));
        let unit = &world.units[pad];
        assert_eq!((unit.building.pad_child, world.units.len()), (None, 1));
        assert!(unit.building.queues.is_empty() && world.queue_holders.is_empty());
    }
}

#[test]
fn a_station_an_upgrade_replaced_builds_asks_and_cancels_through_the_queues_the_new_one_took() {
    let database = database();
    let mut world = world(&database, true);
    let frigate = kind(&database, "Frigate");
    let old = unit(&mut world, &database, "Station", 1, [0.0; 3]);
    world.team_mut(0).unwrap().station = Some(1);
    assert_eq!(world.start_build(&database, old, frigate, None), None);
    world.upgrade_station(&database, 1, None);
    let raised = world.place_of(2).unwrap();
    assert_eq!((world.units[old].dead, world.units[raised].kind), (true, kind(&database, "Station_2")));
    for _ in 0..4 {
        assert_eq!(world.start_build(&database, old, frigate, None), None);
    }
    assert_eq!(world.cant_build(&database, old, frigate, None), Some(Unbuildable::QueueFull));
    assert_eq!(world.cant_build(&database, raised, frigate, None), Some(Unbuildable::QueueFull));
    let mut five = vec!["Frigate 3.0 3.0 1"; 5];
    assert_eq!(queues(&world, raised, &database), format!("1:Tactical_Units=[{}]", five.join("; ")));
    let held: Vec<_> = world.queues_of(old, 1).iter().map(|&(name, items)| (name.to_owned(), items.len())).collect();
    assert_eq!(held, [("1:Tactical_Units".to_owned(), 5)]);
    assert_eq!(world.queue_holders.iter().copied().collect::<Vec<_>>(), [2]);
    let counted = (world.queued_count(1, frigate, false), world.queued_pop(&database, 1));
    assert_eq!((counted, world.player(1).unwrap().credits), ((5, 10.0), 3500.0));
    world.cancel_build(&database, old, "1:Tactical_Units", 1);
    five.pop();
    assert_eq!(queues(&world, raised, &database), format!("1:Tactical_Units=[{}]", five.join("; ")));
    assert_eq!(bought(&world, 1), (4000.0, vec![(frigate, 4.0)]));
    turns(&mut world, &database, 1, 2.0);
    five[0] = "Frigate 3.0 1.0 1";
    assert_eq!(queues(&world, raised, &database), format!("1:Tactical_Units=[{}]", five.join("; ")));
}
