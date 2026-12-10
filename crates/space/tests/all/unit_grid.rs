//! The units filed by cell as a step begins, and found again through them, on a database built here; every value
//! expected is the reference's own `World`'s `near`, `nearestUnit`, `unitsAround` and `seekTarget` on the same units,
//! filed by `updateBegin`.

use std::collections::BTreeMap;

use xml::{Database, PrioritySets};

use space::{PlayerEntry, Setup, TeamSetup, UNIT_CELL, UNIT_PAD, Unit, World};

pub(super) fn database_with(constants: &str) -> Database {
    let files = files(constants);
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// The targeting priority sets: a hunter's, ranking hulks before ships.
pub(super) fn priority_sets() -> PrioritySets {
    let files = files("");
    PrioritySets::load(&|path| files.get(path).cloned())
}

fn files(constants: &str) -> BTreeMap<String, Vec<u8>> {
    [
        ("GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
        (
            "Factions.xml",
            r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#
                .to_owned(),
        ),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>".to_owned()),
        (
            "Units.xml",
            r#"<Units><SpaceUnit Name="Ship"><Behavior>STARSHIP_LOCOMOTOR</Behavior>
                <Tactical_Health>100</Tactical_Health></SpaceUnit>
                <SpaceUnit Name="Hulk"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
                <HardPoints>HP_Armor, HP_Engine</HardPoints></SpaceUnit>
                <SpaceUnit Name="Hunter"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
                <Targeting_Priority_Set>Hunt</Targeting_Priority_Set></SpaceUnit></Units>"#
                .to_owned(),
        ),
        (
            "HardPoints.xml",
            r#"<HardPoints><HardPoint Name="HP_Armor"><Health>50</Health><Is_Destroyable>Yes</Is_Destroyable></HardPoint>
                <HardPoint Name="HP_Engine"><Health>70</Health><Is_Destroyable>No</Is_Destroyable></HardPoint>
                </HardPoints>"#
                .to_owned(),
        ),
        ("TargetingPrioritySetFiles.xml", "<Files><File>Priorities.xml</File></Files>".to_owned()),
        (
            "Priorities.xml",
            r#"<Priority_Sets><Priority_Set Name="Hunt"><Attack_Priorities>Ship, 2, Hulk, 1</Attack_Priorities>
                </Priority_Set></Priority_Sets>"#
                .to_owned(),
        ),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect()
}

/// The Empire's players 1 and 3, allies, and the Rebels' player 2.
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
    World::set_up(database, &setup).unwrap()
}

/// A ship of a player at a point, by its place.
pub(super) fn ship(world: &mut World, database: &Database, player: i32, at: [f64; 3]) -> usize {
    let id = world.spawn(database, &database.object_type("Ship").unwrap(), player, at).unwrap();
    world.place_of(id).unwrap()
}

fn anyone(_: &Unit) -> bool {
    true
}

#[test]
fn near_lists_the_units_filed_within_reach_and_pad_in_their_order_then_those_made_since() {
    let database = database_with("");
    let mut world = world(&database);
    // Filed in cell 1, cell 0, cell 4 and cell -2 across.
    let places = [1500.0, 0.0, 5000.0, -1300.0].map(|x| ship(&mut world, &database, 1, [x, 0.0, 0.0]));
    // Every unit where none is filed yet.
    assert_eq!(world.near(0.0, 0.0, 0.0), [0, 1, 2, 3]);
    world.file_units();
    let later = ship(&mut world, &database, 2, [9000.0, 9000.0, 0.0]);
    world.units[places[1]].dead = true;
    // The pad reaches cell 1 from 700 across; the dead are listed too, the caller tests what it needs.
    assert_eq!(world.near(700.0, 0.0, 200.0), [places[0], places[1], later]);
    assert_eq!(world.near(300.0, 0.0, 200.0), [places[1], later]);
    assert_eq!(world.near(0.0, 0.0, 5000.0), [0, 1, 2, 3, later]);
    assert_eq!(world.near(f64::NAN, 0.0, 100.0), [later]);
    assert_eq!((UNIT_CELL, UNIT_PAD), (1024.0, 200.0));
}

/// The reference's `tools/test-space-proximity-range.mjs`: a script's reach far past the map, as the stock buoy's
/// 20,000,000, walks only the cells that hold units.
#[test]
fn a_reach_past_the_map_walks_only_the_cells_units_are_filed_in() {
    let database = database_with("");
    let mut world = world(&database);
    for at in [[-3000.0, 100.0, 0.0], [2000.0, -1500.0, 0.0], [500.0, 500.0, 0.0]] {
        ship(&mut world, &database, 1, at);
    }
    world.file_units();
    assert_eq!(world.near(0.0, 0.0, 100.0), [2]);
    assert_eq!(world.near(0.0, 0.0, 20_000_000.0), [0, 1, 2]);
}

#[test]
fn the_span_takes_each_live_units_cell_each_way_on_its_own() {
    let database = database_with("");
    let mut world = world(&database);
    ship(&mut world, &database, 1, [1500.0, 0.0, 0.0]);
    // Not a number down: counted across only, and filed nowhere.
    let odd = ship(&mut world, &database, 2, [-4000.0, f64::NAN, 0.0]);
    // Infinitely far down: counted both ways.
    ship(&mut world, &database, 2, [9000.0, f64::INFINITY, 0.0]);
    let dead = ship(&mut world, &database, 1, [50_000.0, 50_000.0, 0.0]);
    world.units[dead].dead = true;
    world.file_units();
    let grid = world.unit_grid.as_ref().unwrap();
    assert_eq!(grid.span(), [-4.0, 8.0, 0.0, f64::INFINITY]);
    assert!(world.near(-4000.0, 0.0, 0.0).iter().all(|&place| place != odd));
}

#[test]
fn the_nearest_unit_is_found_on_the_plane_ring_by_ring_of_equals_the_first() {
    let database = database_with("");
    let mut world = world(&database);
    // As near the point as each other, in cells 1 and 0 across: the first is found though its ring is looked at later.
    let first = ship(&mut world, &database, 1, [1048.0, 0.0, 0.0]);
    let second = ship(&mut world, &database, 1, [952.0, 0.0, 0.0]);
    // Nearest on the plane, far above it.
    let above = ship(&mut world, &database, 2, [1010.0, 0.0, 0.0]);
    world.units[above].z = 500.0;
    world.file_units();
    assert_eq!(world.nearest_unit(1000.0, 0.0, None, anyone), Some(above));
    assert_eq!(world.nearest_unit(1000.0, 0.0, Some(above), anyone), Some(first));
    assert_eq!(world.nearest_unit(1000.0, 0.0, Some(first), |unit| unit.player == 1), Some(second));
    world.units[above].dead = true;
    assert_eq!(world.nearest_unit(1000.0, 0.0, None, anyone), Some(first));
    assert_eq!(world.nearest_unit(1000.0, 0.0, None, |_| false), None);

    // The nearest in the point's own cell is 800 off; one in the next ring 250 off is still looked for.
    let mut world = self::world(&database);
    let own_cell = ship(&mut world, &database, 1, [900.0, 100.0, 0.0]);
    let next_ring = ship(&mut world, &database, 1, [-150.0, 100.0, 0.0]);
    world.file_units();
    assert_eq!(world.nearest_unit(100.0, 100.0, None, anyone), Some(next_ring));
    assert_eq!(world.nearest_unit(100.0, 100.0, Some(next_ring), anyone), Some(own_cell));
    // Those made since the step filed them are looked at too.
    let made = ship(&mut world, &database, 2, [100.0, 150.0, 0.0]);
    assert_eq!(world.nearest_unit(100.0, 100.0, None, anyone), Some(made));

    // Two filed in the same ring, two cells off, both moved near the point since: the whole ring is looked through.
    let mut world = self::world(&database);
    let first = ship(&mut world, &database, 1, [2100.0, 100.0, 0.0]);
    let second = ship(&mut world, &database, 1, [-1900.0, 100.0, 0.0]);
    world.file_units();
    (world.units[first].x, world.units[second].x) = (400.0, 150.0);
    assert_eq!(world.nearest_unit(100.0, 100.0, None, anyone), Some(second));
}

#[test]
fn units_around_either_point_are_looked_for_as_far_as_the_widest_hit_circle_reaches() {
    let database = database_with("");
    let mut world = world(&database);
    let wide = ship(&mut world, &database, 1, [1500.0, 0.0, 0.0]);
    let far = ship(&mut world, &database, 2, [5100.0, 0.0, 0.0]);
    let near = ship(&mut world, &database, 2, [0.0, 0.0, 0.0]);
    world.units[wide].hit_radius = 1000.0;
    world.file_units();
    assert_eq!(world.units_around(([0.0, 0.0], 100.0), None, anyone), [wide, near]);
    world.units[wide].hit_radius = 0.0;
    world.file_units();
    assert_eq!(world.units_around(([0.0, 0.0], 100.0), None, anyone), [near]);
    assert_eq!(world.units_around(([0.0, 0.0], 100.0), Some(([5000.0, 0.0], 0.0)), anyone), [far, near]);
    // Those made since that pass, after those filed; every unit that passes where none is filed yet.
    let made = ship(&mut world, &database, 1, [9000.0, 0.0, 0.0]);
    let _ = ship(&mut world, &database, 2, [9000.0, 0.0, 0.0]);
    let empire = |unit: &Unit| unit.player == 1;
    assert_eq!(world.units_around(([1500.0, 0.0], 0.0), None, empire), [wide, made]);
    world.unit_grid = None;
    assert_eq!(world.units_around(([0.0, 0.0], 0.0), None, empire), [wide, made]);
}

#[test]
fn a_homing_shot_seeks_the_nearest_enemy_in_three_dimensions_that_is_not_jammed() {
    let database = database_with("");
    let mut world = world(&database);
    world.time = 10.0;
    let ally = ship(&mut world, &database, 3, [50.0, 0.0, 0.0]);
    let raised = ship(&mut world, &database, 2, [60.0, 0.0, 0.0]);
    world.units[raised].z = 290.0;
    let enemy = ship(&mut world, &database, 2, [100.0, 0.0, 0.0]);
    let further = ship(&mut world, &database, 2, [200.0, 0.0, 0.0]);
    world.file_units();
    let seek = |world: &World, scan| world.seek_target(&database, [0.0, 0.0, 0.0], scan, Some(0));
    assert_eq!(seek(&world, 300.0), Some(enemy));
    // Within the scan, not on it.
    assert_eq!(seek(&world, 100.0), None);
    // No team's shot seeks its allies too.
    assert_eq!(world.seek_target(&database, [0.0, 0.0, 0.0], 300.0, None), Some(ally));
    // Jammed for half a second.
    world.units[enemy].jammed_at = 9.6;
    assert_eq!(seek(&world, 300.0), Some(further));
    world.units[further].targetable_unit = false;
    assert_eq!(seek(&world, 300.0), Some(raised));
    world.units[enemy].jammed_at = 9.5;
    assert_eq!(seek(&world, 300.0), Some(enemy));
    // As far as a unit may have moved since the step filed it.
    world.units[further].targetable_unit = true;
    let moved = ship(&mut world, &database, 2, [1100.0, 0.0, 0.0]);
    world.file_units();
    world.units[moved].x = 990.0;
    assert_eq!(world.seek_target(&database, [900.0, 0.0, 0.0], 100.0, Some(0)), Some(moved));
    // Those made since the step filed them are sought too.
    let made = ship(&mut world, &database, 2, [-10.0, 0.0, 0.0]);
    assert_eq!(seek(&world, 300.0), Some(made));
    world.units[made].dead = true;
    world.unit_grid = None;
    assert_eq!(seek(&world, 300.0), Some(enemy));
    // Jammed for Sensor_Jamming_Time where the database gives it.
    let jamming = database_with("<Sensor_Jamming_Time>1</Sensor_Jamming_Time>");
    let mut world = self::world(&jamming);
    world.time = 10.0;
    let jammed = ship(&mut world, &jamming, 2, [100.0, 0.0, 0.0]);
    let clear = ship(&mut world, &jamming, 2, [200.0, 0.0, 0.0]);
    world.units[jammed].jammed_at = 9.5;
    world.file_units();
    assert_eq!(world.seek_target(&jamming, [0.0, 0.0, 0.0], 300.0, Some(0)), Some(clear));
}
