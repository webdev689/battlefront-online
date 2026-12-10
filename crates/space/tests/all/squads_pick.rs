//! What a squadron picks, from the faults the comparison could not reach: whether a unit's guns bear (`canFire`),
//! the reach of its fighters and its ranges at their edges, what hurt it or what it guards, low health and the
//! stickiness of what it fires on, and the attacks it answers in a dogfight and goes back from. Every value expected
//! is the reference's own: its `World`'s `canFire`, `squadPick`, `dogEnemy`, `dogAnswer`, `autoAttack` and
//! `attackOver` on the same units.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use xml::{Database, PrioritySets};

use crate::moving::{moving_to, unit};
use crate::squads_turn::{ship, squadron};
use space::{Hurt, Order, OrderKind, World};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Gun"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Targeting_Max_Attack_Distance>300</Targeting_Max_Attack_Distance><Projectile_Types>Shot</Projectile_Types>
<Turret_Rotate_Extent_Degrees>30</Turret_Rotate_Extent_Degrees>
<Turret_Elevate_Extent_Degrees>10</Turret_Elevate_Extent_Degrees></SpaceUnit>
<SpaceUnit Name="Flat_Gun"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Projectile_Types>Shot</Projectile_Types><Turret_XY_Only>Yes</Turret_XY_Only></SpaceUnit>
<Projectile Name="Shot"/>
<SpaceUnit Name="Picky"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Targeting_Max_Attack_Distance>300</Targeting_Max_Attack_Distance><Targeting_Priority_Set>Ranks</Targeting_Priority_Set>
<Targeting_Stickiness_Time_Threshold>15</Targeting_Stickiness_Time_Threshold></SpaceUnit>
<SpaceUnit Name="Plain"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Targeting_Max_Attack_Distance>0</Targeting_Max_Attack_Distance></SpaceUnit>
<SpaceUnit Name="Forward"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Fires_Forward>Yes</Fires_Forward></SpaceUnit>
<SpaceUnit Name="Ace"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>ION_CANNON_SHOT</Type></Unit_Ability>
<Unit_Ability><Type>LUCKY_SHOT</Type></Unit_Ability></Unit_Abilities_Data></SpaceUnit>
<Squadron Name="Gun_Squadron"><Squadron_Units>Gun, Gun</Squadron_Units><Idle_Chase_Range>500</Idle_Chase_Range>
<Guard_Chase_Range>400</Guard_Chase_Range><Attack_Move_Response_Range>300</Attack_Move_Response_Range>
<Autonomous_Move_Extension_Vs_Attacker>200</Autonomous_Move_Extension_Vs_Attacker></Squadron>
<Squadron Name="Flat_Squadron"><Squadron_Units>Flat_Gun</Squadron_Units></Squadron>
<Squadron Name="Picky_Squadron"><Squadron_Units>Picky</Squadron_Units><Idle_Chase_Range>500</Idle_Chase_Range>
</Squadron>
<Squadron Name="Plain_Squadron"><Squadron_Units>Plain, Plain</Squadron_Units><Idle_Chase_Range>500</Idle_Chase_Range>
</Squadron>
<Squadron Name="Forward_Squadron"><Squadron_Units>Forward</Squadron_Units><Idle_Chase_Range>500</Idle_Chase_Range>
</Squadron>
<Squadron Name="Ace_Squadron"><Squadron_Units>Ace</Squadron_Units></Squadron>
<SpaceUnit Name="Ship"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Custom_Hard_XExtent>50</Custom_Hard_XExtent><Custom_Hard_YExtent>50</Custom_Hard_YExtent></SpaceUnit>
<SpaceUnit Name="Tug"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Custom_Hard_XExtent>50</Custom_Hard_XExtent><Custom_Hard_YExtent>50</Custom_Hard_YExtent></SpaceUnit>
<SpaceUnit Name="Hulk"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Custom_Hard_XExtent>50</Custom_Hard_XExtent><Custom_Hard_YExtent>50</Custom_Hard_YExtent></SpaceUnit>
</Units>"#;

const PRIORITIES: &str = r#"<Priority_Sets>
<Priority_Set Name="Ranks"><Attack_Priorities>Ship, 0.5, Tug, 0</Attack_Priorities><Unit_Exclusions>Hulk</Unit_Exclusions>
</Priority_Set>
</Priority_Sets>"#;

fn files() -> BTreeMap<String, Vec<u8>> {
    [
        ("GameConstants.xml", "<GameConstants/>"),
        (
            "Factions.xml",
            r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#,
        ),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>"),
        ("Units.xml", UNITS),
        ("HardPoints.xml", "<HardPoints/>"),
        ("TargetingPrioritySetFiles.xml", "<Files><File>Priorities.xml</File></Files>"),
        ("Priorities.xml", PRIORITIES),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.as_bytes().to_vec()))
    .collect()
}

fn database() -> Database {
    let files = files();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// The moving tests' world, with the priority sets read.
fn world(database: &Database) -> World {
    let mut world = crate::moving::world(database);
    let files = files();
    world.priority_sets = PrioritySets::load(&|path| files.get(path).cloned());
    world
}

/// Puts a unit somewhere, by its place.
fn put(world: &mut World, place: usize, [x, y, z]: [f64; 3]) {
    (world.units[place].x, world.units[place].y, world.units[place].z) = (x, y, z);
}

/// A squadron's first fighter put somewhere, heading along x, level and still, by its place.
fn lead(world: &mut World, squad: usize, at: [f64; 3]) -> usize {
    let first = world.place_of(world.squads[squad].fighters[0]).unwrap();
    put(world, first, at);
    let unit = &mut world.units[first];
    (unit.heading, unit.pitch, unit.speed) = (0.0, 0.0, 0.0);
    first
}

fn place(world: &World, id: u32) -> usize {
    world.place_of(id).unwrap()
}

/// What a squadron goes after and what it fires on, picked about its first fighter.
fn pick(world: &mut World, database: &Database, squad: usize) -> (Option<u32>, Option<u32>) {
    let first = place(world, world.squads[squad].fighters[0]);
    let picked = world.squad_pick(database, squad, first, None, None);
    (picked, world.squads[squad].plan.fire_target)
}

/// A squadron's fighter hurt by a unit.
fn hurt(world: &mut World, squad: usize, fighter: usize, from: u32) {
    let at = place(world, world.squads[squad].fighters[fighter]);
    world.units[at].hurt_by = vec![Hurt { from, value: 5.0, at: 0.0, tracked: 5.0 }];
}

/// A squadron idling, standing alone or parked, about a home.
fn idle(world: &mut World, squad: usize, alone: bool, home: [f64; 2]) {
    world.set_squad_order(squad, Order::of(OrderKind::Idle), false);
    world.squads[squad].alone = alone;
    world.squads[squad].plan.home = Some(home);
}

#[test]
fn a_units_guns_bear_where_its_shots_meet_the_other_within_its_turrets_extents() {
    let database = database();
    let mut world = world(&database);
    let gun = squadron(&mut world, &database, "Gun_Squadron", 1, [0.0; 3]);
    let first = lead(&mut world, gun, [0.0; 3]);
    let target = ship(&mut world, &database, 2, 300.0, 150.0);
    let other = place(&world, target);
    assert_eq!((world.squads[gun].id, world.squads[gun].fighters.as_slice(), target), (1, &[2, 3][..], 4));
    let (unit, them) = (&world.units[first], &world.units[other]);
    assert_eq!((unit.own_weapon().is_some(), unit.max_range, unit.hit_radius), (true, 300.0, 20.0));
    assert_eq!((them.hit_radius, them.health, them.max_health), (20.0, 100.0, 100.0));
    let fires = |world: &World, from: usize, at: usize| world.can_fire(&database, from, at);
    assert!(fires(&world, first, other));
    (world.units[other].speed, world.units[other].heading) = (30.0, PI / 2.0);
    assert!(fires(&world, first, other));
    world.units[other].speed = 10.0;
    assert!(fires(&world, first, other));
    world.units[other].speed = 0.0;
    put(&mut world, other, [300.0, 0.0, 150.0]);
    world.units[first].pitch = 0.5;
    assert!(fires(&world, first, other));
    world.units[other].z = 0.0;
    assert!(!fires(&world, first, other));
    world.units[first].pitch = 0.0;
    put(&mut world, first, [-300.0, 0.0, 0.0]);
    put(&mut world, other, [0.0; 3]);
    assert!(fires(&world, first, other), "at a point at the origin too, where the reference refuses");
    let mine = ship(&mut world, &database, 1, 0.0, 0.0);
    let mine = place(&world, mine);
    for at in [mine, other] {
        (world.units[at].x, world.units[at].cloaked) = (0.5, true);
    }
    assert_eq!((fires(&world, first, mine), fires(&world, first, other)), (true, false));
    let flat = squadron(&mut world, &database, "Flat_Squadron", 1, [0.0; 3]);
    let flat = lead(&mut world, flat, [-300.0, 0.0, 0.0]);
    world.units[other].cloaked = false;
    put(&mut world, other, [0.0, 0.0, 200.0]);
    assert_eq!((fires(&world, flat, other), fires(&world, first, other)), (true, false));
}

#[test]
fn a_squadron_fires_within_its_reach_and_answers_within_its_range_to_their_edges() {
    let database = database();
    let mut world = world(&database);
    let gun = squadron(&mut world, &database, "Gun_Squadron", 1, [0.0; 3]);
    lead(&mut world, gun, [0.0; 3]);
    world.set_squad_order(gun, moving_to(0.0, 5000.0), false);
    let target = ship(&mut world, &database, 2, 320.0, 0.0);
    let other = place(&world, target);
    assert_eq!((target, pick(&mut world, &database, gun)), (4, (None, Some(4))));
    world.units[other].x = 320.5;
    assert_eq!(pick(&mut world, &database, gun), (None, None));
    let plain = squadron(&mut world, &database, "Plain_Squadron", 1, [0.0, 3000.0, 0.0]);
    let plain_lead = lead(&mut world, plain, [0.0, 3000.0, 0.0]);
    world.set_squad_order(plain, moving_to(0.0, 9000.0), false);
    put(&mut world, other, [420.0, 3000.0, 0.0]);
    assert_eq!((world.units[plain_lead].max_range, pick(&mut world, &database, plain)), (0.0, (None, Some(4))));
    world.units[other].x = 420.5;
    assert_eq!(pick(&mut world, &database, plain), (None, None));
    idle(&mut world, gun, true, [0.0, 2000.0]);
    world.squads[gun].plan.fire_target = None;
    put(&mut world, other, [310.0, 0.0, 0.0]);
    assert_eq!(pick(&mut world, &database, gun), (Some(4), Some(4)), "in reach, though far from home");
    world.squads[gun].plan.home = Some([0.0, 0.0]);
    world.units[other].x = 820.0;
    assert_eq!(pick(&mut world, &database, gun), (Some(4), Some(4)));
    world.units[other].x = 820.5;
    assert_eq!(pick(&mut world, &database, gun), (None, None));
}

#[test]
fn a_squadron_answers_farther_what_hurt_any_of_its_fighters_by_any_of_theirs_as_the_grid_files_them() {
    let database = database();
    let mut world = world(&database);
    let gun = squadron(&mut world, &database, "Gun_Squadron", 1, [0.0; 3]);
    lead(&mut world, gun, [0.0; 3]);
    idle(&mut world, gun, true, [0.0, 0.0]);
    let enemy = squadron(&mut world, &database, "Gun_Squadron", 2, [3000.0, 3000.0, 0.0]);
    let [first, second] = [0, 1].map(|index| world.squads[enemy].fighters[index]);
    let [first_at, second_at] = [first, second].map(|id| place(&world, id));
    for at in [first_at, second_at] {
        world.units[at].seen_by = 3;
    }
    put(&mut world, first_at, [900.0, 0.0, 0.0]);
    put(&mut world, second_at, [3000.0, 3000.0, 0.0]);
    assert_eq!((world.squads[enemy].id, first, second), (4, 5, 6));
    assert_eq!(pick(&mut world, &database, gun), (None, None));
    hurt(&mut world, gun, 1, second);
    assert_eq!(pick(&mut world, &database, gun), (Some(4), Some(4)));
    world.units[first_at].x = 1100.0;
    world.file_units();
    world.units[first_at].x = 900.0;
    world.squads[gun].plan.fire_target = None;
    let reach = world.unit_grid.as_ref().unwrap().hit_reach;
    assert_eq!((reach, pick(&mut world, &database, gun)), (20.0, (Some(4), Some(4))));
    world.units[first_at].x = 1020.5;
    assert_eq!(pick(&mut world, &database, gun), (None, None));
}

#[test]
fn a_parked_squadron_answers_only_what_hurt_it() {
    let database = database();
    let mut world = world(&database);
    let plain = squadron(&mut world, &database, "Plain_Squadron", 1, [0.0; 3]);
    lead(&mut world, plain, [0.0; 3]);
    idle(&mut world, plain, false, [0.0, 0.0]);
    let target = ship(&mut world, &database, 2, 700.0, 0.0);
    assert_eq!((target, pick(&mut world, &database, plain)), (4, (None, None)));
    hurt(&mut world, plain, 0, target);
    assert_eq!(pick(&mut world, &database, plain), (Some(4), Some(4)));
    let other = place(&world, target);
    world.units[other].x = 920.0;
    assert_eq!(pick(&mut world, &database, plain), (Some(4), Some(4)));
}

#[test]
fn a_squadron_guarding_another_answers_about_it_within_its_width_and_farther_what_hurt_it() {
    let database = database();
    let mut world = world(&database);
    let gun = squadron(&mut world, &database, "Gun_Squadron", 1, [-100.0, 0.0, 0.0]);
    lead(&mut world, gun, [-100.0, 0.0, 0.0]);
    let kept = squadron(&mut world, &database, "Gun_Squadron", 1, [-100.0, 0.0, 0.0]);
    lead(&mut world, kept, [-100.0, 0.0, 0.0]);
    let kept_id = world.squads[kept].id;
    world.set_squad_order(gun, Order { target: Some(kept_id), ..Order::of(OrderKind::Guard) }, false);
    let [near, far] = [650.0, 830.0].map(|x| ship(&mut world, &database, 2, x, 0.0));
    let [near_at, far_at] = [near, far].map(|id| place(&world, id));
    world.units[far_at].seen_by = 0;
    assert_eq!((kept_id, near, far, world.radius_of(kept_id)), (4, 7, 8, 60.0));
    assert_eq!(pick(&mut world, &database, gun), (Some(7), Some(7)));
    world.units[near_at].x = 680.5;
    assert_eq!(pick(&mut world, &database, gun), (None, None));
    (world.units[near_at].seen_by, world.units[far_at].seen_by) = (0, 3);
    assert_eq!(pick(&mut world, &database, gun), (None, None));
    hurt(&mut world, kept, 1, far);
    assert_eq!(pick(&mut world, &database, gun), (Some(8), Some(8)));
    world.units[far_at].x = 1100.0;
    world.file_units();
    world.units[far_at].x = 830.0;
    world.squads[gun].plan.fire_target = None;
    assert_eq!(pick(&mut world, &database, gun), (Some(8), Some(8)));
}

#[test]
fn a_squadron_guarding_one_gone_answers_about_its_orders_point() {
    let database = database();
    let mut world = world(&database);
    let gun = squadron(&mut world, &database, "Gun_Squadron", 1, [2000.0, 0.0, 0.0]);
    lead(&mut world, gun, [2000.0, 0.0, 0.0]);
    let guarded = ship(&mut world, &database, 1, 0.0, 0.0);
    let order = Order { target: Some(guarded), point: Some([2000.0, 0.0]), ..Order::of(OrderKind::Guard) };
    world.set_squad_order(gun, order, false);
    let enemy = ship(&mut world, &database, 2, 2600.0, 0.0);
    assert_eq!((guarded, enemy, pick(&mut world, &database, gun)), (4, 5, (None, None)));
    world.kill(&database, guarded, None);
    let squad = &world.squads[gun];
    assert_eq!((squad.order.kind, squad.order.target), (OrderKind::Guard, Some(4)));
    assert_eq!(pick(&mut world, &database, gun), (Some(5), Some(5)));
}

#[test]
fn a_squadron_picks_the_low_in_health_first_then_the_nearer() {
    let database = database();
    let mut world = world(&database);
    let gun = squadron(&mut world, &database, "Gun_Squadron", 1, [0.0; 3]);
    lead(&mut world, gun, [0.0; 3]);
    world.squads[gun].alone = true;
    let [hurt, whole] = [250.0, 200.0].map(|x| ship(&mut world, &database, 2, x, 0.0));
    let hurt_at = place(&world, hurt);
    world.units[hurt_at].health = 40.0;
    let fraction = world.units[hurt_at].health_fraction();
    assert_eq!((hurt, whole, fraction, pick(&mut world, &database, gun)), (4, 5, 0.4, (Some(5), Some(5))));
    world.units[hurt_at].health = 20.0;
    world.squads[gun].plan.fire_target = None;
    let fraction = world.units[hurt_at].health_fraction();
    assert_eq!((fraction, pick(&mut world, &database, gun)), (0.2, (Some(4), Some(4))));
}

#[test]
fn a_squadron_without_a_weapon_of_its_own_never_weighs_where_its_guns_bear() {
    let database = database();
    let mut world = world(&database);
    let forward = squadron(&mut world, &database, "Forward_Squadron", 1, [0.0; 3]);
    let first = lead(&mut world, forward, [0.0; 3]);
    world.squads[forward].alone = true;
    let [cloaked, open] = [200.0, 250.0].map(|x| ship(&mut world, &database, 2, x, 0.0));
    let cloaked_at = place(&world, cloaked);
    world.units[cloaked_at].cloaked = true;
    assert_eq!((world.units[first].own_weapon().is_some(), cloaked, open), (false, 3, 4));
    assert_eq!(pick(&mut world, &database, forward), (Some(3), Some(3)));
}

#[test]
fn what_a_squadron_fires_on_sticks_while_it_ranks_first_or_is_near_its_end_ranked_0_or_more() {
    let database = database();
    let mut world = world(&database);
    let picky = squadron(&mut world, &database, "Picky_Squadron", 1, [0.0; 3]);
    lead(&mut world, picky, [0.0; 3]);
    world.squads[picky].alone = true;
    let [was, near] = [250.0, 100.0].map(|x| ship(&mut world, &database, 2, x, 0.0));
    let hulk_at = unit(&mut world, &database, "Hulk", 2, [3000.0, 0.0, 0.0]);
    let hulk = world.units[hulk_at].id;
    world.units[hulk_at].seen_by = 3;
    let tug_at = unit(&mut world, &database, "Tug", 2, [5000.0, 0.0, 0.0]);
    let tug = world.units[tug_at].id;
    world.units[tug_at].seen_by = 3;
    let [was_at, near_at] = [was, near].map(|id| place(&world, id));
    world.time = 4.0;
    let unit = &mut world.units[was_at];
    (unit.shield, unit.loss_rate, unit.loss_at) = (50.0, 10.0, 4.0);
    world.squads[picky].plan.fire_target = Some(was);
    let rate = world.damage_rate(&world.units[was_at]);
    assert_eq!((was, near, hulk, rate, pick(&mut world, &database, picky)), (3, 4, 5, 10.0, (Some(3), Some(3))));
    world.units[was_at].shield = 100.0;
    world.squads[picky].plan.fire_target = Some(was);
    assert_eq!(pick(&mut world, &database, picky), (Some(4), Some(4)));
    put(&mut world, hulk_at, [200.0, 0.0, 0.0]);
    (world.units[hulk_at].loss_rate, world.units[hulk_at].loss_at) = (100.0, 4.0);
    world.units[near_at].seen_by = 0;
    world.squads[picky].plan.fire_target = Some(hulk);
    assert_eq!(pick(&mut world, &database, picky), (Some(3), Some(3)));
    put(&mut world, tug_at, [280.0, 0.0, 0.0]);
    (world.units[tug_at].loss_rate, world.units[tug_at].loss_at) = (100.0, 4.0);
    (world.units[hulk_at].seen_by, world.units[was_at].health) = (0, 20.0);
    world.squads[picky].plan.fire_target = Some(tug);
    assert_eq!((tug, pick(&mut world, &database, picky)), (6, (Some(6), Some(6))), "ranked 0, near its end");
}

/// A squadron's order's kind and target, whether it is automatic, what it goes back to after, whether it stood
/// alone, whether it stands alone, and its queue's length.
type State = (OrderKind, Option<u32>, bool, Option<OrderKind>, bool, bool, usize);

fn state(world: &World, squad: usize) -> State {
    let squad = &world.squads[squad];
    let order = squad.order;
    let resume = squad.plan.resume.filter(|_| order.auto).map(|resume| resume.kind);
    (order.kind, order.target, order.auto, resume, order.was_alone, squad.alone, squad.queue.len())
}

#[test]
fn a_squadron_fights_in_its_dogfight_cell_only_a_squadron_of_another_team_with_fighters() {
    let database = database();
    let mut world = world(&database);
    let ours = squadron(&mut world, &database, "Gun_Squadron", 1, [0.0; 3]);
    let ally = squadron(&mut world, &database, "Gun_Squadron", 3, [50.0, 0.0, 0.0]);
    let empty = squadron(&mut world, &database, "Gun_Squadron", 2, [100.0, 0.0, 0.0]);
    let enemy = squadron(&mut world, &database, "Gun_Squadron", 2, [150.0, 0.0, 0.0]);
    let key = world.dog_choose(0.0, 0.0);
    for squad in [ours, ally, empty, enemy] {
        world.dog_join(squad, key);
    }
    world.squads[empty].fighters.clear();
    let ids = [ally, empty, enemy].map(|squad| world.squads[squad].id);
    assert_eq!((ids, key, world.dog_enemy(ours)), ([4, 7, 10], 200_753.0, Some(10)));
    world.dog_remove(enemy);
    assert_eq!(world.dog_enemy(ours), None);
}

#[test]
fn a_squadron_set_upon_does_not_answer_playing_a_shot_held_or_already_fighting_a_live_squadron() {
    let database = database();
    let mut world = world(&database);
    let ace = squadron(&mut world, &database, "Ace_Squadron", 1, [0.0; 3]);
    let enemy = squadron(&mut world, &database, "Gun_Squadron", 2, [150.0, 0.0, 0.0]);
    let enemy_id = world.squads[enemy].id;
    let first = place(&world, world.squads[ace].fighters[0]);
    let calm = (OrderKind::Idle, None, false, None, false, true, 0);
    assert_eq!(world.units[first].abilities.len(), 2);
    for index in 0..2 {
        world.units[first].abilities[index].active = true;
        world.dog_answer(&database, ace, enemy_id);
        assert_eq!(state(&world, ace), calm);
        world.units[first].abilities[index].active = false;
    }
    world.squads[ace].no_opportunity = true;
    world.dog_answer(&database, ace, enemy_id);
    assert_eq!(state(&world, ace), calm);
    world.squads[ace].no_opportunity = false;
    let other = squadron(&mut world, &database, "Gun_Squadron", 2, [300.0, 0.0, 0.0]);
    let other_id = world.squads[other].id;
    world.squads[ace].plan.fire_target = Some(other_id);
    world.dog_answer(&database, ace, enemy_id);
    assert_eq!(state(&world, ace), calm);
    world.squads[ace].plan.fire_target = None;
    for fighter in world.squads[other].fighters.clone() {
        world.kill(&database, fighter, None);
    }
    world.squads[ace].target = Some(other_id);
    world.dog_answer(&database, ace, enemy_id);
    let answered = (OrderKind::Attack, Some(3), true, Some(OrderKind::Idle), true, false, 0);
    assert_eq!((other_id, world.squads[other].dead, state(&world, ace)), (6, true, answered));
}

#[test]
fn a_squadron_attacking_of_itself_keeps_its_queue_and_goes_back_after_to_the_order_it_broke_off() {
    let database = database();
    let mut world = world(&database);
    let ours = squadron(&mut world, &database, "Gun_Squadron", 1, [0.0; 3]);
    let kept = squadron(&mut world, &database, "Gun_Squadron", 1, [0.0, 500.0, 0.0]);
    let kept_id = world.squads[kept].id;
    let enemies =
        [1.0, 2.0, 3.0, 4.0].map(|step| squadron(&mut world, &database, "Gun_Squadron", 2, [300.0 * step, 0.0, 0.0]));
    let [first, second, third, fourth] = enemies.map(|squad| world.squads[squad].id);
    world.set_squad_order(ours, Order { target: Some(kept_id), ..Order::of(OrderKind::Guard) }, false);
    world.squads[ours].queue = vec![moving_to(0.0, 900.0)];
    world.squads[ours].alone = true;
    world.auto_attack(ours, first);
    let guard = Some(OrderKind::Guard);
    assert_eq!(state(&world, ours), (OrderKind::Attack, Some(7), true, guard, true, false, 1));
    world.auto_attack(ours, second);
    assert_eq!(state(&world, ours), (OrderKind::Attack, Some(10), true, guard, true, false, 1));
    world.attack_over(ours);
    assert_eq!(state(&world, ours), (OrderKind::Guard, Some(4), false, None, false, true, 1));
    world.set_squad_order(ours, Order { target: Some(third), ..Order::of(OrderKind::Attack) }, false);
    world.auto_attack(ours, fourth);
    assert_eq!((fourth, state(&world, ours)), (16, (OrderKind::Attack, Some(16), true, None, false, false, 0)));
    world.squads[ours].plan.home_of = Some(world.squads[ours].order.id);
    world.attack_over(ours);
    let idle = (OrderKind::Idle, None, false, None, false, true, 0);
    let squad = &world.squads[ours];
    assert_eq!((state(&world, ours), squad.plan.home_of, squad.scan_timer), (idle, None, 0.0));
    world.set_squad_order(ours, Order::of(OrderKind::Idle), false);
    world.squads[ours].alone = false;
    world.auto_attack(ours, first);
    world.attack_over(ours);
    assert_eq!(state(&world, ours), idle);
}
