use std::collections::BTreeMap;

use land::{LandSetup, LandWorld, members};
use maps::{Layer, Terrain, Water};
use xml::Database;

fn database() -> Database {
    let files: BTreeMap<&str, &str> = [
        ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        ("Data/XML/GameConstants.xml", "<GameConstants/>"),
        (
            "Data/XML/Factions.xml",
            r#"<Factions><Faction Name="Empire"><Land_Skirmish_Unit_Cap_By_Player_Count>2, 20, 6, 8</Land_Skirmish_Unit_Cap_By_Player_Count></Faction><Faction Name="Rebel"/></Factions>"#,
        ),
        (
            "Data/XML/Units.xml",
            "<Units><GroundInfantry Name=\"A\"/><GroundInfantry Name=\"B\"><Tactical_Build_Prerequisites>A</Tactical_Build_Prerequisites></GroundInfantry></Units>",
        ),
    ]
    .into_iter()
    .collect();
    Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap()
}

fn layer(texture: &str) -> Layer {
    Layer {
        texture: texture.to_owned(),
        bump: String::new(),
        tile: 0.0,
        shininess: 0.0,
        turn: 0.0,
        tilt: 0.0,
        diffuse: [0.0; 3],
        specular: [0.0; 3],
        kind: 0,
        hole: false,
    }
}

/// Two cells a side: the third untextured, the last above the water, the second water by its kind.
fn terrain() -> Terrain {
    Terrain {
        size: 2,
        width: 0,
        depth: 0,
        heights: vec![0.0, 0.0, 0.0, 5.0],
        layer_index: vec![0, 0, 1, 0],
        shade: vec![0; 4],
        layers: vec![layer("a"), layer("")],
        water: Some(Water {
            mode: 1,
            level: 1.0,
            reflect: 0.0,
            bend: 0.0,
            bend_under: 0.0,
            tint_alpha: 0.0,
            tint: [0.0; 3],
            glint: [0.0; 3],
            textures: Default::default(),
            fade: 0.0,
            least: 0.0,
            ripples: Vec::new(),
        }),
        clouds: None,
        passability: Some(vec![1, 33, 1, 5]),
    }
}

fn three_sides() -> LandSetup {
    LandSetup {
        factions: vec!["Empire".to_owned(), "Rebel".to_owned(), "Empire".to_owned()],
        teams: Some(vec![0, 1, 0]),
        ..LandSetup::default()
    }
}

#[test]
fn a_faction_s_unit_cap_is_found_between_its_table_s_counts() {
    let world = LandWorld::new(&database(), &terrain(), &three_sides());
    assert_eq!(world.pop_limits, [17.0, 10.0, 17.0]);
    assert_eq!(world.wild, 3);
    assert_eq!(world.credits, [6000.0; 3]);
}

#[test]
fn the_ground_drops_clear_and_closes_untextured_cells() {
    let world = LandWorld::new(&database(), &terrain(), &three_sides());
    assert_eq!(world.ground.kind, [1, 32, 256, 4]);
    assert_eq!(world.ground.wet, [1, 1, 1, 0]);
    assert_eq!(world.ground.open, [1; 4]);
}

#[test]
fn sides_of_a_team_own_together() {
    let db = database();
    let mut world = LandWorld::new(&db, &terrain(), &three_sides());
    let b = db.object_type("B").unwrap();
    assert_eq!(world.missing_for(&db, 2, &b).len(), 1);
    world.own(0, "A");
    assert!(world.missing_for(&db, 2, &b).is_empty());
    assert_eq!(world.missing_for(&db, 1, &b).len(), 1);
}

#[test]
fn a_squad_totals_its_members() {
    let db = database();
    let mut world = LandWorld::new(&db, &terrain(), &three_sides());
    let mut squad = world.make_squad(0, 1);
    assert_eq!(squad.id, 1);
    assert!(squad.dead());
    for health in [30.0, 50.0] {
        let id = world.add_unit(0, 1);
        let unit = world.unit_mut(id).unwrap();
        (unit.health, unit.max_health, unit.base_range) = (health, 100.0, Some(health * 2.0));
        squad.members.push(id);
    }
    squad.full = 300.0;
    let units = world.members_of(&squad);
    let totals = members(&squad, &units);
    assert_eq!((totals.health(), totals.max_health(), totals.health_share()), (80.0, 300.0, 80.0 / 300.0));
    assert_eq!(totals.max_range(), 100.0);
    assert_eq!(world.make_squad(0, 0).id, 2);
}
