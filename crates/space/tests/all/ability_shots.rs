//! Abilities that fire, shoot down or are held off by shots, on the database of the blast tests: a barrage from the
//! guns that stand, laser defences by their reach in three dimensions and the kinds of shots they name, cluster bombs
//! of the count where none is named, and an ion stun holding a defence and the shields. Every value expected is the
//! reference's own, as in the blast tests.

use crate::blasts::{database, shots, turn, turns, using, world};
use crate::moving::unit;
use space::AbilityTarget;

#[test]
fn a_barrage_fires_only_from_its_units_guns_that_stand() {
    let database = database();
    let mut world = world(&database);
    let barrager = unit(&mut world, &database, "Barrager", 1, [0.0; 3]);
    unit(&mut world, &database, "Hulk", 2, [400.0, 0.0, 0.0]);
    world.units[barrager].hardpoints[1].alive = false;
    let point = Some(AbilityTarget::Point { x: 400.0, y: 0.0 });
    assert_eq!(using(&mut world, &database, barrager, "BARRAGE", point), None);
    turns(&mut world, &database, None, 10);
    let expected = [
        (
            [179.514_715_803_894_5, -13.208_588_488_063_056, 0.0],
            0.0,
            Some([429.985_842_886_969_5, -31.638_108_491_291_167, 0.0]),
        ),
        (
            [29.172_690_791_307_264, 6.996_721_517_594_977_5, 0.0],
            0.0,
            Some([407.499_230_708_922, 97.733_824_291_384_51, 0.0]),
        ),
    ];
    assert_eq!(shots(&world), expected);
}

/// Turns of an enemy firing at a laser defender, its shots lifted to a height as they are launched where one is given:
/// the turns the shots in flight numbered otherwise, and how many there were then.
fn defended(name: &str, shooter: &str, from: f64, lift: f64) -> (Vec<(usize, usize)>, f64) {
    let database = database();
    let mut world = world(&database);
    let defender = unit(&mut world, &database, name, 1, [0.0; 3]);
    let shooter = unit(&mut world, &database, shooter, 2, [from, 0.0, 0.0]);
    world.units[shooter].enemies = vec![world.units[defender].id];
    assert_eq!(using(&mut world, &database, defender, "LASER_DEFENSE", None), None);
    let mut seen = Vec::new();
    for count in 1..=40 {
        let before = world.projectiles.len();
        turn(&mut world, &database, Some(shooter));
        if world.projectiles.len() > before && lift != 0.0 {
            let row = world.projectiles[world.projectiles.len() - 1].row;
            world.shots[row].z = lift;
        }
        if world.projectiles.len() != before {
            seen.push((count, world.projectiles.len()));
        }
    }
    (seen, world.units[defender].health)
}

#[test]
fn a_laser_defence_of_no_radius_named_reaches_500_measured_in_three_dimensions_and_shoots_down_the_kinds_it_names() {
    let far = defended("Wide_Defender", "Launcher", 700.0, 0.0);
    assert_eq!(far, (vec![(4, 1), (15, 2), (18, 1), (26, 2), (30, 1), (37, 2), (40, 1)], 100.0));
    let high = defended("Defender", "Launcher", 500.0, 280.0);
    assert_eq!(high, (vec![(4, 1), (15, 2), (24, 1), (26, 2), (34, 1), (37, 2)], 100.0));
    // Naming lasers, it shoots down the ion bolts fired at it.
    let lasers = defended("Laser_Defender", "Ioner", 500.0, 0.0);
    assert_eq!(lasers, (vec![(4, 1), (8, 0), (15, 1), (20, 0), (26, 1), (30, 0), (37, 1)], 100.0));
}

#[test]
fn a_laser_defence_shoots_down_a_shot_whose_height_is_nan_as_within_its_reach() {
    let lost = defended("Defender", "Launcher", 500.0, f64::NAN);
    assert_eq!(lost, (vec![(4, 1), (8, 0), (15, 1), (20, 0), (26, 1), (30, 0), (37, 1)], 100.0));
}

#[test]
fn a_cluster_bomb_of_no_count_named_throws_twelve() {
    let database = database();
    let mut world = world(&database);
    let thrower = unit(&mut world, &database, "Thrower", 1, [0.0; 3]);
    let point = Some(AbilityTarget::Point { x: 300.0, y: 0.0 });
    assert_eq!(using(&mut world, &database, thrower, "CLUSTER_BOMB", point), None);
    turns(&mut world, &database, None, 1);
    assert_eq!((world.projectiles.len(), world.timers.len()), (12, 0));
}

#[test]
fn an_ion_stun_about_to_end_still_holds_a_defence_off() {
    let database = database();
    let mut world = world(&database);
    let stunned = unit(&mut world, &database, "Stunnable", 2, [0.0; 3]);
    world.units[stunned].ion_until = world.time + 0.5;
    assert_eq!(using(&mut world, &database, stunned, "DEFEND", None).as_deref(), Some("Disabled by an ion stun"));
}

#[test]
fn shields_do_not_recharge_under_an_ion_stun() {
    let database = database();
    let mut shields = Vec::new();
    for stun in [false, true] {
        let mut world = world(&database);
        let place = unit(&mut world, &database, "Recharging", 1, [0.0; 3]);
        world.units[place].shield = 10.0;
        if stun {
            world.units[place].ion_until = 1e9;
        }
        for _ in 0..40 {
            world.time += 0.1;
            world.update_unit(&database, place, 0.1);
        }
        shields.push(world.units[place].shield);
    }
    assert_eq!(shields, [15.0, 10.0]);
}
