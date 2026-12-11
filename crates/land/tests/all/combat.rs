use indexmap::IndexMap;
use land::{LandSetup, LandWorld, ModSource, UnitMods};
use maps::{Ground, Layer, Terrain};
use tactical::Mod;
use xml::{Database, LandTables, Phase, Scenario, Surface, SurfaceGroup, Weather};

fn database() -> Database {
    Database::load(&|path| match path {
        "Data/XML/GameObjectFiles.xml" => Some(b"<Files><File>Units.xml</File></Files>".to_vec()),
        "Data/XML/GameConstants.xml" => Some(
            b"<GameConstants><EnergyRechargeIntervalInSecs>1</EnergyRechargeIntervalInSecs></GameConstants>".to_vec(),
        ),
        "Data/XML/Factions.xml" => {
            Some(br#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/></Factions>"#.to_vec())
        }
        "Data/XML/Units.xml" => Some(
            br#"<Units>
            <GroundInfantry Name="Trooper"><CategoryMask>Infantry</CategoryMask><MovementClass>Infantry</MovementClass>
            <SurfaceFX_Name>Infantry</SurfaceFX_Name></GroundInfantry>
            <GroundInfantry Name="Officer"><CategoryMask>Infantry</CategoryMask>
            <Abilities><Combat_Bonus_Ability Name="Rally"><Health_Bonus_Percentage>0.5</Health_Bonus_Percentage>
            <Applicable_Unit_Categories>Infantry</Applicable_Unit_Categories></Combat_Bonus_Ability></Abilities>
            </GroundInfantry>
            <GroundVehicle Name="Walker"><CategoryMask>Vehicle</CategoryMask><Behavior>Powered</Behavior>
            <Energy_Capacity>100</Energy_Capacity><Energy_Refresh_Rate>10</Energy_Refresh_Rate></GroundVehicle>
            </Units>"#
                .to_vec(),
        ),
        _ => None,
    })
    .unwrap()
}

/// Four cells a side of lava (layer kind 8).
fn terrain() -> Terrain {
    let layer = Layer {
        texture: "lava.dds".to_owned(),
        bump: String::new(),
        tile: 0.0,
        shininess: 0.0,
        turn: 0.0,
        tilt: 0.0,
        diffuse: [0.0; 3],
        specular: [0.0; 3],
        kind: 8,
        hole: false,
    };
    Terrain {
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
    }
}

fn tables() -> LandTables {
    let phase = |name: &str, strength: f64| Phase {
        name: name.to_owned(),
        strength,
        seconds: 2.0,
        ease: 1.0,
        lightning: 0.0,
        fog: 0.0,
    };
    let phases = vec![phase("rain", 1.0), phase("clear", 0.0)];
    let rain = Weather {
        sight: IndexMap::from([("INFANTRY".to_owned(), 0.5)]),
        speed: IndexMap::from([("DEFAULT".to_owned(), 0.8)]),
        ..Weather::default()
    };
    let lava = Surface { damage: 5.0, delay: 1.0, ..Surface::default() };
    let group = SurfaceGroup { kinds: IndexMap::from([("lava".to_owned(), lava)]), bones: Vec::new() };
    LandTables {
        weather: IndexMap::from([("rain".to_owned(), rain)]),
        scenarios: IndexMap::from([("STORM".to_owned(), Scenario { emitter: String::new(), phases })]),
        surface: IndexMap::from([("INFANTRY".to_owned(), group)]),
        ..LandTables::default()
    }
}

fn world(database: &Database) -> LandWorld {
    let mut world = LandWorld::new(database, &terrain(), &LandSetup::default());
    world.tables = Some(tables());
    world
}

fn unit(database: &Database, world: &mut LandWorld, name: &str, side: i32, health: f64) -> u32 {
    let id = world.add_unit(database.object_type(name).unwrap().place(), side);
    let unit = world.unit_mut(id).unwrap();
    (unit.x, unit.y, unit.max_health, unit.health) = (20.0, 20.0, health, health);
    unit.mods = Some(UnitMods::default());
    id
}

#[test]
fn weather_runs_its_phases_and_eases_into_the_next() {
    let database = database();
    let mut world = world(&database);
    world.set_weather("storm");
    let trooper = unit(&database, &mut world, "Trooper", 0, 10.0);
    let seen = world.unit(trooper).unwrap();
    assert_eq!(world.weather.now(), "rain");
    assert_eq!(world.sight_mod(&database, seen), 0.5);
    assert_eq!(world.weather_of(&database, seen).speed, 0.8);
    assert_eq!(world.tick_weather(2.0), None);
    assert!(world.weather.out);
    world.tick_weather(0.75);
    assert_eq!(world.weather.level, 0.25);
    assert_eq!(world.weather.now(), "clear");
    assert_eq!(world.tick_weather(0.25), Some("clear".to_owned()));
    world.weatherproof.insert(0);
    world.set_weather("STORM");
    assert_eq!(world.sight_mod(&database, world.unit(trooper).unwrap()), 1.0);
}

#[test]
fn a_health_modifier_scales_health_and_taking_it_scales_it_back() {
    let database = database();
    let mut world = world(&database);
    let trooper = unit(&database, &mut world, "Trooper", 0, 100.0);
    world.unit_mut(trooper).unwrap().health = 40.0;
    let source = ModSource::Surface("test".to_owned());
    world.add_combat_mod(&database, trooper, Mod::Health, 0.0, source.clone(), 0.5);
    let scaled = world.unit(trooper).unwrap();
    assert_eq!((scaled.max_health, scaled.health), (150.0, 90.0));
    world.drop_combat_mod(trooper, &source);
    let back = world.unit(trooper).unwrap();
    assert_eq!((back.max_health, back.health), (100.0, 90.0));
}

#[test]
fn a_powered_unit_refills_its_energy_each_interval() {
    let database = database();
    let mut world = world(&database);
    let walker = unit(&database, &mut world, "Walker", 0, 10.0);
    let trooper = unit(&database, &mut world, "Trooper", 0, 10.0);
    assert_eq!(world.energy_of(&database, trooper), None);
    let full = world.energy_of(&database, walker).unwrap();
    assert_eq!((full.value, full.every), (100.0, 1.0));
    if let Some(Some(energy)) = &mut world.unit_mut(walker).unwrap().energy {
        energy.value = 50.0;
    }
    world.service_energy(&database, walker, 0.5);
    assert_eq!(world.energy_of(&database, walker).unwrap().value, 50.0);
    world.service_energy(&database, walker, 0.5);
    assert_eq!(world.energy_of(&database, walker).unwrap().value, 60.0);
    world.unit_mut(walker).unwrap().unpowered = true;
    world.service_energy(&database, walker, 1.0);
    assert_eq!(world.energy_of(&database, walker).unwrap().value, 0.0);
}

#[test]
fn a_unit_with_a_bonus_gives_it_to_allies_while_it_lives() {
    let database = database();
    let mut world = world(&database);
    let trooper = unit(&database, &mut world, "Trooper", 0, 100.0);
    let enemy = unit(&database, &mut world, "Trooper", 1, 100.0);
    let officer = unit(&database, &mut world, "Officer", 0, 100.0);
    world.sync_combat_bonuses(&database);
    assert_eq!(world.unit(trooper).unwrap().max_health, 150.0);
    assert_eq!(world.unit(enemy).unwrap().max_health, 100.0);
    assert_eq!(world.unit(officer).unwrap().max_health, 100.0);
    world.powers.set("Empire", "Officer", "Rally", true);
    world.refresh_bonuses(&database, database.object_type("Officer").unwrap().place());
    assert_eq!(world.unit(trooper).unwrap().max_health, 100.0);
    world.powers.set("Empire", "Officer", "Rally", false);
    world.refresh_bonuses(&database, database.object_type("Officer").unwrap().place());
    assert_eq!(world.unit(trooper).unwrap().max_health, 150.0);
    world.unit_mut(officer).unwrap().dead = true;
    world.sync_combat_bonuses(&database);
    assert_eq!(world.unit(trooper).unwrap().max_health, 100.0);
    assert!(world.bonus_holders.is_empty());
}

#[test]
fn lava_burns_a_soldier_each_delay_till_it_leaves() {
    let database = database();
    let mut world = world(&database);
    let trooper = unit(&database, &mut world, "Trooper", 0, 100.0);
    let (terrain, ground) = (terrain(), Ground::default());
    assert!(world.tick_surfaces(&database, &terrain, &ground).is_empty());
    assert_eq!(world.unit(trooper).unwrap().standing.surface, Some(8));
    world.time = 0.5;
    assert!(world.tick_surfaces(&database, &terrain, &ground).is_empty());
    world.time = 1.0;
    let burns = world.tick_surfaces(&database, &terrain, &ground);
    assert_eq!(burns.len(), 1);
    assert_eq!((burns[0].unit, burns[0].damage), (trooper, 5.0));
    world.unit_mut(trooper).unwrap().dead = true;
    world.time = 2.0;
    assert!(world.tick_surfaces(&database, &terrain, &ground).is_empty());
    assert_eq!(world.unit(trooper).unwrap().standing.surface, Some(-1));
}
