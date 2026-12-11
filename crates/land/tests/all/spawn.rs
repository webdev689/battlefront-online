use game::Random;
use land::{LandSetup, LandWorld, Making, ModelBox, SavedMember, SpawnAsk, UnitKind};
use maps::{Layer, Terrain};
use xml::Database;

const UNITS: &str = r#"<Units>
<GroundInfantry Name="Trooper"><Land_Model_Name>m.alo</Land_Model_Name><MovementClass>Infantry</MovementClass><CategoryMask>Infantry</CategoryMask><Tactical_Health>20</Tactical_Health></GroundInfantry>
<GroundVehicle Name="Tank"><Land_Model_Name>m.alo</Land_Model_Name><MovementClass>Tracked</MovementClass><LandBehavior>LOCOMOTOR</LandBehavior><Max_Speed>2</Max_Speed><Shield_Points>10</Shield_Points></GroundVehicle>
<GroundVehicle Name="Ghost"><Land_Model_Name>gone.alo</Land_Model_Name></GroundVehicle>
<GroundCompany Name="Squad"><Company_Units>Trooper, Trooper, Trooper, Trooper</Company_Units><Max_Squad_Size>3</Max_Squad_Size></GroundCompany>
</Units>"#;

fn database() -> Database {
    Database::load(&|path| match path {
        "Data/XML/GameObjectFiles.xml" => Some(b"<Files><File>Units.xml</File></Files>".to_vec()),
        "Data/XML/GameConstants.xml" => Some(b"<GameConstants/>".to_vec()),
        "Data/XML/Factions.xml" => {
            Some(br#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/></Factions>"#.to_vec())
        }
        "Data/XML/Units.xml" => Some(UNITS.as_bytes().to_vec()),
        _ => None,
    })
    .unwrap()
}

/// Eight cells a side, all clear and open.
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
        size: 8,
        width: 0,
        depth: 0,
        shade: vec![0; 64],
        heights: vec![0.0; 64],
        layer_index: vec![0; 64],
        layers: vec![layer],
        water: None,
        clouds: None,
        passability: None,
    };
    LandWorld::new(database, &terrain, &LandSetup::default())
}

const EMPTY: ModelBox = [[-1.0; 3], [1.0; 3]];

fn spawn(world: &mut LandWorld, database: &Database, type_name: &str, saved: Option<&[SavedMember]>) -> Option<u32> {
    let random = Random::seeded(1);
    let model_box = |file: &str| (file == "m.alo").then_some(EMPTY);
    let mut making = Making { names: None, random: &random, model_box: &model_box };
    let asked = SpawnAsk { type_name, x: 60.0, y: 60.0, heading: 0.0, side: 1, saved };
    world.spawn(database, &mut making, &asked)
}

#[test]
fn a_company_fills_squads_of_its_size_in_order() {
    let database = database();
    let mut world = world(&database);
    assert_eq!(spawn(&mut world, &database, "Squad", None), Some(1));
    let sizes: Vec<usize> = world.squads.iter().map(|squad| squad.members.len()).collect();
    assert_eq!(sizes, [3, 1]);
    assert_eq!(world.squads[0].mates, [1, 2]);
    assert_eq!(world.squads[1].expected, 1);
    assert!(world.squads.iter().all(|squad| squad.company == Some(1) && !squad.forming));
    assert_eq!(world.units[0].kind, UnitKind::Infantry);
    assert!(world.units[0].foot);
    assert_eq!(world.squads[0].full, 60.0);
}

#[test]
fn a_lone_unit_stands_where_it_was_asked_for_with_what_its_type_gives() {
    let database = database();
    let mut world = world(&database);
    spawn(&mut world, &database, "Tank", None);
    let tank = &world.units[0];
    assert_eq!([tank.x, tank.y], [60.0, 60.0]);
    assert_eq!(tank.speed, 60.0);
    assert_eq!((tank.max_health, tank.shield), (50.0, 10.0));
    assert_eq!(tank.kind, UnitKind::Vehicle);
    assert_eq!(tank.base_range, Some(140.0));
}

#[test]
fn nothing_is_made_without_a_model_or_a_type() {
    let database = database();
    let mut world = world(&database);
    assert_eq!(spawn(&mut world, &database, "Nothing", None), None);
    assert_eq!(spawn(&mut world, &database, "Ghost", None), Some(1));
    assert!(world.units.is_empty() && world.squads.is_empty());
}

#[test]
fn a_side_s_difficulty_and_a_save_change_health() {
    let database = database();
    let mut world = world(&database);
    world.mods[1].health = 2.0;
    let saved =
        [SavedMember { object_type: "Tank".to_owned(), x: 5.0, y: 6.0, health: Some(30.0), ..SavedMember::default() }];
    spawn(&mut world, &database, "Tank", Some(&saved));
    let tank = &world.units[0];
    assert_eq!((tank.max_health, tank.health), (100.0, 30.0));
    assert_eq!([tank.x, tank.y], [5.0, 6.0]);
    assert!(tank.restoring);
}
