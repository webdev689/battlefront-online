//! A space unit's abilities from unit files built here; every line expected is the reference's own `parseAbilities`
//! and `autoSpecials` on the same file.

use std::collections::BTreeMap;

use xml::Database;

use crate::{Ability, Target, abilities, automatic_abilities};

fn database(units: &str) -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", "<GameConstants></GameConstants>".to_owned()),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("Units.xml", format!("<Units>{units}</Units>")),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// An ability as one line, as the reference's answers were written.
fn line(ability: &Ability<'_>) -> String {
    let mark = |node: Option<&xml::Node>| node.and_then(|node| node.attr("Mark")).unwrap_or("-").to_owned();
    let mods: Vec<String> = ability.mods.iter().map(|(name, value)| format!("[\"{name}\",{value}]")).collect();
    let target = match ability.target {
        Target::None => "none",
        Target::Point => "point",
        Target::Unit => "unit",
    };
    format!(
        "{} mods=[{}] noDim={} node={} spec={} blast={} target={target} dur={} buy={} gui={:?} recharge={} def={} \
         toggle={} range={} immobile={} autofire={} passive={}",
        ability.kind,
        mods.join(","),
        ability.no_diminish,
        mark(Some(ability.node)),
        mark(ability.spec),
        ability.blast.map_or("-", |blast| blast.name()),
        ability.duration,
        ability.must_buy,
        ability.gui,
        ability.recharge,
        ability.by_default,
        ability.toggle,
        ability.range,
        ability.immobile,
        ability.autofire,
        ability.passive,
    )
}

fn lines(database: &Database, name: &str) -> (Vec<String>, Vec<String>) {
    let object = database.object_type(name).unwrap();
    let read = abilities(database, &object).iter().map(line).collect();
    let automatic = automatic_abilities(&object).iter().map(line).collect();
    (read, automatic)
}

const SHIPS: &str = r#"
<SpaceUnit Name="Base">
  <Unit_Abilities_Data SubObjectList="Yes">
    <Unit_Ability Mark="b1"><Type>hunt</Type></Unit_Ability>
  </Unit_Abilities_Data>
  <Abilities SubObjectList="Yes">
    <Sensor_Jamming_Ability Name="Jammer" Mark="b-jam"><Activation_Max_Range>900</Activation_Max_Range>
      <Must_Be_Bought_On_Black_Market>Yes</Must_Be_Bought_On_Black_Market></Sensor_Jamming_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Child">
  <Variant_Of_Existing_Type>Base</Variant_Of_Existing_Type>
</SpaceUnit>
<SpaceUnit Name="Ship">
  <Variant_Of_Existing_Type>Base</Variant_Of_Existing_Type>
  <Unit_Abilities_Data SubObjectList="Yes">
    <Unit_Ability Mark="u1"><Type>Turbo</Type>
      <Mod_Multiplier>Speed_Multiplier, 2</Mod_Multiplier>
      <Mod_Multiplier>SHIELD_REGEN_MULTIPLIER, 0.5</Mod_Multiplier>
      <Mod_Multiplier>speed_multiplier, 3</Mod_Multiplier>
      <Mod_Multiplier>, 4</Mod_Multiplier>
      <Mod_Multiplier>DAMAGE_MULTIPLIER</Mod_Multiplier>
      <Mod_Multiplier>ROF_MULTIPLIER, fast</Mod_Multiplier>
      <Recharge_Seconds>40</Recharge_Seconds>
    </Unit_Ability>
    <Unit_Ability Mark="u2"><Type>TURBO</Type>
      <Mod_Multiplier>SPEED_MULTIPLIER, 9</Mod_Multiplier></Unit_Ability>
    <Unit_Ability Mark="u3"><Type>POWER_TO_WEAPONS</Type></Unit_Ability>
    <Unit_Ability Mark="u4"><Type>Sensor_Jamming</Type>
      <GUI_Activated_Ability_Name> jammer </GUI_Activated_Ability_Name>
      <Expiration_Seconds>12</Expiration_Seconds></Unit_Ability>
    <Unit_Ability Mark="u5"><Type>ION_CANNON_SHOT</Type><Expiration_Seconds>5</Expiration_Seconds>
      <Supports_Autofire>True</Supports_Autofire><Active_By_Default>1</Active_By_Default></Unit_Ability>
    <Unit_Ability Mark="u6"><Type>LUCKY_SHOT</Type>
      <Projectile_Types_Override>Proj_Long</Projectile_Types_Override>
      <Expiration_Seconds>9</Expiration_Seconds><Disable_Movement>yes</Disable_Movement></Unit_Ability>
    <Unit_Ability Mark="u7"><Type>FULL_SALVO</Type>
      <Mod_Flag>ALLOW_TARGET_DIMINISHING_FIREPOWER_FLAG, No</Mod_Flag></Unit_Ability>
    <Unit_Ability Mark="u8"><Type>HARMONIC_BOMB</Type>
      <Spawned_Object_Type>proj_bomb</Spawned_Object_Type></Unit_Ability>
    <Unit_Ability Mark="u9"><Type>AREA_HEAL</Type><Spawned_Object_Type> Proj_Bomb </Spawned_Object_Type>
      <Effective_Radius>350</Effective_Radius></Unit_Ability>
    <Unit_Ability Mark="u10"><Type>AREA_STUN</Type>
      <Spawned_Object_Type>Child</Spawned_Object_Type></Unit_Ability>
    <Unit_Ability Mark="u11"><Type>BARRAGE</Type><Spawned_Object_Type>Proj_Bomb</Spawned_Object_Type>
      <Must_Be_Bought_On_Black_Market>TRUE</Must_Be_Bought_On_Black_Market></Unit_Ability>
  </Unit_Abilities_Data>
</SpaceUnit>
<Projectile Name="Proj_Long"><Projectile_Max_Flight_Distance>2000</Projectile_Max_Flight_Distance></Projectile>
<Projectile Name="Proj_Bomb"></Projectile>
"#;

#[test]
fn a_type_keeps_the_first_ability_of_each_kind_that_does_something() {
    let (read, automatic) = lines(&database(SHIPS), "Ship");
    let expected = [
        "TURBO mods=[[\"SPEED_MULTIPLIER\",3],[\"SHIELD_REGEN_MULTIPLIER\",0.5]] noDim=false node=u1 spec=- blast=- \
         target=none dur=0 buy=false gui=\"\" recharge=40 def=false toggle=true range=0 immobile=false autofire=false \
         passive=false",
        "SENSOR_JAMMING mods=[] noDim=false node=u4 spec=b-jam blast=- target=none dur=12 buy=true gui=\"jammer\" \
         recharge=0 def=false toggle=false range=900 immobile=false autofire=false passive=false",
        "ION_CANNON_SHOT mods=[] noDim=false node=u5 spec=- blast=- target=unit dur=5 buy=false gui=\"\" recharge=0 \
         def=true toggle=false range=700 immobile=false autofire=true passive=false",
        "LUCKY_SHOT mods=[] noDim=false node=u6 spec=- blast=- target=unit dur=0 buy=false gui=\"\" recharge=0 \
         def=false toggle=false range=1800 immobile=true autofire=false passive=false",
        "FULL_SALVO mods=[] noDim=true node=u7 spec=- blast=- target=none dur=7 buy=false gui=\"\" recharge=0 \
         def=false toggle=false range=0 immobile=false autofire=false passive=false",
        "HARMONIC_BOMB mods=[] noDim=false node=u8 spec=- blast=Proj_Bomb target=none dur=0 buy=false gui=\"\" \
         recharge=0 def=false toggle=false range=0 immobile=false autofire=false passive=false",
        "AREA_HEAL mods=[] noDim=false node=u9 spec=- blast=Proj_Bomb target=none dur=0 buy=false gui=\"\" \
         recharge=0 def=false toggle=false range=350 immobile=false autofire=false passive=false",
        "BARRAGE mods=[] noDim=false node=u11 spec=- blast=- target=point dur=0 buy=true gui=\"\" recharge=0 \
         def=false toggle=false range=0 immobile=false autofire=false passive=false",
    ];
    assert_eq!(read, expected);
    assert!(automatic.is_empty());
}

#[test]
fn a_variant_with_no_abilities_of_its_own_takes_its_parents() {
    let database = database(SHIPS);
    let hunt = "HUNT mods=[] noDim=false node=b1 spec=- blast=- target=none dur=0 buy=false gui=\"\" recharge=0 \
                def=false toggle=true range=0 immobile=false autofire=false passive=false";
    assert_eq!(lines(&database, "Base").0, [hunt]);
    assert_eq!(lines(&database, "Child").0, [hunt]);
    assert!(lines(&database, "Proj_Long").0.is_empty());
}

const STATIONS: &str = r#"
<SpaceUnit Name="Base">
  <Abilities SubObjectList="Yes">
    <Blast_Ability Name="Cannon" Mark="b-cannon"><Charge_Up_Seconds>4</Charge_Up_Seconds></Blast_Ability>
    <Super_Laser_Ability Name="Laser" Mark="b-laser"><Fire_Frame>90</Fire_Frame></Super_Laser_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Station">
  <Variant_Of_Existing_Type>Base</Variant_Of_Existing_Type>
  <Unit_Abilities_Data SubObjectList="Yes">
    <Unit_Ability Mark="s1"><Type>BLAST</Type>
      <GUI_Activated_Ability_Name>CANNON</GUI_Activated_Ability_Name></Unit_Ability>
    <Unit_Ability Mark="s2"><Type>SUPER_LASER</Type>
      <GUI_Activated_Ability_Name>Laser</GUI_Activated_Ability_Name></Unit_Ability>
    <Unit_Ability Mark="s3"><Type>LEECH_SHIELDS</Type>
      <GUI_Activated_Ability_Name>Defence</GUI_Activated_Ability_Name>
      <Expiration_Seconds>8</Expiration_Seconds></Unit_Ability>
    <Unit_Ability Mark="s4"><Type>SELF_DESTRUCT</Type>
      <Expiration_Seconds>-0</Expiration_Seconds></Unit_Ability>
    <Unit_Ability Mark="s5"><Type>TRACTOR_BEAM</Type><Expiration_Seconds>8</Expiration_Seconds></Unit_Ability>
    <Unit_Ability Mark="s6"><Type>CORRUPT_SYSTEMS</Type>
      <Expiration_Seconds>8</Expiration_Seconds></Unit_Ability>
    <Unit_Ability Mark="s7"><Type>LASER_DEFENSE</Type>
      <GUI_Activated_Ability_Name>Defence</GUI_Activated_Ability_Name></Unit_Ability>
    <Unit_Ability Mark="s8"><Type>STEALTH</Type>
      <Mod_Multiplier>SPEED_MULTIPLIER, 0.5</Mod_Multiplier></Unit_Ability>
    <Unit_Ability Mark="s9"><Type>DEFEND</Type><Mod_Multiplier>SHIELD_MULTIPLIER, 2</Mod_Multiplier>
      <Expiration_Seconds>10</Expiration_Seconds></Unit_Ability>
  </Unit_Abilities_Data>
  <Abilities SubObjectList="Yes">
    <Laser_Defense_Ability Name="Defence" Mark="d1"><Activation_Style>Space_Automatic</Activation_Style>
      <Defense_Duration_In_Secs>15</Defense_Duration_In_Secs></Laser_Defense_Ability>
    <Laser_Defense_Ability Name=" Point_Defence " Mark="d2">
      <Activation_Style> combat_automatic </Activation_Style>
      <Defense_Duration_In_Secs>12</Defense_Duration_In_Secs></Laser_Defense_Ability>
    <Laser_Defense_Ability Name="Off" Mark="d3"><Activation_Style>Space_Automatic</Activation_Style>
      <Initially_Enabled>False</Initially_Enabled></Laser_Defense_Ability>
    <Laser_Defense_Ability Name="Manual" Mark="d4">
      <Activation_Style>User_Input</Activation_Style></Laser_Defense_Ability>
    <Laser_Defense_Ability Mark="d5">
      <Activation_Style>Global_Automatic</Activation_Style></Laser_Defense_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Escort">
  <Unit_Abilities_Data SubObjectList="Yes">
    <Unit_Ability Mark="e1"><Type>HUNT</Type></Unit_Ability>
  </Unit_Abilities_Data>
  <Abilities SubObjectList="Yes">
    <Laser_Defense_Ability Mark="e-d1">
      <Activation_Style>Skirmish_Automatic</Activation_Style></Laser_Defense_Ability>
    <Laser_Defense_Ability Name="Named" Mark="e-d2"><Activation_Style>SPACE_AUTOMATIC</Activation_Style>
      <Initially_Enabled>yes</Initially_Enabled></Laser_Defense_Ability>
  </Abilities>
</SpaceUnit>
"#;

#[test]
fn durations_come_from_the_kind_and_its_spec_found_up_the_parents() {
    let (read, _) = lines(&database(STATIONS), "Station");
    let expected = [
        "BLAST mods=[] noDim=false node=s1 spec=b-cannon blast=- target=none dur=7 buy=false gui=\"CANNON\" recharge=0 \
         def=false toggle=false range=0 immobile=false autofire=false passive=false",
        "SUPER_LASER mods=[] noDim=false node=s2 spec=b-laser blast=- target=unit dur=5 buy=false gui=\"Laser\" \
         recharge=0 def=false toggle=false range=0 immobile=false autofire=false passive=false",
        "LEECH_SHIELDS mods=[] noDim=false node=s3 spec=d1 blast=- target=unit dur=25 buy=false gui=\"Defence\" \
         recharge=0 def=false toggle=false range=0 immobile=false autofire=false passive=false",
        "SELF_DESTRUCT mods=[] noDim=false node=s4 spec=- blast=- target=none dur=3.5 buy=false gui=\"\" recharge=0 \
         def=false toggle=false range=0 immobile=false autofire=false passive=false",
        "TRACTOR_BEAM mods=[] noDim=false node=s5 spec=- blast=- target=unit dur=20 buy=false gui=\"\" recharge=0 \
         def=false toggle=false range=0 immobile=false autofire=false passive=false",
        "CORRUPT_SYSTEMS mods=[] noDim=false node=s6 spec=- blast=- target=unit dur=0 buy=false gui=\"\" recharge=0 \
         def=false toggle=false range=0 immobile=false autofire=false passive=false",
        "LASER_DEFENSE mods=[] noDim=false node=s7 spec=d1 blast=- target=none dur=15 buy=false gui=\"Defence\" \
         recharge=0 def=false toggle=false range=0 immobile=false autofire=false passive=false",
        "STEALTH mods=[[\"SPEED_MULTIPLIER\",0.5]] noDim=false node=s8 spec=- blast=- target=none dur=0 buy=false \
         gui=\"\" recharge=0 def=false toggle=false range=0 immobile=false autofire=false passive=false",
        "DEFEND mods=[[\"SHIELD_MULTIPLIER\",2]] noDim=false node=s9 spec=- blast=- target=none dur=10 buy=false \
         gui=\"\" recharge=0 def=false toggle=false range=0 immobile=false autofire=false passive=false",
    ];
    assert_eq!(read, expected);
}

#[test]
fn automatic_laser_defences_are_those_no_ability_names() {
    let database = database(STATIONS);
    let point_defence = "LASER_DEFENSE mods=[] noDim=false node=d2 spec=d2 blast=- target=none dur=12 buy=false \
                         gui=\"\" recharge=0 def=true toggle=false range=0 immobile=false autofire=false passive=true";
    assert_eq!(lines(&database, "Station").1, [point_defence]);
    let named = "LASER_DEFENSE mods=[] noDim=false node=e-d2 spec=e-d2 blast=- target=none dur=30 buy=false gui=\"\" \
                 recharge=0 def=true toggle=false range=0 immobile=false autofire=false passive=true";
    assert_eq!(lines(&database, "Escort").1, [named]);
}
