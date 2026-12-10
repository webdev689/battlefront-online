//! Arrivals from hyperspace on a database built here: a unit's jump frame by frame, held and freed, a squadron's,
//! firing once it shows, and the vulnerability of what is brought in. Every value expected is the reference's own:
//! its `World`'s `spawn` with `hyperspace`, `updateSome`, `updateSquad` and `damage`, on the same files and steps.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use tactical::Mod;
use xml::Database;

use space::{Hit, Jump, ModSource, PlayerEntry, Setup, TeamSetup, Vulnerable, World};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Frigate"><Behavior>SELECTABLE, STARSHIP_LOCOMOTOR</Behavior><Space_Layer>Frigate</Space_Layer>
<Tactical_Health>400</Tactical_Health><Max_Speed>4</Max_Speed><Custom_Hard_XExtent>60</Custom_Hard_XExtent>
<Custom_Hard_YExtent>20</Custom_Hard_YExtent><Population_Value>2</Population_Value></SpaceUnit>
<SpaceUnit Name="Corvette"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Space_Layer>Corvette</Space_Layer>
<Tactical_Health>100</Tactical_Health><Custom_Hard_XExtent>20</Custom_Hard_XExtent>
<Custom_Hard_YExtent>10</Custom_Hard_YExtent><Population_Value>1.4</Population_Value></SpaceUnit>
<SpaceUnit Name="Gunner"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Space_Layer>Frigate</Space_Layer>
<Tactical_Health>300</Tactical_Health><Projectile_Types>Bolt</Projectile_Types>
<Targeting_Max_Attack_Distance>800</Targeting_Max_Attack_Distance></SpaceUnit>
<SpaceUnit Name="Wing"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Tactical_Health>10</Tactical_Health><Custom_Hard_XExtent>5</Custom_Hard_XExtent>
<Custom_Hard_YExtent>4</Custom_Hard_YExtent></SpaceUnit>
<Squadron Name="Wing_Squadron"><Squadron_Units>Wing, Wing</Squadron_Units><Squadron_Offsets>0, 0</Squadron_Offsets>
<Squadron_Offsets>-20, 30</Squadron_Offsets><Population_Value>1</Population_Value></Squadron>
<SpaceUnit Name="Platform"><Behavior>SELECTABLE</Behavior><Space_Layer>StaticObject</Space_Layer>
<Tactical_Health>800</Tactical_Health><Custom_Hard_XExtent>80</Custom_Hard_XExtent>
<Custom_Hard_YExtent>80</Custom_Hard_YExtent><Reinforcement_Prevention_Radius>500</Reinforcement_Prevention_Radius>
</SpaceUnit>
<SpaceUnit Name="Well"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Space_Layer>Capital</Space_Layer>
<Is_Interdictor>Yes</Is_Interdictor><Reinforcement_Prevention_Radius>700</Reinforcement_Prevention_Radius>
<Tactical_Health>500</Tactical_Health></SpaceUnit>
<SpaceUnit Name="Storm"><Behavior>SPACE_OBSTACLE</Behavior><Space_Layer>StaticObject</Space_Layer>
<Is_Ion_Storm>Yes</Is_Ion_Storm><Space_Obstacle_Radius>100</Space_Obstacle_Radius>
<Space_Obstacle_Offset>50, 0, 0</Space_Obstacle_Offset></SpaceUnit>
<SpaceUnit Name="Cloud"><Behavior>SPACE_OBSTACLE</Behavior><Space_Layer>StaticObject</Space_Layer>
<Is_Nebula>Yes</Is_Nebula><Custom_Soft_Footprint_Radius>150</Custom_Soft_Footprint_Radius>
<Space_Obstacle_Radius>400</Space_Obstacle_Radius><Scale_Factor>2</Scale_Factor></SpaceUnit>
<SpaceUnit Name="Rocks"><Behavior>SPACE_OBSTACLE</Behavior><Space_Layer>StaticObject</Space_Layer>
<Is_Asteroid_Field>Yes</Is_Asteroid_Field><Space_Obstacle_Radius>80</Space_Obstacle_Radius></SpaceUnit>
<SpaceUnit Name="Deployer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Abilities SubObjectList="Yes"><Battlefield_Modifier_Ability>
<Disable_Reinforcement_Vulnerability> yes </Disable_Reinforcement_Vulnerability></Battlefield_Modifier_Ability>
</Abilities></SpaceUnit>
<SpaceUnit Name="Fleet_Deployer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Abilities SubObjectList="Yes"><Battlefield_Modifier_Ability>
<Disable_Reinforcement_Vulnerability>Yes</Disable_Reinforcement_Vulnerability>
<Apply_To_All_Allies>TRUE</Apply_To_All_Allies></Battlefield_Modifier_Ability></Abilities></SpaceUnit>
<SpaceUnit Name="Twin_Deployer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Abilities SubObjectList="Yes"><Battlefield_Modifier_Ability>
<Disable_Reinforcement_Vulnerability>Yes</Disable_Reinforcement_Vulnerability>
<Apply_To_All_Allies>Yes</Apply_To_All_Allies></Battlefield_Modifier_Ability><Battlefield_Modifier_Ability>
<Disable_Reinforcement_Vulnerability>Yes</Disable_Reinforcement_Vulnerability></Battlefield_Modifier_Ability>
</Abilities></SpaceUnit>
<SpaceUnit Name="Capital"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Space_Layer>Capital</Space_Layer>
<Tactical_Health>500</Tactical_Health><Custom_Hard_XExtent>60</Custom_Hard_XExtent>
<Custom_Hard_YExtent>20</Custom_Hard_YExtent></SpaceUnit>
<SpaceUnit Name="Super"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Space_Layer>SuperCapital</Space_Layer>
<Tactical_Health>900</Tactical_Health><Custom_Hard_XExtent>60</Custom_Hard_XExtent>
<Custom_Hard_YExtent>20</Custom_Hard_YExtent></SpaceUnit>
<SpaceUnit Name="Gunboat"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Space_Layer>Corvette|Frigate</Space_Layer>
<Tactical_Health>150</Tactical_Health><Custom_Hard_XExtent>20</Custom_Hard_XExtent>
<Custom_Hard_YExtent>10</Custom_Hard_YExtent></SpaceUnit>
<SpaceUnit Name="Drift"><Behavior>SPACE_OBSTACLE</Behavior><Space_Layer>StaticObject</Space_Layer>
<Space_Obstacle_Radius>50</Space_Obstacle_Radius><Space_Obstacle_Offset>0, 80, 0</Space_Obstacle_Offset></SpaceUnit>
<Squadron Name="Long_Squadron"><Squadron_Units>Wing, Wing</Squadron_Units><Squadron_Offsets>-60, 0</Squadron_Offsets>
<Squadron_Offsets>0, 0</Squadron_Offsets></Squadron>
<Squadron Name="Layered_Squadron"><Space_Layer>Frigate</Space_Layer><Squadron_Units>Wing</Squadron_Units>
<Squadron_Offsets>0, 0</Squadron_Offsets></Squadron>
<SpaceUnit Name="Escort_Company"><Company_Units>Frigate</Company_Units><Abilities SubObjectList="Yes">
<Combat_Bonus_Ability Name="Escort"><Activation_Style>Space_Automatic</Activation_Style>
<Damage_Bonus_Percentage>0.25</Damage_Bonus_Percentage><Applicable_Unit_Types>Frigate</Applicable_Unit_Types>
</Combat_Bonus_Ability></Abilities></SpaceUnit>
<Projectile Name="Bolt"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage>
<Projectile_Category>LASER</Projectile_Category></Projectile></Units>"#;

/// The Empire may field 4; the Rebels nothing of their own.
const FACTIONS: &str = r#"<Factions>
<Faction Name="Empire"><Space_Tactical_Unit_Cap>4</Space_Tactical_Unit_Cap></Faction>
<Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#;

pub(super) fn database_with(constants: &str) -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
        ("Factions.xml", FACTIONS.to_owned()),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("Units.xml", UNITS.to_owned()),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

pub(super) fn database() -> Database {
    database_with("")
}

/// The Empire's players 1 and 3, allies, and the Rebels' player 2, the fog off.
pub(super) fn world(database: &Database) -> World {
    let player = |id, team| PlayerEntry { id, team, ..PlayerEntry::default() };
    let setup = Setup {
        seed: 7,
        min: [-20_000.0; 2],
        max: [20_000.0; 2],
        teams: vec![
            TeamSetup { faction: "Empire".to_owned(), ..TeamSetup::default() },
            TeamSetup { faction: "Rebel".to_owned(), ..TeamSetup::default() },
        ],
        players: vec![player(1, 0), player(2, 1), player(3, 0)],
        ..Setup::default()
    };
    let mut world = World::set_up(database, &setup).unwrap();
    world.fog = false;
    world
}

/// A unit of a type for a player where it stands and heads, by its place.
pub(super) fn unit(world: &mut World, database: &Database, name: &str, player: i32, at: [f64; 3]) -> usize {
    let id = world.spawn(database, &database.object_type(name).unwrap(), player, at).unwrap();
    let place = world.place_of(id).unwrap();
    world.units[place].z = 0.0;
    place
}

/// What a player brings in from hyperspace, by its number.
pub(super) fn jumping(world: &mut World, database: &Database, name: &str, player: i32, at: [f64; 3]) -> u32 {
    world.spawn_from_hyperspace(database, &database.object_type(name).unwrap(), player, at).unwrap()
}

/// A tenth of a second of the units' turns.
fn turn(world: &mut World, database: &Database) {
    world.time += 0.1;
    world.update_units(database, 0.1);
}

fn jump(frame: f64, to: [f64; 2], heading: f64, shown: bool) -> Option<Jump> {
    Some(Jump { frame, to, heading, shown })
}

fn place(world: &World, place: usize) -> [f64; 2] {
    [world.units[place].x, world.units[place].y]
}

/// An ion hit past the shields, which no armour here changes.
fn ion() -> Hit {
    Hit { damage_type: "Damage_Ion".to_owned(), shields: false, ..Hit::default() }
}

const LATER: Option<Vulnerable> = Some(Vulnerable { until: 15.0, factor: -3.0 });

#[test]
fn a_ship_jumps_in_from_far_behind_along_its_heading_shows_at_frame_35_and_lands_after_150() {
    let database = database();
    let mut world = world(&database);
    let id = jumping(&mut world, &database, "Frigate", 1, [1000.0, 500.0, 0.5]);
    let at = world.place_of(id).unwrap();
    let to = [1000.0, 500.0];
    assert_eq!(place(&world, at), [-8_481.190_728_787_577, -4_679.598_101_820_516]);
    assert_eq!((world.units[at].hyper, world.units[at].vulnerable), (jump(0.0, to, 0.5, false), LATER));
    // Each step is three frames: still until frame 25, then fast; shown from 35; landed at 150.
    let seen: [(usize, [f64; 2], Option<Jump>); 8] = [
        (1, [-8_481.190_728_787_577, -4_679.598_101_820_516], jump(3.0, to, 0.5, false)),
        (8, [-8_481.190_728_787_577, -4_679.598_101_820_516], jump(24.0, to, 0.5, false)),
        (9, [-7_164.816_885_952_017, -3_960.459_793_914_211_3], jump(27.0, to, 0.5, false)),
        (11, [-3_215.695_357_445_34, -1_803.044_870_195_297_8], jump(33.0, to, 0.5, false)),
        (12, [-1_327.942_134_938_990_9, -771.760_584_529_439_9], jump(36.0, to, 0.5, true)),
        (30, [706.440_507_283_208_5, 339.627_718_211_536_7], jump(90.0, to, 0.5, true)),
        (49, [999.947_182_530_998_1, 499.971_145_685_177], jump(147.0, to, 0.5, true)),
        (50, to, None),
    ];
    let mut steps = 0;
    for (step, expected, hyper) in seen {
        while steps < step {
            turn(&mut world, &database);
            steps += 1;
        }
        assert_eq!((step, place(&world, at), world.units[at].hyper), (step, expected, hyper));
    }
}

#[test]
fn held_jumps_wait_and_what_cannot_move_comes_in_where_it_is() {
    let database = database();
    let mut world = world(&database);
    let id = jumping(&mut world, &database, "Frigate", 1, [0.0, 0.0, PI]);
    let at = world.place_of(id).unwrap();
    world.hold_hyperspace = true;
    for _ in 0..5 {
        turn(&mut world, &database);
    }
    let behind = [10_803.759_259_259_26, -1.323_078_919_561_043_2e-12];
    assert_eq!((place(&world, at), world.units[at].hyper), (behind, jump(0.0, [0.0; 2], PI, false)));
    world.hold_hyperspace = false;
    turn(&mut world, &database);
    assert_eq!((place(&world, at), world.units[at].hyper), (behind, jump(3.0, [0.0; 2], PI, false)));
    let platform = jumping(&mut world, &database, "Platform", 1, [300.0, 300.0, 0.0]);
    let platform = world.place_of(platform).unwrap();
    let unit = &world.units[platform];
    assert_eq!(([unit.x, unit.y], unit.hyper, unit.vulnerable), ([300.0; 2], None, None));
}

#[test]
fn a_squadron_s_fighters_jump_together_as_it_counts_five_seconds_down_standing_at_their_middle() {
    let database = database();
    let mut world = world(&database);
    jumping(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let fighters = world.squads[0].fighters.clone();
    let places: Vec<usize> = fighters.iter().map(|&id| world.place_of(id).unwrap()).collect();
    let squad = |world: &World| (world.squads[0].hyper, [world.squads[0].x, world.squads[0].y]);
    let state = |world: &World| places.iter().map(|&at| (place(world, at), world.units[at].hyper)).collect::<Vec<_>>();
    assert_eq!((squad(&world), world.squads[0].alone), ((5.0, [0.0; 2]), true));
    let tos = [[0.0, 0.0], [-20.0, 30.0]];
    let starting = [-10_803.759_259_259_26, -10_823.759_259_259_26];
    let fighter = |at: usize, x: f64, frame: Option<f64>| {
        ([x, tos[at][1]], frame.and_then(|frame| jump(frame, tos[at], 0.0, frame >= 35.0)))
    };
    assert_eq!(state(&world), vec![fighter(0, starting[0], Some(0.0)), fighter(1, starting[1], Some(0.0))]);
    assert!(places.iter().all(|&at| world.units[at].vulnerable == LATER));
    let seen = [
        (1, 4.9, [-10_813.759_259_259_26, 15.0], starting, Some(3.0)),
        (
            12,
            3.800_000_000_000_003_4,
            [-2_662.675_925_925_926, 15.0],
            [-2_652.675_925_925_926, -2_672.675_925_925_926],
            Some(36.0),
        ),
        (
            49,
            0.100_000_000_000_001_03,
            [-10.060_185_185_184_31, 15.0],
            [-0.060_185_185_184_309_375, -20.060_185_185_184_31],
            Some(147.0),
        ),
        (50, 1.026_956_297_778_269_8e-15, [-10.0, 15.0], [0.0, -20.0], None),
        (51, 0.0, [-10.0, 15.0], [0.0, -20.0], None),
    ];
    let mut steps = 0;
    for (step, left, middle, xs, frame) in seen {
        while steps < step {
            turn(&mut world, &database);
            world.update_squad(&database, 0, 0.1);
            steps += 1;
        }
        assert_eq!((step, squad(&world)), (step, (left, middle)));
        assert_eq!(state(&world), vec![fighter(0, xs[0], frame), fighter(1, xs[1], frame)]);
    }
}

#[test]
fn a_ship_that_shows_scans_and_fires_while_it_finishes_its_jump() {
    let database = database();
    let mut world = world(&database);
    let foe = unit(&mut world, &database, "Gunner", 2, [-1200.0, 0.0, PI]);
    let gunner = jumping(&mut world, &database, "Gunner", 1, [0.0; 3]);
    let at = world.place_of(gunner).unwrap();
    let mut seen = Vec::new();
    for _ in 0..24 {
        world.update_sight(&database);
        turn(&mut world, &database);
        let targets: Vec<Option<u32>> = world.projectiles.iter().map(|shot| shot.target).collect();
        seen.push((world.units[at].scan_timer, world.units[at].target, world.units[foe].target, targets));
    }
    let (first_draw, second_draw) = (0.154_569_637_612_439_7, 0.447_562_347_538_769_3);
    // Its timer stands still until it shows at the twelfth step.
    assert!(seen[..11].iter().all(|step| *step == (first_draw, None, None, vec![])));
    assert_eq!(seen[11], (0.054_569_637_612_439_686, None, None, vec![]));
    assert_eq!(seen[12], (second_draw, Some(1), None, vec![]));
    assert_eq!(seen[15], (0.147_562_347_538_769_23, Some(1), Some(gunner), vec![]));
    assert_eq!(seen[17], (0.547_562_497_807_666_7, Some(1), Some(gunner), vec![Some(gunner)]));
    assert_eq!(seen[18], (0.447_562_497_807_666_77, Some(1), Some(gunner), vec![Some(gunner), Some(1)]));
    assert_eq!(seen[23].0, 0.580_105_163_389_816_9);
    assert_eq!(world.units[at].hyper.map(|jump| jump.shown), Some(true));
}

#[test]
fn what_jumps_in_takes_no_harm_then_four_times_its_damage_until_its_vulnerability_runs_out() {
    let database = database();
    let mut world = world(&database);
    let id = jumping(&mut world, &database, "Frigate", 1, [0.0; 3]);
    let at = world.place_of(id).unwrap();
    world.damage(&database, id, 10.0, &ion());
    assert_eq!(world.units[at].health, 400.0);
    for _ in 0..50 {
        turn(&mut world, &database);
    }
    world.damage(&database, id, 10.0, &ion());
    assert_eq!((world.time, world.units[at].health, world.units[at].vulnerable), (4.999_999_999_999_998, 360.0, LATER));
    world.time = 15.0;
    world.damage(&database, id, 10.0, &ion());
    assert_eq!((world.units[at].health, world.units[at].vulnerable), (350.0, None));
}

#[test]
fn a_side_s_type_that_spares_its_arrivals_spares_its_own_player_s_and_where_it_says_its_allies() {
    let database = database();
    for (name, owner, expected) in
        [("Deployer", 1, None), ("Deployer", 3, LATER), ("Fleet_Deployer", 3, None), ("Fleet_Deployer", 2, LATER)]
    {
        let mut world = world(&database);
        unit(&mut world, &database, name, owner, [2000.0, 2000.0, 0.0]);
        let id = jumping(&mut world, &database, "Frigate", 1, [0.0; 3]);
        assert_eq!((name, owner, world.unit(id).unwrap().vulnerable), (name, owner, expected));
    }
}

#[test]
fn the_constants_set_the_vulnerability_s_time_and_modifier_and_none_where_either_is_none() {
    let none = |constants: &str| {
        let database = database_with(constants);
        let mut world = world(&database);
        let id = jumping(&mut world, &database, "Frigate", 1, [0.0; 3]);
        world.unit(id).unwrap().vulnerable
    };
    assert_eq!(none("<Space_Elevated_Vulnerability_Duration>0</Space_Elevated_Vulnerability_Duration>"), None);
    assert_eq!(none("<Space_Elevated_Vulnerability_Factor>0</Space_Elevated_Vulnerability_Factor>"), None);
    let database = database_with(
        "<Space_Elevated_Vulnerability_Duration>4</Space_Elevated_Vulnerability_Duration>\
         <Space_Elevated_Vulnerability_Factor>-0.5</Space_Elevated_Vulnerability_Factor>",
    );
    let mut world = world(&database);
    world.time = 2.0;
    let id = jumping(&mut world, &database, "Frigate", 1, [0.0; 3]);
    let at = world.place_of(id).unwrap();
    world.hold_hyperspace = true;
    if let Some(jump) = &mut world.units[at].hyper {
        jump.shown = true;
    }
    world.damage(&database, id, 10.0, &ion());
    let unit = &world.units[at];
    assert_eq!((unit.vulnerable, unit.health), (Some(Vulnerable { until: 6.0, factor: -0.5 }), 385.0));
}

#[test]
fn an_ally_s_type_spares_arrivals_where_any_of_its_abilities_says_so_for_allies_but_not_once_it_is_dead() {
    let database = database();
    for (name, dead, expected) in [("Twin_Deployer", false, None), ("Fleet_Deployer", true, LATER)] {
        let mut world = world(&database);
        let deployer = unit(&mut world, &database, name, 3, [2000.0, 2000.0, 0.0]);
        world.units[deployer].dead = dead;
        let id = jumping(&mut world, &database, "Frigate", 1, [0.0; 3]);
        assert_eq!((name, world.unit(id).unwrap().vulnerable), (name, expected));
    }
}

#[test]
fn a_squadron_already_out_jumps_alone_and_only_its_live_fighters_are_made_vulnerable() {
    let database = database();
    let mut world = world(&database);
    let kind = database.object_type("Wing_Squadron").unwrap();
    let id = world.spawn(&database, &kind, 1, [0.0; 3]).unwrap();
    world.squads[0].alone = false;
    let fighters: Vec<usize> = world.squads[0].fighters.iter().map(|&id| world.place_of(id).unwrap()).collect();
    world.units[fighters[1]].dead = true;
    world.start_hyperspace(&database, id);
    assert_eq!((world.squads[0].alone, world.squads[0].hyper), (true, 5.0));
    assert_eq!([world.units[fighters[0]].vulnerable, world.units[fighters[1]].vulnerable], [LATER, None]);
}

#[test]
fn a_unit_turned_while_it_jumps_still_comes_along_the_jump_s_way() {
    let database = database();
    let mut world = world(&database);
    let id = jumping(&mut world, &database, "Frigate", 1, [0.0; 3]);
    let at = world.place_of(id).unwrap();
    turn(&mut world, &database);
    world.units[at].heading = 1.0;
    for _ in 0..10 {
        turn(&mut world, &database);
    }
    assert_eq!(
        (place(&world, at), world.units[at].hyper),
        ([-4_803.759_259_259_259, 0.0], jump(33.0, [0.0; 2], 0.0, false))
    );
}

#[test]
fn a_shown_jumping_ship_whose_scan_timer_runs_out_exactly_scans() {
    let database = database();
    let mut world = world(&database);
    let id = jumping(&mut world, &database, "Gunner", 1, [0.0; 3]);
    let at = world.place_of(id).unwrap();
    if let Some(jump) = &mut world.units[at].hyper {
        jump.shown = true;
    }
    world.units[at].scan_timer = 0.1;
    turn(&mut world, &database);
    assert_eq!(world.units[at].scan_timer, 0.461_827_855_044_975_9);
}

#[test]
fn the_vulnerability_s_modifier_is_held_to_its_limit_and_stacks_in_the_first_category() {
    let shown = |world: &mut World, database: &Database| {
        let id = jumping(world, database, "Frigate", 1, [0.0; 3]);
        let at = world.place_of(id).unwrap();
        if let Some(jump) = &mut world.units[at].hyper {
            jump.shown = true;
        }
        (id, at)
    };
    let held = database_with("<Space_Elevated_Vulnerability_Factor>0.9</Space_Elevated_Vulnerability_Factor>");
    let mut capped = world(&held);
    let (id, at) = shown(&mut capped, &held);
    capped.damage(&held, id, 10.0, &ion());
    let factor = Some(Vulnerable { until: 15.0, factor: 0.9 });
    assert_eq!((capped.units[at].health, capped.units[at].vulnerable), (397.5, factor));
    let database = database();
    let mut world = world(&database);
    let (id, at) = shown(&mut world, &database);
    world.units[at].combat_mods.set(Mod::Defense, 0.0, ModSource::Projectile(0), 0.5);
    world.damage(&database, id, 10.0, &ion());
    assert_eq!(world.units[at].health, 395.0);
}
