//! Abilities in play on a space world built here; every value expected is the reference's own `useAbility`,
//! `tickAbilities` and `addStatus` (`abilities.js`), through its `World`'s `updateSome`, `damage` and `bonusSource`,
//! set up as the battle thread's `setUp` does, on the same files and steps. A campaign's black market holds an
//! ability back by the list the world keeps for each faction, which the reference reads from its market. Those that act
//! on other units are in [`on_others`].

use std::collections::BTreeMap;

use xml::Database;

use space::{
    AbilityData, AbilityState, AbilityTarget, Event, Hit, Interdictor, Mods, PlayerEntry, Refusal, Setup, Status,
    StatusSource, TeamSetup, Unit, World,
};

mod on_others;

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
<SpaceUnit Name="Racer">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health>
  <HardPoints>HP_Engine, HP_Engine_B</HardPoints>
  <Should_Be_Destroyed_When_All_Hardpoints_Destroyed>No</Should_Be_Destroyed_When_All_Hardpoints_Destroyed>
  <Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>TURBO</Type>
    <Mod_Multiplier>SPEED_MULTIPLIER, 2</Mod_Multiplier></Unit_Ability></Unit_Abilities_Data>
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
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health><HardPoints>HP_Gun</HardPoints>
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
    <Unit_Ability><Type>WEAKEN_ENEMY</Type><Effective_Radius>1000</Effective_Radius></Unit_Ability>
    <Unit_Ability><Type>LEECH_SHIELDS</Type><Effective_Radius>600</Effective_Radius></Unit_Ability>
    <Unit_Ability><Type>BUZZ_DROIDS</Type>
      <GUI_Activated_Ability_Name>Swarm_Spec</GUI_Activated_Ability_Name></Unit_Ability>
  </Unit_Abilities_Data>
  <Abilities SubObjectList="Yes">
    <Unit_Ability_Spec Name="Swarm_Spec"><Object_Type>Frigate</Object_Type></Unit_Ability_Spec></Abilities>
</SpaceUnit>
<SpaceUnit Name="Buzzer">
  <Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
  <Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>BUZZ_DROIDS</Type></Unit_Ability></Unit_Abilities_Data>
</SpaceUnit>
<Squadron Name="Buzz_Squadron"><Squadron_Units>Buzzer, Buzzer</Squadron_Units></Squadron>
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
<Projectile Name="Weak_Drain"><Projectile_Does_Energy_Damage>Yes</Projectile_Does_Energy_Damage>
  <Projectile_Disables_Engines_When_Power_Drained>Yes</Projectile_Disables_Engines_When_Power_Drained></Projectile>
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

/// A damage that turns a hit on shields around, the drain it does giving power back.
const CONSTANTS: &str = "<Damage_To_Armor_Mod>Damage_Drain, Shield_Default, -1</Damage_To_Armor_Mod>";

const HARDPOINTS: &str = r#"
<HardPoint Name="HP_Engine"><Type>HARD_POINT_ENGINE</Type><Health>50</Health><Is_Destroyable>Yes</Is_Destroyable>
  <Collision_Mesh>Engine_Mesh</Collision_Mesh></HardPoint>
<HardPoint Name="HP_Engine_B"><Type>HARD_POINT_ENGINE</Type><Health>50</Health>
  <Is_Destroyable>Yes</Is_Destroyable>
  <Collision_Mesh>Engine_B_Mesh</Collision_Mesh></HardPoint>
<HardPoint Name="HP_Gun"><Type>HARD_POINT_WEAPON_LASER</Type>
  <Fire_Projectile_Type>Shot_A</Fire_Projectile_Type></HardPoint>
<HardPoint Name="HP_Well"><Type>HARD_POINT_GRAVITY_WELL</Type><Health>50</Health><Is_Destroyable>Yes</Is_Destroyable>
  <Collision_Mesh>Well_Mesh</Collision_Mesh></HardPoint>
"#;

fn database() -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{CONSTANTS}</GameConstants>")),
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
fn a_boost_holds_while_any_engine_stands() {
    let database = database();
    let mut world = world(&database);
    let racer = spawn(&mut world, &database, "Racer", 1, 0.0);
    assert_eq!(using(&mut world, &database, racer, "TURBO", true, None), None);
    turn(&mut world, &database, 1.0, 1);
    world.damage(&database, racer, 60.0, &Hit { hardpoint: Some((racer, 0)), ..normal(false) });
    turn(&mut world, &database, 1.0, 1);
    assert!(unit(&world, racer).abilities[0].active);
    world.damage(&database, racer, 60.0, &Hit { hardpoint: Some((racer, 1)), ..normal(false) });
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(unit(&world, racer).abilities[0], state(false, 0.0, 0.0, Some(0.0), None));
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
fn a_blast_charges_then_multiplies_its_damage_once_and_a_passive_defense_comes_into_play() {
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
    let mut world = self::world(&database);
    let blaster = spawn(&mut world, &database, "Blaster", 1, 0.0);
    // Held fire keeps its gun from counting down and looking for targets of its own.
    unit_mut(&mut world, blaster).hold_fire = true;
    assert_eq!(using(&mut world, &database, blaster, "BLAST", true, None), None);
    turn(&mut world, &database, 0.5, 4);
    assert_eq!(unit(&world, blaster).hardpoints[0].cooldown, 0.0);
    unit_mut(&mut world, blaster).hardpoints[0].cooldown = 2.0;
    turn(&mut world, &database, 0.5, 1);
    assert_eq!(unit(&world, blaster).hardpoints[0].cooldown, 2.0);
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
    let edge = spawn(&mut world, &database, "Frigate", 2, 500.0);
    let past = spawn(&mut world, &database, "Frigate", 2, 501.0);
    assert_eq!(using(&mut world, &database, jammer, "SENSOR_JAMMING", true, None), None);
    turn(&mut world, &database, 1.0, 1);
    let jammed = |world: &World| [near, far, platform, ally, edge, past].map(|id| unit(world, id).jammed_at);
    assert_eq!(jammed(&world), [1.0, -1.0, -1.0, -1.0, 1.0, -1.0]);
    let lure = AbilityState { accumulated: 1.0, ..state(true, 0.0, 0.0, None, data(None, 1.0, false)) };
    assert_eq!(unit(&world, jammer).abilities[2], lure);
    turn(&mut world, &database, 1.0, 3);
    assert_eq!(jammed(&world), [3.0, -1.0, -1.0, -1.0, 3.0, -1.0]);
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
fn buzz_droids_a_squadron_set_on_a_ship_go_on_hurting_it_until_the_squadron_is_dead() {
    let database = database();
    let mut world = world(&database);
    let squad = spawn(&mut world, &database, "Buzz_Squadron", 1, 0.0);
    let cruiser = spawn(&mut world, &database, "Cruiser", 2, 100.0);
    let fighters = world.squad(squad).unwrap().fighters.clone();
    assert_eq!((squad, fighters.as_slice(), cruiser), (1, &[2, 3][..], 4));
    assert_eq!(using(&mut world, &database, 3, "BUZZ_DROIDS", true, point(100.0)), None);
    let status = unit(&world, cruiser).statuses[0];
    assert_eq!((status.kind, status.source, status.until), ("BUZZ", StatusSource::Unit(1), 20.0));
    turn(&mut world, &database, 0.1, 1);
    assert_eq!((unit(&world, cruiser).health, unit(&world, cruiser).statuses.len()), (998.8, 1));
    world.kill(&database, 2, None);
    turn(&mut world, &database, 0.1, 1);
    assert_eq!((unit(&world, cruiser).health, unit(&world, cruiser).statuses.len()), (997.599_999_999_999_9, 1));
    world.kill(&database, 3, None);
    assert!(world.squad(squad).unwrap().dead);
    turn(&mut world, &database, 0.1, 1);
    assert_eq!((unit(&world, cruiser).health, unit(&world, cruiser).statuses.len()), (997.599_999_999_999_9, 0));
}
