//! How shots end, on the database of the flight tests: shots at points going off and leaving their survivors, bolts
//! running out of life, shots that go off at what they were aimed at, the blasts of shots that run out, and a shot
//! fired at a target where it stands. Every value expected is the reference's own, as in the flight tests.

use super::flight::{database, first, health, until_changed, world};
use super::moving::unit;

#[test]
fn a_shot_at_a_point_of_no_blast_reach_blasts_60_about_it_and_leaves_its_survivors_facing_the_way_it_flew() {
    let database = database();
    let mut world = world(&database);
    let gun = unit(&mut world, &database, "Gun", 1, [0.0; 3]);
    let near = unit(&mut world, &database, "Hulk", 2, [670.0, 0.0, 0.0]);
    let far = unit(&mut world, &database, "Hulk", 2, [690.0, 0.0, 0.0]);
    world.launch_point(&database.object_type("Bolt").unwrap(), gun, [0.0; 3], [600.0, 0.0, 0.0], 0.0);
    assert_eq!(until_changed(&mut world, &database, None, 60), (10, 0));
    assert_eq!(health(&world, &[near, far]), [90.0, 100.0]);
    let units = world.units.len();
    world.launch_point(&database.object_type("Shrapnel").unwrap(), gun, [0.0; 3], [0.0, 600.0, 0.0], 0.0);
    assert_eq!(until_changed(&mut world, &database, None, 60), (10, 0));
    // Flying straight up the map it faces as one flying a little across it would.
    let made: Vec<_> = world.units[units..]
        .iter()
        .map(|unit| {
            (database.types.at(unit.kind).unwrap().name().to_owned(), unit.player, unit.x, unit.y, unit.heading)
        })
        .collect();
    assert_eq!(made, [("Wreck".to_owned(), 1, 0.0, 540.0, 1.569_129_661_671_437_2)]);
}

#[test]
fn a_bolt_of_no_reach_ends_on_the_moment_its_life_runs_out() {
    let database = database();
    let mut world = world(&database);
    let gun = unit(&mut world, &database, "Gun", 1, [0.0; 3]);
    let ghost = unit(&mut world, &database, "Ghost", 2, [300.0, 0.0, 0.0]);
    world.units[gun].enemies = vec![world.units[ghost].id];
    assert_eq!(until_changed(&mut world, &database, Some(gun), 30), (9, 1));
    let row = world.projectiles[0].row;
    (world.shots[row].reach, world.shots[row].life) = (0.0, 0.5);
    assert_eq!(until_changed(&mut world, &database, None, 30), (4, 0));
}

#[test]
fn a_shot_of_no_category_that_says_so_goes_off_at_what_it_was_aimed_at_and_no_other() {
    let database = database();
    for (name, expected) in [("Popper_Gun", 4), ("Laser_Popper_Gun", 6), ("Popper_Bomber", 6), ("Slug_Gun", 6)] {
        let mut world = world(&database);
        let gun = unit(&mut world, &database, name, 1, [0.0; 3]);
        let ghost = unit(&mut world, &database, "Ghost", 2, [300.0, 0.0, 0.0]);
        world.units[gun].enemies = vec![world.units[ghost].id];
        assert_eq!(until_changed(&mut world, &database, Some(gun), 30), (9, 1));
        // Gone off at 300, else run out at 420.
        assert_eq!(until_changed(&mut world, &database, None, 30), (expected, 0), "{name}");
    }
}

#[test]
fn a_shot_that_runs_out_does_not_blast_where_its_blast_does_no_damage() {
    let database = database();
    let mut world = world(&database);
    let dudder = unit(&mut world, &database, "Dudder", 1, [0.0; 3]);
    let ghost = unit(&mut world, &database, "Ghost", 2, [300.0, 0.0, 0.0]);
    let near = unit(&mut world, &database, "Hulk", 2, [420.0, 100.0, 0.0]);
    world.units[dudder].enemies = vec![world.units[ghost].id];
    assert_eq!(until_changed(&mut world, &database, Some(dudder), 60), (43, 1));
    assert_eq!(until_changed(&mut world, &database, None, 60), (6, 0));
    assert_eq!((world.timers.len(), health(&world, &[near])), (0, vec![100.0]));
}

#[test]
fn a_shot_that_runs_out_blasts_with_its_shooters_bonus() {
    let database = database();
    let mut world = world(&database);
    let sheller = unit(&mut world, &database, "Sheller", 1, [0.0; 3]);
    let ghost = unit(&mut world, &database, "Ghost", 2, [300.0, 0.0, 0.0]);
    let near = unit(&mut world, &database, "Hulk", 2, [420.0, 60.0, 0.0]);
    world.units[sheller].bonus.damage = 2.0;
    world.units[sheller].enemies = vec![world.units[ghost].id];
    assert_eq!(until_changed(&mut world, &database, Some(sheller), 60), (43, 1));
    assert_eq!(until_changed(&mut world, &database, None, 60), (6, 0));
    assert_eq!(health(&world, &[near]), [20.0]);
}

#[test]
fn a_shot_at_a_target_where_it_is_fired_from_stands_still() {
    let database = database();
    let mut world = world(&database);
    let gun = unit(&mut world, &database, "Gun", 1, [0.0; 3]);
    let ghost = unit(&mut world, &database, "Ghost", 2, [0.0; 3]);
    world.units[gun].enemies = vec![world.units[ghost].id];
    assert_eq!(until_changed(&mut world, &database, Some(gun), 30), (9, 1));
    assert_eq!(first(&world), [0.0, 0.0, 0.0, 60.0, 0.1]);
}
