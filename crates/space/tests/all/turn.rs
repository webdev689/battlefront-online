//! A unit's own turn, on a database built here; every value expected is the reference's own `World`'s `updateSome`,
//! `applyUpgrade` and projectile mods' end in `updateEnd`, set up as the battle thread's `setUp` does, on the same files
//! and steps; but where an upgrade raises the station, which the space crate's note lists.

use std::collections::BTreeMap;

use xml::Database;

use space::{Adjust, Event, Hit, PlayerEntry, Setup, TeamSetup, World};

const UNITS: &str = r#"
<SpaceUnit Name="Cruiser">
  <Behavior>STARSHIP_LOCOMOTOR, POWERED</Behavior><Tactical_Health>1000</Tactical_Health>
  <Shield_Points>300</Shield_Points><Shield_Refresh_Rate>30</Shield_Refresh_Rate>
  <Energy_Capacity>400</Energy_Capacity><Energy_Refresh_Rate>40</Energy_Refresh_Rate>
  <HardPoints>HP_Fixed</HardPoints><CategoryMask>Capital</CategoryMask>
</SpaceUnit>
<SpaceUnit Name="Drained">
  <Behavior>STARSHIP_LOCOMOTOR, POWERED</Behavior><Tactical_Health>100</Tactical_Health>
  <Energy_Capacity>100</Energy_Capacity><Energy_Refresh_Rate>-150</Energy_Refresh_Rate>
</SpaceUnit>
<SpaceUnit Name="Gunship">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>400</Tactical_Health><CategoryMask>Frigate</CategoryMask>
  <HardPoints>HP_Fixed</HardPoints>
</SpaceUnit>
<SpaceUnit Name="Field_Medic">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>300</Tactical_Health>
  <Abilities SubObjectList="Yes">
    <Force_Healing_Ability><Heal_Range>1000</Heal_Range><Heal_Amount>10</Heal_Amount>
      <Applicable_Unit_Categories>All</Applicable_Unit_Categories></Force_Healing_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Hastener">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
  <Abilities SubObjectList="Yes">
    <Income_Stream_Mod_Ability Name="Quick"><Interval_Multiplier>0.5</Interval_Multiplier>
      <Stacking_Category>D</Stacking_Category><Target_Stream_Source>Mine</Target_Stream_Source>
      <Initially_Enabled>Yes</Initially_Enabled></Income_Stream_Mod_Ability>
    <Income_Stream_Mod_Ability Name="Plain"><Stacking_Category>D</Stacking_Category>
      <Target_Stream_Source>Mine</Target_Stream_Source><Initially_Enabled>Yes</Initially_Enabled>
    </Income_Stream_Mod_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Carrier">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>1000</Tactical_Health>
  <Shield_Points>300</Shield_Points><Shield_Refresh_Rate>30</Shield_Refresh_Rate>
  <HardPoints>HP_Generator, HP_Generator</HardPoints><CategoryMask>Capital</CategoryMask>
</SpaceUnit>
<SpaceUnit Name="Frigate">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>400</Tactical_Health><CategoryMask>Frigate</CategoryMask>
</SpaceUnit>
<SpaceUnit Name="Hero">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>400</Tactical_Health><CategoryMask>SpaceHero</CategoryMask>
</SpaceUnit>
<SpaceStructure Name="Platform">
  <Tactical_Health>400</Tactical_Health><CategoryMask>Frigate</CategoryMask>
</SpaceStructure>
<SpaceUnit Name="Medic">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>300</Tactical_Health><CategoryMask>Corvette</CategoryMask>
  <Abilities SubObjectList="Yes">
    <Force_Healing_Ability><Heal_Range>1000</Heal_Range><Heal_Percent>0.1</Heal_Percent><Heal_Amount>5</Heal_Amount>
      <Heal_Interval_In_Secs>2</Heal_Interval_In_Secs>
      <Applicable_Unit_Categories>Frigate, Hero</Applicable_Unit_Categories>
    </Force_Healing_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Tender">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>300</Tactical_Health><CategoryMask>Corvette</CategoryMask>
  <Abilities SubObjectList="Yes">
    <Force_Healing_Ability><Heal_Range>1000</Heal_Range><Heal_Amount>50</Heal_Amount>
      <Single_Target_Heal>No</Single_Target_Heal>
      <Applicable_Unit_Types>Carrier</Applicable_Unit_Types><Excluded_Unit_Types>Frigate</Excluded_Unit_Types>
    </Force_Healing_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Self_Repair">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>1000</Tactical_Health>
  <HardPoints>HP_Generator, HP_Generator</HardPoints>
  <Abilities SubObjectList="Yes">
    <Force_Healing_Ability><Heal_Percent>0.2</Heal_Percent><Heal_Interval_In_Secs>1</Heal_Interval_In_Secs>
    </Force_Healing_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Mine">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
  <Abilities SubObjectList="Yes">
    <Income_Stream_Ability><Base_Income_Value>100</Base_Income_Value><Base_Interval_In_Secs>10</Base_Interval_In_Secs>
    </Income_Stream_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Skirmish_Mine">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
  <Abilities SubObjectList="Yes">
    <Income_Stream_Ability><Base_Income_Value>100</Base_Income_Value>
      <Activation_Style>Skirmish_Automatic</Activation_Style></Income_Stream_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Booster">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
  <HardPoints>HP_Enabler</HardPoints>
  <Abilities SubObjectList="Yes">
    <Income_Stream_Mod_Ability Name="Strong"><Income_Multiplier>2</Income_Multiplier>
      <Interval_Multiplier>2</Interval_Multiplier><Stacking_Category>A</Stacking_Category>
      <Target_Stream_Source>Mine</Target_Stream_Source><Initially_Enabled>Yes</Initially_Enabled>
    </Income_Stream_Mod_Ability>
    <Income_Stream_Mod_Ability Name="Weak"><Income_Multiplier>1.5</Income_Multiplier>
      <Stacking_Category>A</Stacking_Category><Target_Stream_Source>Mine</Target_Stream_Source>
      <Initially_Enabled>Yes</Initially_Enabled></Income_Stream_Mod_Ability>
    <Income_Stream_Mod_Ability Name="Boost"><Income_Additive_Value>20</Income_Additive_Value>
      <Stacking_Category>B</Stacking_Category><Target_Stream_Source>Mine</Target_Stream_Source>
      <Affects_All_Allied_Sources>Yes</Affects_All_Allied_Sources><Initially_Enabled>Yes</Initially_Enabled>
    </Income_Stream_Mod_Ability>
    <Income_Stream_Mod_Ability Name="Drain"><Income_Additive_Value>-1000</Income_Additive_Value>
      <Stacking_Category>C</Stacking_Category><Target_Stream_Source>Mine</Target_Stream_Source>
      <Reverse_Application_Logic>Yes</Reverse_Application_Logic></Income_Stream_Mod_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Point">
  <Behavior>CAPTURE_POINT</Behavior><Tactical_Health>500</Tactical_Health><Capture_Point_Radius>500</Capture_Point_Radius>
  <Capture_Point_Transition_Time_Seconds>4</Capture_Point_Transition_Time_Seconds>
  <Tactical_Buildable_Objects_Multiplayer>Empire, Frigate, Rebel, Cruiser</Tactical_Buildable_Objects_Multiplayer>
</SpaceUnit>
<SpaceUnit Name="Mine_Pad">
  <Behavior>CAPTURE_POINT</Behavior><Capture_Point_Radius>500</Capture_Point_Radius>
  <Capture_Point_Transition_Time_Seconds>2</Capture_Point_Transition_Time_Seconds><Affiliation>Rebel</Affiliation>
</SpaceUnit>
<SpaceUnit Name="Probe">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>50</Tactical_Health>
  <Influences_Capture_Point>No</Influences_Capture_Point>
</SpaceUnit>
<SpaceUnit Name="Gunboat">
  <Behavior>STARSHIP_LOCOMOTOR, AMBIENT_SFX</Behavior><Tactical_Health>300</Tactical_Health>
  <Shield_Points>100</Shield_Points><SFXEvent_Ambient_Moving>Unit_Fly_By</SFXEvent_Ambient_Moving>
  <SFXEvent_Ambient_Moving_Min_Delay_Seconds>2</SFXEvent_Ambient_Moving_Min_Delay_Seconds>
  <SFXEvent_Ambient_Moving_Max_Delay_Seconds>6</SFXEvent_Ambient_Moving_Max_Delay_Seconds>
  <Projectile_Types>Ion_Shot</Projectile_Types>
</SpaceUnit>
<Projectile Name="Ion_Shot">
  <Projectile_Combat_Mod>COMBAT_MOD_DAMAGE</Projectile_Combat_Mod>
  <Projectile_Combat_Mod_Value>-0.5</Projectile_Combat_Mod_Value>
  <Projectile_Combat_Mod_Duration>3</Projectile_Combat_Mod_Duration>
</Projectile>
<UpgradeObject Name="Refinery">
  <Abilities SubObjectList="Yes">
    <Income_Stream_Mod_Ability><Income_Multiplier>1.5</Income_Multiplier><Income_Additive_Value>10</Income_Additive_Value>
      <Target_Stream_Source>Mine, Other</Target_Stream_Source></Income_Stream_Mod_Ability>
    <Bounty_On_Faction_Ability><Bounty_Percentage_Amount>0.5</Bounty_Percentage_Amount>
      <Target_Faction_Names>Rebel</Target_Faction_Names></Bounty_On_Faction_Ability>
  </Abilities>
</UpgradeObject>
<UpgradeObject Name="Station_Upgrade">
  <Abilities SubObjectList="Yes">
    <Starbase_Upgrade_Ability/>
    <Income_Stream_Mod_Ability><Income_Multiplier>3</Income_Multiplier></Income_Stream_Mod_Ability>
  </Abilities>
</UpgradeObject>
"#;

const HARDPOINTS: &str = r#"
<HardPoint Name="HP_Fixed"><Type>HARD_POINT_SHIELD_GENERATOR</Type><Health>100</Health>
  <Is_Destroyable>No</Is_Destroyable></HardPoint>
<HardPoint Name="HP_Generator"><Type>HARD_POINT_SHIELD_GENERATOR</Type><Health>100</Health>
  <Is_Destroyable>Yes</Is_Destroyable></HardPoint>
<HardPoint Name="HP_Enabler"><Type>HARD_POINT_ENABLE_SPECIAL_ABILITY</Type><Health>50</Health>
  <Special_Ability_Name> drain </Special_Ability_Name></HardPoint>
"#;

fn database_with(constants: &str) -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
        (
            "Factions.xml",
            r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#
                .to_owned(),
        ),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>".to_owned()),
        ("Units.xml", format!("<Units>{UNITS}</Units>")),
        ("HardPoints.xml", format!("<HardPoints>{HARDPOINTS}</HardPoints>")),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

fn database() -> Database {
    database_with("")
}

/// The Empire's players 1 and 3, allies, player 3 earning twice the credits, and the Rebels' player 2.
fn world_with(database: &Database, campaign: bool) -> World {
    world_of(database, campaign, Adjust { health: 1.0, shield: 1.0, damage: 1.0, credit: 2.0, build_space: 1.0 })
}

/// The Empire's players 1 and 3, allies, player 3 adjusted, and the Rebels' player 2.
fn world_of(database: &Database, campaign: bool, doubled: Adjust) -> World {
    let player = |id, team| PlayerEntry { id, team, ..PlayerEntry::default() };
    let setup = Setup {
        seed: 7,
        min: [-4000.0; 2],
        max: [4000.0; 2],
        campaign,
        teams: vec![
            TeamSetup { faction: "Empire".to_owned(), ..TeamSetup::default() },
            TeamSetup { faction: "Rebel".to_owned(), ..TeamSetup::default() },
        ],
        players: vec![player(1, 0), player(2, 1), PlayerEntry { adjust: Some(doubled), ..player(3, 0) }],
        ..Setup::default()
    };
    World::set_up(database, &setup).unwrap()
}

fn world(database: &Database) -> World {
    world_with(database, false)
}

fn spawn(world: &mut World, database: &Database, name: &str, player: i32, x: f64) -> usize {
    let id = world.spawn(database, &database.object_type(name).unwrap(), player, [x, 0.0, 0.0]).unwrap();
    world.place_of(id).unwrap()
}

/// Turns of the units, each of a step's length, as the step takes them.
fn turn(world: &mut World, database: &Database, step: f64, times: usize) {
    for _ in 0..times {
        world.time += step;
        world.update_units(database, step);
    }
}

#[test]
fn energy_refills_and_shields_recharge_paying_in_energy_each_by_its_interval() {
    let database = database();
    let mut world = world(&database);
    let cruiser = spawn(&mut world, &database, "Cruiser", 1, 0.0);
    world.units[cruiser].shield = 100.0;
    turn(&mut world, &database, 1.0, 3);
    let unit = &world.units[cruiser];
    let energy = unit.energy.unwrap();
    assert_eq!((unit.shield, unit.shield_tick, energy.value, energy.tick), (130.0, 0.0, 250.0, 3.0));
    turn(&mut world, &database, 1.0, 2);
    let unit = &world.units[cruiser];
    let energy = unit.energy.unwrap();
    assert_eq!((unit.shield, unit.shield_tick, energy.value, energy.tick, energy.every), (130.0, 2.0, 290.0, 0.0, 5.0));
}

#[test]
fn a_units_mods_scale_its_recharges_and_energy_drained_stops_at_none() {
    let database = database();
    let mut world = world(&database);
    let cruiser = spawn(&mut world, &database, "Cruiser", 1, 0.0);
    world.units[cruiser].energy.as_mut().unwrap().value = 100.0;
    world.units[cruiser].mods.energy_interval = 2.0;
    world.units[cruiser].mods.energy_regen = 0.5;
    turn(&mut world, &database, 1.0, 16);
    let energy = world.units[cruiser].energy.unwrap();
    assert_eq!((energy.value, energy.tick, energy.every), (140.0, 1.0, 10.0));
    let mut world = self::world(&database);
    let carrier = spawn(&mut world, &database, "Carrier", 1, 0.0);
    world.units[carrier].shield = 0.0;
    world.units[carrier].mods.shield_interval = 0.5;
    world.units[carrier].mods.shield_regen = 2.0;
    turn(&mut world, &database, 1.0, 2);
    assert_eq!((world.units[carrier].shield, world.units[carrier].shield_tick), (60.0, 0.5));
    turn(&mut world, &database, 1.0, 1);
    assert_eq!((world.units[carrier].shield, world.units[carrier].shield_tick), (120.0, 0.0));
    let mut world = self::world(&database);
    let drained = spawn(&mut world, &database, "Drained", 1, 0.0);
    turn(&mut world, &database, 5.0, 1);
    assert_eq!(world.units[drained].energy.unwrap().value, 0.0);
}

#[test]
fn shields_wait_for_the_energy_they_cost_and_come_back_only_to_a_cap_while_held_down() {
    let database = database();
    let mut world = world(&database);
    let lacking = spawn(&mut world, &database, "Cruiser", 1, 0.0);
    world.units[lacking].shield = 100.0;
    turn(&mut world, &database, 1.0, 2);
    world.units[lacking].energy.as_mut().unwrap().value = 10.0;
    turn(&mut world, &database, 1.0, 1);
    assert_eq!((world.units[lacking].shield, world.units[lacking].energy.unwrap().value), (100.0, 10.0));
    let mut world = self::world(&database);
    let held = spawn(&mut world, &database, "Cruiser", 1, 0.0);
    world.units[held].shield = 0.0;
    world.units[held].shield_down_timer = 4.0;
    turn(&mut world, &database, 1.0, 3);
    let unit = &world.units[held];
    assert_eq!((unit.shield, unit.shield_down_timer, unit.energy.unwrap().value), (0.25, 1.0, 398.75));
}

#[test]
fn fallen_generators_slow_the_shields_and_the_hull_and_hardpoints_are_held_together() {
    let database = database();
    let mut world = world(&database);
    let carrier = spawn(&mut world, &database, "Carrier", 1, 0.0);
    world.units[carrier].shield = 0.0;
    world.units[carrier].hardpoints[1].alive = false;
    world.units[carrier].hardpoints[1].health = 0.0;
    turn(&mut world, &database, 1.0, 3);
    assert_eq!((world.units[carrier].health, world.units[carrier].shield), (700.0, 15.0));
    let mut world = self::world(&database);
    let carrier = spawn(&mut world, &database, "Carrier", 1, 0.0);
    world.units[carrier].health = 100.0;
    world.units[carrier].hardpoints[1].health = 10.0;
    turn(&mut world, &database, 1.0, 1);
    let healths: Vec<f64> = world.units[carrier].hardpoints.iter().map(|hardpoint| hardpoint.health).collect();
    assert_eq!((world.units[carrier].health, healths), (100.0, vec![75.0, 7.5]));
    // A fallen hardpoint gives up none, even with health on it, as a station's upgrade leaves one.
    let mut world = self::world(&database);
    let carrier = spawn(&mut world, &database, "Carrier", 1, 0.0);
    world.units[carrier].health = 100.0;
    world.units[carrier].hardpoints[1].alive = false;
    world.units[carrier].hardpoints[1].health = 50.0;
    turn(&mut world, &database, 1.0, 1);
    let healths: Vec<f64> = world.units[carrier].hardpoints.iter().map(|hardpoint| hardpoint.health).collect();
    assert_eq!((world.units[carrier].health, healths), (100.0, vec![80.0, 50.0]));
    // A constraint below 0 lets a ruined hull take its hardpoints down with it, and their shields.
    let database = database_with("<Hull_Vs_Hard_Points_Health_Constraint>-0.2</Hull_Vs_Hard_Points_Health_Constraint>");
    let mut world = self::world(&database);
    let carrier = spawn(&mut world, &database, "Carrier", 1, 0.0);
    world.units[carrier].health = 0.0;
    turn(&mut world, &database, 1.0, 1);
    let unit = &world.units[carrier];
    assert!(unit.hardpoints.iter().all(|hardpoint| !hardpoint.alive && hardpoint.health == 0.0));
    assert_eq!((unit.shield, unit.shield_down_timer, unit.dead), (0.0, 5.0, false));
}

#[test]
fn a_healer_mends_the_most_hurt_unit_it_may_each_interval_and_says_so() {
    let database = database();
    let mut world = world(&database);
    let medic = spawn(&mut world, &database, "Medic", 1, 0.0);
    let hurt = [("Frigate", 1, 300.0, 200.0), ("Hero", 3, 600.0, 100.0), ("Frigate", 2, 100.0, 10.0)];
    let others = [("Platform", 1, 200.0, 10.0), ("Frigate", 1, 3000.0, 10.0), ("Cruiser", 1, 100.0, 10.0)];
    let mut places = Vec::new();
    for (name, player, x, health) in hurt.into_iter().chain(others) {
        let place = spawn(&mut world, &database, name, player, x);
        world.units[place].health = health;
        places.push(place);
    }
    turn(&mut world, &database, 1.0, 3);
    let healths: Vec<f64> = places.iter().map(|&place| world.units[place].health).collect();
    assert_eq!(healths, [200.0, 190.0, 10.0, 10.0, 10.0, 10.0]);
    assert_eq!(world.units[medic].heals[0].timer, 2.0);
    let hero = world.units[places[1]].id;
    let healed = Event::Healed { unit: hero, by: world.units[medic].id };
    assert_eq!(world.events, [healed.clone(), healed]);
    // A hardpoint that cannot fall is not mended: the hull is.
    let mut world = self::world(&database);
    spawn(&mut world, &database, "Medic", 1, 0.0);
    let gunship = spawn(&mut world, &database, "Gunship", 1, 300.0);
    world.units[gunship].health = 200.0;
    world.units[gunship].hardpoints[0].health = 30.0;
    turn(&mut world, &database, 1.0, 1);
    assert_eq!((world.units[gunship].health, world.units[gunship].hardpoints[0].health), (245.0, 30.0));
    // `ALL` names every category.
    let mut world = self::world(&database);
    spawn(&mut world, &database, "Field_Medic", 1, 0.0);
    let cruiser = spawn(&mut world, &database, "Cruiser", 1, 300.0);
    world.units[cruiser].health = 500.0;
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(world.units[cruiser].health, 510.0);
}

#[test]
fn a_healer_of_many_mends_each_it_may_and_one_without_reach_mends_itself_weakest_part_first() {
    let database = database();
    let mut world = world(&database);
    spawn(&mut world, &database, "Tender", 1, 0.0);
    let carrier = spawn(&mut world, &database, "Carrier", 1, 300.0);
    let frigate = spawn(&mut world, &database, "Frigate", 1, 300.0);
    let whole = spawn(&mut world, &database, "Carrier", 3, 600.0);
    world.units[carrier].hardpoints[0].health = 40.0;
    world.units[frigate].health = 100.0;
    world.units[whole].health = 800.0;
    turn(&mut world, &database, 1.0, 1);
    let hardpoints =
        |place: usize| -> Vec<f64> { world.units[place].hardpoints.iter().map(|point| point.health).collect() };
    assert_eq!((hardpoints(carrier), world.units[frigate].health), (vec![90.0, 100.0], 100.0));
    assert_eq!((hardpoints(whole), world.units[whole].health), (vec![100.0, 100.0], 800.0));
    assert!(world.events.is_empty());
    let mut world = self::world(&database);
    let repair = spawn(&mut world, &database, "Self_Repair", 1, 0.0);
    world.units[repair].hardpoints[1].health = 30.0;
    world.units[repair].health = 500.0;
    turn(&mut world, &database, 1.0, 2);
    world.units[repair].hardpoints[1].health = 100.0;
    turn(&mut world, &database, 1.0, 1);
    let healths: Vec<f64> = world.units[repair].hardpoints.iter().map(|point| point.health).collect();
    assert_eq!((healths, world.units[repair].health), (vec![88.875, 72.5], 500.0));
    // A whole hull is not whole health where a hardpoint it dies with is hurt.
    let mut world = self::world(&database);
    let repair = spawn(&mut world, &database, "Self_Repair", 1, 0.0);
    world.units[repair].hardpoints[1].health = 70.0;
    turn(&mut world, &database, 1.0, 1);
    let healths: Vec<f64> = world.units[repair].hardpoints.iter().map(|point| point.health).collect();
    assert_eq!((healths, world.units[repair].health), (vec![100.0, 90.0], 1000.0));
}

#[test]
fn a_heal_finds_a_units_standing_hardpoints_and_neither_share_passes_whole() {
    let database = database();
    let mut world = world(&database);
    let frigate = spawn(&mut world, &database, "Frigate", 1, 0.0);
    let carrier = spawn(&mut world, &database, "Carrier", 1, 0.0);
    world.units[frigate].health = 600.0;
    let unit = &mut world.units[carrier];
    unit.hardpoints[1].alive = false;
    unit.hardpoints[1].health = 0.0;
    unit.hardpoints[0].health = 50.0;
    unit.health = 900.0;
    let shares = |place: usize| (world.units[place].heal_share(), world.units[place].health_fraction());
    assert_eq!((shares(frigate), shares(carrier)), ((1.0, 1.0), (0.5, 0.25)));
}

#[test]
fn income_takes_its_teams_upgrades_and_the_largest_of_each_category_its_side_gives() {
    let database = database();
    let mut world = world(&database);
    let mine = spawn(&mut world, &database, "Mine", 1, 0.0);
    spawn(&mut world, &database, "Booster", 1, 0.0);
    spawn(&mut world, &database, "Booster", 3, 0.0);
    assert!(world.apply_upgrade(&database, 1, &database.object_type("Refinery").unwrap(), None));
    turn(&mut world, &database, 1.0, 1);
    let income = world.units[mine].income.unwrap();
    assert_eq!((income.rate, income.timer), (Some(16.5), 1.0));
    let credits: Vec<(f64, f64)> = world.players.iter().map(|player| (player.credits, player.stats.earned)).collect();
    assert_eq!(credits, [(6016.5, 16.5), (6000.0, 0.0), (6033.0, 33.0)]);
    // With its enabling hardpoint gone, a modifier of reversed logic gives.
    let mut world = self::world(&database);
    let mine = spawn(&mut world, &database, "Mine", 1, 0.0);
    let booster = spawn(&mut world, &database, "Booster", 1, 0.0);
    world.units[booster].hardpoints[0].alive = false;
    world.units[booster].hardpoints[0].health = 0.0;
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(world.units[mine].income.unwrap().rate, Some(-39.0));
    let credits: Vec<f64> = world.players.iter().map(|player| player.stats.earned).collect();
    assert_eq!((credits, world.units[booster].health), (vec![-39.0, 0.0, -78.0], 20.0));
    // A modifier that does not stretch the interval leaves its category's shortening as it is.
    let mut world = self::world(&database);
    let mine = spawn(&mut world, &database, "Mine", 1, 0.0);
    spawn(&mut world, &database, "Hastener", 1, 0.0);
    turn(&mut world, &database, 1.0, 1);
    assert_eq!((world.units[mine].income.unwrap().rate, world.players[0].stats.earned), (Some(20.0), 20.0));
    // An enemy's modifiers, even those for all its allies, give nothing.
    let mut world = self::world(&database);
    let mine = spawn(&mut world, &database, "Mine", 1, 0.0);
    spawn(&mut world, &database, "Booster", 2, 0.0);
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(world.units[mine].income.unwrap().rate, Some(10.0));
    let earned: Vec<f64> = world.players.iter().map(|player| player.stats.earned).collect();
    assert_eq!(earned, [10.0, 0.0, 20.0]);
}

#[test]
fn income_comes_by_the_second_and_a_campaign_pays_none_that_is_for_skirmishes() {
    let database = database();
    let mut world = world(&database);
    let mine = spawn(&mut world, &database, "Mine", 1, 0.0);
    turn(&mut world, &database, 4.0, 3);
    assert_eq!((world.units[mine].income.unwrap().timer, world.players[0].credits), (2.0, 6120.0));
    let mut world = world_with(&database, true);
    let skirmish = spawn(&mut world, &database, "Skirmish_Mine", 1, 0.0);
    spawn(&mut world, &database, "Mine", 2, 0.0);
    turn(&mut world, &database, 1.0, 1);
    let income = world.units[skirmish].income.unwrap();
    assert_eq!((income.rate, income.timer), (None, 0.0));
    let earned: Vec<f64> = world.players.iter().map(|player| player.stats.earned).collect();
    assert_eq!(earned, [0.0, 10.0, 0.0]);
}

#[test]
fn an_upgrade_takes_effect_for_its_team_but_one_raising_the_station_is_not_held_by_name() {
    let database = database();
    let mut world = world(&database);
    let raise = database.object_type("Station_Upgrade").unwrap();
    assert!(world.apply_upgrade(&database, 1, &raise, None));
    assert!(world.teams[0].upgrades.is_empty());
    let multipliers: Vec<f64> = world.teams[0].income_mods.iter().map(|made| made.multiplier).collect();
    assert_eq!(multipliers, [3.0]);
    world.teams[0].income_mods.clear();
    let refinery = database.object_type("Refinery").unwrap();
    assert!(!world.apply_upgrade(&database, 9, &refinery, None));
    assert!(world.apply_upgrade(&database, 2, &refinery, None));
    let team = &world.teams[1];
    let made = &team.income_mods[0];
    assert_eq!(team.upgrades.iter().collect::<Vec<_>>(), ["REFINERY"]);
    assert_eq!((made.multiplier, made.add, made.stack.as_str(), made.source.as_str()), (1.5, 10.0, "", "MINE, OTHER"));
    let bounties: Vec<f64> = [1, 2, 3].iter().map(|player| world.bounty.percent(player, "Rebel")).collect();
    assert_eq!(bounties, [0.0, 0.5, 0.0]);
}

#[test]
fn a_capture_point_goes_to_the_one_team_in_reach_and_back_to_nobody_when_contested() {
    let database = database();
    let mut world = world(&database);
    let point = spawn(&mut world, &database, "Point", -1, 0.0);
    spawn(&mut world, &database, "Frigate", 1, 100.0);
    spawn(&mut world, &database, "Probe", 2, 100.0);
    turn(&mut world, &database, 1.0, 3);
    let capture = world.units[point].capture.unwrap();
    assert_eq!((capture.by, capture.progress, world.units[point].player), (Some(1), 3.0, -1));
    turn(&mut world, &database, 1.0, 1);
    let unit = &world.units[point];
    let capture = unit.capture.unwrap();
    assert_eq!((capture.by, capture.progress, unit.player, unit.pad_owner), (Some(1), 0.0, 1, Some(1)));
    let built: Vec<&str> = unit.build_list.iter().map(|&kind| database.types.at(kind).unwrap().name()).collect();
    assert_eq!(built, ["Frigate"]);
    let id = unit.id;
    assert_eq!(world.events, [Event::Captured { pad: id, player: 1 }]);
    // Contested before the countdown has passed, it stays.
    spawn(&mut world, &database, "Frigate", 2, 200.0);
    turn(&mut world, &database, 1.0, 3);
    assert_eq!(world.units[point].capture.unwrap().progress, 0.0);
    world.time += 30.0;
    turn(&mut world, &database, 1.0, 4);
    let unit = &world.units[point];
    let capture = unit.capture.unwrap();
    assert_eq!((capture.by, capture.progress, unit.player, unit.pad_owner), (None, 0.0, -1, Some(1)));
    assert!(unit.build_list.is_empty());
    assert_eq!(world.events[1], Event::Neutralised { pad: id, player: 1 });
}

#[test]
fn a_capture_point_goes_to_the_first_player_found_of_the_team_in_reach() {
    let database = database();
    let mut world = world(&database);
    let point = spawn(&mut world, &database, "Point", -1, 0.0);
    spawn(&mut world, &database, "Frigate", 3, 100.0);
    spawn(&mut world, &database, "Frigate", 1, 100.0);
    turn(&mut world, &database, 1.0, 4);
    let unit = &world.units[point];
    assert_eq!((unit.player, unit.pad_owner, unit.capture.unwrap().by), (3, Some(3), Some(3)));
    assert_eq!(world.events, [Event::Captured { pad: world.units[point].id, player: 3 }]);
}

#[test]
fn a_capture_point_loses_its_progress_while_contested_and_ignores_units_beyond_its_reach() {
    let database = database();
    let mut world = world(&database);
    let point = spawn(&mut world, &database, "Point", -1, 0.0);
    spawn(&mut world, &database, "Frigate", 1, 100.0);
    turn(&mut world, &database, 1.0, 3);
    spawn(&mut world, &database, "Frigate", 2, 200.0);
    turn(&mut world, &database, 1.0, 2);
    let capture = world.units[point].capture.unwrap();
    assert_eq!((capture.by, capture.progress), (Some(1), 1.0));
    let mut world = self::world(&database);
    let point = spawn(&mut world, &database, "Point", -1, 0.0);
    spawn(&mut world, &database, "Frigate", 1, 600.0);
    turn(&mut world, &database, 1.0, 5);
    let capture = world.units[point].capture.unwrap();
    assert_eq!((capture.by, capture.progress), (None, 0.0));
}

#[test]
fn a_pad_goes_only_to_a_faction_it_names_and_to_nobody_once_left() {
    let database = database();
    let mut world = world(&database);
    let pad = spawn(&mut world, &database, "Mine_Pad", -1, 0.0);
    let empire = spawn(&mut world, &database, "Frigate", 1, 100.0);
    let rebel = spawn(&mut world, &database, "Frigate", 2, 100.0);
    turn(&mut world, &database, 1.0, 2);
    let unit = &world.units[pad];
    assert_eq!((unit.pad_owner, unit.capture.unwrap().by, unit.player), (Some(2), Some(2), -1));
    for place in [rebel, empire] {
        world.units[place].dead = true;
    }
    world.time += 30.0;
    turn(&mut world, &database, 1.0, 2);
    let unit = &world.units[pad];
    assert_eq!((unit.pad_owner, unit.capture.unwrap().by), (None, None));
    let id = unit.id;
    assert_eq!(world.events, [Event::Captured { pad: id, player: 2 }, Event::Neutralised { pad: id, player: 2 }]);
}

#[test]
fn who_hurt_a_unit_fades_every_five_seconds_until_forgotten() {
    let database = database();
    let mut world = world(&database);
    let cruiser = spawn(&mut world, &database, "Cruiser", 1, 0.0);
    let frigate = spawn(&mut world, &database, "Frigate", 2, 0.0);
    let (target, from) = (world.units[cruiser].id, world.units[frigate].id);
    let hit = Hit { damage_type: "Damage_Normal".to_owned(), from: Some(from), attacker: Some(2), ..Hit::default() };
    world.damage(&database, target, 120.0, &hit);
    assert_eq!((world.units[cruiser].hurt_by[0].tracked, world.units[cruiser].hurt_by_next), (120.0, Some(1.0 / 30.0)));
    world.time += 5.0;
    turn(&mut world, &database, 0.5, 1);
    let unit = &world.units[cruiser];
    assert_eq!((unit.hurt_by[0].tracked, unit.hurt_by_next), (55.0, Some(1.0 / 30.0 + 5.0)));
    world.time += 5.0;
    turn(&mut world, &database, 0.5, 1);
    assert!(world.units[cruiser].hurt_by.is_empty());
    assert_eq!(world.units[cruiser].hurt_by_next, None);
    // Due the very moment the turn comes.
    let mut world = self::world(&database);
    let cruiser = spawn(&mut world, &database, "Cruiser", 1, 0.0);
    let frigate = spawn(&mut world, &database, "Frigate", 2, 0.0);
    let (target, from) = (world.units[cruiser].id, world.units[frigate].id);
    world.damage(&database, target, 120.0, &Hit { from: Some(from), ..hit.clone() });
    world.time += 1.0 / 30.0;
    turn(&mut world, &database, 0.0, 1);
    let unit = &world.units[cruiser];
    assert_eq!((unit.hurt_by[0].tracked, unit.hurt_by_next), (55.0, Some(1.0 / 30.0 + 5.0)));
    // One faded to none exactly is forgotten.
    let mut world = self::world(&database);
    let cruiser = spawn(&mut world, &database, "Cruiser", 1, 0.0);
    let frigate = spawn(&mut world, &database, "Frigate", 2, 0.0);
    let (target, from) = (world.units[cruiser].id, world.units[frigate].id);
    world.damage(&database, target, 65.0, &Hit { from: Some(from), ..hit });
    world.time += 5.0;
    turn(&mut world, &database, 0.5, 1);
    assert!(world.units[cruiser].hurt_by.is_empty());
    assert_eq!(world.units[cruiser].hurt_by_next, None);
}

#[test]
fn a_projectiles_mod_ends_once_its_time_is_up() {
    let database = database();
    let mut world = world(&database);
    let frigate = spawn(&mut world, &database, "Frigate", 1, 0.0);
    let gunboat = spawn(&mut world, &database, "Gunboat", 2, 0.0);
    let projectile = database.object_type("Ion_Shot").map(|shot| shot.place());
    let from = Some(world.units[gunboat].id);
    let hit = Hit { damage_type: "Damage_Normal".to_owned(), from, attacker: Some(2), projectile, ..Hit::default() };
    world.damage(&database, world.units[frigate].id, 10.0, &hit);
    world.time += 2.0;
    world.expire_projectile_mods(&database);
    assert_eq!((world.units[frigate].bonus.damage, world.units[frigate].combat_mods.len()), (0.5, 1));
    world.time += 1.0;
    world.expire_projectile_mods(&database);
    assert_eq!((world.units[frigate].bonus.damage, world.units[frigate].combat_mods.len()), (1.0, 0));
    // Its unit's player's adjustment holds as it works its bonuses out again; a dead unit's mod is left.
    let adjust = Adjust { health: 2.0, shield: 1.5, damage: 1.0, credit: 2.0, build_space: 1.0 };
    let mut world = world_of(&database, false, adjust);
    let adjusted = spawn(&mut world, &database, "Frigate", 3, 0.0);
    let dead = spawn(&mut world, &database, "Frigate", 1, 0.0);
    let gunboat = spawn(&mut world, &database, "Gunboat", 2, 0.0);
    let hit = Hit { from: Some(world.units[gunboat].id), ..hit };
    world.damage(&database, world.units[adjusted].id, 10.0, &hit);
    world.damage(&database, world.units[dead].id, 10.0, &hit);
    world.units[dead].dead = true;
    world.time += 3.0;
    world.expire_projectile_mods(&database);
    let unit = &world.units[adjusted];
    assert_eq!(
        (unit.health, unit.max_health, unit.bonus.health_adjust, unit.combat_mods.len()),
        (790.0, 800.0, 2.0, 0)
    );
    let unit = &world.units[dead];
    assert_eq!((unit.bonus.damage, unit.combat_mods.len()), (0.5, 1));
}

#[test]
fn units_that_fire_draw_their_next_scan_and_those_that_fly_by_their_next_sound() {
    let database = database();
    let mut world = world(&database);
    let armed = spawn(&mut world, &database, "Gunboat", 2, 0.0);
    let neutral = spawn(&mut world, &database, "Gunboat", -1, 0.0);
    turn(&mut world, &database, 1.0, 1);
    let timers = |world: &World, place: usize| (world.units[place].scan_timer, world.units[place].fly_timer);
    assert_eq!(timers(&world, armed), (0.574_146_749_777_719_4, Some(1.932_291_952_893_138)));
    assert_eq!(timers(&world, neutral), (0.154_569_637_612_439_7, Some(1.693_810_494_616_627_7)));
    // Its scan draws when it may next pick a target, after its next scan's wait.
    assert_eq!(world.units[armed].pick_at, Some(2.095_006_034_127_436_6));
    turn(&mut world, &database, 1.5, 3);
    assert_eq!(timers(&world, armed), (0.580_105_163_389_816_9, Some(2.392_468_820_326_030_3)));
    assert_eq!(timers(&world, neutral), (0.154_569_637_612_439_7, Some(1.092_378_870_584_070_7)));
    assert_eq!((world.units[armed].pick_at, world.random.draws()), (Some(6.643_757_862_737_402), 16));

    // A scan due the very moment the turn comes is drawn again.
    let mut world = self::world(&database);
    let armed = spawn(&mut world, &database, "Gunboat", 2, 0.0);
    world.units[armed].scan_timer = 1.0;
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(timers(&world, armed), (0.462_905_651_191_249_5, Some(2.236_557_100_899_517_5)));
    assert_eq!((world.units[armed].pick_at, world.random.draws()), (Some(2.116_536_494_111_642_2), 5));
}
