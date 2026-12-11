//! Reinforcements called in, on the arrival tests' database: what keeps one out (the battle's bounds, sight, enemies
//! and what stands in the lane it comes in along), the way it faces, the population room and the call-in itself.
//! Every value expected is the reference's own: its `World`'s `cantReinforce`, `startFacing`, `popRoom`,
//! `deployReinforcement` and `carryOnArrival` on the same units.

use std::f64::consts::{FRAC_PI_2, PI};

use xml::Database;

use crate::arrivals::{database, database_with, jumping, unit, world as new_world};
use space::{Barred, Event, Jump, Reveal, Vulnerable, World};

/// Why player 1 cannot bring a type in at a point, facing a way or, where none, as their reinforcements face.
fn why(world: &World, database: &Database, at: [f64; 2], name: Option<&str>, heading: Option<f64>) -> Option<Barred> {
    let kind = name.map(|name| database.object_type(name).unwrap());
    world.cant_reinforce(database, 1, at, kind.as_ref(), heading)
}

fn frigate(world: &World, database: &Database, at: [f64; 2]) -> Option<Barred> {
    why(world, database, at, Some("Frigate"), None)
}

fn fogged(database: &Database) -> World {
    let mut world = new_world(database);
    world.fog = true;
    world
}

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap().place()
}

#[test]
fn a_call_in_must_be_within_the_battle_and_seen_by_the_side_its_units_jumping_in_or_a_place_shown_to_it() {
    let database = database();
    let mut world = fogged(&database);
    assert_eq!(frigate(&world, &database, [0.0; 2]), Some(Barred::NotSeen));
    assert_eq!(frigate(&world, &database, [20_001.0, 0.0]), Some(Barred::OutsideTheBattle));
    assert_eq!(frigate(&world, &database, [0.0, -20_001.0]), Some(Barred::OutsideTheBattle));
    assert_eq!(frigate(&world, &database, [20_000.0, 0.0]), Some(Barred::NotSeen));
    unit(&mut world, &database, "Frigate", 1, [600.0, 0.0, 0.0]);
    assert_eq!(frigate(&world, &database, [0.0; 2]), None);
    assert_eq!(frigate(&world, &database, [-0.001, 0.0]), Some(Barred::NotSeen));
    let mut world = fogged(&database);
    unit(&mut world, &database, "Frigate", 3, [0.0, -600.0, 0.0]);
    assert_eq!(frigate(&world, &database, [0.0; 2]), None);
    let mut world = fogged(&database);
    let ally = jumping(&mut world, &database, "Frigate", 3, [0.0; 3]);
    let ally = world.place_of(ally).unwrap();
    world.hold_hyperspace = true;
    (world.units[ally].x, world.units[ally].y) = (500.0, 0.0);
    assert_eq!(frigate(&world, &database, [0.0; 2]), None);
    assert_eq!(frigate(&world, &database, [-101.0, 0.0]), Some(Barred::NotSeen));
    world.units[ally].x = 5000.0;
    world.reveals.push(Reveal { team: 0, x: 0.0, y: 400.0, reach: 500.0, until: 99.0 });
    assert_eq!(frigate(&world, &database, [0.0; 2]), None);
    assert_eq!(frigate(&world, &database, [0.0, -100.0]), Some(Barred::NotSeen));
    world.reveals[0].team = 1;
    assert_eq!(frigate(&world, &database, [0.0; 2]), Some(Barred::NotSeen));
}

#[test]
fn an_enemy_s_structure_or_gravity_well_keeps_a_call_in_out_within_its_prevention_radius() {
    let database = database();
    let mut world = new_world(&database);
    unit(&mut world, &database, "Platform", 2, [300.0, 0.0, 0.0]);
    assert_eq!(frigate(&world, &database, [0.0; 2]), Some(Barred::NearEnemyStructure));
    assert_eq!(frigate(&world, &database, [-200.0, 0.0]), None);
    assert_eq!(frigate(&world, &database, [-200.001, 0.0]), None);
    let kind = database.object_type("Frigate").unwrap();
    assert_eq!(world.cant_reinforce(&database, 2, [0.0; 2], Some(&kind), None), None);
    let mut world = new_world(&database);
    unit(&mut world, &database, "Well", 2, [0.0, 600.0, 0.0]);
    assert_eq!(frigate(&world, &database, [0.0; 2]), Some(Barred::GravityWell));
    assert_eq!(frigate(&world, &database, [0.0, -100.5]), None);
    assert_eq!(why(&world, &database, [0.0; 2], None, None), Some(Barred::GravityWell));
    let mut world = new_world(&database);
    unit(&mut world, &database, "Platform", 3, [300.0, 0.0, 0.0]);
    assert_eq!(frigate(&world, &database, [0.0; 2]), None);
    unit(&mut world, &database, "Platform", -1, [0.0, 300.0, 0.0]);
    assert_eq!(frigate(&world, &database, [0.0; 2]), Some(Barred::NearEnemyStructure));
}

#[test]
fn what_stands_in_the_lane_a_type_arrives_along_keeps_it_out_on_its_layers_and_the_static_one() {
    let database = database();
    let way = Some(Barred::InTheWay);
    // What stands where, heading and at what speed; then why a frigate, nothing, a corvette and a squadron can't
    // come in at the origin facing 0.
    let cases = [
        ("Storm", [-400.0, 0.0], 0.0, 0.0, [Some(Barred::IonStorm), None, None, None]),
        ("Storm", [-400.0, 0.0], PI, 0.0, [None; 4]),
        ("Storm", [-420.0, 0.0], 0.0, 0.0, [None; 4]),
        ("Cloud", [0.0, 310.0], 0.0, 0.0, [Some(Barred::Nebula), None, None, Some(Barred::Nebula)]),
        ("Cloud", [0.0, 330.0], 0.0, 0.0, [None, None, None, Some(Barred::Nebula)]),
        ("Rocks", [100.0, 50.0], 0.0, 0.0, [Some(Barred::AsteroidField), None, None, Some(Barred::AsteroidField)]),
        ("Rocks", [100.0, 70.0], 0.0, 0.0, [Some(Barred::AsteroidField), None, None, None]),
        ("Frigate", [-100.0, 70.0], FRAC_PI_2, 0.0, [way, None, None, None]),
        ("Frigate", [-100.0, 90.0], FRAC_PI_2, 0.0, [None; 4]),
        ("Frigate", [-100.0, 90.0], -FRAC_PI_2, 3.0, [way, None, None, None]),
        ("Frigate", [-100.0, 90.0], -FRAC_PI_2, 0.5, [None; 4]),
        ("Corvette", [-100.0, 25.0], 0.0, 0.0, [None, None, way, None]),
        ("Corvette", [-100.0, 35.0], 0.0, 0.0, [None; 4]),
        ("Platform", [0.0, 110.0], 0.0, 0.0, [None, None, None, way]),
    ];
    for (name, [x, y], heading, speed, expected) in cases {
        let mut world = new_world(&database);
        let at = unit(&mut world, &database, name, 1, [x, y, heading]);
        world.units[at].speed = speed;
        let barred = [Some("Frigate"), None, Some("Corvette"), Some("Wing_Squadron")]
            .map(|arriving| why(&world, &database, [0.0; 2], arriving, None));
        assert_eq!((name, x, y, speed, barred), (name, x, y, speed, expected));
    }
    let mut world = new_world(&database);
    unit(&mut world, &database, "Platform", 1, [0.0, 120.0, 0.0]);
    assert_eq!(why(&world, &database, [0.0; 2], Some("Wing_Squadron"), Some(0.0)), None);
}

#[test]
fn the_lane_reaches_the_collision_check_distance_behind() {
    let database = database_with(
        "<Space_Reinforcement_Collision_Check_Distance>50</Space_Reinforcement_Collision_Check_Distance>",
    );
    let mut world = new_world(&database);
    let storm = unit(&mut world, &database, "Storm", -1, [-400.0, 0.0, 0.0]);
    assert_eq!(why(&world, &database, [0.0; 2], Some("Frigate"), Some(0.0)), None);
    world.units[storm].x = -250.0;
    assert_eq!(why(&world, &database, [0.0; 2], Some("Frigate"), Some(0.0)), Some(Barred::IonStorm));
}

#[test]
fn reinforcements_face_as_the_side_s_first_spawn_point_where_it_has_a_way() {
    let database = database();
    for (points, facing, barred) in [
        (vec![], 0.0, None),
        (vec![[0.0, 0.0, FRAC_PI_2], [0.0, 0.0, 0.0]], FRAC_PI_2, Some(Barred::AsteroidField)),
        (vec![[0.0, 0.0, f64::NAN]], 0.0, None),
    ] {
        let mut world = new_world(&database);
        world.team_mut(0).unwrap().spawn_points.extend(points);
        unit(&mut world, &database, "Rocks", -1, [0.0, -300.0, 0.0]);
        assert_eq!((world.start_facing(1), frigate(&world, &database, [0.0; 2])), (facing, barred));
        assert_eq!(why(&world, &database, [0.0; 2], Some("Frigate"), Some(0.0)), None);
    }
}

#[test]
fn a_waiting_reinforcement_comes_in_jumping_where_there_is_room_for_it_and_takes_what_its_company_left() {
    let database = database();
    let mut world = new_world(&database);
    unit(&mut world, &database, "Frigate", 1, [5000.0, 0.0, 0.0]);
    let (frigate, corvette) = (kind(&database, "Frigate"), kind(&database, "Corvette"));
    world.player_mut(1).unwrap().reinforcements.extend([frigate, corvette]);
    let owner = world.player(1).unwrap();
    assert_eq!((owner.pop, owner.pop_cap, world.pop_room(&database, 1)), (2.0, 4.0, 5.4));
    world.campaign = true;
    assert_eq!(world.pop_room(&database, 1), 2.0);
    world.campaign = false;
    let squadron = kind(&database, "Wing_Squadron");
    assert_eq!(world.deploy_reinforcement(&database, 1, squadron, [0.0; 2], Some(0.0)), Err(Barred::NotAvailable));
    let outside = world.deploy_reinforcement(&database, 1, frigate, [30_000.0, 0.0], Some(0.0));
    assert_eq!((outside, world.player(1).unwrap().reinforcements.len()), (Err(Barred::OutsideTheBattle), 2));
    world.carry_on_arrival(1, frigate, frigate);
    assert!(world.carried.is_empty());
    world.events.clear();
    assert_eq!(world.deploy_reinforcement(&database, 1, frigate, [100.0, 200.0], Some(1.0)), Ok(Some(2)));
    assert_eq!(world.player(1).unwrap().reinforcements, vec![corvette]);
    assert_eq!(
        world.events,
        vec![Event::Built { player: 1, kind: frigate, unit: Some(2), unit_kind: Some(frigate), replaced: None }]
    );
    let made = world.unit(2).unwrap();
    let jump = Some(Jump { frame: 0.0, to: [100.0, 200.0], heading: 1.0, shown: false });
    assert_eq!((made.hyper, made.vulnerable), (jump, Some(Vulnerable { until: 15.0, factor: -3.0 })));
    assert_eq!([made.x, made.y], [-5_737.296_039_822_043, -8_891.049_943_516_32]);
    assert_eq!((world.player(1).unwrap().pop, world.pop_room(&database, 1)), (5.4, 0.0));
    unit(&mut world, &database, "Frigate", 1, [5000.0, 500.0, 0.0]);
    assert_eq!((world.player(1).unwrap().pop, world.pop_room(&database, 1)), (7.4, -2.0));
    let full = world.deploy_reinforcement(&database, 1, corvette, [0.0; 2], Some(f64::NAN));
    assert_eq!((full, world.units.len()), (Err(Barred::PopulationCap), 3));
}

#[test]
fn a_reinforcement_needs_its_population_rounded_and_faces_the_way_given_or_none() {
    let database = database();
    let mut world = new_world(&database);
    for at in 0..3 {
        unit(&mut world, &database, "Frigate", 1, [5000.0, f64::from(at) * 300.0, 0.0]);
    }
    let (frigate, corvette) = (kind(&database, "Frigate"), kind(&database, "Corvette"));
    world.player_mut(1).unwrap().reinforcements.push(frigate);
    let full = world.deploy_reinforcement(&database, 1, frigate, [0.0; 2], Some(0.0));
    assert_eq!((world.pop_room(&database, 1), full), (0.0, Err(Barred::PopulationCap)));
    world.player_mut(1).unwrap().reinforcements.push(corvette);
    assert_eq!(world.pop_room(&database, 1), 1.4);
    let made = world.deploy_reinforcement(&database, 1, corvette, [0.0; 2], None).unwrap().unwrap();
    let made = world.unit(made).unwrap();
    let jump = Some(Jump { frame: 0.0, to: [0.0; 2], heading: 0.0, shown: false });
    assert_eq!((made.heading, made.hyper), (0.0, jump));
    let mut world = new_world(&database);
    world.player_mut(1).unwrap().reinforcements.push(corvette);
    let made = world.deploy_reinforcement(&database, 1, corvette, [10.0, 20.0], Some(f64::NAN)).unwrap().unwrap();
    let made = world.unit(made).unwrap();
    let jump = made.hyper.unwrap();
    assert!(made.heading.is_nan() && jump.heading.is_nan() && made.x.is_nan() && made.y.is_nan());
    assert_eq!((jump.frame, jump.to, jump.shown), (0.0, [10.0, 20.0], false));
}

#[test]
fn a_lane_is_kept_by_the_layers_named_the_offsets_and_headings_and_how_far_a_mover_goes() {
    let database = database();
    let arriving = ["Frigate", "Capital", "Gunboat", "Wing_Squadron", "Long_Squadron", "Layered_Squadron"];
    let (w, n, i) = (Some(Barred::InTheWay), None, Some(Barred::IonStorm));
    // What stands where, heading and at what speed; then why each arriving type can't come in at the origin
    // facing 0. The last four cases reach the lane's segment test at each of its ends.
    let cases = [
        ("Super", [-100.0, 0.0], 0.0, 0.0, [n; 6]),
        ("Capital", [-100.0, 0.0], 0.0, 0.0, [n, w, n, n, n, n]),
        ("Frigate", [-100.0, 200.0], -FRAC_PI_2, 31.4, [w, n, n, n, n, n]),
        ("Frigate", [-100.0, 50.0], FRAC_PI_2, 0.0, [w, n, w, n, n, w]),
        ("Drift", [-100.0, -80.0], 0.0, 0.0, [w; 6]),
        ("Drift", [120.0, 0.0], FRAC_PI_2, 0.0, [w; 6]),
        ("Rocks", [142.0, 0.0], 0.0, 0.0, [n, n, n, n, Some(Barred::AsteroidField), n]),
        ("Gunboat", [-100.0, 30.0], 0.0, 0.0, [w, n, n, w, n, n]),
        ("Frigate", [-100.0, 30.0], 0.0, 0.0, [w, n, w, n, n, w]),
        ("Storm", [-400.0, 0.0], f64::NAN, 0.0, [i, i, n, n, i, n]),
        ("Platform", [200.0, 0.0], PI, 30.0, [n; 6]),
        ("Frigate", [-100.0, 81.0], -FRAC_PI_2, 0.5, [n; 6]),
        ("Frigate", [-100.0, 80.0], 0.0, 0.0, [n; 6]),
        ("Frigate", [200.0, -50.0], FRAC_PI_2, 30.0, [n; 6]),
        ("Frigate", [0.0, 100.0], FRAC_PI_2, 30.0, [n; 6]),
        ("Frigate", [0.0, 70.0], FRAC_PI_2, 30.0, [w, n, n, n, n, n]),
        ("Frigate", [0.0, 200.0], -FRAC_PI_2, 30.0, [n; 6]),
    ];
    for (name, [x, y], heading, speed, expected) in cases {
        let mut world = new_world(&database);
        let at = unit(&mut world, &database, name, 1, [x, y, heading]);
        world.units[at].speed = speed;
        let barred = arriving.map(|arriving| why(&world, &database, [0.0; 2], Some(arriving), Some(0.0)));
        assert_eq!((name, x, y, speed, barred), (name, x, y, speed, expected));
    }
}

#[test]
fn a_lane_with_no_collision_check_distance_is_a_point_where_its_type_reaches_no_further_ahead() {
    let database =
        database_with("<Space_Reinforcement_Collision_Check_Distance>0</Space_Reinforcement_Collision_Check_Distance>");
    let rocks = Some(Barred::AsteroidField);
    for (name, x, speed, expected) in
        [("Rocks", 50.0, 0.0, [rocks; 2]), ("Gunboat", 300.0, 30.0, [None; 2]), ("Rocks", 120.0, 0.0, [None, rocks])]
    {
        let mut world = new_world(&database);
        let at = unit(&mut world, &database, name, 1, [x, 0.0, 0.0]);
        world.units[at].speed = speed;
        let barred =
            ["Wing_Squadron", "Frigate"].map(|arriving| why(&world, &database, [0.0; 2], Some(arriving), Some(0.0)));
        assert_eq!((name, x, barred), (name, x, expected));
    }
}

#[test]
fn an_enemy_keeps_out_only_within_its_prevention_radius_and_while_it_lives() {
    let database = database();
    let mut world = new_world(&database);
    let enemy = unit(&mut world, &database, "Platform", 2, [500.0, 0.0, 0.0]);
    assert!(!world.inside_prevention(&database, 1, [0.0; 2]));
    assert!(world.inside_prevention(&database, 1, [0.001, 0.0]));
    world.units[enemy].dead = true;
    assert!(!world.inside_prevention(&database, 1, [0.001, 0.0]));
    assert_eq!(why(&world, &database, [0.001, 0.0], Some("Frigate"), Some(0.0)), None);
}

#[test]
fn reinforcements_face_0_where_the_first_spawn_point_heads_no_finite_way_and_the_least_corner_is_in_the_battle() {
    let database = database();
    let mut world = new_world(&database);
    world.team_mut(0).unwrap().spawn_points.push([0.0, 0.0, f64::INFINITY]);
    assert_eq!(world.start_facing(1), 0.0);
    let world = fogged(&database);
    assert_eq!(frigate(&world, &database, [-20_000.0, 0.0]), Some(Barred::NotSeen));
    assert_eq!(frigate(&world, &database, [0.0, -20_000.0]), Some(Barred::NotSeen));
    assert_eq!(frigate(&world, &database, [-20_000.001, 0.0]), Some(Barred::OutsideTheBattle));
}

#[test]
fn what_a_company_left_is_carried_in_by_the_first_of_its_type_alone() {
    let database = database();
    let mut world = new_world(&database);
    let (frigate, company) = (kind(&database, "Frigate"), kind(&database, "Escort_Company"));
    world.player_mut(1).unwrap().reinforcements.extend([frigate, frigate]);
    world.carry_on_arrival(1, frigate, company);
    assert_eq!(world.deploy_reinforcement(&database, 1, frigate, [0.0; 2], Some(0.0)), Ok(Some(1)));
    let holders = |world: &World| {
        world
            .bonus_holders
            .iter()
            .map(|holder| (holder.kind, holder.owner, holder.host, holder.carried))
            .collect::<Vec<_>>()
    };
    assert!(world.carried.is_empty());
    assert_eq!(holders(&world), vec![(company, 1, Some(1), true)]);
    assert_eq!(world.deploy_reinforcement(&database, 1, frigate, [0.0, 2000.0], Some(0.0)), Ok(Some(2)));
    assert_eq!(holders(&world), vec![(company, 1, Some(1), true)]);
}
