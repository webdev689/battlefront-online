//! A unit's scan, on a database built here; every value expected is the reference's own `World`'s `scan` and
//! `holdScan`, with the lists `scanjobs.js`'s `ScanAhead` gathers as `updateBegin` runs, on the same units.

use xml::Database;

use crate::unit_grid::{database_with, priority_sets, ship, world};
use space::{Order, OrderKind, World};

/// Both teams' bits.
const SEEN: i32 = 3;

/// A Rebel ship the Empire sees, at a point on the plane.
fn enemy(world: &mut World, database: &Database, x: f64, y: f64) -> usize {
    let place = ship(world, database, 2, [x, y, 0.0]);
    world.units[place].seen_by = SEEN;
    place
}

/// A ship of a player with weapons reaching 500, due to scan.
fn armed(world: &mut World, database: &Database, player: i32, x: f64) -> usize {
    let place = ship(world, database, player, [x, 0.0, 0.0]);
    let unit = &mut world.units[place];
    (unit.has_weapons, unit.max_range, unit.scan_timer, unit.seen_by) = (true, 500.0, 0.1, SEEN);
    place
}

fn ids(world: &World, places: &[usize]) -> Vec<u32> {
    places.iter().map(|&place| world.units[place].id).collect()
}

/// An order to attack a unit, by number.
fn attack(target: u32) -> Order {
    Order { target: Some(target), ..Order::of(OrderKind::Attack) }
}

#[test]
fn the_step_gathers_for_each_unit_due_to_scan_the_enemies_its_team_sees_within_reach_and_250() {
    let database = database_with("");
    let mut world = world(&database);
    let scanner = armed(&mut world, &database, 1, 0.0);
    let not_due = armed(&mut world, &database, 1, 0.0);
    world.units[not_due].scan_timer = 0.2;
    let neutral = armed(&mut world, &database, -1, 0.0);
    let edge = enemy(&mut world, &database, 750.0, 0.0);
    let _beyond = enemy(&mut world, &database, 750.000_1, 0.0);
    let unseen = enemy(&mut world, &database, 100.0, 0.0);
    world.units[unseen].seen_by = 2;
    let untargetable = enemy(&mut world, &database, 100.0, 0.0);
    world.units[untargetable].targetable_unit = false;
    // Gathered though in limbo and closed to fire: the scan does not test those again.
    let limbo = enemy(&mut world, &database, -100.0, 0.0);
    let closed = enemy(&mut world, &database, 0.0, 100.0);
    (world.units[limbo].limbo, world.units[closed].no_opportunity) = (true, true);
    let _ally = armed(&mut world, &database, 3, 10.0);
    world.begin_turns(&database, 0.1);
    assert_eq!(world.scan_ahead.take(scanner), Some(vec![edge, limbo, closed]));
    assert_eq!(world.scan_ahead.take(scanner), None);
    assert_eq!((world.scan_ahead.take(not_due), world.scan_ahead.take(neutral)), (None, None));
}

#[test]
fn a_scan_lists_the_enemies_gathered_less_the_dead_else_those_near_it_then_those_made_since() {
    let database = database_with("");
    let mut world = world(&database);
    let scanner = armed(&mut world, &database, 1, 0.0);
    let inside = enemy(&mut world, &database, 100.0, 0.0);
    let edge = enemy(&mut world, &database, 750.0, 0.0);
    let limbo = enemy(&mut world, &database, -100.0, 0.0);
    let closed = enemy(&mut world, &database, 0.0, 100.0);
    (world.units[limbo].limbo, world.units[closed].no_opportunity) = (true, true);
    world.begin_turns(&database, 0.1);
    let made = enemy(&mut world, &database, 0.0, -100.0);
    world.units[inside].dead = true;
    world.scan(&database, scanner);
    assert_eq!(world.units[scanner].enemies, ids(&world, &[edge, limbo, closed, made]));
    // Nothing gathered: those near it in the battle and open to fire.
    world.units[inside].dead = false;
    world.scan(&database, scanner);
    assert_eq!(world.units[scanner].enemies, ids(&world, &[inside, edge, made]));
    // Nothing filed: every unit it may list.
    world.unit_grid = None;
    world.units[edge].x = 750.000_1;
    world.scan(&database, scanner);
    assert_eq!(world.units[scanner].enemies, ids(&world, &[inside, made]));
}

#[test]
fn a_unit_targets_what_it_is_ordered_to_attack_where_that_lives_and_is_no_friend() {
    let database = database_with("");
    let mut world = world(&database);
    let scanner = armed(&mut world, &database, 1, 0.0);
    let near = enemy(&mut world, &database, 300.0, 0.0);
    let far = enemy(&mut world, &database, 5000.0, 0.0);
    let friend = armed(&mut world, &database, 3, 100.0);
    let dead = enemy(&mut world, &database, 200.0, 0.0);
    world.units[dead].dead = true;
    world.file_units();
    let order = |world: &mut World, place: usize| world.units[scanner].order = attack(world.units[place].id);
    let target = |world: &mut World| {
        world.scan(&database, scanner);
        world.units[scanner].target.and_then(|id| world.place_of(id))
    };
    order(&mut world, far);
    assert_eq!(target(&mut world), Some(far));
    // Else it picks: a friend or the dead ordered.
    for ordered in [friend, dead] {
        (world.units[scanner].target, world.units[scanner].pick_at) = (None, None);
        order(&mut world, ordered);
        assert_eq!(target(&mut world), Some(near));
    }
    world.units[scanner].no_opportunity = true;
    assert_eq!(target(&mut world), None);
    order(&mut world, far);
    assert_eq!(target(&mut world), Some(far));
    // A team held calm lists none and targets only what it is ordered to.
    world.calm_teams = vec![0];
    world.units[scanner].no_opportunity = false;
    assert_eq!((target(&mut world), world.units[scanner].enemies.len()), (Some(far), 0));
    for ordered in [friend, dead] {
        order(&mut world, ordered);
        assert_eq!(target(&mut world), None);
    }
    world.units[scanner].order = Order::default();
    assert_eq!(target(&mut world), None);
    // The neutral side's units are no friends of each other.
    let neutral = armed(&mut world, &database, -1, 0.0);
    let other = ship(&mut world, &database, -1, [9000.0, 0.0, 0.0]);
    world.units[neutral].order = attack(world.units[other].id);
    world.scan(&database, neutral);
    assert_eq!(world.units[neutral].target, Some(world.units[other].id));
}

#[test]
fn a_unit_picks_from_those_within_its_reach_to_their_edge_and_waits_to_pick_again() {
    let database = database_with("");
    let mut world = world(&database);
    world.time = 4.0;
    let scanner = armed(&mut world, &database, 1, 0.0);
    // Its reach is 500, and their hit radius 20.
    let edge = enemy(&mut world, &database, 520.0, 0.0);
    let _beyond = enemy(&mut world, &database, 520.000_1, 0.0);
    world.file_units();
    world.scan(&database, scanner);
    assert_eq!(world.units[scanner].target, Some(world.units[edge].id));
    let pick_at = world.units[scanner].pick_at.unwrap();
    assert!((5.0..5.5).contains(&pick_at));
}

/// Picks afresh: no target held, and free to pick.
fn pick(world: &mut World, database: &Database, scanner: usize) -> Option<usize> {
    (world.units[scanner].target, world.units[scanner].pick_at) = (None, None);
    world.scan(database, scanner);
    world.units[scanner].target.and_then(|id| world.place_of(id))
}

#[test]
fn a_unit_picks_the_low_on_health_first_then_the_nearer_of_equals_the_first() {
    let database = database_with("");
    let mut world = world(&database);
    let scanner = armed(&mut world, &database, 1, 0.0);
    let right = enemy(&mut world, &database, 300.0, 0.0);
    let left = enemy(&mut world, &database, -300.0, 0.0);
    let low = enemy(&mut world, &database, 450.0, 0.0);
    world.file_units();
    assert_eq!(world.units[low].max_health, 100.0);
    // Low at a third of its health and less.
    for (health, picked) in [(33.0, low), (31.0, low), (34.0, right)] {
        world.units[low].health = health;
        assert_eq!(pick(&mut world, &database, scanner), Some(picked));
    }
    let lower = database_with("<Health_Low_Percent_Threshold>0.5</Health_Low_Percent_Threshold>");
    world.units[low].health = 50.0;
    assert_eq!(pick(&mut world, &lower, scanner), Some(low));
    world.units[right].x = 299.0;
    assert_eq!(pick(&mut world, &database, scanner), Some(right));
    world.units[left].x = -299.0;
    assert_eq!(pick(&mut world, &database, scanner), Some(right));
}

#[test]
fn a_unit_drops_its_target_once_its_team_no_longer_sees_it_or_it_is_no_target() {
    let database = database_with("");
    let mut world = world(&database);
    let scanner = armed(&mut world, &database, 1, 0.0);
    let held = enemy(&mut world, &database, 100.0, 0.0);
    let other = enemy(&mut world, &database, 300.0, 0.0);
    world.file_units();
    assert_eq!(pick(&mut world, &database, scanner), Some(held));
    world.scan(&database, scanner);
    assert_eq!(world.units[scanner].target, Some(world.units[held].id));
    world.units[held].seen_by = 2;
    world.units[scanner].pick_at = None;
    world.scan(&database, scanner);
    assert_eq!(world.units[scanner].target, Some(world.units[other].id));
    world.units[held].seen_by = SEEN;
    world.units[scanner].target = Some(world.units[held].id);
    world.units[held].targetable_unit = false;
    world.units[scanner].pick_at = None;
    world.scan(&database, scanner);
    assert_eq!(world.units[scanner].target, Some(world.units[other].id));
}

#[test]
fn the_damage_a_unit_takes_fades_by_e_every_two_seconds_and_its_hull_or_hardpoints_carry_its_health() {
    let database = database_with("");
    let mut world = world(&database);
    world.time = 5.0;
    let hit = enemy(&mut world, &database, 0.0, 0.0);
    (world.units[hit].loss_rate, world.units[hit].loss_at) = (100.0, 1.0);
    assert_eq!(world.damage_rate(&world.units[hit]), 100.0 * libm::exp(-2.0));
    world.units[hit].loss_rate = f64::NAN;
    assert_eq!(world.damage_rate(&world.units[hit]), 0.0);
    assert_eq!(world.units[hit].to_kill(), 100.0);
    let id = world.spawn(&database, &database.object_type("Hulk").unwrap(), 2, [0.0; 3]).unwrap();
    let place = world.place_of(id).unwrap();
    let hulk = &mut world.units[place];
    let healths: Vec<f64> = hulk.hardpoints.iter().map(|hardpoint| hardpoint.health).collect();
    assert_eq!((healths, hulk.to_kill()), (vec![50.0, 70.0], 50.0));
    hulk.hardpoints[0].health = 0.0;
    assert_eq!(hulk.to_kill(), 0.0);
}

#[test]
fn a_unit_ranks_its_target_among_the_others_once_free_to_pick_again() {
    let database = database_with("");
    let mut world = world(&database);
    world.priority_sets = priority_sets();
    let id = world.spawn(&database, &database.object_type("Hunter").unwrap(), 1, [0.0; 3]).unwrap();
    let hunter = world.place_of(id).unwrap();
    (world.units[hunter].has_weapons, world.units[hunter].max_range) = (true, 500.0);
    let held = enemy(&mut world, &database, 100.0, 0.0);
    let id = world.spawn(&database, &database.object_type("Hulk").unwrap(), 2, [300.0, 0.0, 0.0]).unwrap();
    let hulk = world.place_of(id).unwrap();
    world.units[hulk].seen_by = SEEN;
    world.file_units();
    world.units[hunter].target = Some(world.units[held].id);
    world.scan(&database, hunter);
    assert_eq!(world.units[hunter].target, Some(world.units[hulk].id));
    // Not until it may pick again.
    world.units[hunter].target = Some(world.units[held].id);
    world.scan(&database, hunter);
    assert_eq!(world.units[hunter].target, Some(world.units[held].id));
}
