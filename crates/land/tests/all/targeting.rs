use game::Random;
use land::{Among, Attacker, LandSetup, LandWorld, UnitKind};
use maps::{Layer, Terrain};
use xml::{Database, PrioritySets};

fn read(path: &str) -> Option<Vec<u8>> {
    let text: &str = match path {
        "Data/XML/GameObjectFiles.xml" => "<Files><File>Units.xml</File></Files>",
        "Data/XML/GameConstants.xml" => "<GameConstants/>",
        "Data/XML/Factions.xml" => r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/></Factions>"#,
        "Data/XML/Units.xml" => {
            r#"<Units>
            <GroundInfantry Name="Trooper"><CategoryMask>Infantry</CategoryMask>
            <Targeting_Priority_Set>Hunter</Targeting_Priority_Set></GroundInfantry>
            <GroundVehicle Name="Tank"><CategoryMask>Vehicle</CategoryMask>
            <LandBehavior>Damage_Tracking</LandBehavior></GroundVehicle>
            <GroundVehicle Name="Speeder"><CategoryMask>Air</CategoryMask></GroundVehicle>
            <GroundInfantry Name="Rifleman"><CategoryMask>Infantry</CategoryMask>
            <Attack_Category_Restrictions>Vehicle</Attack_Category_Restrictions></GroundInfantry>
            </Units>"#
        }
        "Data/XML/TargetingPrioritySetFiles.xml" => "<Files><File>Sets.xml</File></Files>",
        "Data/XML/Sets.xml" => {
            r#"<Priority_Sets><Priority_Set Name="Hunter">
            <Attack_Priorities>Vehicle, 1, Infantry, 2</Attack_Priorities></Priority_Set></Priority_Sets>"#
        }
        _ => return None,
    };
    Some(text.as_bytes().to_vec())
}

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
    Terrain {
        size: 2,
        width: 0,
        depth: 0,
        shade: vec![0; 4],
        heights: vec![0.0; 4],
        layer_index: vec![0; 4],
        layers: vec![layer],
        water: None,
        clouds: None,
        passability: None,
    }
}

fn setting() -> (Database, LandWorld) {
    let database = Database::load(&read).unwrap();
    let mut world = LandWorld::new(&database, &terrain(), &LandSetup::default());
    world.priority_sets = PrioritySets::load(&read);
    (database, world)
}

fn add(world: &mut LandWorld, database: &Database, name: &str, side: i32, at: [f64; 2]) -> u32 {
    let id = world.add_unit(database.object_type(name).unwrap().place(), side);
    let unit = world.unit_mut(id).unwrap();
    (unit.x, unit.y, unit.health, unit.max_health, unit.armed) = (at[0], at[1], 100.0, 100.0, true);
    id
}

#[test]
fn a_unit_takes_the_foe_its_set_ranks_first_in_reach() {
    let (database, mut world) = setting();
    let trooper = add(&mut world, &database, "Trooper", 0, [0.0, 0.0]);
    let infantry = add(&mut world, &database, "Rifleman", 1, [30.0, 0.0]);
    let tank = add(&mut world, &database, "Tank", 1, [80.0, 0.0]);
    add(&mut world, &database, "Tank", 0, [10.0, 0.0]);
    add(&mut world, &database, "Tank", 1, [500.0, 0.0]);
    assert_eq!(world.nearest_foe(&database, trooper, Among::All, 140.0, None), Some(tank));
    world.unit_mut(tank).unwrap().dead = true;
    assert_eq!(world.nearest_foe(&database, trooper, Among::All, 140.0, None), Some(infantry));
}

#[test]
fn a_foe_low_on_health_comes_before_rank() {
    let (database, mut world) = setting();
    let trooper = add(&mut world, &database, "Trooper", 0, [0.0, 0.0]);
    add(&mut world, &database, "Tank", 1, [80.0, 0.0]);
    let infantry = add(&mut world, &database, "Rifleman", 1, [30.0, 0.0]);
    world.unit_mut(infantry).unwrap().health = 20.0;
    assert_eq!(world.nearest_foe(&database, trooper, Among::All, 140.0, None), Some(infantry));
}

#[test]
fn barred_categories_and_the_air_are_not_taken() {
    let (database, mut world) = setting();
    let rifleman = add(&mut world, &database, "Rifleman", 0, [0.0, 0.0]);
    add(&mut world, &database, "Tank", 1, [20.0, 0.0]);
    let speeder = add(&mut world, &database, "Speeder", 1, [40.0, 0.0]);
    world.unit_mut(speeder).unwrap().flies = true;
    assert_eq!(world.nearest_foe(&database, rifleman, Among::All, 140.0, None), None);
    let flier = add(&mut world, &database, "Rifleman", 0, [0.0, 10.0]);
    world.unit_mut(flier).unwrap().flies = true;
    world.unit_mut(speeder).unwrap().kind = UnitKind::Air;
    assert_eq!(world.nearest_foe(&database, flier, Among::All, 140.0, None), Some(speeder));
}

#[test]
fn calm_sides_and_retreating_units_take_no_targets_of_opportunity() {
    let (database, mut world) = setting();
    let trooper = add(&mut world, &database, "Trooper", 0, [0.0, 0.0]);
    let tank = add(&mut world, &database, "Tank", 1, [50.0, 0.0]);
    world.calm_sides.insert(0);
    assert_eq!(world.nearest_foe(&database, trooper, Among::All, 140.0, None), None);
    assert_eq!(world.nearest_foe(&database, trooper, Among::Given(&[tank]), 140.0, None), Some(tank));
    world.unit_mut(trooper).unwrap().retreating = true;
    assert_eq!(world.nearest_foe(&database, trooper, Among::Given(&[tank]), 140.0, None), None);
}

#[test]
fn damage_is_tracked_by_attacker_and_decays() {
    let (database, mut world) = setting();
    let mut random = Random::seeded(7);
    let tank = add(&mut world, &database, "Tank", 0, [0.0, 0.0]);
    let trooper = add(&mut world, &database, "Trooper", 1, [50.0, 0.0]);
    world.track_damage(&database, &mut random, tank, 20.0, Some(trooper));
    assert_eq!(random.draws(), 1);
    let next = world.unit(tank).unwrap().damage_track.as_ref().unwrap().next;
    assert!((0.0..1.0).contains(&next));
    // at the period's end the 20 taken is the rate, and the trooper's 20 decays by a twentieth of the most health
    world.time = next;
    assert!((world.time_to_kill(&database, tank) - 5.0).abs() < 1e-12);
    assert!(world.attacked_by(&database, tank, Attacker::Unit(trooper)));
    world.time = next + 1.0;
    assert!(world.time_to_kill(&database, tank) >= 1e18);
    world.time = next + 3.0;
    assert!(!world.attacked_by(&database, tank, Attacker::Unit(trooper)));
    // a type that does not track damage keeps none
    world.track_damage(&database, &mut random, trooper, 20.0, Some(tank));
    assert!(world.unit(trooper).unwrap().damage_track.is_none());
}

#[test]
fn rethinking_waits_then_takes_a_better_foe() {
    let (database, mut world) = setting();
    let mut random = Random::seeded(3);
    let trooper = add(&mut world, &database, "Trooper", 0, [0.0, 0.0]);
    let infantry = add(&mut world, &database, "Rifleman", 1, [30.0, 0.0]);
    let tank = add(&mut world, &database, "Tank", 1, [80.0, 0.0]);
    assert_eq!(world.rethink(&database, &mut random, trooper, infantry, 140.0, None), infantry);
    let at = world.unit(trooper).unwrap().rethink_at.unwrap();
    assert!((1.0..1.5).contains(&at));
    world.time = 2.0;
    assert_eq!(world.rethink(&database, &mut random, trooper, infantry, 140.0, None), tank);
}

#[test]
fn only_an_unarmed_unit_free_to_move_turns_its_body_to_aim() {
    let (database, mut world) = setting();
    let tank = add(&mut world, &database, "Tank", 0, [0.0, 0.0]);
    let unit = world.unit_mut(tank).unwrap();
    (unit.armed, unit.speed, unit.turn) = (false, 10.0, 1.0);
    assert!(LandWorld::head_turns(world.unit(tank).unwrap()));
    world.unit_mut(tank).unwrap().rooted = true;
    assert!(!LandWorld::head_turns(world.unit(tank).unwrap()));
    let unit = world.unit_mut(tank).unwrap();
    (unit.rooted, unit.setup) = (false, true);
    assert!(!LandWorld::head_turns(world.unit(tank).unwrap()));
}
