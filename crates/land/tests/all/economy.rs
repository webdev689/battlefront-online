use land::{CantReinforce, Heal, Income, IncomeSplit, LandSetup, LandWorld, PointEvent};
use maps::{Layer, Terrain};
use xml::Database;

fn database(constants: &str) -> Database {
    let constants = format!("<GameConstants>{constants}</GameConstants>");
    Database::load(&|path| match path {
        "Data/XML/GameObjectFiles.xml" => Some(b"<Files><File>Units.xml</File></Files>".to_vec()),
        "Data/XML/GameConstants.xml" => Some(constants.as_bytes().to_vec()),
        "Data/XML/Factions.xml" => Some(
            br#"<Factions><Faction Name="Empire"><Base_Population_Capacity>4</Base_Population_Capacity>
            <Is_Playable>yes</Is_Playable></Faction>
            <Faction Name="Rebel"><Is_Playable>yes</Is_Playable></Faction>
            <Faction Name="Pirates"><Is_Playable>yes</Is_Playable></Faction></Factions>"#
                .to_vec(),
        ),
        "Data/XML/Units.xml" => Some(
            br#"<Units>
            <GroundStructure Name="Reinforcement_Point"><Capture_Point_Transition_Time_Seconds>2</Capture_Point_Transition_Time_Seconds>
            <Additional_Population_Capacity>3</Additional_Population_Capacity></GroundStructure>
            <GroundStructure Name="Outpost"><Ownership_Sticks>yes</Ownership_Sticks></GroundStructure>
            <GroundInfantry Name="Trooper"><Population_Value>1</Population_Value><CategoryMask>Infantry</CategoryMask>
            </GroundInfantry>
            <GroundInfantry Name="Mine"><Abilities><Income_Stream_Mod_Ability><Target_Stream_Source>mine</Target_Stream_Source>
            <Income_Multiplier>2</Income_Multiplier></Income_Stream_Mod_Ability></Abilities></GroundInfantry>
            </Units>"#
                .to_vec(),
        ),
        _ => None,
    })
    .unwrap()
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
        size: 10,
        width: 0,
        depth: 0,
        shade: vec![0; 100],
        heights: vec![0.0; 100],
        layer_index: vec![0; 100],
        layers: vec![layer],
        water: None,
        clouds: None,
        passability: None,
    }
}

fn unit(world: &mut LandWorld, database: &Database, name: &str, side: i32, at: [f64; 2]) -> u32 {
    let id = world.add_unit(database.object_type(name).unwrap().place(), side);
    let unit = world.unit_mut(id).unwrap();
    (unit.x, unit.y, unit.health, unit.max_health) = (at[0], at[1], 100.0, 100.0);
    id
}

#[test]
fn a_point_is_taken_by_the_side_standing_on_it_and_lost_back_to_none() {
    let database = database("");
    let mut world = LandWorld::new(&database, &terrain(), &LandSetup::default());
    let point = database.object_type("Reinforcement_Point").unwrap().place();
    let at = world.add_point(&database, point, [100.0, 100.0, 0.0], -1);
    assert!(world.points[at].reinforce, "a reinforcement point by its name");
    let trooper = unit(&mut world, &database, "Trooper", 0, [110.0, 100.0]);
    assert_eq!(world.update_points(&database, 1.0), vec![PointEvent::Taking { point: 0, lead: 0 }]);
    assert_eq!((world.points[at].taker, world.points[at].progress), (0, 0.5));
    assert_eq!(world.update_points(&database, 1.0), vec![PointEvent::Taken { point: 0, was: -1 }]);
    assert_eq!((world.points[at].side, world.points[at].taker), (0, -1));
    // a reinforcement point stays held with no one on it; an enemy on it alone takes it from its holder to none
    world.unit_mut(trooper).unwrap().dead = true;
    assert!(world.update_points(&database, 1.0).is_empty());
    unit(&mut world, &database, "Trooper", 1, [100.0, 90.0]);
    world.update_points(&database, 2.0);
    assert_eq!(world.points[at].side, -1);
}

#[test]
fn two_enemies_on_a_point_hold_it_for_none() {
    let database = database("");
    let mut world = LandWorld::new(&database, &terrain(), &LandSetup::default());
    let at = world.add_point(&database, database.object_type("Outpost").unwrap().place(), [100.0, 100.0, 0.0], -1);
    unit(&mut world, &database, "Trooper", 0, [100.0, 100.0]);
    unit(&mut world, &database, "Trooper", 1, [100.0, 100.0]);
    assert_eq!(world.point_lead(&database, &world.points[at]), -1);
}

#[test]
fn the_cap_counts_the_base_and_held_points_and_use_rounds_by_the_constant() {
    let database =
        database("<Allow_Reinforcement_Percentage_Normalized>0.5</Allow_Reinforcement_Percentage_Normalized>");
    let mut world = LandWorld::new(&database, &terrain(), &LandSetup::default());
    world.add_point(&database, database.object_type("Reinforcement_Point").unwrap().place(), [50.0, 50.0, 0.0], 0);
    assert_eq!(world.pop_cap(&database, 0), 7.0);
    assert_eq!(world.pop_cap(&database, 1), 0.0);
    let trooper = database.object_type("Trooper").unwrap().place();
    let mut squad = world.make_squad(trooper, 0);
    squad.arriving = true;
    world.squads.push(squad);
    assert_eq!(world.pop_used(&database, 0), 1.0);
    assert_eq!(world.cant_reinforce(&database, 0, "Trooper", [60.0, 60.0], 0.0), None);
    assert_eq!(
        world.cant_reinforce(&database, 0, "Trooper", [160.0, 160.0], 5.5),
        Some(CantReinforce::PopulationLimit)
    );
    assert_eq!(world.cant_reinforce(&database, 1, "Trooper", [60.0, 60.0], 0.0), Some(CantReinforce::PopulationLimit));
    assert_eq!(world.cant_reinforce(&database, 0, "Nobody", [60.0, 60.0], 0.0), Some(CantReinforce::UnknownUnit));
    assert_eq!(world.cant_reinforce(&database, 0, "Trooper", [900.0, 900.0], 0.0), Some(CantReinforce::NotNearPoint));
}

#[test]
fn a_stream_pays_its_owner_times_what_its_team_owns() {
    let database = database("");
    let mut world = LandWorld::new(&database, &terrain(), &LandSetup::default());
    world.own(0, "Mine");
    let mine = unit(&mut world, &database, "Mine", 0, [10.0, 10.0]);
    let structure = world.unit_mut(mine).unwrap();
    structure.structure = true;
    structure.income = Some(Income { value: 10.0, every: 2.0, timer: 0.0, skirmish: false, split: None });
    world.update_economy(&database, 1.0);
    assert_eq!(world.credits[0], 6000.0);
    world.update_economy(&database, 1.0);
    assert_eq!((world.credits[0], world.earned[0]), (6020.0, 20.0));
}

#[test]
fn a_stream_favouring_its_owner_gives_allies_the_rest() {
    let database = database("");
    let setup = LandSetup { teams: Some(vec![0, 0]), ..LandSetup::default() };
    let world = LandWorld::new(&database, &terrain(), &setup);
    let split = IncomeSplit { split: true, full: false, favors: true, owner_share: Some(0.75) };
    let income = Income { value: 10.0, every: 1.0, timer: 0.0, skirmish: false, split: Some(split) };
    let mut owner = land::LandUnit::new(1, 0, 0);
    owner.structure = true;
    assert_eq!(world.income_shares(&owner, &income), vec![(0, 0.75), (1, 0.25)]);
}

#[test]
fn the_two_teams_behind_are_paid_toward_the_one_earning_most() {
    let database = database(
        "<Multiplayer_Losing_Team_Bonus_Credit_Percentage>0.5</Multiplayer_Losing_Team_Bonus_Credit_Percentage>",
    );
    let setup = LandSetup {
        factions: vec!["Empire".to_owned(), "Rebel".to_owned(), "Pirates".to_owned()],
        credits: 0.0,
        ..LandSetup::default()
    };
    let mut world = LandWorld::new(&database, &terrain(), &setup);
    let mine = unit(&mut world, &database, "Trooper", 0, [10.0, 10.0]);
    let structure = world.unit_mut(mine).unwrap();
    structure.structure = true;
    structure.income = Some(Income { value: 10.0, every: 5.0, timer: 0.0, skirmish: false, split: None });
    world.losing_team_bonus(&database, 1.0);
    assert_eq!(world.credits, vec![0.0, 1.0, 1.0]);
}

#[test]
fn a_structure_heals_its_most_hurt_ally_in_reach() {
    let database = database("");
    let mut world = LandWorld::new(&database, &terrain(), &LandSetup::default());
    let healer = unit(&mut world, &database, "Trooper", 0, [0.0, 0.0]);
    let near = unit(&mut world, &database, "Trooper", 0, [30.0, 0.0]);
    let worse = unit(&mut world, &database, "Trooper", 0, [0.0, 40.0]);
    let far = unit(&mut world, &database, "Trooper", 0, [300.0, 0.0]);
    for (id, health) in [(near, 80.0), (worse, 50.0), (far, 10.0)] {
        world.unit_mut(id).unwrap().health = health;
    }
    let structure = world.unit_mut(healer).unwrap();
    structure.structure = true;
    structure.heals = vec![Heal {
        range: 100.0,
        amount: 5.0,
        percent: 0.1,
        every: 1.0,
        timer: 0.0,
        categories: vec!["INFANTRY".to_owned()],
        types: Vec::new(),
        excluded: Vec::new(),
        sound: "Heal".to_owned(),
        effect: String::new(),
    }];
    let healed = world.update_economy(&database, 1.0);
    assert_eq!(healed.iter().map(|healed| healed.unit).collect::<Vec<_>>(), vec![worse]);
    assert_eq!(world.unit(worse).unwrap().health, 65.0);
}
