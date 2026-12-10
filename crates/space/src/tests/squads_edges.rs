//! The edges of squadrons and what units keep, on the squadron tests' database: a loss making a unit wait only where
//! the kinds before it were full and the lost one was, the rings a ship is set down on and launched to, a fighter
//! launched at its unit and sent out held within the map, the order a company makes its units in, abilities switched
//! off for a squadron's type, aimed at its first fighter, held while a super laser fires or skipped by a fighter
//! recharging, a lure passing over squadrons that move, a friend's squadron attacked with its first fighter dead, and
//! a guard held to twice a moving squadron's speed. Every value expected is the reference's own, on the same units.

use super::moving::{moving_to, steps, unit, world};
use super::squads::{database, kept, kept_of, launch_step, spawn};
use crate::{AbilityTarget, Order, OrderKind, Refusal, World};

/// A kept unit of a type, its want, those left, those launched and those launched still alive.
type Kept = (String, f64, f64, f64, Vec<u32>);

/// A unit that keeps ships: where it set them down; then, once it lost them all, its wait, and what it keeps, its
/// wait and the units after it launched again, with a blocker set down first where given.
fn relaunched(name: &str, heading: f64, blocker: Option<[f64; 3]>) -> (World, usize, f64) {
    let database = database();
    let mut world = world(&database);
    let keeper = spawn(&mut world, &database, name, 1, [0.0, 0.0, heading]);
    let keeper = world.place_of(keeper).unwrap();
    launch_step(&mut world, &database, keeper, 0.01);
    for lost in world.units[keeper].garrison[0].live.clone() {
        world.kill(&database, lost, None);
    }
    launch_step(&mut world, &database, keeper, 0.01);
    let waited = world.units[keeper].spawn_timer;
    if let Some(at) = blocker {
        spawn(&mut world, &database, "Frigate", 2, at);
    }
    world.units[keeper].spawn_timer = 0.0;
    launch_step(&mut world, &database, keeper, 0.01);
    (world, keeper, waited)
}

fn placed(world: &World, id: u32) -> (f64, f64, f64) {
    let unit = world.unit(id).unwrap();
    (unit.x, unit.y, unit.heading)
}

fn kept_now(world: &World, place: usize) -> Vec<Kept> {
    kept(world, &database(), place)
}

#[test]
fn a_loss_makes_a_unit_wait_only_where_the_kinds_before_it_were_full_and_the_lost_one_was() {
    let database = database();
    let mut world = world(&database);
    let keeper = spawn(&mut world, &database, "Keeper", 1, [0.0; 3]);
    let keeper = world.place_of(keeper).unwrap();
    launch_step(&mut world, &database, keeper, 0.01);
    let placed: Vec<_> = world.units.iter().map(|unit| (unit.id, unit.x, unit.y)).collect();
    assert_eq!(placed, [(1, 0.0, 0.0), (2, 0.0, 0.0), (3, 0.0, 0.0), (4, 0.0, 0.0), (5, 0.0, 0.0)]);
    let full = [kept_of("Pod_A", 2.0, 0.0, 2.0, &[2, 3]), kept_of("Pod_B", 1.0, 0.0, 1.0, &[4])];
    assert_eq!(kept(&world, &database, keeper)[..2], full);
    assert_eq!(world.units[keeper].spawn_timer, 0.0625);
    let mut timers = Vec::new();
    // The first of two lost, then the last kind's one after a kind not full, then the second of two.
    for (pod, reset) in [(2, false), (5, true), (3, true)] {
        if reset {
            world.units[keeper].spawn_timer = 0.0;
        }
        world.kill(&database, pod, None);
        launch_step(&mut world, &database, keeper, 0.01);
        timers.push(world.units[keeper].spawn_timer);
    }
    assert_eq!(timers, [4.0, 0.0, 0.0]);
    let left = [
        kept_of("Pod_A", 2.0, 0.0, 2.0, &[]),
        kept_of("Pod_B", 1.0, 0.0, 1.0, &[4]),
        kept_of("Pod_C", 1.0, 0.0, 1.0, &[]),
    ];
    assert_eq!(kept(&world, &database, keeper), left);
}

#[test]
fn a_ship_too_big_for_near_rings_is_set_down_on_a_far_one_and_launched_on_its_bay_s_last() {
    let (world, yard, waited) = relaunched("Yard", 0.0, None);
    assert_eq!(world.units[yard].layer, 15);
    assert_eq!(placed(&world, 2), (1_187.939_392_393_399_9, -1_187.939_392_393_399_7, 0.0));
    assert_eq!(waited, 4.99);
    assert_eq!(
        (kept_now(&world, yard), world.units[yard].spawn_timer),
        (vec![kept_of("Huge", 1.0, -1.0, 2.0, &[3])], 5.0)
    );
    assert_eq!(placed(&world, 3), (800.0, 0.0, 0.0));
}

#[test]
fn a_unit_whose_bay_finds_no_room_for_a_ship_counts_it_launched_and_waits_its_delay() {
    let (world, yard, waited) = relaunched("Big_Yard", 0.0, None);
    assert_eq!(placed(&world, 2), (1_527.350_647_362_942_7, -1_527.350_647_362_942_5, 0.0));
    assert_eq!(waited, 2.99);
    let none_alive = vec![kept_of("Colossal", 1.0, -1.0, 2.0, &[])];
    assert_eq!((kept_now(&world, yard), world.units[yard].spawn_timer, world.units.len()), (none_alive, 3.0, 2));
}

#[test]
fn a_bay_sets_a_ship_down_ahead_where_clear_else_round_by_eighths() {
    let (world, slip, waited) = relaunched("Slip", 0.0, Some([200.0, 0.0, 0.0]));
    assert_eq!(placed(&world, 2), (84.852_813_742_385_7, -84.852_813_742_385_69, 0.0));
    assert_eq!(waited, 4.99);
    assert_eq!(kept_now(&world, slip), [kept_of("Frigate", 1.0, -1.0, 2.0, &[4])]);
    assert_eq!((world.units[slip].spawn_timer, world.units.len()), (5.0, 4));
    assert_eq!(placed(&world, 4), (141.421_356_237_309_5, 141.421_356_237_309_48, 0.0));
    let (world, dock, _) = relaunched("Dock", 0.3, None);
    assert_eq!(kept_now(&world, dock), [kept_of("Frigate", 3.0, -1.0, 4.0, &[5])]);
    assert_eq!(placed(&world, 5), (191.067_297_825_121_2, 59.104_041_332_267_91, 0.3));
}

#[test]
fn a_bay_launches_a_lone_fighter_at_its_unit_and_sends_it_out_held_within_the_map() {
    let database = database();
    let mut world = world(&database);
    let hive = spawn(&mut world, &database, "Hive", 2, [0.0, 0.0, 0.5]);
    let hive = world.place_of(hive).unwrap();
    launch_step(&mut world, &database, hive, 1.0);
    assert_eq!(kept(&world, &database, hive), [kept_of("Tie", 1.0, 0.0, 1.0, &[2])]);
    let squad = world.squad(2).unwrap();
    assert_eq!(squad.fighters, [3]);
    assert_eq!((squad.order.kind, squad.order.point), (OrderKind::Move, Some([19_900.0, 19_900.0])));
    assert_eq!(placed(&world, 3), (0.0, 0.0, 0.5));
}

#[test]
fn a_company_makes_its_hero_s_space_unit_before_the_hero() {
    let database = database();
    let mut world = world(&database);
    let last = spawn(&mut world, &database, "Company2", 1, [0.0; 3]);
    let name = |kind: usize| database.types.at(kind).unwrap().name().to_owned();
    let made: Vec<_> = world.units.iter().map(|unit| (unit.id, name(unit.kind))).collect();
    assert_eq!((last, made), (2, vec![(1, "Frigate".to_owned()), (2, "Hero2".to_owned())]));
}

#[test]
fn an_ability_a_story_switched_off_for_a_squadron_s_type_is_refused_to_the_squadron() {
    let database = database();
    let mut world = world(&database);
    let squad = spawn(&mut world, &database, "Gui_Squadron", 1, [0.0; 3]);
    assert!(world.powers.set("Empire", "Gui_Squadron", "Turbo_Gui", true));
    let refused = world.use_ability(&database, squad, "TURBO", true, None).map_err(Refusal::message);
    assert_eq!(refused, Err("Not available".to_owned()));
    world.powers.set("Empire", "Gui_Squadron", "Turbo_Gui", false);
    assert_eq!(world.use_ability(&database, squad, "TURBO", true, None), Ok(()));
    let fighters = world.squads[0].fighters.iter().map(|&id| world.unit(id).unwrap().abilities[0].active);
    assert_eq!(fighters.collect::<Vec<_>>(), [true, true]);
}

#[test]
fn an_ability_aimed_at_a_squadron_is_aimed_at_its_first_fighter_and_a_super_laser_firing_is_not_ready() {
    let database = database();
    let mut world = world(&database);
    let focuser = spawn(&mut world, &database, "Focuser", 1, [0.0; 3]);
    let squad = spawn(&mut world, &database, "Tie_Squadron", 2, [200.0, 0.0, 0.0]);
    assert_eq!((squad, placed(&world, 3), placed(&world, 4)), (2, (200.0, 0.0, 0.0), (230.0, -30.0, 0.0)));
    assert!(world.unit(5).unwrap().x.is_nan());
    let at = |id| Some(AbilityTarget::Unit(id));
    assert_eq!(world.use_ability(&database, focuser, "CONCENTRATE_FIRE", true, at(squad)), Ok(()));
    let state = |world: &World, index: usize| {
        let state = world.unit(focuser).unwrap().abilities[index];
        (state.active, state.cooldown, state.data.and_then(|data| data.target))
    };
    assert_eq!(state(&world, 0), (false, 0.0, at(3)));
    let frigate = spawn(&mut world, &database, "Frigate", 2, [250.0, 0.0, 0.0]);
    assert_eq!(world.use_ability(&database, focuser, "SUPER_LASER", true, at(frigate)), Ok(()));
    assert_eq!(world.use_ability(&database, focuser, "SUPER_LASER", true, at(frigate)), Err(Refusal::NotReady));
    assert_eq!((frigate, state(&world, 1)), (6, (true, 0.0, at(6))));
}

#[test]
fn a_fighter_recharging_sits_out_its_squadron_s_use() {
    let database = database();
    let mut world = world(&database);
    let squad = spawn(&mut world, &database, "Tie_Squadron", 1, [0.0; 3]);
    assert_eq!(world.use_ability(&database, 4, "TURBO", true, None), Ok(()));
    assert_eq!(world.use_ability(&database, 4, "TURBO", false, None), Ok(()));
    assert_eq!(world.use_ability(&database, squad, "TURBO", true, None), Ok(()));
    let states = |id| world.unit(id).unwrap().abilities.iter().map(|state| (state.active, state.cooldown)).collect();
    let states: Vec<Vec<_>> = [2, 3, 4].map(states).into();
    let on = vec![(true, 0.0), (false, 0.0)];
    assert_eq!(states, [on.clone(), on, vec![(false, 5.0), (false, 0.0)]]);
}

#[test]
fn a_lure_draws_the_enemy_squadrons_near_its_leader_but_those_moving() {
    let database = database();
    let mut world = world(&database);
    let lure = spawn(&mut world, &database, "Lure_Squadron", 1, [0.0; 3]);
    let idle = spawn(&mut world, &database, "Tie_Squadron", 2, [300.0, 0.0, 0.0]);
    let moving = spawn(&mut world, &database, "Tie_Squadron", 2, [0.0, 300.0, 0.0]);
    world.set_squad_order(2, moving_to(0.0, 5000.0), false);
    assert_eq!((lure, world.squads[0].fighters.as_slice(), idle, moving), (1, &[2][..], 3, 7));
    assert_eq!(world.use_ability(&database, lure, "LURE", true, None), Ok(()));
    let leader = world.place_of(2).unwrap();
    world.tick_abilities(&database, leader, 1.0);
    assert_eq!((world.squads[1].target, world.squads[2].target), (Some(1), None));
}

#[test]
fn a_friend_s_squadron_ordered_attacked_is_no_target_though_its_first_fighter_is_dead_and_the_attack_holds() {
    let database = database();
    let mut world = world(&database);
    let ship = unit(&mut world, &database, "Frigate", 1, [0.0; 3]);
    let squad = spawn(&mut world, &database, "Tie_Squadron", 3, [300.0, 0.0, 0.0]);
    let first = world.place_of(3).unwrap();
    world.units[first].dead = true;
    world.set_order(ship, Order { target: Some(squad), ..Order::of(OrderKind::Attack) }, false);
    world.scan(&database, ship);
    assert_eq!(world.units[ship].target, None);
    world.calm_teams.push(0);
    world.scan(&database, ship);
    assert_eq!(world.units[ship].target, None);
    steps(&mut world, &database, ship, 1);
    assert_eq!((world.units[ship].order.kind, world.units[ship].order.target), (OrderKind::Attack, Some(2)));
}

#[test]
fn a_guard_following_a_moving_squadron_goes_no_faster_than_twice_its_speed() {
    let database = database();
    let mut world = world(&database);
    let guard = unit(&mut world, &database, "Guard_Ship", 1, [0.0; 3]);
    let squad = spawn(&mut world, &database, "Tie_Squadron", 1, [100.0, 0.0, 0.0]);
    world.set_squad_order(0, moving_to(3000.0, 0.0), false);
    world.set_order(guard, Order { target: Some(squad), ..Order::of(OrderKind::Guard) }, false);
    steps(&mut world, &database, guard, 3);
    let unit = &world.units[guard];
    assert_eq!((world.squads[0].speed, unit.guard_follow, unit.cruise), (90.0, Some(2), 180.0));
    assert_eq!([unit.x, unit.y, unit.heading, unit.speed, unit.roll], [45.0, 0.0, 0.0, 180.0, 0.0]);
}
