use land::{Area, LandSetup, LandWorld};
use maps::{Layer, Terrain};
use paths::LandPoint;
use xml::Database;

fn database() -> Database {
    Database::load(&|path| match path {
        "Data/XML/GameObjectFiles.xml" => Some(b"<Files><File>Units.xml</File></Files>".to_vec()),
        "Data/XML/GameConstants.xml" => Some(b"<GameConstants/>".to_vec()),
        "Data/XML/Factions.xml" => {
            Some(br#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/></Factions>"#.to_vec())
        }
        "Data/XML/Units.xml" => Some(br#"<Units><GroundInfantry Name="Trooper"/></Units>"#.to_vec()),
        _ => None,
    })
    .unwrap()
}

/// Six cells a side, all clear and open.
fn world(database: &Database) -> LandWorld {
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
        size: 6,
        width: 0,
        depth: 0,
        shade: vec![0; 36],
        heights: vec![0.0; 36],
        layer_index: vec![0; 36],
        layers: vec![layer],
        water: None,
        clouds: None,
        passability: None,
    };
    LandWorld::new(database, &terrain, &LandSetup::default())
}

#[test]
fn an_area_is_a_cell_wider_than_its_cells_and_a_way_crosses_it_leg_by_leg() {
    let area = Area::of(&[7, 8], 6);
    assert_eq!((area.least, area.most), ([0.0, 0.0], [60.0, 40.0]));
    assert!(area.holds(65.0, 10.0, 5.0) && !area.holds(65.0, 10.0, 0.0));
    let way = [LandPoint { x: 100.0, y: 100.0 }, LandPoint { x: 100.0, y: 20.0 }, LandPoint { x: 30.0, y: 20.0 }];
    assert!(area.crossed(100.0, 0.0, &way));
    assert!(!area.crossed(100.0, 0.0, &way[..2]));
}

#[test]
fn on_open_ground_a_move_starts_at_its_centre_and_places_inside_share_a_zone() {
    let database = database();
    let mut world = world(&database);
    assert_eq!(world.move_start([10.0, 10.0], [60.0, 60.0], 1, 0.0), [60.0, 60.0]);
    assert!(world.same_zone([10.0, 10.0], [60.0, 60.0], 1));
    assert!(!world.same_zone([10.0, 10.0], [90.0, 90.0], 1), "the map's edge cells are in no zone");
    assert!(world.reaches([30.0, 30.0], [60.0, 60.0], 1));
}

#[test]
fn a_unit_on_ground_that_closes_is_moved_to_a_free_cell() {
    let database = database();
    let mut world = world(&database);
    let id = world.add_unit(0, 0);
    let unit = world.unit_mut(id).unwrap();
    (unit.x, unit.y, unit.foot) = (40.0, 40.0, true);
    world.ground.occupy(1, &[14], 4);
    world.ground.changed();
    world.reroute(&database, Some(&[14]));
    let unit = world.unit(id).unwrap();
    assert_eq!([unit.x, unit.y], [20.0, 20.0]);
}
