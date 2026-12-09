//! Abilities in play on a space world built here; every value expected is the reference's own `useAbility`,
//! `tickAbilities` and `addStatus` (`abilities.js`), through its `World`'s `updateSome`, `damage` and `bonusSource`,
//! set up as the battle thread's `setUp` does, on the same files and steps. A campaign's black market holds an
//! ability back by the list the world keeps for each faction, which the reference reads from its market.

use std::collections::BTreeMap;

use xml::Database;

use crate::{
    AbilityData, AbilityState, AbilityTarget, Event, Hit, Interdictor, Mods, PlayerEntry, Refusal, Reveal, Setup,
    Status, StatusSource, TeamSetup, Unit, World,
};

const UNITS: &str = r#"
<SpaceUnit Name="Booster">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health><CategoryMask>Corvette</CategoryMask>
  <Shield_Points>200</Shield_Points><Shield_Refresh_Rate>20</Shield_Refresh_Rate><HardPoints>HP_Engine</HardPoints>
  <Should_Be_Destroyed_When_All_Hardpoints_Destroyed>No</Should_Be_Destroyed_When_All_Hardpoints_Destroyed>
  <Unit_Abilities_Data SubObjectList="Yes">
    <Unit_Ability><Type>TURBO</Type><Recharge_Seconds>10</Recharge_Seconds>
      <GUI_Activated_Ability_Name>Turbo_Gui</GUI_Activated_Ability_Name>
      <Must_Be_Bought_On_Black_Market>Yes</Must_Be_Bought_On_Black_Market>
      <Mod_Multiplier>SPEED_MULTIPLIER, 2</Mod_Multiplier>
      <Mod_Multiplier>FIRE_RATE_MULTIPLIER, 0.05</Mod_Multiplier></Unit_Ability>
    <Unit_Ability><Type>DEFEND</Type><Expiration_Seconds>4</Expiration_Seconds>
      <Recharge_Seconds>20</Recharge_Seconds>
      <Mod_Multiplier>TAKE_DAMAGE_MULTIPLIER, 0.5</Mod_Multiplier>
      <Mod_Multiplier>SHIELD_REGEN_MULTIPLIER, 2</Mod_Multiplier>
      <Mod_Flag>ALLOW_TARGET_DIMINISHING_FIREPOWER, No</Mod_Flag>
      <Disable_Movement>Yes</Disable_Movement></Unit_Ability>
  </Unit_Abilities_Data>
</SpaceUnit>
<SpaceUnit Name="Weakener">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health>
  <Unit_Abilities_Data SubObjectList="Yes">
    <Unit_Ability><Type>WEAKEN_ENEMY</Type><Recharge_Seconds>30</Recharge_Seconds>
      <Spawned_Object_Type>Weaken_Shot</Spawned_Object_Type>
      <GUI_Activated_Ability_Name>Weaken_Spec</GUI_Activated_Ability_Name></Unit_Ability>
    <Unit_Ability><Type>CONCENTRATE_FIRE</Type><Expiration_Seconds>6</Expiration_Seconds>
      <Recharge_Seconds>12.5</Recharge_Seconds>
      <GUI_Activated_Ability_Name>Focus_Spec</GUI_Activated_Ability_Name></Unit_Ability>
    <Unit_Ability><Type>FOW_REVEAL_PING</Type><Recharge_Seconds>5</Recharge_Seconds>
      <Spawned_Object_Type>Ping</Spawned_Object_Type></Unit_Ability>
  </Unit_Abilities_Data>
  <Abilities SubObjectList="Yes">
    <Weaken_Enemy_Ability Name="Weaken_Spec">
      <Activation_Max_Range>1000</Activation_Max_Range></Weaken_Enemy_Ability>
    <Concentrate_Fire_Attack_Ability Name="Focus_Spec">
      <Target_Damage_Increase_Percent>0.25</Target_Damage_Increase_Percent>
      <Activation_Max_Range>800</Activation_Max_Range>
      <Applicable_Unit_Categories>Capital</Applicable_Unit_Categories>
    </Concentrate_Fire_Attack_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Corrupter">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health>
  <Unit_Abilities_Data SubObjectList="Yes">
    <Unit_Ability><Type>STEALTH</Type><Expiration_Seconds>20</Expiration_Seconds>
      <Recharge_Seconds>3</Recharge_Seconds></Unit_Ability>
    <Unit_Ability><Type>CORRUPT_SYSTEMS</Type><Recharge_Seconds>30</Recharge_Seconds>
      <GUI_Activated_Ability_Name>Corrupt_Spec</GUI_Activated_Ability_Name></Unit_Ability>
    <Unit_Ability><Type>BUZZ_DROIDS</Type><Recharge_Seconds>30</Recharge_Seconds></Unit_Ability>
  </Unit_Abilities_Data>
  <Abilities SubObjectList="Yes">
    <Corrupt_Systems_Ability Name="Corrupt_Spec"><Duration_In_Seconds>4</Duration_In_Seconds>
      <Shield_Drain_Per_Second>50</Shield_Drain_Per_Second><Excluded_Unit_Types>Frigate</Excluded_Unit_Types>
    </Corrupt_Systems_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Tractor">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health><Shield_Points>100</Shield_Points>
  <Unit_Abilities_Data SubObjectList="Yes">
    <Unit_Ability><Type>TRACTOR_BEAM</Type><Recharge_Seconds>8</Recharge_Seconds>
      <GUI_Activated_Ability_Name>Tractor_Spec</GUI_Activated_Ability_Name></Unit_Ability>
    <Unit_Ability><Type>LEECH_SHIELDS</Type><Recharge_Seconds>9</Recharge_Seconds>
      <GUI_Activated_Ability_Name>Leech_Spec</GUI_Activated_Ability_Name></Unit_Ability>
  </Unit_Abilities_Data>
  <Abilities SubObjectList="Yes">
    <Tractor_Beam_Ability Name="Tractor_Spec"><Activation_Max_Range>500</Activation_Max_Range>
      <Target_Speed_Decrease_Percent>0.4</Target_Speed_Decrease_Percent>
      <Applicable_Unit_Categories>Frigate</Applicable_Unit_Categories>
      <Applicable_Unit_Types>Carrier</Applicable_Unit_Types></Tractor_Beam_Ability>
    <Leech_Shields_Ability Name="Leech_Spec"><Activation_Max_Range>600</Activation_Max_Range>
      <Duration_In_Secs>3</Duration_In_Secs>
      <Shield_Damage_Per_Second>40</Shield_Damage_Per_Second>
      <Applicable_Unit_Categories>Corvette | All</Applicable_Unit_Categories></Leech_Shields_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Blaster">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health>
  <Unit_Abilities_Data SubObjectList="Yes">
    <Unit_Ability><Type>BLAST</Type><Recharge_Seconds>15</Recharge_Seconds>
      <GUI_Activated_Ability_Name>Blast_Spec</GUI_Activated_Ability_Name></Unit_Ability>
    <Unit_Ability><Type>SELF_DESTRUCT</Type><Expiration_Seconds>2</Expiration_Seconds></Unit_Ability>
  </Unit_Abilities_Data>
  <Abilities SubObjectList="Yes">
    <Blast_Ability Name="Blast_Spec"><Charge_Up_Seconds>2</Charge_Up_Seconds>
      <Damage_Multiplier>3</Damage_Multiplier></Blast_Ability>
    <Laser_Defense_Ability Name="Guard"><Activation_Style>Space_Automatic</Activation_Style>
      <Defense_Duration_In_Secs>30</Defense_Duration_In_Secs>
      <Recharge_Time_In_Secs>0.75</Recharge_Time_In_Secs></Laser_Defense_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Jammer">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health><HardPoints>HP_Well</HardPoints>
  <Should_Be_Destroyed_When_All_Hardpoints_Destroyed>No</Should_Be_Destroyed_When_All_Hardpoints_Destroyed>
  <Projectile_Types>Shot_A, Shot_B</Projectile_Types>
  <Unit_Abilities_Data SubObjectList="Yes">
    <Unit_Ability><Type>SENSOR_JAMMING</Type><Expiration_Seconds>3</Expiration_Seconds>
      <Effective_Radius>500</Effective_Radius>
      <Recharge_Seconds>6</Recharge_Seconds></Unit_Ability>
    <Unit_Ability><Type>INTERDICT</Type><Recharge_Seconds>4</Recharge_Seconds></Unit_Ability>
    <Unit_Ability><Type>LURE</Type><Active_By_Default>Yes</Active_By_Default></Unit_Ability>
    <Unit_Ability><Type>SWAP_WEAPONS</Type></Unit_Ability>
  </Unit_Abilities_Data>
</SpaceUnit>
<SpaceUnit Name="Barrager">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health>
  <Targeting_Max_Attack_Distance>1000</Targeting_Max_Attack_Distance>
  <Unit_Abilities_Data SubObjectList="Yes">
    <Unit_Ability><Type>BARRAGE</Type><Expiration_Seconds>5</Expiration_Seconds></Unit_Ability>
  </Unit_Abilities_Data>
</SpaceUnit>
<SpaceUnit Name="Cruiser">
  <Behavior>STARSHIP_LOCOMOTOR, POWERED</Behavior><Tactical_Health>1000</Tactical_Health>
  <Energy_Capacity>400</Energy_Capacity><Energy_Refresh_Rate>40</Energy_Refresh_Rate>
  <CategoryMask>Capital</CategoryMask>
</SpaceUnit>
<SpaceUnit Name="Carrier">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>1000</Tactical_Health>
  <Shield_Points>300</Shield_Points><CategoryMask>Capital</CategoryMask>
</SpaceUnit>
<SpaceUnit Name="Frigate">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>400</Tactical_Health><CategoryMask>Frigate</CategoryMask>
</SpaceUnit>
<SpaceStructure Name="Platform">
  <Tactical_Health>400</Tactical_Health><CategoryMask>Frigate</CategoryMask>
</SpaceStructure>
<Projectile Name="Weaken_Shot"><Projectile_Weaken_Enemy_Radius>300</Projectile_Weaken_Enemy_Radius>
  <Projectile_Weaken_Enemy_Duration_Seconds>5</Projectile_Weaken_Enemy_Duration_Seconds>
  <Projectile_Weaken_Enemy_Take_Damage_Increase_Percent>0.5</Projectile_Weaken_Enemy_Take_Damage_Increase_Percent>
</Projectile>
<Projectile Name="Ping"><Space_FOW_Reveal_Range>800</Space_FOW_Reveal_Range></Projectile>
<Projectile Name="Shot_A"><Projectile_Damage>10</Projectile_Damage></Projectile>
<Projectile Name="Shot_B"><Projectile_Damage>20</Projectile_Damage></Projectile>
<Projectile Name="Drain_Shot"><Projectile_Does_Energy_Damage>Yes</Projectile_Does_Energy_Damage>
  <Projectile_Disables_Engines_When_Power_Drained>Yes</Projectile_Disables_Engines_When_Power_Drained>
  <Projectile_Disable_Engines_Duration>3</Projectile_Disable_Engines_Duration>
</Projectile>
<UpgradeObject Name="Quick_Recharge">
  <Abilities SubObjectList="Yes">
    <Combat_Bonus_Ability><Ability_Recharge_Bonus_Percentage>-0.25</Ability_Recharge_Bonus_Percentage>
      <Applicable_Unit_Types>Booster</Applicable_Unit_Types></Combat_Bonus_Ability>
  </Abilities>
</UpgradeObject>
"#;

const HARDPOINTS: &str = r#"
<HardPoint Name="HP_Engine"><Type>HARD_POINT_ENGINE</Type><Health>50</Health><Is_Destroyable>Yes</Is_Destroyable>
  <Collision_Mesh>Engine_Mesh</Collision_Mesh></HardPoint>
<HardPoint Name="HP_Well"><Type>HARD_POINT_GRAVITY_WELL</Type><Health>50</Health><Is_Destroyable>Yes</Is_Destroyable>
  <Collision_Mesh>Well_Mesh</Collision_Mesh></HardPoint>
"#;

fn database() -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", "<GameConstants></GameConstants>".to_owned()),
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

/// The Empire's players 1 and 3, allies, and the Rebels' player 2.
fn world(database: &Database) -> World {
    let player = |id, team| PlayerEntry { id, team, ..PlayerEntry::default() };
    let setup = Setup {
        seed: 7,
        min: [-4000.0; 2],
        max: [4000.0; 2],
        teams: vec![
            TeamSetup { faction: "Empire".to_owned(), ..TeamSetup::default() },
            TeamSetup { faction: "Rebel".to_owned(), ..TeamSetup::default() },
        ],
        players: vec![player(1, 0), player(2, 1), player(3, 0)],
        ..Setup::default()
    };
    World::set_up(database, &setup).unwrap()
}

fn spawn(world: &mut World, database: &Database, name: &str, player: i32, x: f64) -> u32 {
    world.spawn(database, &database.object_type(name).unwrap(), player, [x, 0.0, 0.0]).unwrap()
}

/// Turns of the units, each of a step's length, the last step's interdictors cleared before each.
fn turn(world: &mut World, database: &Database, step: f64, times: usize) {
    for _ in 0..times {
        world.time += step;
        world.interdictors.clear();
        world.update_units(database, step);
    }
}

fn unit(world: &World, id: u32) -> &Unit {
    world.unit(id).unwrap()
}

fn unit_mut(world: &mut World, id: u32) -> &mut Unit {
    let place = world.place_of(id).unwrap();
    &mut world.units[place]
}

/// What using an ability answers: nothing where it was used, else the reference's text for its refusal.
fn using(
    world: &mut World,
    database: &Database,
    unit: u32,
    kind: &str,
    on: bool,
    target: Option<AbilityTarget>,
) -> Option<String> {
    world.use_ability(database, unit, kind, on, target).err().map(Refusal::message)
}

fn point(x: f64) -> Option<AbilityTarget> {
    Some(AbilityTarget::Point { x, y: 0.0 })
}

fn at(unit: u32) -> Option<AbilityTarget> {
    Some(AbilityTarget::Unit(unit))
}

/// An ability's state, with nothing counted up, not firing by itself and not waiting to start.
fn state(active: bool, timer: f64, cooldown: f64, span: Option<f64>, data: Option<AbilityData>) -> AbilityState {
    AbilityState { active, timer, cooldown, span, accumulated: 0.0, auto: false, pending: false, data }
}

fn data(target: Option<AbilityTarget>, time: f64, fired: bool) -> Option<AbilityData> {
    Some(AbilityData { target, time, fired })
}

fn status(kind: &'static str, source: StatusSource, duration: f64, until: f64) -> Status {
    Status { until, ..Status::new(kind, source, duration) }
}

fn normal(shields: bool) -> Hit {
    Hit { damage_type: "Damage_Normal".to_owned(), shields, ..Hit::default() }
}

#[test]
fn a_switched_ability_scales_its_owner_until_switched_off_and_then_recharges() {
    let database = database();
    let mut world = world(&database);
    let booster = spawn(&mut world, &database, "Booster", 1, 0.0);
    assert_eq!(using(&mut world, &database, booster, "TURBO", true, None), None);
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(unit(&world, booster).abilities[0], state(true, 0.0, 0.0, None, data(None, 1.0, false)));
    assert_eq!(unit(&world, booster).mods, Mods { weapon_delay: 10.0, speed: 2.0, ..Mods::default() });
    assert_eq!(using(&mut world, &database, booster, "TURBO", false, None), None);
    turn(&mut world, &database, 1.0, 2);
    assert_eq!(unit(&world, booster).abilities[0], state(false, 0.0, 8.0, Some(10.0), None));
    assert_eq!(unit(&world, booster).mods, Mods::default());
    assert_eq!(using(&mut world, &database, booster, "TURBO", true, None).as_deref(), Some("Recharging (8s)"));
    assert_eq!(using(&mut world, &database, booster, "TURBO", false, None).as_deref(), Some("Not ready"));
}

#[test]
fn a_timed_ability_runs_out_and_a_shield_boost_ends_when_its_shields_fall() {
    let database = database();
    let mut world = world(&database);
    let booster = spawn(&mut world, &database, "Booster", 1, 0.0);
    assert_eq!(using(&mut world, &database, booster, "DEFEND", true, None), None);
    turn(&mut world, &database, 1.0, 2);
    let defended = Mods { shield_regen: 2.0, speed: 0.0, damage_taken: 0.5, diminish: false, ..Mods::default() };
    assert_eq!(unit(&world, booster).mods, defended);
    assert_eq!(using(&mut world, &database, booster, "DEFEND", true, None), None);
    assert_eq!(unit(&world, booster).abilities[1], state(true, 2.0, 0.0, None, data(None, 2.0, false)));
    world.damage(&database, booster, 500.0, &normal(true));
    turn(&mut world, &database, 1.0, 1);
    let booster_now = unit(&world, booster);
    assert_eq!((booster_now.health, booster_now.shield), (450.0, 0.25));
    assert_eq!(booster_now.abilities[1], state(false, 2.0, 19.0, Some(20.0), None));
    assert_eq!(booster_now.mods, Mods::default());
    let mut world = self::world(&database);
    let booster = spawn(&mut world, &database, "Booster", 1, 0.0);
    assert_eq!(using(&mut world, &database, booster, "DEFEND", true, None), None);
    turn(&mut world, &database, 1.0, 5);
    assert_eq!(unit(&world, booster).abilities[1], state(false, 0.0, 19.0, Some(20.0), None));
}

#[test]
fn an_engine_falling_switches_off_the_boost_and_a_bonus_quickens_every_recharge() {
    let database = database();
    let mut world = world(&database);
    let booster = spawn(&mut world, &database, "Booster", 1, 0.0);
    assert_eq!(using(&mut world, &database, booster, "TURBO", true, None), None);
    turn(&mut world, &database, 1.0, 1);
    world.damage(&database, booster, 60.0, &Hit { hardpoint: Some((booster, 0)), ..normal(false) });
    turn(&mut world, &database, 1.0, 1);
    let booster_now = unit(&world, booster);
    assert_eq!((booster_now.health, booster_now.hardpoints[0].alive), (500.0, false));
    assert_eq!(booster_now.abilities[0], state(false, 0.0, 9.0, Some(10.0), None));
    assert_eq!(booster_now.mods, Mods::default());
    let mut world = self::world(&database);
    let booster = spawn(&mut world, &database, "Booster", 1, 0.0);
    world.bonus_source(&database, &database.object_type("Quick_Recharge").unwrap(), 1, None, false, false);
    assert_eq!(unit(&world, booster).combat_mods.len(), 1);
    assert_eq!(using(&mut world, &database, booster, "TURBO", true, None), None);
    assert_eq!(using(&mut world, &database, booster, "TURBO", false, None), None);
    assert_eq!(unit(&world, booster).abilities[0], state(false, 0.0, 7.5, Some(7.5), None));
    assert_eq!(using(&mut world, &database, booster, "TURBO", true, None).as_deref(), Some("Recharging (8s)"));
    unit_mut(&mut world, booster).abilities[1].cooldown = 1e21;
    assert_eq!(using(&mut world, &database, booster, "DEFEND", true, None).as_deref(), Some("Recharging (1e+21s)"));
    unit_mut(&mut world, booster).abilities[1].cooldown = 0.25;
    assert_eq!(using(&mut world, &database, booster, "DEFEND", true, None).as_deref(), Some("Recharging (1s)"));
}

#[test]
fn an_ability_a_story_switched_off_or_the_market_holds_back_or_a_type_lacks_is_refused() {
    let database = database();
    let mut world = world(&database);
    let booster = spawn(&mut world, &database, "Booster", 1, 0.0);
    assert!(world.powers.set("Empire", "Booster", "Turbo_Gui", true));
    assert_eq!(using(&mut world, &database, booster, "TURBO", true, None).as_deref(), Some("Not available"));
    assert_eq!(using(&mut world, &database, booster, "TURBO", false, None).as_deref(), Some("Not ready"));
    assert_eq!(using(&mut world, &database, booster, "DEFEND", true, None), None);
    let frigate = spawn(&mut world, &database, "Frigate", 1, 0.0);
    assert_eq!(using(&mut world, &database, frigate, "TURBO", true, None).as_deref(), Some("No such ability"));
    assert_eq!(using(&mut world, &database, booster, "NOPE", true, None).as_deref(), Some("No such ability"));
    let mut world = self::world(&database);
    let booster = spawn(&mut world, &database, "Booster", 1, 0.0);
    world.held_back.insert("Empire".to_owned(), vec!["TURBO_GUI".to_owned()]);
    assert_eq!(using(&mut world, &database, booster, "TURBO", true, None), None);
    assert_eq!(using(&mut world, &database, booster, "TURBO", false, None), None);
    unit_mut(&mut world, booster).abilities[0].cooldown = 0.0;
    world.campaign = true;
    let bought = Some("Must be bought on the Black Market");
    assert_eq!(using(&mut world, &database, booster, "TURBO", true, None).as_deref(), bought);
}

#[test]
fn a_weakening_marks_the_enemies_about_its_point_and_an_allys_takes_its_place() {
    let database = database();
    let mut world = world(&database);
    let weakener = spawn(&mut world, &database, "Weakener", 1, 0.0);
    let near = spawn(&mut world, &database, "Frigate", 2, 500.0);
    let edge = spawn(&mut world, &database, "Frigate", 2, 900.0);
    let ally = spawn(&mut world, &database, "Frigate", 3, 550.0);
    let far = spawn(&mut world, &database, "Frigate", 2, 2000.0);
    let second = spawn(&mut world, &database, "Weakener", 3, 100.0);
    assert_eq!(
        using(&mut world, &database, weakener, "WEAKEN_ENEMY", true, None).as_deref(),
        Some("Select a location")
    );
    let out = using(&mut world, &database, weakener, "WEAKEN_ENEMY", true, point(5000.0));
    assert_eq!(out.as_deref(), Some("Out of range"));
    assert_eq!(using(&mut world, &database, weakener, "WEAKEN_ENEMY", true, point(600.0)), None);
    let again = using(&mut world, &database, weakener, "WEAKEN_ENEMY", true, point(600.0));
    assert_eq!(again.as_deref(), Some("Recharging (30s)"));
    let weakened =
        |until| Status { damage_taken: 1.5, damage_dealt: 0.8, ..status("WEAKEN", StatusSource::Team(0), 5.0, until) };
    for id in [near, edge] {
        assert_eq!(unit(&world, id).statuses, vec![weakened(5.0)]);
        assert_eq!(unit(&world, id).mods, Mods { damage_taken: 1.5, damage_dealt: 0.8, ..Mods::default() });
    }
    assert!(unit(&world, ally).statuses.is_empty() && unit(&world, far).statuses.is_empty());
    turn(&mut world, &database, 1.0, 2);
    assert_eq!(using(&mut world, &database, second, "WEAKEN_ENEMY", true, point(700.0)), None);
    assert_eq!(unit(&world, near).statuses, vec![weakened(7.0)]);
    assert_eq!(unit(&world, edge).statuses, vec![weakened(7.0)]);
    turn(&mut world, &database, 1.0, 5);
    assert!(unit(&world, near).statuses.is_empty() && unit(&world, edge).statuses.is_empty());
    assert_eq!(unit(&world, near).mods, Mods::default());
    let target = point(600.0);
    assert_eq!(unit(&world, weakener).abilities[0], state(false, 0.0, 23.0, Some(30.0), data(target, 0.0, false)));
    assert_eq!(unit(&world, second).abilities[0].cooldown, 25.0);
}

#[test]
fn a_focus_of_fire_marks_one_enemy_it_may_target_and_a_ping_shows_a_point_to_the_team() {
    let database = database();
    let mut world = world(&database);
    let weakener = spawn(&mut world, &database, "Weakener", 1, 0.0);
    let frigate = spawn(&mut world, &database, "Frigate", 2, 300.0);
    let ally = spawn(&mut world, &database, "Cruiser", 3, 300.0);
    let far = spawn(&mut world, &database, "Carrier", 2, 2000.0);
    let carrier = spawn(&mut world, &database, "Carrier", 2, 300.0);
    let answers: Vec<Option<String>> = [None, at(frigate), at(ally), at(far), at(carrier), at(carrier)]
        .into_iter()
        .map(|target| using(&mut world, &database, weakener, "CONCENTRATE_FIRE", true, target))
        .collect();
    let refused = ["Select an enemy target", "Cannot be used on that target", "Select an enemy target", "Out of range"];
    let expected: Vec<Option<String>> = refused
        .iter()
        .map(|text| Some((*text).to_owned()))
        .chain([None, Some("Recharging (13s)".to_owned())])
        .collect();
    assert_eq!(answers, expected);
    assert_eq!(using(&mut world, &database, weakener, "FOW_REVEAL_PING", true, point(5000.0)), None);
    let marked = Status { damage_taken: 1.25, mark: true, ..status("CONCENTRATE", StatusSource::Team(0), 6.0, 6.0) };
    assert_eq!(unit(&world, carrier).statuses, vec![marked]);
    assert_eq!(unit(&world, carrier).mods, Mods { damage_taken: 1.25, ..Mods::default() });
    let focus = state(false, 6.0, 12.5, Some(12.5), data(at(carrier), 0.0, false));
    assert_eq!(unit(&world, weakener).abilities[1], focus);
    assert_eq!(world.reveals, vec![Reveal { team: 0, x: 5000.0, y: 0.0, reach: 800.0, until: 15.0 }]);
    assert_eq!(unit(&world, weakener).abilities[2].cooldown, 5.0);
    turn(&mut world, &database, 1.0, 7);
    assert!(unit(&world, carrier).statuses.is_empty());
    assert_eq!(unit(&world, weakener).abilities[1].cooldown, 5.5);
}

#[test]
fn reach_counts_both_hit_radii_and_its_very_edge_and_a_barrage_reaches_past_its_guns() {
    let database = database();
    let mut world = world(&database);
    let weakener = spawn(&mut world, &database, "Weakener", 1, 0.0);
    let edge = spawn(&mut world, &database, "Carrier", 2, 840.0);
    let past = spawn(&mut world, &database, "Carrier", 2, 841.0);
    let beyond = using(&mut world, &database, weakener, "CONCENTRATE_FIRE", true, at(past));
    assert_eq!(beyond.as_deref(), Some("Out of range"));
    assert_eq!(using(&mut world, &database, weakener, "CONCENTRATE_FIRE", true, at(edge)), None);
    assert_eq!(unit(&world, edge).statuses.len(), 1);
    let mut world = self::world(&database);
    let weakener = spawn(&mut world, &database, "Weakener", 1, 0.0);
    let edge = spawn(&mut world, &database, "Frigate", 2, 920.0);
    let past = spawn(&mut world, &database, "Frigate", 2, 921.0);
    assert_eq!(using(&mut world, &database, weakener, "WEAKEN_ENEMY", true, point(600.0)), None);
    assert_eq!((unit(&world, edge).statuses.len(), unit(&world, past).statuses.len()), (1, 0));
    let mut world = self::world(&database);
    let barrager = spawn(&mut world, &database, "Barrager", 1, 0.0);
    let beyond = using(&mut world, &database, barrager, "BARRAGE", true, point(1151.0));
    assert_eq!(beyond.as_deref(), Some("Out of range"));
    assert_eq!(using(&mut world, &database, barrager, "BARRAGE", true, point(1150.0)), None);
    assert_eq!(unit(&world, barrager).abilities[0], state(true, 5.0, 0.0, None, data(point(1150.0), 0.0, false)));
}

#[test]
fn a_corruption_drains_shields_until_its_source_dies_and_ends_a_stealth() {
    let database = database();
    let mut world = world(&database);
    let corrupter = spawn(&mut world, &database, "Corrupter", 1, 0.0);
    let carrier = spawn(&mut world, &database, "Carrier", 2, 300.0);
    let frigate = spawn(&mut world, &database, "Frigate", 2, 300.0);
    assert_eq!(using(&mut world, &database, corrupter, "STEALTH", true, None), None);
    turn(&mut world, &database, 1.0, 1);
    assert!(unit(&world, corrupter).cloaked);
    let excluded = using(&mut world, &database, corrupter, "CORRUPT_SYSTEMS", true, at(frigate));
    assert_eq!(excluded.as_deref(), Some("Cannot be used on that target"));
    assert_eq!(using(&mut world, &database, corrupter, "CORRUPT_SYSTEMS", true, at(carrier)), None);
    assert!(!unit(&world, corrupter).cloaked);
    assert_eq!(unit(&world, corrupter).abilities[0], state(false, 19.0, 3.0, Some(3.0), None));
    let source = StatusSource::Unit(corrupter);
    let corrupted = Status { shield_drain: 50.0, damage_dealt: 0.6, ..status("CORRUPT", source, 4.0, 5.0) };
    assert_eq!(unit(&world, carrier).statuses, vec![corrupted]);
    turn(&mut world, &database, 1.0, 2);
    assert_eq!(unit(&world, carrier).shield, 200.0);
    unit_mut(&mut world, corrupter).dead = true;
    turn(&mut world, &database, 1.0, 1);
    assert!(unit(&world, carrier).statuses.is_empty());
    assert_eq!((unit(&world, carrier).shield, unit(&world, carrier).mods), (200.0, Mods::default()));
}

#[test]
fn corruptions_from_two_units_drain_together_and_each_ends_with_its_own_source() {
    let database = database();
    let mut world = world(&database);
    let first = spawn(&mut world, &database, "Corrupter", 1, 0.0);
    let second = spawn(&mut world, &database, "Corrupter", 3, 100.0);
    let carrier = spawn(&mut world, &database, "Carrier", 2, 300.0);
    for corrupter in [first, second] {
        assert_eq!(using(&mut world, &database, corrupter, "CORRUPT_SYSTEMS", true, at(carrier)), None);
    }
    turn(&mut world, &database, 1.0, 1);
    let corrupted = |source| Status {
        shield_drain: 50.0,
        damage_dealt: 0.6,
        ..status("CORRUPT", StatusSource::Unit(source), 4.0, 4.0)
    };
    assert_eq!(unit(&world, carrier).statuses, vec![corrupted(first), corrupted(second)]);
    assert_eq!(unit(&world, carrier).shield, 200.0);
    assert_eq!(unit(&world, carrier).mods.damage_dealt, 0.36);
    unit_mut(&mut world, first).dead = true;
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(unit(&world, carrier).statuses, vec![corrupted(second)]);
    assert_eq!((unit(&world, carrier).shield, unit(&world, carrier).mods.damage_dealt), (150.0, 0.6));
}

#[test]
fn buzz_droids_go_to_the_nearest_enemy_about_their_point_and_hurt_it_throwing_sparks() {
    let database = database();
    let mut world = world(&database);
    let corrupter = spawn(&mut world, &database, "Corrupter", 1, 0.0);
    let first = spawn(&mut world, &database, "Frigate", 2, 400.0);
    let nearest = spawn(&mut world, &database, "Frigate", 2, 450.0);
    let far = using(&mut world, &database, corrupter, "BUZZ_DROIDS", true, point(800.0));
    assert_eq!(far.as_deref(), Some("Out of range"));
    assert_eq!(using(&mut world, &database, corrupter, "BUZZ_DROIDS", true, point(440.0)), None);
    let buzzing = Status {
        damage_per_second: 12.0,
        sparks: true,
        owner: Some(1),
        ..status("BUZZ", StatusSource::Unit(corrupter), 20.0, 20.0)
    };
    assert_eq!(unit(&world, nearest).statuses, vec![buzzing]);
    assert!(unit(&world, first).statuses.is_empty());
    assert_eq!(world.random.draws(), 3);
    turn(&mut world, &database, 0.5, 4);
    assert_eq!(unit(&world, nearest).health, 376.0);
    assert_eq!(world.random.draws(), 15);
}

#[test]
fn a_tractor_beam_slows_its_target_takes_a_new_one_and_lets_go_out_of_reach() {
    let database = database();
    let mut world = world(&database);
    let tractor = spawn(&mut world, &database, "Tractor", 1, 0.0);
    let first = spawn(&mut world, &database, "Carrier", 2, 400.0);
    let second = spawn(&mut world, &database, "Carrier", 2, 450.0);
    assert_eq!(using(&mut world, &database, tractor, "TRACTOR_BEAM", true, at(first)), None);
    turn(&mut world, &database, 1.0, 1);
    let held = |until| Status { speed: 0.6, ..status("TRACTOR", StatusSource::Unit(tractor), 999.0, until) };
    assert_eq!(unit(&world, first).statuses, vec![held(1000.0)]);
    assert_eq!(unit(&world, first).mods, Mods { speed: 0.6, ..Mods::default() });
    assert_eq!(unit(&world, tractor).abilities[0], state(true, 19.0, 0.0, None, data(at(first), 1.0, false)));
    assert_eq!(using(&mut world, &database, tractor, "TRACTOR_BEAM", true, at(second)), None);
    assert_eq!(unit(&world, tractor).abilities[0].data, data(at(second), 1.0, false));
    assert_eq!(unit(&world, tractor).target, Some(second));
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(unit(&world, second).statuses, vec![held(1001.0)]);
    assert_eq!(unit(&world, first).statuses, vec![held(1000.0)]);
    unit_mut(&mut world, second).x = 1000.0;
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(unit(&world, tractor).abilities[0], state(false, 18.0, 8.0, Some(8.0), None));
    assert!(unit(&world, second).statuses.is_empty());
    assert_eq!(unit(&world, first).statuses, vec![held(1000.0)]);
}

#[test]
fn a_spec_allows_the_categories_and_types_it_names_or_all() {
    let database = database();
    let mut world = world(&database);
    let tractor = spawn(&mut world, &database, "Tractor", 1, 0.0);
    let frigate = spawn(&mut world, &database, "Frigate", 2, 300.0);
    let cruiser = spawn(&mut world, &database, "Cruiser", 2, 300.0);
    let carrier = spawn(&mut world, &database, "Carrier", 2, 300.0);
    let refused = using(&mut world, &database, tractor, "TRACTOR_BEAM", true, at(cruiser));
    assert_eq!(refused.as_deref(), Some("Cannot be used on that target"));
    assert_eq!(using(&mut world, &database, tractor, "TRACTOR_BEAM", true, at(frigate)), None);
    assert_eq!(using(&mut world, &database, tractor, "TRACTOR_BEAM", true, at(carrier)), None);
    assert_eq!(unit(&world, tractor).abilities[0], state(true, 20.0, 0.0, None, data(at(carrier), 0.0, false)));
    assert_eq!(using(&mut world, &database, tractor, "LEECH_SHIELDS", true, at(frigate)), None);
    assert_eq!(unit(&world, tractor).abilities[1], state(true, 3.0, 0.0, None, data(at(frigate), 0.0, false)));
    assert_eq!(unit(&world, tractor).target, Some(frigate));
}

#[test]
fn a_leech_takes_shields_up_to_its_owners_most_and_ends_on_time() {
    let database = database();
    let mut world = world(&database);
    let tractor = spawn(&mut world, &database, "Tractor", 1, 0.0);
    let carrier = spawn(&mut world, &database, "Carrier", 2, 400.0);
    unit_mut(&mut world, tractor).shield = 20.0;
    unit_mut(&mut world, carrier).shield = 50.0;
    assert_eq!(using(&mut world, &database, tractor, "LEECH_SHIELDS", true, at(carrier)), None);
    turn(&mut world, &database, 1.0, 4);
    assert_eq!((unit(&world, tractor).shield, unit(&world, carrier).shield), (70.0, 0.0));
    assert_eq!(unit(&world, tractor).abilities[1], state(false, 0.0, 8.0, Some(9.0), None));
    assert_eq!(unit(&world, tractor).target, Some(carrier));
}

#[test]
fn a_blast_charges_then_multiplies_its_damage_and_a_passive_defense_comes_into_play() {
    let database = database();
    let mut world = world(&database);
    let blaster = spawn(&mut world, &database, "Blaster", 1, 0.0);
    assert_eq!(using(&mut world, &database, blaster, "BLAST", true, None), None);
    turn(&mut world, &database, 0.5, 1);
    assert_eq!(unit(&world, blaster).abilities[0], state(true, 4.5, 0.0, None, data(None, 0.5, false)));
    let guard = AbilityState { accumulated: 0.5, ..state(true, 30.0, 0.0, None, data(None, 0.5, false)) };
    assert_eq!(unit(&world, blaster).passives[0], guard);
    turn(&mut world, &database, 0.5, 3);
    assert_eq!(unit(&world, blaster).abilities[0], state(true, 3.0, 0.0, None, data(None, 2.0, true)));
    assert_eq!(unit(&world, blaster).mods, Mods { damage_dealt: 3.0, ..Mods::default() });
    assert_eq!(unit(&world, blaster).passives[0].accumulated, 0.0);
    turn(&mut world, &database, 1.0, 3);
    assert_eq!(unit(&world, blaster).abilities[0], state(false, 0.0, 15.0, Some(15.0), None));
    assert_eq!(unit(&world, blaster).mods, Mods::default());
}

#[test]
fn a_self_destruct_kills_its_owner_once_its_time_is_up() {
    let database = database();
    let mut world = world(&database);
    let blaster = spawn(&mut world, &database, "Blaster", 1, 0.0);
    assert_eq!(using(&mut world, &database, blaster, "SELF_DESTRUCT", true, None), None);
    turn(&mut world, &database, 1.0, 1);
    assert!(!unit(&world, blaster).dead);
    turn(&mut world, &database, 1.0, 1);
    assert!(unit(&world, blaster).dead);
    assert_eq!(world.events, vec![Event::Killed { unit: blaster, killer: None }, Event::Died { unit: blaster }]);
    assert_eq!(unit(&world, blaster).abilities[1], state(true, 0.0, 0.0, None, data(None, 2.0, false)));
}

#[test]
fn jamming_marks_the_moving_enemies_in_reach_and_a_lure_on_by_default_starts_itself() {
    let database = database();
    let mut world = world(&database);
    let jammer = spawn(&mut world, &database, "Jammer", 1, 0.0);
    let near = spawn(&mut world, &database, "Frigate", 2, 400.0);
    let far = spawn(&mut world, &database, "Frigate", 2, 700.0);
    let platform = spawn(&mut world, &database, "Platform", 2, 100.0);
    let ally = spawn(&mut world, &database, "Frigate", 3, 100.0);
    assert_eq!(using(&mut world, &database, jammer, "SENSOR_JAMMING", true, None), None);
    turn(&mut world, &database, 1.0, 1);
    let jammed = |world: &World| [near, far, platform, ally].map(|id| unit(world, id).jammed_at);
    assert_eq!(jammed(&world), [1.0, -1.0, -1.0, -1.0]);
    let lure = AbilityState { accumulated: 1.0, ..state(true, 0.0, 0.0, None, data(None, 1.0, false)) };
    assert_eq!(unit(&world, jammer).abilities[2], lure);
    turn(&mut world, &database, 1.0, 3);
    assert_eq!(jammed(&world), [3.0, -1.0, -1.0, -1.0]);
    assert_eq!(unit(&world, jammer).abilities[0], state(false, 0.0, 5.0, Some(6.0), None));
    assert_eq!(unit(&world, jammer).abilities[2].accumulated, 4.0);
}

#[test]
fn a_lure_switched_off_keeps_its_count_until_it_starts_again_from_none() {
    let database = database();
    let mut world = world(&database);
    let jammer = spawn(&mut world, &database, "Jammer", 1, 0.0);
    turn(&mut world, &database, 1.0, 2);
    assert_eq!(using(&mut world, &database, jammer, "LURE", false, None), None);
    let off = AbilityState { accumulated: 2.0, ..state(false, 0.0, 0.0, Some(0.0), None) };
    assert_eq!(unit(&world, jammer).abilities[2], off);
    assert_eq!(using(&mut world, &database, jammer, "LURE", true, None), None);
    assert_eq!(unit(&world, jammer).abilities[2], state(true, 0.0, 0.0, Some(0.0), data(None, 0.0, false)));
}

#[test]
fn an_interdiction_tells_the_room_stands_each_step_and_ends_with_its_gravity_well() {
    let database = database();
    let mut world = world(&database);
    let jammer = spawn(&mut world, &database, "Jammer", 1, 0.0);
    assert_eq!(using(&mut world, &database, jammer, "INTERDICT", true, None), None);
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(world.interdictors, vec![Interdictor { team: 0, x: 0.0, y: 0.0 }]);
    world.damage(&database, jammer, 60.0, &Hit { hardpoint: Some((jammer, 0)), ..normal(false) });
    let told = vec![Event::Interdict { unit: jammer, on: true }, Event::Interdict { unit: jammer, on: false }];
    assert_eq!(world.events, told);
    turn(&mut world, &database, 1.0, 1);
    assert!(world.interdictors.is_empty());
    let fallen = using(&mut world, &database, jammer, "INTERDICT", true, None);
    assert_eq!(fallen.as_deref(), Some("The gravity well is destroyed"));
    assert_eq!(unit(&world, jammer).abilities[1], state(false, 0.0, 3.0, Some(4.0), None));
    assert_eq!(unit(&world, jammer).health, 500.0);
}

#[test]
fn a_swap_turns_to_the_other_weapon_and_back() {
    let database = database();
    let mut world = world(&database);
    let jammer = spawn(&mut world, &database, "Jammer", 1, 0.0);
    assert_eq!(using(&mut world, &database, jammer, "SWAP_WEAPONS", true, None), None);
    assert_eq!(unit(&world, jammer).weapon_index, 1);
    assert_eq!(using(&mut world, &database, jammer, "SWAP_WEAPONS", false, None), None);
    assert_eq!(unit(&world, jammer).weapon_index, 0);
    assert_eq!(unit(&world, jammer).abilities[3], state(false, 0.0, 0.0, Some(0.0), None));
    assert_eq!(world.random.draws(), 4);
}

#[test]
fn draining_a_units_power_stops_its_engines_for_a_while() {
    let database = database();
    let mut world = world(&database);
    let cruiser = spawn(&mut world, &database, "Cruiser", 1, 0.0);
    let projectile = database.object_type("Drain_Shot").map(|kind| kind.place());
    world.damage(&database, cruiser, 50.0, &Hit { attacker: Some(2), projectile, ..normal(true) });
    assert_eq!(unit(&world, cruiser).energy.unwrap().value, 350.0);
    let stopped = Status { speed: 0.0, ..status("ENGINES_OFF", StatusSource::None, 3.0, 3.0) };
    assert_eq!(unit(&world, cruiser).statuses, vec![stopped]);
    assert_eq!(unit(&world, cruiser).mods, Mods { speed: 0.0, ..Mods::default() });
    turn(&mut world, &database, 1.0, 2);
    assert_eq!(unit(&world, cruiser).statuses, vec![stopped]);
    turn(&mut world, &database, 1.0, 1);
    assert!(unit(&world, cruiser).statuses.is_empty());
    assert_eq!(unit(&world, cruiser).mods, Mods::default());
}
