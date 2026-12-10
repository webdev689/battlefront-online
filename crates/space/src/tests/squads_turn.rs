//! A squadron's turn, on a database built here: what it picks and fires on, closing on and chasing a target out of
//! reach, its wingmen out of formation and brought back, its moves' ends, its guard, the idle cells it keeps about,
//! its dogfights and the attacks it answers there, and a calm team's squadrons. Every value expected is the
//! reference's own: its `World`'s `updateSquad`, `dogChoose`, `dogJoin`, `dogEnemy` and `dogAnswer` on the same units.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use xml::Database;

use super::moving::{attack, moving_to, unit, world};
use super::squads::spawn;
use crate::{Hurt, Order, OrderKind, SquadronMode, World};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Wing"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Targeting_Max_Attack_Distance>300</Targeting_Max_Attack_Distance><Strafe_Distance>100</Strafe_Distance></SpaceUnit>
<SpaceUnit Name="Slow_Wing"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>3</Max_Speed></SpaceUnit>
<Squadron Name="Wing_Squadron"><Squadron_Units>Wing, Slow_Wing, Wing</Squadron_Units>
<Squadron_Offsets>0, 0</Squadron_Offsets><Squadron_Offsets>-20, 20</Squadron_Offsets>
<Squadron_Offsets>-20, -20</Squadron_Offsets><Idle_Chase_Range>500</Idle_Chase_Range>
<Guard_Chase_Range>400</Guard_Chase_Range><Attack_Move_Response_Range>300</Attack_Move_Response_Range>
<Autonomous_Move_Extension_Vs_Attacker>200</Autonomous_Move_Extension_Vs_Attacker></Squadron>
<SpaceUnit Name="Rush"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>6</Max_Speed>
<Keep_Moving_In_Battle>Yes</Keep_Moving_In_Battle><Targeting_Max_Attack_Distance>300</Targeting_Max_Attack_Distance>
</SpaceUnit>
<Squadron Name="Rush_Squadron"><Squadron_Units>Rush, Rush</Squadron_Units><Idle_Chase_Range>500</Idle_Chase_Range>
</Squadron>
<SpaceUnit Name="Mender"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>4</Max_Speed>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>REPLENISH_WINGMEN</Type>
<Recharge_Seconds>2</Recharge_Seconds></Unit_Ability></Unit_Abilities_Data></SpaceUnit>
<Squadron Name="Mend_Squadron"><Squadron_Units>Mender, Wing, Wing</Squadron_Units>
<Squadron_Offsets>0, 0, 10</Squadron_Offsets><Squadron_Offsets>-30, 30, 0</Squadron_Offsets>
<Squadron_Offsets>-30, -30, -10</Squadron_Offsets><Population_Value>3</Population_Value></Squadron>
<SpaceUnit Name="Hunter"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>HUNT</Type></Unit_Ability></Unit_Abilities_Data>
</SpaceUnit>
<Squadron Name="Hunt_Squadron"><Squadron_Units>Hunter, Hunter</Squadron_Units></Squadron>
<SpaceUnit Name="Cruiser"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Engine, HP_Engine</HardPoints>
<Custom_Hard_XExtent>80</Custom_Hard_XExtent><Custom_Hard_YExtent>40</Custom_Hard_YExtent></SpaceUnit>
<SpaceUnit Name="Ship"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Custom_Hard_XExtent>50</Custom_Hard_XExtent>
<Custom_Hard_YExtent>50</Custom_Hard_YExtent></SpaceUnit>
</Units>"#;

const HARDPOINTS: &str = r#"<HardPoints>
<HardPoint Name="HP_Engine"><Type>HARD_POINT_ENGINE</Type><Health>50</Health></HardPoint>
</HardPoints>"#;

pub(super) fn database() -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", "<GameConstants/>"),
        (
            "Factions.xml",
            r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#,
        ),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>"),
        ("Units.xml", UNITS),
        ("HardPoints.xml", HARDPOINTS),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.as_bytes().to_vec()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// A squadron of a type for a player, where it stands and heads, by its place.
fn squadron(world: &mut World, database: &Database, name: &str, player: i32, at: [f64; 3]) -> usize {
    let id = spawn(world, database, name, player, at);
    world.squad_place(id).unwrap()
}

/// A ship of a player both teams see, on the plane, by its id.
fn ship(world: &mut World, database: &Database, player: i32, x: f64, y: f64) -> u32 {
    let place = unit(world, database, "Ship", player, [x, y, 0.0]);
    world.units[place].seen_by = 3;
    world.units[place].id
}

fn turn(world: &mut World, database: &Database, place: usize, dt: f64) {
    world.update_squad(database, place, dt);
}

fn move_unit(world: &mut World, id: u32, x: f64, y: f64) {
    let place = world.place_of(id).unwrap();
    (world.units[place].x, world.units[place].y) = (x, y);
}

/// What a squadron is set on after its turn: its order's kind and target, whether it stands alone, its target and
/// what it fires on, its mode, and whether it closes out of formation, follows its route and runs in.
type SetOn = (OrderKind, Option<u32>, bool, Option<u32>, Option<u32>, Option<SquadronMode>, [bool; 3]);

fn set_on(world: &World, place: usize) -> SetOn {
    let squad = &world.squads[place];
    let plan = &squad.plan;
    let flags = [plan.approach, plan.routed, plan.run_in];
    (squad.order.kind, squad.order.target, squad.alone, squad.target, plan.fire_target, plan.mode, flags)
}

/// What a squadron chases, where its chase goes for, and when it looks again.
fn chase(world: &World, place: usize) -> Option<(u32, [f64; 2], f64)> {
    world.squads[place].plan.chase.map(|chase| (chase.of, chase.at, chase.look_at))
}

/// A route's goal, start, way and whether it is done.
type RouteOf = ([f64; 2], [f64; 2], [f64; 2], bool);

fn route(world: &World, place: usize) -> Option<RouteOf> {
    world.squads[place].plan.route.map(|route| (route.goal, route.from, route.way, route.done))
}

/// The point a squadron keeps about and whether that is a cell, and where it was found from.
/// A point and whether it is a cell.
type Cell = Option<([f64; 2], bool)>;

fn about(world: &World, place: usize) -> (Cell, Option<[f64; 2]>) {
    let plan = &world.squads[place].plan;
    (plan.about.map(|about| (about.at, about.cell)), plan.idle_from)
}

use SquadronMode::{Combat, Idle, Move};

#[test]
fn a_squadron_picks_what_comes_near_and_chases_it_out_of_reach_looking_again_each_second() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let target = ship(&mut world, &database, 2, 350.0, 0.0);
    assert_eq!((world.squads[wing].id, world.squads[wing].fighters.as_slice(), target), (1, &[2, 3, 4][..], 5));
    world.squads[wing].scan_timer = 0.0;
    turn(&mut world, &database, wing, 0.1);
    let chasing = (OrderKind::Idle, None, true, Some(5), Some(5), Some(Move), [false, true, false]);
    assert_eq!(set_on(&world, wing), chasing);
    let squad = &world.squads[wing];
    assert_eq!(
        [squad.x, squad.y, squad.heading, squad.speed, squad.scan_timer],
        [0.0, 0.0, 0.0, 90.0, 1.435_366_874_444_298_4]
    );
    assert_eq!((squad.plan.aim, squad.plan.home, squad.plan.error), (Some([350.0, 0.0, 0.0]), Some([0.0, 0.0]), 0.0));
    assert_eq!((squad.plan.goal_point(), chase(&world, wing)), (Some([350.0, 0.0]), Some((5, [350.0, 0.0], 1.0))));
    assert_eq!(route(&world, wing), Some(([350.0, 0.0], [0.0, 0.0], [1.0, 0.0], false)));
    move_unit(&mut world, target, 700.0, 0.0);
    world.squads[wing].scan_timer = 0.0;
    world.time += 0.5;
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(set_on(&world, wing), chasing);
    assert_eq!(
        (world.squads[wing].scan_timer, world.squads[wing].plan.aim),
        (1.095_006_034_127_436_6, Some([700.0, 0.0, 0.0]))
    );
    assert_eq!(
        (world.squads[wing].plan.goal_point(), chase(&world, wing)),
        (Some([350.0, 0.0]), Some((5, [350.0, 0.0], 1.0)))
    );
    move_unit(&mut world, target, 1000.0, 0.0);
    world.time += 1.1;
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(set_on(&world, wing), chasing);
    assert_eq!(
        (world.squads[wing].plan.goal_point(), chase(&world, wing)),
        (Some([1000.0, 0.0]), Some((5, [1000.0, 0.0], 2.6)))
    );
    assert_eq!(route(&world, wing), Some(([1000.0, 0.0], [0.0, 0.0], [1.0, 0.0], false)));
    move_unit(&mut world, target, 1100.0, 0.0);
    world.time += 0.3;
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(
        (world.squads[wing].scan_timer, world.squads[wing].plan.aim),
        (0.895_006_034_127_436_6, Some([1100.0, 0.0, 0.0]))
    );
    assert_eq!(
        (world.squads[wing].plan.goal_point(), chase(&world, wing)),
        (Some([1000.0, 0.0]), Some((5, [1000.0, 0.0], 2.6)))
    );
    move_unit(&mut world, 2, 300.0, 50.0);
    world.kill(&database, target, None);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(set_on(&world, wing), (OrderKind::Idle, None, true, None, None, Some(Idle), [false; 3]));
    assert_eq!(about(&world, wing), (Some(([280.0, 100.0], true)), Some([300.0, 50.0])));
    let squad = &world.squads[wing];
    assert_eq!(
        (squad.scan_timer, squad.plan.home, squad.plan.chase),
        (1.086_726_311_827_078_5, Some([300.0, 50.0]), None)
    );
}

#[test]
fn a_squadron_that_keeps_moving_in_battle_closes_in_formation_and_runs_in_within_a_quarter_turn() {
    let database = database();
    let mut world = world(&database);
    let rush = squadron(&mut world, &database, "Rush_Squadron", 1, [0.0; 3]);
    let target = ship(&mut world, &database, 2, 700.0, 0.0);
    world.squads[rush].scan_timer = 0.0;
    turn(&mut world, &database, rush, 0.1);
    let combat = |flags| (OrderKind::Idle, None, true, Some(target), Some(target), Some(Combat), flags);
    assert_eq!((target, set_on(&world, rush)), (4, combat([true, false, false])));
    let squad = &world.squads[rush];
    assert_eq!(
        (squad.speed, squad.scan_timer, squad.plan.chase, squad.plan.route),
        (180.0, 1.116_536_494_111_642_2, None, None)
    );
    world.squads[rush].scan_timer = 5.0;
    move_unit(&mut world, target, 15.0, 3.0);
    turn(&mut world, &database, rush, 0.1);
    assert_eq!(
        (set_on(&world, rush), world.squads[rush].plan.aim),
        (combat([false, false, true]), Some([15.0, 3.0, 0.0]))
    );
    move_unit(&mut world, target, 5.0, 15.0);
    turn(&mut world, &database, rush, 0.1);
    assert_eq!((set_on(&world, rush), world.squads[rush].scan_timer), (combat([false; 3]), 4.800_000_000_000_001));
}

#[test]
fn a_squadron_s_formation_error_is_its_worst_wingman_s_along_its_first_fighter_s_way_and_pitch() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let place = |world: &World, member: usize| world.place_of(world.squads[wing].fighters[member]).unwrap();
    let set = |world: &mut World, member: usize, at: [f64; 3]| {
        let at_place = place(world, member);
        let fighter = &mut world.units[at_place];
        (fighter.x, fighter.y, fighter.z) = (at[0], at[1], at[2]);
    };
    set(&mut world, 0, [0.0; 3]);
    let lead = place(&world, 0);
    (world.units[lead].heading, world.units[lead].pitch) = (0.0, 0.0);
    set(&mut world, 1, [-10.0, 20.0, 0.0]);
    set(&mut world, 2, [-25.0, -20.0, 0.0]);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(world.squads[wing].plan.error, 10.0);
    world.units[lead].pitch = 0.3;
    set(&mut world, 1, [-10.0, 20.0, 5.0]);
    set(&mut world, 2, [-45.0, -20.0, -20.0]);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(world.squads[wing].plan.error, -29.793_816_361_366_94);
    let mend = squadron(&mut world, &database, "Mend_Squadron", 1, [500.0, 500.0, 0.0]);
    let fighters = world.squads[mend].fighters.clone();
    for (id, at) in fighters.iter().zip([[500.0, 500.0, 50.0], [470.0, 530.0, 60.0], [471.0, 470.0, 40.0]]) {
        let fighter = world.place_of(*id).unwrap();
        (world.units[fighter].x, world.units[fighter].y, world.units[fighter].z) = (at[0], at[1], at[2]);
    }
    let lead = world.place_of(fighters[0]).unwrap();
    (world.units[lead].heading, world.units[lead].pitch) = (0.0, 0.2);
    turn(&mut world, &database, mend, 0.1);
    assert_eq!((world.squads[mend].stacked, world.squads[mend].plan.error), (true, 3.973_386_615_901_224_3));
}

#[test]
fn a_squadron_brings_back_its_lost_wingmen_about_its_living_leader_as_its_recharge_runs_out() {
    let database = database();
    let mut world = world(&database);
    let mend = squadron(&mut world, &database, "Mend_Squadron", 1, [100.0, 100.0, 0.5]);
    let pop = |world: &World| world.player(1).unwrap().pop;
    let timer = |world: &World| world.squads[mend].replenish.unwrap().timer;
    let replenish = world.squads[mend].replenish.unwrap();
    assert_eq!((world.squads[mend].fighters.as_slice(), replenish.every, replenish.timer), (&[2, 3, 4][..], 2.0, 2.0));
    world.recount_pop(&database);
    assert_eq!(pop(&world), 3.0);
    world.kill(&database, 3, None);
    let leader = world.place_of(2).unwrap();
    let unit = &mut world.units[leader];
    (unit.x, unit.y, unit.z, unit.heading) = (120.0, 90.0, 40.0, 0.25);
    turn(&mut world, &database, mend, 1.0);
    assert_eq!((world.squads[mend].fighters.as_slice(), timer(&world), pop(&world)), (&[2, 4][..], 1.0, 3.0));
    world.players.iter_mut().for_each(|player| player.pop = 0.0);
    turn(&mut world, &database, mend, 1.0);
    assert_eq!((world.squads[mend].fighters.as_slice(), timer(&world), pop(&world)), (&[2, 4, 5][..], 2.0, 3.0));
    let made = world.unit(5).unwrap();
    assert_eq!(made.wing.map(|wing| wing.member), Some(1));
    assert_eq!(
        [made.x, made.y, made.z, made.speed, made.heading],
        [83.510_508_571_044_97, 111.645_253_873_683_66, 40.0, 120.0, 0.25]
    );
    turn(&mut world, &database, mend, 0.5);
    assert_eq!(timer(&world), 2.0);
    world.kill(&database, 4, None);
    turn(&mut world, &database, mend, 0.5);
    assert_eq!(timer(&world), 1.5);
    world.kill(&database, 2, None);
    turn(&mut world, &database, mend, 0.5);
    assert_eq!((world.squads[mend].fighters.as_slice(), timer(&world)), (&[5][..], 2.0));
}

#[test]
fn a_squadron_s_move_ends_once_its_first_fighter_passes_the_point_idling_there_or_taking_the_next_order() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let order = Order { face: Some(1.2), ..moving_to(500.0, 0.0) };
    world.set_squad_order(wing, order, false);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(set_on(&world, wing), (OrderKind::Move, None, false, None, None, Some(Move), [false, true, false]));
    assert_eq!((world.squads[wing].plan.goal_point(), about(&world, wing)), (Some([500.0, 0.0]), (None, None)));
    assert_eq!(route(&world, wing), Some(([500.0, 0.0], [0.0, 0.0], [1.0, 0.0], false)));
    move_unit(&mut world, 2, 501.0, 0.0);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(set_on(&world, wing), (OrderKind::Idle, None, true, None, None, Some(Idle), [false; 3]));
    assert_eq!((world.squads[wing].order.face, world.squads[wing].plan.error), (Some(1.2), -501.0));
    assert_eq!(about(&world, wing), (Some(([460.0, -20.0], true)), Some([500.0, 0.0])));
    assert_eq!(route(&world, wing).map(|route| route.3), Some(true));
    let next = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0, 1000.0, 0.0]);
    world.set_squad_order(next, moving_to(30.0, 1000.0), false);
    world.squads[next].queue = vec![moving_to(0.0, 1500.0), moving_to(0.0, 2000.0)];
    turn(&mut world, &database, next, 0.1);
    assert_eq!(set_on(&world, next), (OrderKind::Move, None, false, None, None, Some(Idle), [false; 3]));
    assert_eq!(about(&world, next), (Some(([40.0, 1060.0], true)), Some([30.0, 1000.0])));
    assert_eq!(route(&world, next), Some(([30.0, 1000.0], [0.0, 1000.0], [1.0, 0.0], true)));
    turn(&mut world, &database, next, 0.1);
    assert_eq!(set_on(&world, next), (OrderKind::Move, None, false, None, None, Some(Move), [false, true, false]));
    assert_eq!((world.squads[next].plan.goal_point(), world.squads[next].queue.len()), (Some([0.0, 1500.0]), 1));
    assert_eq!(route(&world, next), Some(([0.0, 1500.0], [0.0, 1000.0], [0.0, 1.0], false)));
}

#[test]
fn a_squadron_guarding_goes_to_its_spot_keeps_about_it_near_and_idles_once_the_guarded_one_dies() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let guarded = ship(&mut world, &database, 1, 1000.0, 0.0);
    world.set_squad_order(wing, Order { target: Some(guarded), ..Order::of(OrderKind::Guard) }, false);
    turn(&mut world, &database, wing, 0.1);
    let guarding = |mode| (OrderKind::Guard, Some(5), false, None, None, Some(mode), [false; 3]);
    assert_eq!((guarded, set_on(&world, wing)), (5, guarding(Move)));
    let plan = &world.squads[wing].plan;
    assert_eq!(
        (plan.goal_point(), plan.guard, plan.guard_follow),
        (Some([1000.0, 0.0]), (Some([1000.0, 0.0]), Some(5)), None)
    );
    move_unit(&mut world, 2, 1100.0, 100.0);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(set_on(&world, wing), guarding(Idle));
    assert_eq!(about(&world, wing), (Some(([1060.0, -20.0], true)), Some([1000.0, 0.0])));
    world.kill(&database, guarded, None);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(set_on(&world, wing), (OrderKind::Idle, None, true, None, None, Some(Idle), [false; 3]));
    assert_eq!(about(&world, wing), (Some(([1060.0, -20.0], true)), Some([1000.0, 0.0])));
}

#[test]
fn idle_squadrons_keep_about_free_cells_nearest_their_point_ring_by_ring_and_after_64_looks_the_point() {
    let database = database();
    let mut world = world(&database);
    let squads: Vec<usize> = (0..50).map(|_| squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3])).collect();
    for &place in &squads {
        turn(&mut world, &database, place, 0.1);
    }
    let cell = |world: &World, place: usize| about(world, place).0;
    let first: Vec<_> = squads[..12].iter().map(|&place| cell(&world, place)).collect();
    let cells = [
        [-20.0, -20.0],
        [100.0, -20.0],
        [40.0, 100.0],
        [-80.0, 100.0],
        [-140.0, -20.0],
        [40.0, -140.0],
        [-80.0, -140.0],
        [160.0, 100.0],
        [160.0, -140.0],
        [220.0, -20.0],
        [-20.0, 220.0],
        [-200.0, 100.0],
    ];
    assert_eq!(first, cells.map(|at| Some((at, true))));
    let last: Vec<_> = squads[47..].iter().map(|&place| cell(&world, place)).collect();
    assert_eq!(last, [Some(([400.0, 340.0], true)), Some(([400.0, -380.0], true)), Some(([0.0, 0.0], false))]);
    let edge = squadron(&mut world, &database, "Wing_Squadron", 1, [-19_990.0, 70.0, 0.0]);
    turn(&mut world, &database, edge, 0.1);
    assert_eq!(cell(&world, edge), Some(([-19_880.0, 100.0], true)));
    turn(&mut world, &database, squads[0], 0.1);
    assert_eq!(about(&world, squads[0]), (Some(([-20.0, -20.0], true)), Some([0.0, 0.0])));
    let first = world.squads[squads[0]].fighters[0];
    move_unit(&mut world, first, 400.0, 0.0);
    turn(&mut world, &database, squads[0], 0.1);
    assert_eq!(about(&world, squads[0]), (Some(([-20.0, -20.0], true)), Some([0.0, 0.0])));
}

#[test]
fn squadrons_meet_in_a_dogfight_cell_and_one_set_upon_attacks_of_itself_going_back_to_its_order_after() {
    let database = database();
    let mut world = world(&database);
    let ours = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let theirs = squadron(&mut world, &database, "Wing_Squadron", 2, [100.0, 0.0, PI]);
    let (our_id, their_id) = (world.squads[ours].id, world.squads[theirs].id);
    let key = world.dog_choose(10.0, 20.0);
    assert_eq!((key, world.dog_centre(key)), (200_753.0, [0.0, -200.0]));
    assert_eq!((world.dog_choose(-19_999.0, 19_999.0), world.dog_choose(450.0, 410.0)), (405_504.0, 208_946.0));
    world.dog_join(ours, key);
    let chosen = [[10.0, 20.0], [390.0, 20.0], [-500.0, -500.0]].map(|[x, y]| world.dog_choose(x, y));
    assert_eq!(chosen, [key; 3]);
    world.dog_join(theirs, world.dog_choose(10.0, 20.0));
    assert_eq!((world.squads[ours].plan.dog_key, world.squads[theirs].plan.dog_key), (key, key));
    assert_eq!(world.dog_cells.in_cell(key), [our_id, their_id]);
    assert_eq!((world.dog_enemy(ours), world.dog_enemy(theirs)), (Some(their_id), Some(our_id)));
    world.squads[theirs].no_opportunity = true;
    assert_eq!((world.dog_enemy(ours), world.dog_enemy(theirs)), (None, None));
    world.squads[theirs].no_opportunity = false;
    world.set_squad_order(ours, moving_to(0.0, 900.0), false);
    world.dog_answer(&database, ours, their_id);
    assert_eq!(world.squads[ours].order.kind, OrderKind::Move);
    world.set_squad_order(ours, Order::of(OrderKind::Idle), false);
    world.squads[ours].alone = true;
    world.dog_answer(&database, ours, their_id);
    let squad = &world.squads[ours];
    assert_eq!(
        (squad.order.kind, squad.order.target, squad.order.auto, squad.alone),
        (OrderKind::Attack, Some(5), true, false)
    );
    assert_eq!((squad.order.was_alone, squad.plan.resume.map(|order| order.kind)), (true, Some(OrderKind::Idle)));
    turn(&mut world, &database, ours, 0.1);
    let attack = (OrderKind::Attack, Some(5), false, Some(5), Some(5), Some(Combat), [false; 3]);
    assert_eq!((set_on(&world, ours), world.squads[ours].plan.aim), (attack, Some([100.0, 0.0, 0.0])));
    assert_eq!((world.squads[ours].plan.dog_key, world.squads[ours].scan_timer), (key, -0.055_506_436_992_436_65));
    for fighter in world.squads[theirs].fighters.clone() {
        world.kill(&database, fighter, None);
    }
    assert_eq!((world.squads[theirs].dead, world.squads[theirs].plan.dog_key), (true, -1.0));
    assert_eq!(world.dog_cells.in_cell(key), [our_id]);
    turn(&mut world, &database, ours, 0.1);
    assert_eq!(set_on(&world, ours), (OrderKind::Idle, None, true, None, None, Some(Idle), [false; 3]));
    let squad = &world.squads[ours];
    assert_eq!(
        (squad.order.auto, squad.scan_timer, squad.plan.home, squad.plan.dog_key),
        (false, 1.118_905_868_846_923_1, Some([0.0, 0.0]), -1.0)
    );
}

#[test]
fn a_calm_team_s_squadron_keeps_only_what_it_was_ordered_to_attack() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let target = ship(&mut world, &database, 2, 250.0, 0.0);
    world.calm_teams = vec![0];
    let squad = &mut world.squads[wing];
    (squad.target, squad.plan.fire_target, squad.scan_timer) = (Some(target), Some(target), 0.0);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(set_on(&world, wing), (OrderKind::Idle, None, true, None, None, Some(Idle), [false; 3]));
    assert_eq!((world.squads[wing].scan_timer, world.squads[wing].plan.home), (-0.1, None));
    world.set_squad_order(wing, attack(target), false);
    turn(&mut world, &database, wing, 0.1);
    let ordered = (OrderKind::Attack, Some(5), false, Some(5), Some(5), Some(Move), [false, true, false]);
    assert_eq!((set_on(&world, wing), chase(&world, wing)), (ordered, Some((5, [250.0, 0.0], 1.0))));
}

#[test]
fn a_squadron_parked_answers_only_what_hurt_it_beyond_its_guns_reach() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let target = ship(&mut world, &database, 2, 600.0, 0.0);
    world.set_squad_order(wing, Order::of(OrderKind::Idle), false);
    world.squads[wing].scan_timer = 0.0;
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(set_on(&world, wing), (OrderKind::Idle, None, false, None, None, Some(Idle), [false; 3]));
    assert_eq!(
        (world.squads[wing].scan_timer, world.squads[wing].plan.home),
        (1.435_366_874_444_298_4, Some([0.0, 0.0]))
    );
    let wingman = world.place_of(3).unwrap();
    world.units[wingman].hurt_by.push(Hurt { from: target, value: 5.0, at: 0.0, tracked: 5.0 });
    world.squads[wing].scan_timer = 0.0;
    turn(&mut world, &database, wing, 0.1);
    let chasing = (OrderKind::Idle, None, false, Some(5), Some(5), Some(Move), [false, true, false]);
    assert_eq!((set_on(&world, wing), chase(&world, wing)), (chasing, Some((5, [600.0, 0.0], 1.0))));
}

#[test]
fn a_squadron_s_attack_is_over_once_its_target_dies_and_it_never_attacks_a_friend() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let target = ship(&mut world, &database, 2, 2000.0, 0.0);
    world.set_squad_order(wing, attack(target), false);
    turn(&mut world, &database, wing, 0.1);
    let attacking = (OrderKind::Attack, Some(5), false, Some(5), Some(5), Some(Move), [false, true, false]);
    assert_eq!((set_on(&world, wing), chase(&world, wing)), (attacking, Some((5, [2000.0, 0.0], 1.0))));
    world.kill(&database, target, None);
    turn(&mut world, &database, wing, 0.1);
    let idle = (OrderKind::Idle, None, true, None, None, Some(Idle), [false; 3]);
    assert_eq!((set_on(&world, wing), chase(&world, wing)), (idle, None));
    let squad = &world.squads[wing];
    assert_eq!(
        (squad.scan_timer, squad.plan.home, squad.plan.goal_point()),
        (1.435_366_874_444_298_4, Some([0.0, 0.0]), Some([2000.0, 0.0]))
    );
    assert_eq!(about(&world, wing), (Some(([-20.0, -20.0], true)), Some([0.0, 0.0])));
    let friend = ship(&mut world, &database, 3, 900.0, 0.0);
    world.set_squad_order(wing, attack(friend), false);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!((set_on(&world, wing), world.squads[wing].scan_timer), (idle, 1.086_726_311_827_078_5));
}

#[test]
fn a_hunting_squadron_attacks_the_nearest_enemy_and_searches_once_none_is_left() {
    let database = database();
    let mut world = world(&database);
    let hunters = squadron(&mut world, &database, "Hunt_Squadron", 1, [0.0; 3]);
    let target = ship(&mut world, &database, 2, 5000.0, 0.0);
    let id = world.squads[hunters].id;
    assert_eq!(world.use_ability(&database, id, "HUNT", true, None), Ok(()));
    turn(&mut world, &database, hunters, 0.1);
    let squad = &world.squads[hunters];
    assert_eq!((squad.order.kind, squad.order.target, squad.order.hunt), (OrderKind::Attack, Some(4), true));
    assert_eq!((squad.target, squad.plan.hunt_timer, squad.plan.mode), (Some(4), 1.0, Some(Move)));
    turn(&mut world, &database, hunters, 0.5);
    let squad = &world.squads[hunters];
    assert_eq!((squad.order.kind, squad.plan.hunt_timer), (OrderKind::Attack, 0.5));
    world.kill(&database, target, None);
    turn(&mut world, &database, hunters, 0.6);
    let squad = &world.squads[hunters];
    assert_eq!((squad.order.kind, squad.order.hunt, squad.plan.hunt_timer), (OrderKind::AttackMove, true, 1.0));
    assert_eq!(squad.order.point, Some([-9_075.518_400_408_328, 12_604.947_462_212_294]));
}

#[test]
fn a_squadron_in_a_dogfight_takes_an_enemy_there_in_place_of_a_target_lost_on_an_attack_or_not() {
    let database = database();
    for attacking in [false, true] {
        let mut world = world(&database);
        let ours = squadron(&mut world, &database, "Wing_Squadron", 1, [-19_900.0, -19_900.0, 0.0]);
        let lost = squadron(&mut world, &database, "Wing_Squadron", 2, [-19_850.0, -19_900.0, 0.0]);
        let other = squadron(&mut world, &database, "Wing_Squadron", 2, [-19_900.0, -19_850.0, 0.0]);
        for fighter in world.squads[lost].fighters.clone() {
            let place = world.place_of(fighter).unwrap();
            world.units[place].seen_by = 3;
        }
        let key = world.dog_choose(-19_900.0, -19_900.0);
        for place in [ours, lost, other] {
            world.dog_join(place, key);
        }
        let lost_id = world.squads[lost].id;
        if attacking {
            world.set_squad_order(ours, attack(lost_id), false);
            world.squads[ours].queue = vec![moving_to(0.0, 0.0)];
        } else {
            world.squads[ours].target = Some(lost_id);
        }
        world.squads[ours].scan_timer = 5.0;
        for fighter in world.squads[lost].fighters.clone() {
            world.kill(&database, fighter, None);
        }
        turn(&mut world, &database, ours, 0.1);
        let squad = &world.squads[ours];
        assert_eq!((key, world.squads[other].id, squad.plan.dog_key), (0.0, 9, 0.0));
        assert_eq!((squad.plan.aim, squad.queue.len()), (Some([-19_900.0, -19_850.0, 0.0]), usize::from(attacking)));
        if attacking {
            let fights = (OrderKind::Attack, Some(9), false, Some(9), Some(9), Some(Combat), [false; 3]);
            assert_eq!((set_on(&world, ours), squad.scan_timer), (fights, 0.0));
        } else {
            let fights = (OrderKind::Idle, None, true, Some(9), None, Some(Combat), [false; 3]);
            assert_eq!((set_on(&world, ours), squad.scan_timer), (fights, 1.368_906_244_519_166_6));
        }
    }
}

#[test]
fn a_squadron_stops_firing_on_what_died_or_a_squadron_with_no_fighters() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let target = ship(&mut world, &database, 2, 3000.0, 0.0);
    world.kill(&database, target, None);
    (world.squads[wing].plan.fire_target, world.squads[wing].scan_timer) = (Some(target), 5.0);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(world.squads[wing].plan.fire_target, None);
    let empty = squadron(&mut world, &database, "Wing_Squadron", 2, [3000.0, 3000.0, 0.0]);
    world.squads[empty].fighters.clear();
    world.squads[wing].plan.fire_target = Some(world.squads[empty].id);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!((world.squads[empty].id, world.squads[wing].plan.fire_target), (6, None));
}

#[test]
fn a_squadron_chases_an_enemy_squadron_out_of_reach_when_neither_is_in_a_dogfight() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let enemy = squadron(&mut world, &database, "Wing_Squadron", 2, [450.0, 0.0, 0.0]);
    for fighter in world.squads[enemy].fighters.clone() {
        let place = world.place_of(fighter).unwrap();
        world.units[place].seen_by = 3;
    }
    world.squads[wing].scan_timer = 0.0;
    turn(&mut world, &database, wing, 0.1);
    let chasing = (OrderKind::Idle, None, true, Some(5), Some(5), Some(Move), [false, true, false]);
    assert_eq!((world.squads[enemy].id, set_on(&world, wing)), (5, chasing));
    assert_eq!(
        (world.squads[wing].plan.aim, chase(&world, wing)),
        (Some([450.0, 0.0, 0.0]), Some((5, [450.0, 0.0], 1.0)))
    );
}

#[test]
fn a_squadron_runs_in_within_its_strafe_distance_and_the_target_s_width_and_a_cone_in_three_dimensions() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let target = ship(&mut world, &database, 2, 120.0, 0.0);
    world.squads[wing].scan_timer = 0.0;
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(
        set_on(&world, wing),
        (OrderKind::Idle, None, true, Some(5), Some(5), Some(Combat), [false, false, true])
    );
    move_unit(&mut world, target, 121.0, 0.0);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(set_on(&world, wing), (OrderKind::Idle, None, true, Some(5), Some(5), Some(Move), [false, true, true]));
    let rush = squadron(&mut world, &database, "Rush_Squadron", 1, [0.0, 5000.0, 0.0]);
    let close = ship(&mut world, &database, 2, 5.0, 5000.0);
    let place = world.place_of(close).unwrap();
    world.units[place].z = 10.0;
    world.squads[rush].scan_timer = 0.0;
    let runs =
        |world: &World| (world.squads[rush].target, world.squads[rush].plan.mode, world.squads[rush].plan.run_in);
    turn(&mut world, &database, rush, 0.1);
    assert_eq!(runs(&world), (Some(close), Some(Combat), false));
    (world.units[place].x, world.units[place].y) = (18.0, 5003.0);
    turn(&mut world, &database, rush, 0.1);
    assert_eq!(runs(&world), (Some(close), Some(Combat), false));
    (world.units[place].x, world.units[place].y, world.units[place].z) = (15.0, 5003.0, 5.0);
    turn(&mut world, &database, rush, 0.1);
    assert_eq!(runs(&world), (Some(close), Some(Combat), true));
}

#[test]
fn a_squadron_keeps_within_150_and_the_guarded_one_s_width_of_its_spot_and_twice_90_of_its_idle_home() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let guarded = ship(&mut world, &database, 1, 1000.0, 0.0);
    world.set_squad_order(wing, Order { target: Some(guarded), ..Order::of(OrderKind::Guard) }, false);
    turn(&mut world, &database, wing, 0.1);
    let radius = world.unit(guarded).unwrap().radius;
    move_unit(&mut world, 2, 1000.0, 150.0 + radius);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!((radius, world.squads[wing].plan.mode), (30.0, Some(Idle)));
    move_unit(&mut world, 2, 1000.0, 151.0 + radius);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!((world.squads[wing].plan.mode, world.squads[wing].plan.goal_point()), (Some(Move), Some([1000.0, 0.0])));
    let idle = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0, 3000.0, 0.0]);
    world.squads[idle].scan_timer = 0.0;
    turn(&mut world, &database, idle, 0.1);
    let lead = world.squads[idle].fighters[0];
    move_unit(&mut world, lead, 150.0, 3000.0);
    turn(&mut world, &database, idle, 0.1);
    let plan = &world.squads[idle].plan;
    assert_eq!((plan.home, plan.mode, plan.goal_point()), (Some([0.0, 3000.0]), Some(Idle), None));
    move_unit(&mut world, lead, 181.0, 3000.0);
    turn(&mut world, &database, idle, 0.1);
    let plan = &world.squads[idle].plan;
    assert_eq!((plan.mode, plan.goal_point()), (Some(Move), Some([0.0, 3000.0])));
}

#[test]
fn a_squadron_aims_at_the_nearest_live_hardpoint_of_a_unit_whose_hardpoints_carry_its_health_and_keeps_it() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let cruiser = |world: &mut World, x: f64, locals: [[f64; 3]; 2]| {
        let place = unit(world, &database, "Cruiser", 2, [x, 0.0, 0.0]);
        world.units[place].seen_by = 3;
        for (hardpoint, local) in world.units[place].hardpoints.iter_mut().zip(locals) {
            hardpoint.local = local;
        }
        place
    };
    let first = cruiser(&mut world, 250.0, [[60.0, 40.0, 5.0], [-60.0, -40.0, 0.0]]);
    let aimed = |world: &World| {
        let plan = &world.squads[wing].plan;
        (plan.aim_hp, plan.pick, plan.aim)
    };
    world.squads[wing].scan_timer = 0.0;
    turn(&mut world, &database, wing, 0.1);
    let unit = &world.units[first];
    assert_eq!((unit.id, unit.hardpoints_driven, world.squads[wing].plan.mode), (5, true, Some(Move)));
    let nearest = (Some((5, 1)), Some((5, Some(1))), Some([190.0, -40.0, 0.0]));
    assert_eq!(aimed(&world), nearest);
    move_unit(&mut world, 2, 400.0, 100.0);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(aimed(&world), nearest);
    world.units[first].hardpoints[1].alive = false;
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(aimed(&world), (Some((5, 0)), Some((5, Some(0))), Some([310.0, 40.0, 5.0])));
    let second = cruiser(&mut world, -250.0, [[60.0, -40.0, 0.0], [-60.0, 40.0, 0.0]]);
    move_unit(&mut world, 2, 0.0, 0.0);
    world.units[first].hardpoints[1].alive = true;
    world.set_squad_order(wing, attack(world.units[second].id), false);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(aimed(&world), (Some((6, 0)), Some((6, Some(0))), Some([-190.0, -40.0, 0.0])));
}

#[test]
fn squadrons_in_the_same_dogfight_cell_fight_there_however_far_apart() {
    let database = database();
    let mut world = world(&database);
    let ours = squadron(&mut world, &database, "Wing_Squadron", 1, [-19_950.0, -19_950.0, 0.0]);
    let theirs = squadron(&mut world, &database, "Wing_Squadron", 2, [-19_650.0, -19_950.0, 0.0]);
    for fighter in world.squads[theirs].fighters.clone() {
        let place = world.place_of(fighter).unwrap();
        world.units[place].seen_by = 3;
    }
    for place in [ours, theirs] {
        world.dog_join(place, 0.0);
    }
    (world.squads[ours].target, world.squads[ours].scan_timer) = (Some(world.squads[theirs].id), 5.0);
    turn(&mut world, &database, ours, 0.1);
    let fights = (OrderKind::Idle, None, true, Some(5), None, Some(Combat), [false; 3]);
    let plan = &world.squads[ours].plan;
    assert_eq!((set_on(&world, ours), plan.dog_key, plan.aim), (fights, 0.0, Some([-19_650.0, -19_950.0, 0.0])));
}

#[test]
fn a_squadron_idle_again_finds_its_cell_afresh_where_another_took_it_meanwhile() {
    let database = database();
    let mut world = world(&database);
    let first = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    turn(&mut world, &database, first, 0.1);
    world.set_squad_order(first, moving_to(1000.0, 0.0), false);
    turn(&mut world, &database, first, 0.1);
    let second = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    turn(&mut world, &database, second, 0.1);
    assert_eq!(world.squads[first].plan.mode, Some(Move));
    assert_eq!(
        (about(&world, first).0, about(&world, second).0),
        (Some(([-20.0, -20.0], true)), Some(([-20.0, -20.0], true)))
    );
    world.set_squad_order(first, moving_to(0.0, 0.0), false);
    turn(&mut world, &database, first, 0.1);
    assert_eq!(world.squads[first].plan.mode, Some(Idle));
    assert_eq!(about(&world, first), (Some(([100.0, -20.0], true)), Some([0.0, 0.0])));
}
