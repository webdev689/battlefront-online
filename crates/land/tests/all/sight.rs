use land::{LandSetup, LandWorld, Reveal, View};
use maps::{Ground, Layer, Terrain};
use xml::Database;

fn database() -> Database {
    Database::load(&|path| match path {
        "Data/XML/GameObjectFiles.xml" => Some(b"<Files><File>Units.xml</File></Files>".to_vec()),
        "Data/XML/GameConstants.xml" => Some(b"<GameConstants/>".to_vec()),
        "Data/XML/Factions.xml" => {
            Some(br#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/></Factions>"#.to_vec())
        }
        "Data/XML/Units.xml" => Some(
            br#"<Units><GroundInfantry Name="Scout"><Land_FOW_Reveal_Range>150</Land_FOW_Reveal_Range></GroundInfantry>
            <GroundInfantry Name="Hidden"><LandBehavior>HIDE_WHEN_FOGGED</LandBehavior></GroundInfantry></Units>"#
                .to_vec(),
        ),
        _ => None,
    })
    .unwrap()
}

/// Twenty cells a side, flat but for a ridge 200 high from 180 to 220 across, the play area all of it.
fn terrain() -> Terrain {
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
    let heights = (0..400).map(|cell| if (9..=11).contains(&(cell % 20)) { 200.0 } else { 0.0 }).collect();
    Terrain {
        size: 20,
        width: 0,
        depth: 0,
        shade: vec![0; 400],
        heights,
        layer_index: vec![0; 400],
        layers: vec![layer],
        water: None,
        clouds: None,
        passability: None,
    }
}

fn world(database: &Database, terrain: &Terrain) -> LandWorld {
    let setup = LandSetup { play_min: Some([0.0, 0.0]), play_max: Some([380.0, 380.0]), ..LandSetup::default() };
    let mut world = LandWorld::new(database, terrain, &setup);
    world.fog_on = true;
    world
}

fn unit(world: &mut LandWorld, database: &Database, name: &str, side: i32, at: [f64; 2]) -> u32 {
    let id = world.add_unit(database.object_type(name).unwrap().place(), side);
    let unit = world.unit_mut(id).unwrap();
    (unit.x, unit.y) = (at[0], at[1]);
    id
}

#[test]
fn a_team_sees_a_hidden_foe_within_its_reach_and_not_behind_a_ridge() {
    let (database, terrain) = (database(), terrain());
    let mut world = world(&database, &terrain);
    unit(&mut world, &database, "Scout", 0, [120.0, 100.0]);
    let near = unit(&mut world, &database, "Hidden", 1, [170.0, 100.0]);
    let behind = unit(&mut world, &database, "Hidden", 1, [240.0, 100.0]);
    let far = unit(&mut world, &database, "Hidden", 1, [120.0, 300.0]);
    world.team_sight(&database, &terrain, &Ground::default());
    let seen = |id| world.sight_of(&database, 0, world.unit(id).unwrap());
    assert!(seen(near));
    assert!(!seen(behind), "the ridge stands between them");
    assert!(!seen(far), "out of a scout's reach of 150");
    assert!(world.sight_of(&database, 1, world.unit(far).unwrap()), "a side sees its own");
}

#[test]
fn a_foe_once_seen_stays_seen_in_its_fog_cell_for_the_regrow_time() {
    let (database, terrain) = (database(), terrain());
    let mut world = world(&database, &terrain);
    let scout = unit(&mut world, &database, "Scout", 0, [100.0, 100.0]);
    let foe = unit(&mut world, &database, "Hidden", 1, [150.0, 100.0]);
    world.team_sight(&database, &terrain, &Ground::default());
    world.unit_mut(scout).unwrap().dead = true;
    world.time = 5.0;
    world.team_sight(&database, &terrain, &Ground::default());
    assert!(world.sight_of(&database, 0, world.unit(foe).unwrap()));
    world.unit_mut(foe).unwrap().x = 170.0;
    assert!(!world.sight_of(&database, 0, world.unit(foe).unwrap()), "it left the cell it was seen in");
    world.unit_mut(foe).unwrap().x = 150.0;
    world.time = 6.0;
    assert!(!world.sight_of(&database, 0, world.unit(foe).unwrap()), "six seconds have passed");
}

#[test]
fn firing_shows_a_unit_to_the_side_it_fired_on() {
    let (database, terrain) = (database(), terrain());
    let mut world = world(&database, &terrain);
    unit(&mut world, &database, "Scout", 0, [20.0, 20.0]);
    let target = unit(&mut world, &database, "Scout", 0, [40.0, 20.0]);
    let shooter = unit(&mut world, &database, "Hidden", 1, [300.0, 300.0]);
    world.fired_on(&database, shooter, target);
    let spot = world.unit(shooter).unwrap().spotted[0];
    assert_eq!([spot.cell_x, spot.cell_y, spot.cells, spot.until], [20.0, 20.0, 1.0, 6.0]);
    world.team_sight(&database, &terrain, &Ground::default());
    assert!(world.sight_of(&database, 0, world.unit(shooter).unwrap()));
}

#[test]
fn a_view_shows_allies_and_seen_foes_and_marks_the_cells_its_eyes_see() {
    let (database, terrain) = (database(), terrain());
    let mut world = world(&database, &terrain);
    let scout = unit(&mut world, &database, "Scout", 0, [100.0, 100.0]);
    let near = unit(&mut world, &database, "Hidden", 1, [150.0, 100.0]);
    let far = unit(&mut world, &database, "Hidden", 1, [100.0, 300.0]);
    let mut view = View::new(0);
    world.update_sight(&database, &terrain, &Ground::default(), &mut view);
    assert_eq!([view.seen[&scout], view.seen[&near], view.seen[&far]], [true, true, false]);
    assert_eq!(view.eyes, Some(vec![[100.0, 100.0, 150.0]]));
    assert!(!world.view_fogged(&database, &view, 120.0, 120.0));
    assert!(world.view_fogged(&database, &view, 300.0, 300.0));
    assert!(world.view_fogged(&database, &view, -100.0, 0.0), "off the grid");
    world.reveals.push(Reveal { team: 0, x: 0.0, y: 0.0, radius: 1e7, until: f64::INFINITY, lapsed: false });
    world.update_sight(&database, &terrain, &Ground::default(), &mut view);
    assert!(view.eyes.is_none() && view.seen[&far]);
    assert!(!world.view_fogged(&database, &view, 300.0, 300.0), "everything is revealed");
}
