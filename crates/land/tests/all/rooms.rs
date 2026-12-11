use std::collections::BTreeSet;

use land::{LandSetup, LandWorld};
use maps::{Layer, Terrain};
use xml::{Database, LandTables};

fn database() -> Database {
    Database::load(&|path| match path {
        "Data/XML/GameObjectFiles.xml" => Some(b"<Files/>".to_vec()),
        "Data/XML/GameConstants.xml" => Some(b"<GameConstants/>".to_vec()),
        "Data/XML/Factions.xml" => {
            Some(br#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/></Factions>"#.to_vec())
        }
        _ => None,
    })
    .unwrap()
}

/// Four cells a side, all clear, the first closed.
fn world() -> LandWorld {
    let layer = Layer {
        texture: "grass.dds".to_owned(),
        bump: String::new(),
        tile: 0.0,
        shininess: 0.0,
        turn: 0.0,
        tilt: 0.0,
        diffuse: [0.0; 3],
        specular: [0.0; 3],
        kind: 0,
        hole: false,
    };
    let terrain = Terrain {
        size: 4,
        width: 0,
        depth: 0,
        shade: vec![0; 16],
        heights: vec![0.0; 16],
        layer_index: vec![0; 16],
        layers: vec![layer],
        water: None,
        clouds: None,
        passability: None,
    };
    let mut world = LandWorld::new(&database(), &terrain, &LandSetup::default());
    world.ground.open[0] = 0;
    world
}

#[test]
fn rooms_count_down_toward_closed_cells_but_not_the_map_edge() {
    let rooms = world().rooms(1);
    assert_eq!(rooms, [0, 1, 2, 3, 1, 1, 2, 3, 2, 2, 2, 3, 3, 3, 3, 3]);
}

#[test]
fn a_wide_need_wants_two_cells_of_room() {
    let world = world();
    assert!(world.is_open(20.0, 0.0, 1));
    assert!(!world.is_open(20.0, 0.0, 2));
    assert!(world.is_open(40.0, 9.0, 2));
    assert!(!world.is_open(0.0, 0.0, 1));
    assert!(!world.is_open(-20.0, 0.0, 1));
    assert!(!world.is_open(f64::NAN, 0.0, 1));
}

#[test]
fn the_nearest_open_cell_is_found_ring_by_ring_past_those_taken() {
    let world = world();
    assert_eq!(world.nearest_open(0.0, 0.0, 1, None), Some([20.0, 0.0]));
    let taken = BTreeSet::from([1]);
    assert_eq!(world.nearest_open(0.0, 0.0, 1, Some(&taken)), Some([0.0, 20.0]));
    assert_eq!(world.nearest_open(f64::NAN, 0.0, 1, None), None);
}

#[test]
fn a_movement_class_of_its_own_mask_gets_a_need_of_its_own() {
    let mut world = world();
    let mut tables = LandTables::default();
    tables.moves.insert("WHEELED".to_owned(), 3);
    world.tables = Some(tables);
    assert_eq!(world.need_of("wheeled", 1), 5);
    assert_eq!(world.need_of("Wheeled", 2), 6);
    assert_eq!(world.need_of("Nothing", 1), 1);
    assert_eq!(world.mask_of(5), Some(3));
    assert_eq!(world.mask_of(9), None);
    assert_eq!(world.ground.masks, [0, 3]);
}

#[test]
fn ground_occupied_changes_its_kinds_and_rooms_until_left() {
    let mut world = world();
    world.ground.occupy(7, &[5], 4);
    world.ground.changed();
    assert_eq!(world.ground.kind[5], 4);
    assert!(!world.is_open(20.0, 20.0, 1));
    world.ground.vacate(7, &[5]);
    assert_eq!(world.ground.kind[5], 1);
    assert!(world.is_open(20.0, 20.0, 1));
}

#[test]
fn a_dome_covers_the_corners_within_its_radius_while_it_is_up() {
    let mut world = world();
    let mut dome = land::Dome { radius: 20.0, cover: None };
    world.shield_cover(&mut dome, 3, [20.0, 20.0], "Shield", true);
    let covered = dome.cover.clone().map(|(_, cells)| cells);
    assert_eq!(covered, Some(vec![1, 4, 5, 6, 9]));
    assert_eq!(world.ground.kind[5], 64);
    world.shield_cover(&mut dome, 3, [20.0, 20.0], "Shield", false);
    assert_eq!((dome.cover, world.ground.kind[5]), (None, 1));
}

#[test]
fn openness_counts_cells_to_the_nearest_edge_and_a_line_is_clear_only_through_room() {
    let world = world();
    assert_eq!(world.openness(1, 1), [0, 1, 1, 1, 1, 1, 2, 1, 1, 2, 2, 1, 1, 1, 1, 1]);
    assert!(world.clear([20.0, 20.0], [60.0, 60.0], 1));
    assert!(!world.clear([0.0, 0.0], [60.0, 60.0], 1));
    assert!(!world.clear([20.0, 0.0], [0.0, 20.0], 1));
}
