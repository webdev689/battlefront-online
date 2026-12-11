//! Tactical superweapons (`tacticalsuperweapon.js`): which types are one and what they fire at; the planet and whether
//! it may be destroyed; a superweapon taken and placed by its first turn, at its distance along the line to the
//! nearest target (in range at once where it defends, else closing on it, warned of at marks of seconds from range);
//! fired by a player's order, powering up, firing, destroying the target and the planet, putting down what the target
//! leaves, and done; a firing cut short let go; and the orders refused. Every value expected is the reference's own,
//! on the same units, with the port's mends (see The world: tactical superweapons).

use std::collections::BTreeMap;

use space::{
    Event, SuperweaponPlanet, TacticalSuperweapons, Transform, World, is_superweapon_target, is_tactical_superweapon,
};
use xml::Database;

use crate::moving::{unit, world};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Death_Star"><Behavior>STARSHIP_LOCOMOTOR, TACTICAL_SUPER_WEAPON</Behavior>
<Tactical_Health>5000</Tactical_Health><Max_Speed>4</Max_Speed><Max_Thrust>1</Max_Thrust>
<TSW_Start_Distance_From_Target>2000</TSW_Start_Distance_From_Target>
<TSW_Attack_Distance_From_Target>1000</TSW_Attack_Distance_From_Target>
<TSW_Z_Adjust_Relative_To_Target_Pos>50</TSW_Z_Adjust_Relative_To_Target_Pos>
<TSW_Power_Up_Countdown_Seconds>0.1</TSW_Power_Up_Countdown_Seconds>
<TSW_Attack_Anim_Duration_Seconds>0.05</TSW_Attack_Anim_Duration_Seconds>
<TSW_Explosion_Debris_Creation_Frame_Delay>2.7</TSW_Explosion_Debris_Creation_Frame_Delay>
<TSW_Post_Destruction_Wait_Frames>1.9</TSW_Post_Destruction_Wait_Frames>
<TSW_MusicEvent_Activation_Start>Doom_Music</TSW_MusicEvent_Activation_Start></SpaceUnit>
<SpaceUnit Name="Level_Star"><Behavior>tactical_super_weapon</Behavior><Tactical_Health>5000</Tactical_Health>
<Max_Speed>4</Max_Speed><Max_Thrust>1</Max_Thrust><TSW_Start_Distance_From_Target>2000</TSW_Start_Distance_From_Target>
<TSW_Attack_Distance_From_Target>1000</TSW_Attack_Distance_From_Target>
<TSW_Start_Pos_Match_Targets_Z>Yes</TSW_Start_Pos_Match_Targets_Z></SpaceUnit>
<SpaceUnit Name="Quick_Star"><Behavior>TACTICAL_SUPER_WEAPON</Behavior><Tactical_Health>5000</Tactical_Health>
<TSW_Start_Distance_From_Target>2000</TSW_Start_Distance_From_Target>
<TSW_Attack_Distance_From_Target>1000</TSW_Attack_Distance_From_Target>
<TSW_Power_Up_Countdown_Seconds>4.1</TSW_Power_Up_Countdown_Seconds>
<TSW_Attack_Anim_Duration_Seconds>-0.51</TSW_Attack_Anim_Duration_Seconds></SpaceUnit>
<SpaceUnit Name="Even_Star"><Behavior>TACTICAL_SUPER_WEAPON</Behavior><Tactical_Health>5000</Tactical_Health>
<Max_Speed>4</Max_Speed><Max_Thrust>1</Max_Thrust><TSW_Start_Distance_From_Target>1890</TSW_Start_Distance_From_Target>
<TSW_Attack_Distance_From_Target>1000</TSW_Attack_Distance_From_Target>
<TSW_Start_Pos_Match_Targets_Z>Yes</TSW_Start_Pos_Match_Targets_Z></SpaceUnit>
<SpaceUnit Name="Swift_Star"><Behavior>TACTICAL_SUPER_WEAPON</Behavior><Tactical_Health>5000</Tactical_Health>
<Max_Speed>4.1</Max_Speed><Max_Thrust>1</Max_Thrust><TSW_Start_Distance_From_Target>1890</TSW_Start_Distance_From_Target>
<TSW_Attack_Distance_From_Target>1000</TSW_Attack_Distance_From_Target>
<TSW_Start_Pos_Match_Targets_Z>Yes</TSW_Start_Pos_Match_Targets_Z></SpaceUnit>
<SpaceUnit Name="Frigate_Ship"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health></SpaceUnit>
<SpaceProp Name="Planet_Target"><Behavior>DUMMY_TACTICAL_SUPER_WEAPON_TARGET</Behavior>
<Death_Explosions>Boom_A, Boom_B</Death_Explosions>
<Death_By_TSW_Replacements>Rubble, Missing, Dust</Death_By_TSW_Replacements></SpaceProp>
<SpaceProp Name="Bare_Target"><Behavior>DUMMY_TACTICAL_SUPER_WEAPON_TARGET</Behavior></SpaceProp>
<SpaceProp Name="Rock"><Behavior>SELECTABLE</Behavior></SpaceProp>
<SpaceProp Name="Boom_A"/><SpaceProp Name="Boom_B"/><SpaceProp Name="Rubble"/><SpaceProp Name="Dust"/>
<Planet Name="Homeworld"/>
<Planet Name="Sturdy_World"><Planet_Is_Destroyable_By_TSW>No</Planet_Is_Destroyable_By_TSW></Planet>
</Units>
"#;

fn database() -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", "<GameConstants/>"),
        (
            "Factions.xml",
            r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#,
        ),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        ("HardPointDataFiles.xml", "<Files/>"),
        ("Units.xml", UNITS),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.as_bytes().to_vec()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// A target: its type, where it stands, how it is turned and its scale.
type Placed<'a> = (&'a str, [f64; 3], [f64; 3], f64);

/// Gives the world its superweapons: a planet by its type and whether it is destroyed, the team defending it and the
/// map's targets.
fn install(
    world: &mut World,
    database: &Database,
    planet: Option<(&str, bool)>,
    defender: Option<i32>,
    targets: &[Placed<'_>],
) {
    let planet = planet
        .map(|(name, destroyed)| SuperweaponPlanet { kind: database.object_type(name).unwrap().place(), destroyed });
    let mut manager = TacticalSuperweapons::new(planet, defender);
    for &(name, [x, y, z], rotation, scale) in targets {
        manager.add_target(&database.object_type(name).unwrap(), Transform { x, y, z, rotation, scale });
    }
    world.install_tactical_superweapons(database, manager);
}

/// The planet's target at a place, unturned and of scale 1.
fn at(name: &str, place: [f64; 3]) -> Placed<'_> {
    (name, place, [0.0; 3], 1.0)
}

fn manager(world: &World) -> &TacticalSuperweapons {
    world.tactical_superweapons.as_ref().unwrap()
}

/// A superweapon's record: its state, whether placed, its target, the type it closed on, its speed, thrust, steps
/// left and distance from range, and whether it holds the victory back.
type Row = (u8, bool, Option<usize>, Option<String>, f64, f64, f64, f64, bool);

fn record(database: &Database, world: &World, place: usize) -> Row {
    let row = manager(world).record(world.units[place].id).unwrap();
    let kind = row.target_kind.map(|kind| database.types.at(kind).unwrap().name().to_owned());
    let numbers = (row.speed, row.acceleration, row.left, row.previous_distance);
    (row.state, row.initialized, row.target, kind, numbers.0, numbers.1, numbers.2, numbers.3, row.holding)
}

fn row(state: u8, target: Option<usize>, kind: Option<&str>, numbers: [f64; 4], holding: bool) -> Row {
    let [speed, acceleration, left, distance] = numbers;
    (state, true, target, kind.map(str::to_owned), speed, acceleration, left, distance, holding)
}

/// Where a unit stands and the way it heads.
fn place(world: &World, place: usize) -> [f64; 4] {
    let unit = &world.units[place];
    [unit.x, unit.y, unit.z, unit.heading]
}

/// What the superweapons told since last asked, in words, the rest of the world's events let go.
fn told(database: &Database, world: &mut World) -> Vec<String> {
    let name = |kind: usize| database.types.at(kind).unwrap().name().to_owned();
    let one = |event: Event| match event {
        Event::SuperweaponCamera { unit, target } => Some(format!("camera {unit} {target}")),
        Event::SuperweaponMusic { name } => Some(format!("music {name}")),
        Event::SuperweaponVoice { unit, threshold } => Some(format!("voice {unit} {threshold}")),
        Event::SuperweaponReplacement { kind, at, explosion } => {
            let [r0, r1, r2] = at.rotation;
            let numbers = format!("{} {} {} {r0} {r1} {r2} {}", at.x, at.y, at.z, at.scale);
            Some(format!("replace {} {numbers} {explosion}", name(kind)))
        }
        Event::SuperweaponTargetGone { target } => Some(format!("gone {target}")),
        Event::SuperweaponReset => Some("reset".to_owned()),
        Event::PlanetDestroyed { by } => Some(format!("planet {by}")),
        _ => None,
    };
    std::mem::take(&mut world.events).into_iter().filter_map(one).collect()
}

fn update(world: &mut World, database: &Database) {
    world.update_tactical_superweapons(database);
}

#[test]
fn a_planet_may_be_destroyed_where_it_stands_and_its_type_lets_it_and_only_targets_are_taken() {
    let database = database();
    let kinds = ["Death_Star", "Level_Star", "Frigate_Ship", "Planet_Target", "Rock"].map(|name| {
        let kind = database.object_type(name).unwrap();
        (is_tactical_superweapon(&kind), is_superweapon_target(&kind))
    });
    assert_eq!(kinds, [(true, false), (true, false), (false, false), (false, true), (false, false)]);
    let targets = [at("Planet_Target", [0.0; 3]), at("Rock", [1.0; 3]), at("Bare_Target", [5.0; 3])];
    let mut world = world(&database);
    install(&mut world, &database, Some(("Homeworld", false)), None, &targets);
    let names: Vec<&str> =
        manager(&world).targets.iter().map(|target| database.types.at(target.kind).unwrap().name()).collect();
    assert_eq!((names, manager(&world).eligible(&database)), (vec!["Planet_Target", "Bare_Target"], true));
    for (planet, expected) in
        [(None, (false, 1)), (Some(("Sturdy_World", false)), (false, 1)), (Some(("Homeworld", true)), (false, 0))]
    {
        let mut world = crate::moving::world(&database);
        install(&mut world, &database, planet, None, &[at("Planet_Target", [0.0; 3])]);
        assert_eq!((manager(&world).eligible(&database), manager(&world).targets.len()), expected, "{planet:?}");
    }
}

#[test]
fn the_standing_superweapons_are_taken_when_installed_and_made_and_the_first_standing_is_found() {
    let database = database();
    let mut world = world(&database);
    let frigate = unit(&mut world, &database, "Frigate_Ship", 1, [0.0; 3]);
    let star = unit(&mut world, &database, "Death_Star", 1, [-1000.0, 500.0, 0.0]);
    let dead = unit(&mut world, &database, "Death_Star", 2, [0.0; 3]);
    world.units[dead].dead = true;
    install(&mut world, &database, Some(("Homeworld", false)), None, &[at("Planet_Target", [0.0, 0.0, 100.0])]);
    let made = unit(&mut world, &database, "Level_Star", 2, [3000.0, 0.0, 0.0]);
    let ids = [frigate, star, dead, made].map(|place| world.units[place].id);
    assert_eq!(ids, [1, 2, 3, 4]);
    let taken: Vec<u32> = manager(&world).records.iter().map(|record| record.unit).collect();
    assert_eq!(taken, [2, 4]);
    let first = [None, Some(1), Some(2)].map(|player| world.first_superweapon(player));
    assert_eq!(first, [Some(2), Some(2), None]);
    world.units[star].dead = true;
    assert_eq!([None, Some(2)].map(|player| world.first_superweapon(player)), [Some(4), Some(4)]);
}

#[test]
fn an_attacker_is_set_at_its_start_distance_closes_warned_of_and_slows_in_range_then_fires_and_destroys_the_planet() {
    let database = database();
    let mut world = world(&database);
    let star = unit(&mut world, &database, "Death_Star", 1, [-1000.0, 500.0, 0.0]);
    let turned = ("Planet_Target", [0.0, 0.0, 100.0], [0.0, 0.0, 30.0], 2.0);
    install(
        &mut world,
        &database,
        Some(("Homeworld", false)),
        Some(1),
        &[turned, at("Planet_Target", [5000.0, 0.0, 0.0])],
    );
    assert_eq!(record(&database, &world, star), (0, false, None, None, 0.0, 0.0, 0.0, 0.0, false));
    told(&database, &mut world);
    update(&mut world, &database);
    let kind = Some("Planet_Target");
    assert_eq!(record(&database, &world, star), row(3, Some(0), kind, [0.0, 1.0, 0.0, 996.166_933_386_280_3], false));
    let placed = [-1_781.741_577_148_437_5, 890.870_788_574_218_8, -28.174_163_818_359_375, -0.463_647_609_000_806_1];
    assert_eq!((place(&world, star), manager(&world).frame, told(&database, &mut world)), (placed, 1, vec![]));
    let mut steps = 1;
    let mut heard = Vec::new();
    while manager(&world).record(1).unwrap().state == 3 && steps < 2000 {
        update(&mut world, &database);
        steps += 1;
        heard.extend(told(&database, &mut world).into_iter().map(|said| (steps, said)));
    }
    assert_eq!(heard, [(42, "voice 1 5".to_owned()), (253, "voice 1 0".to_owned())]);
    assert_eq!(record(&database, &world, star), row(4, Some(0), kind, [4.0, -1.0, 0.0, 0.0], false));
    let in_range = [-887.378_295_898_437_5, 443.689_147_949_218_75, 36.164_283_752_441_406, -0.463_647_609_000_806_1];
    assert_eq!(place(&world, star), in_range);
    for _ in 0..5 {
        update(&mut world, &database);
    }
    assert_eq!(record(&database, &world, star), row(4, Some(0), kind, [0.0, -1.0, 0.0, 0.0], false));
    let slowed = [-882.022_827_148_437_5, 441.011_413_574_218_75, 36.549_545_288_085_94, -0.463_647_609_000_806_1];
    assert_eq!((place(&world, star), manager(&world).ready(1)), (slowed, true));
    let commands = [world.command_superweapon(&database, 1, 2), world.command_superweapon(&database, 1, 1)];
    assert_eq!((commands, manager(&world).commands.len()), ([false, true], 1));
    let left = [2.0, 1.0, 0.0, 0.0, 1.0, 0.0, 2.0, 1.0, 1.0, 0.0, 0.0, 0.0];
    let states = [5, 5, 6, 7, 8, 9, 10, 10, 12, 13, 0, 0];
    let remains = |name: &str, explosion: bool| format!("replace {name} 0 0 100 0 0 30 2 {explosion}");
    for (step, (state, left)) in states.into_iter().zip(left).enumerate() {
        update(&mut world, &database);
        let holding = (1..10).contains(&step);
        let (target, kind) = if state == 0 { (None, None) } else { (Some(0), kind) };
        let expected = row(state, target, kind, [0.0, -1.0, left, 0.0], holding || step == 0);
        assert_eq!(record(&database, &world, star), expected, "step {step}");
        let depth = if step < 10 { 1 } else { 0 };
        let said = match step {
            0 => vec!["camera 1 0".to_owned(), "music Doom_Music".to_owned()],
            6 => vec![remains("Boom_B", true), "gone 0".to_owned(), "planet 1".to_owned()],
            8 => vec![remains("Rubble", false), remains("Dust", false)],
            10 => vec!["reset".to_owned(), "music ".to_owned()],
            _ => vec![],
        };
        assert_eq!((manager(&world).disable_depth, told(&database, &mut world)), (depth, said), "step {step}");
        let fallen = step >= 6;
        let ended = (
            manager(&world).destroyed,
            manager(&world).destroyer,
            manager(&world).targets.iter().map(|target| target.dead).collect::<Vec<_>>(),
        );
        assert_eq!(ended, (fallen, fallen.then_some(1), vec![fallen, false]), "step {step}");
    }
    let after = (
        manager(&world).eligible(&database),
        world.command_superweapon(&database, 1, 1),
        world.approach_superweapon(&database, 1),
    );
    assert_eq!((after, world.units[star].target, manager(&world).frame), ((false, false, false), None, 270));
}

#[test]
fn a_defender_is_set_at_its_attack_distance_in_range_at_once_and_puts_down_what_its_target_leaves() {
    let database = database();
    let mut world = world(&database);
    let star = unit(&mut world, &database, "Death_Star", 2, [3000.0, 0.0, 0.0]);
    let level = unit(&mut world, &database, "Level_Star", 2, [0.0, -3000.0, 0.0]);
    world.units[level].z = 400.0;
    let targets = [at("Planet_Target", [0.0; 3]), at("Bare_Target", [0.0, -4000.0, 100.0])];
    install(&mut world, &database, Some(("Homeworld", false)), Some(1), &targets);
    update(&mut world, &database);
    let kind = Some("Planet_Target");
    let off = 1.249_219_725_039_324_7;
    assert_eq!(record(&database, &world, star), row(4, Some(0), kind, [0.0, 0.0, 0.0, off], false));
    assert_eq!(record(&database, &world, level), row(4, Some(1), Some("Bare_Target"), [0.0; 4], false));
    assert_eq!(
        [place(&world, star), place(&world, level)],
        [[1000.0, 0.0, 50.0, 0.0], [0.0, -3_042.173_828_125, 100.0, 0.0]]
    );
    assert_eq!(told(&database, &mut world), Vec::<String>::new());
    let fired = [world.fire_superweapon(&database, 1), world.fire_superweapon(&database, 2)];
    assert_eq!(
        (fired, record(&database, &world, star)),
        ([true, true], row(5, Some(0), kind, [0.0, 0.0, 3.0, off], true))
    );
    let said = ["camera 1 0", "music Doom_Music", "camera 2 1", "music "];
    assert_eq!((manager(&world).disable_depth, told(&database, &mut world)), (2, said.map(str::to_owned).to_vec()));
    let mut heard = Vec::new();
    for step in 0..10 {
        update(&mut world, &database);
        heard.extend(told(&database, &mut world).into_iter().map(|said| (step, said)));
        if step == 8 {
            assert_eq!(record(&database, &world, star), row(12, Some(0), kind, [0.0, 0.0, 1.0, off], true));
        }
    }
    let remains = |name: &str, explosion: bool| format!("replace {name} 0 0 0 0 0 0 1 {explosion}");
    let expected = [
        (4, "gone 1".to_owned()),
        (4, "planet 2".to_owned()),
        (6, remains("Boom_A", true)),
        (6, "gone 0".to_owned()),
        (7, "reset".to_owned()),
        (7, "music ".to_owned()),
        (8, remains("Rubble", false)),
        (8, remains("Dust", false)),
    ];
    assert_eq!(heard, expected);
}

#[test]
fn a_firing_cut_short_by_its_superweapon_falling_or_its_target_falling_lets_the_victory_go() {
    let database = database();
    let mut world = world(&database);
    let star = unit(&mut world, &database, "Death_Star", 2, [3000.0, 0.0, 0.0]);
    let other = unit(&mut world, &database, "Death_Star", 2, [-3000.0, 0.0, 0.0]);
    let targets = [at("Planet_Target", [0.0; 3]), at("Planet_Target", [-5000.0, 0.0, 0.0])];
    install(&mut world, &database, Some(("Homeworld", false)), Some(1), &targets);
    update(&mut world, &database);
    told(&database, &mut world);
    let fired = [world.fire_superweapon(&database, 1), world.fire_superweapon(&database, 2)];
    let said = ["camera 1 0", "music Doom_Music", "camera 2 1", "music Doom_Music"].map(str::to_owned).to_vec();
    assert_eq!((fired, manager(&world).disable_depth, told(&database, &mut world)), ([true, true], 2, said));
    world.units[star].dead = true;
    world.tactical_superweapons.as_mut().unwrap().targets[1].dead = true;
    update(&mut world, &database);
    let kind = Some("Planet_Target");
    let off = 1.249_219_725_039_324_7;
    assert_eq!(record(&database, &world, star), row(5, Some(0), kind, [0.0, 0.0, 3.0, off], false));
    assert_eq!(record(&database, &world, other), row(0, None, kind, [0.0, 0.0, 3.0, off], false));
    let said = ["reset", "music ", "reset", "music "].map(str::to_owned).to_vec();
    assert_eq!((manager(&world).disable_depth, told(&database, &mut world)), (0, said));
    update(&mut world, &database);
    assert_eq!((manager(&world).disable_depth, told(&database, &mut world)), (0, Vec::<String>::new()));
}

#[test]
fn orders_are_refused_out_of_turn_or_to_another_player_and_dropped_once_the_superweapon_falls() {
    let database = database();
    let mut world = world(&database);
    let star = unit(&mut world, &database, "Death_Star", 1, [-1000.0, 500.0, 0.0]);
    let neutral = unit(&mut world, &database, "Death_Star", -1, [100.0, 200.0, 0.0]);
    let lone = unit(&mut world, &database, "Level_Star", 3, [300.0, -400.0, 0.0]);
    install(&mut world, &database, Some(("Homeworld", false)), None, &[at("Planet_Target", [0.0; 3])]);
    let before = [world.fire_superweapon(&database, 1), world.approach_superweapon(&database, 2)];
    assert_eq!((before, world.approach_superweapon(&database, 1)), ([false, false], true));
    let closing = (2, false, Some(0), Some("Planet_Target".to_owned()), 0.0, 0.0, 0.0, 0.0, false);
    assert_eq!((record(&database, &world, star), world.approach_superweapon(&database, 1)), (closing, false));
    let commands = [(1, 1), (3, 1), (3, 3)].map(|(unit, player)| world.command_superweapon(&database, unit, player));
    let waiting: Vec<(u32, i32, bool)> =
        manager(&world).commands.iter().map(|command| (command.unit, command.player, command.approach)).collect();
    assert_eq!((commands, waiting), ([false, false, true], vec![(3, 3, true)]));
    update(&mut world, &database);
    let kind = Some("Planet_Target");
    assert_eq!(record(&database, &world, star), row(3, Some(0), kind, [0.0, 1.0, 0.0, 1_000.624_889_093_205], false));
    assert_eq!(record(&database, &world, neutral), row(0, None, None, [0.0; 4], false));
    assert_eq!(record(&database, &world, lone), row(3, Some(0), kind, [0.0, 1.0, 0.0, 1000.0], false));
    let places = [star, neutral, lone].map(|at| place(&world, at));
    let expected = [
        [-1_788.854_370_117_187_5, 894.427_185_058_593_8, 50.0, -0.463_647_609_000_806_1],
        [100.0, 200.0, 0.0, -2.034_443_935_795_702_7],
        [1_200.0, -1_600.0, 0.0, 2.214_297_435_588_181],
    ];
    assert_eq!((places, told(&database, &mut world)), (expected, vec![]));
    assert_eq!([(1, 1), (3, 3)].map(|(unit, player)| world.command_superweapon(&database, unit, player)), [false; 2]);

    let mut world = crate::moving::world(&database);
    let fallen = unit(&mut world, &database, "Death_Star", 1, [-1000.0, 500.0, 0.0]);
    install(&mut world, &database, Some(("Homeworld", false)), None, &[at("Planet_Target", [0.0; 3])]);
    assert_eq!((world.command_superweapon(&database, 1, 1), manager(&world).commands.len()), (true, 1));
    world.units[fallen].dead = true;
    update(&mut world, &database);
    let untouched = (0, false, None, None, 0.0, 0.0, 0.0, 0.0, false);
    assert_eq!(
        (record(&database, &world, fallen), manager(&world).commands.len(), manager(&world).frame),
        (untouched, 0, 1)
    );
    assert_eq!(told(&database, &mut world), Vec::<String>::new());
}

#[test]
fn with_no_target_a_superweapon_turns_to_the_maps_middle_and_with_none_the_step_counts_nothing() {
    let database = database();
    let mut world = world(&database);
    let star = unit(&mut world, &database, "Death_Star", 1, [300.0, -400.0, 0.0]);
    install(&mut world, &database, Some(("Sturdy_World", false)), None, &[]);
    update(&mut world, &database);
    let placed = (record(&database, &world, star), place(&world, star), world.command_superweapon(&database, 1, 1));
    assert_eq!(placed, (row(0, None, None, [0.0; 4], false), [300.0, -400.0, 0.0, 2.214_297_435_588_181], false));
    let mut world = crate::moving::world(&database);
    install(&mut world, &database, Some(("Homeworld", false)), None, &[]);
    update(&mut world, &database);
    assert_eq!(manager(&world).frame, 0);
}

#[test]
fn a_fallen_superweapon_neither_closes_nor_fires_where_the_reference_would() {
    let database = database();
    let mut world = world(&database);
    let star = unit(&mut world, &database, "Death_Star", 2, [3000.0, 0.0, 0.0]);
    install(&mut world, &database, Some(("Homeworld", false)), Some(1), &[at("Planet_Target", [0.0; 3])]);
    update(&mut world, &database);
    let idle = unit(&mut world, &database, "Death_Star", 1, [-3000.0, 0.0, 0.0]);
    told(&database, &mut world);
    world.units[star].dead = true;
    world.units[idle].dead = true;
    let asked = [world.fire_superweapon(&database, 1), world.approach_superweapon(&database, 2)];
    let in_range = row(4, Some(0), Some("Planet_Target"), [0.0, 0.0, 0.0, 1.249_219_725_039_324_7], false);
    let rows = [record(&database, &world, star), record(&database, &world, idle)];
    assert_eq!((asked, rows), ([false; 2], [in_range, (0, false, None, None, 0.0, 0.0, 0.0, 0.0, false)]));
    assert_eq!((manager(&world).disable_depth, told(&database, &mut world)), (0, Vec::<String>::new()));
}

#[test]
fn its_steps_are_counted_from_seconds_as_a_single_rounds_them_cut_toward_nothing_and_it_is_not_ready_as_it_fires() {
    let database = database();
    let mut world = world(&database);
    let quick = unit(&mut world, &database, "Quick_Star", 2, [3000.0, 0.0, 0.0]);
    install(&mut world, &database, Some(("Homeworld", false)), Some(1), &[at("Planet_Target", [0.0; 3])]);
    update(&mut world, &database);
    told(&database, &mut world);
    let kind = Some("Planet_Target");
    // 4.1 seconds are 123 steps, 30 times it being 122.99999999999999 but 123 as a single; -0.51 are -15.
    assert_eq!((world.fire_superweapon(&database, 1), manager(&world).ready(1)), (true, false));
    assert_eq!(record(&database, &world, quick), row(5, Some(0), kind, [0.0, 0.0, 123.0, 0.0], true));
    assert_eq!(told(&database, &mut world), ["camera 1 0", "music "].map(str::to_owned));
    update(&mut world, &database);
    assert_eq!(record(&database, &world, quick), row(5, Some(0), kind, [0.0, 0.0, 122.0, 0.0], true));
    for _ in 1..123 {
        update(&mut world, &database);
    }
    assert_eq!(record(&database, &world, quick), row(6, Some(0), kind, [0.0; 4], true));
    for (state, left) in [(7, 0.0), (8, -15.0), (9, 0.0)] {
        update(&mut world, &database);
        assert_eq!(record(&database, &world, quick), row(state, Some(0), kind, [0.0, 0.0, left, 0.0], true));
    }
}

#[test]
fn a_battle_without_superweapons_takes_none_and_one_installed_is_taken_once() {
    let database = database();
    let mut world = world(&database);
    unit(&mut world, &database, "Death_Star", 1, [-1000.0, 500.0, 0.0]);
    assert!(world.tactical_superweapons.is_none());
    install(&mut world, &database, Some(("Homeworld", false)), None, &[at("Planet_Target", [0.0; 3])]);
    world.add_tactical_superweapon(&database, 1);
    let taken: Vec<u32> = manager(&world).records.iter().map(|record| record.unit).collect();
    assert_eq!(taken, [1]);
}

#[test]
fn the_nearest_target_is_nearest_in_all_three_dimensions_the_first_of_any_as_near() {
    let database = database();
    let mut world = world(&database);
    let star = unit(&mut world, &database, "Death_Star", 1, [0.0; 3]);
    let targets = [at("Planet_Target", [100.0, 0.0, 500.0]), at("Planet_Target", [300.0, 0.0, 0.0])];
    let targets = [targets[0], targets[1], at("Planet_Target", [0.0, 300.0, 0.0])];
    install(&mut world, &database, Some(("Homeworld", false)), None, &targets);
    let closing = (2, false, Some(1), Some("Planet_Target".to_owned()), 0.0, 0.0, 0.0, 0.0, false);
    assert_eq!((world.approach_superweapon(&database, 1), record(&database, &world, star)), (true, closing));
}

#[test]
fn a_player_of_no_faction_name_is_of_the_neutral_side_and_finds_no_target() {
    let database = database();
    let mut world = world(&database);
    let star = unit(&mut world, &database, "Death_Star", 1, [0.0; 3]);
    world.player_mut(1).unwrap().faction_name = String::new();
    install(&mut world, &database, Some(("Homeworld", false)), None, &[at("Planet_Target", [300.0, 0.0, 0.0])]);
    let idle = (0, false, None, None, 0.0, 0.0, 0.0, 0.0, false);
    assert_eq!((world.approach_superweapon(&database, 1), record(&database, &world, star)), (false, idle));
}

#[test]
fn an_order_whose_superweapon_changed_hands_before_the_step_is_dropped() {
    let database = database();
    let mut world = world(&database);
    let star = unit(&mut world, &database, "Death_Star", 2, [3000.0, 0.0, 0.0]);
    install(&mut world, &database, Some(("Homeworld", false)), Some(1), &[at("Planet_Target", [0.0; 3])]);
    update(&mut world, &database);
    told(&database, &mut world);
    assert_eq!((world.command_superweapon(&database, 1, 2), manager(&world).commands.len()), (true, 1));
    world.units[star].player = 1;
    update(&mut world, &database);
    let in_range = row(4, Some(0), Some("Planet_Target"), [0.0, 0.0, 0.0, 1.249_219_725_039_324_7], false);
    let after = (record(&database, &world, star), manager(&world).disable_depth, manager(&world).commands.len());
    assert_eq!((after, told(&database, &mut world)), ((in_range, 0, 0), vec![]));
}

#[test]
fn a_superweapon_fallen_and_taken_off_the_map_as_it_fires_lets_the_victory_go() {
    let database = database();
    let mut world = world(&database);
    let star = unit(&mut world, &database, "Death_Star", 2, [3000.0, 0.0, 0.0]);
    install(&mut world, &database, Some(("Homeworld", false)), Some(1), &[at("Planet_Target", [0.0; 3])]);
    update(&mut world, &database);
    told(&database, &mut world);
    assert_eq!((world.fire_superweapon(&database, 1), manager(&world).disable_depth), (true, 1));
    told(&database, &mut world);
    world.units[star].dead = true;
    world.units.remove(star);
    update(&mut world, &database);
    let row = manager(&world).record(1).map(|record| (record.state, record.left, record.holding));
    let said = ["reset", "music "].map(str::to_owned).to_vec();
    assert_eq!((row, manager(&world).disable_depth, told(&database, &mut world)), (Some((5, 3.0, false)), 0, said));
}

#[test]
fn a_superweapon_standing_at_its_target_stays_there_raised_and_closes_from_there() {
    let database = database();
    let mut world = world(&database);
    let star = unit(&mut world, &database, "Death_Star", 1, [500.0, -200.0, 0.0]);
    install(&mut world, &database, Some(("Homeworld", false)), None, &[at("Planet_Target", [500.0, -200.0, 0.0])]);
    update(&mut world, &database);
    let closing = row(3, Some(0), Some("Planet_Target"), [0.0, 1.0, 0.0, 0.0], false);
    let placed = (record(&database, &world, star), place(&world, star), told(&database, &mut world));
    assert_eq!(placed, (closing, [500.0, -200.0, 50.0, 0.0], vec![]));
}

#[test]
fn its_top_speed_is_scaled_by_its_modifiers() {
    let database = database();
    let mut world = world(&database);
    let star = unit(&mut world, &database, "Even_Star", 1, [3000.0, 0.0, 0.0]);
    world.units[star].mods.speed = 0.5;
    install(&mut world, &database, Some(("Homeworld", false)), None, &[at("Planet_Target", [0.0; 3])]);
    for _ in 0..8 {
        update(&mut world, &database);
    }
    let closing = row(3, Some(0), Some("Planet_Target"), [2.0, 1.0, 0.0, 877.0], false);
    let moved = (record(&database, &world, star), place(&world, star), told(&database, &mut world));
    assert_eq!(moved, (closing, [1877.0, 0.0, 0.0, std::f64::consts::PI], vec![]));
}

/// Closes a superweapon of a type set 3,000 out on the x axis until it is in range: the steps it took, its record,
/// where it stands and what it was told, by step.
fn closed(database: &Database, name: &str) -> (usize, Row, [f64; 4], Vec<(usize, String)>) {
    let mut world = world(database);
    let star = unit(&mut world, database, name, 1, [3000.0, 0.0, 0.0]);
    install(&mut world, database, Some(("Homeworld", false)), None, &[at("Planet_Target", [0.0; 3])]);
    update(&mut world, database);
    let placed = row(3, Some(0), Some("Planet_Target"), [0.0, 1.0, 0.0, 890.0], false);
    assert_eq!(
        (record(database, &world, star), place(&world, star)),
        (placed, [1890.0, 0.0, 0.0, std::f64::consts::PI])
    );
    let (mut steps, mut heard) = (1, Vec::new());
    while manager(&world).record(1).unwrap().state == 3 && steps < 1000 {
        update(&mut world, database);
        steps += 1;
        heard.extend(told(database, &mut world).into_iter().map(|said| (steps, said)));
    }
    (steps, record(database, &world, star), place(&world, star), heard)
}

#[test]
fn it_is_warned_of_as_its_distance_from_range_comes_to_a_mark_and_in_range_as_it_starts_at_its_attack_distance() {
    let database = database();
    let kind = Some("Planet_Target");
    // At 4 a step its distance from range comes to 840 at step 15: 5 seconds from range, at 30 steps a second, and
    // 2 more. It starts step 226 at 1,000, its attack distance, and is in range.
    let heard = vec![(15, "voice 1 5".to_owned()), (226, "voice 1 0".to_owned())];
    let in_range = row(4, Some(0), kind, [4.0, -1.0, 0.0, 0.0], false);
    let half = std::f64::consts::PI;
    assert_eq!(closed(&database, "Even_Star"), (226, in_range, [996.0, 0.0, 0.0, half], heard));
    // A top speed of 4.1 is 4.099999904632568 as a single, which its speed comes to.
    let heard = vec![(10, "voice 1 5".to_owned()), (221, "voice 1 0".to_owned())];
    let in_range = row(4, Some(0), kind, [4.099_999_904_632_568, -1.0, 0.0, 0.0], false);
    assert_eq!(closed(&database, "Swift_Star"), (221, in_range, [994.405_273_437_5, 0.0, 0.0, half], heard));
}

#[test]
fn one_standing_at_its_target_with_nothing_raising_it_stays_there_in_range() {
    let database = database();
    let mut world = world(&database);
    let level = unit(&mut world, &database, "Level_Star", 1, [500.0, -200.0, 0.0]);
    install(&mut world, &database, Some(("Homeworld", false)), None, &[at("Planet_Target", [500.0, -200.0, 0.0])]);
    update(&mut world, &database);
    update(&mut world, &database);
    let in_range = row(4, Some(0), Some("Planet_Target"), [1.0, -1.0, 0.0, 0.0], false);
    let stood = (record(&database, &world, level), place(&world, level), told(&database, &mut world));
    assert_eq!(stood, (in_range, [500.0, -200.0, 0.0, 0.0], vec!["voice 1 0".to_owned()]));
}

#[test]
fn its_own_target_is_let_go_once_it_destroys_the_planets() {
    let database = database();
    let mut world = world(&database);
    let star = unit(&mut world, &database, "Death_Star", 2, [3000.0, 0.0, 0.0]);
    unit(&mut world, &database, "Frigate_Ship", 1, [0.0, 500.0, 0.0]);
    world.units[star].target = Some(2);
    install(&mut world, &database, Some(("Homeworld", false)), Some(1), &[at("Planet_Target", [0.0; 3])]);
    update(&mut world, &database);
    assert!(world.fire_superweapon(&database, 1));
    let mut targets = Vec::new();
    for _ in 0..7 {
        update(&mut world, &database);
        targets.push((manager(&world).record(1).unwrap().state, world.units[star].target));
    }
    let held = [5, 5, 6, 7, 8, 9].map(|state| (state, Some(2)));
    assert_eq!(targets, [&held[..], &[(10, None)]].concat());
}
