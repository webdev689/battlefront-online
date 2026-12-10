//! The bonuses units give each other, on a database built here; every value expected is the reference's own `World`'s
//! `spawn`, `bonusSource`, `refreshBonuses` and `tickBonuses`, set up as the battle thread's `setUp` does, on the same
//! files and steps.

use std::collections::BTreeMap;

use tactical::Mod;
use xml::Database;

use space::{PlayerEntry, Setup, TeamSetup, World};

const UNITS: &str = r#"
<SpaceUnit Name="Flagship">
  <Behavior>SELECTABLE, STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>800</Tactical_Health>
  <CategoryMask>Capital</CategoryMask><Shield_Points>200</Shield_Points>
  <Abilities SubObjectList="Yes">
    <Combat_Bonus_Ability Name="Command"><Activation_Style>Space_Automatic</Activation_Style>
      <Damage_Bonus_Percentage>0.25</Damage_Bonus_Percentage><Shield_Bonus_Percentage>0.5</Shield_Bonus_Percentage>
      <Applicable_Unit_Categories>Frigate | Capital</Applicable_Unit_Categories><Stacking_Category>1</Stacking_Category>
    </Combat_Bonus_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Frigate">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>400</Tactical_Health><Shield_Points>100</Shield_Points>
  <CategoryMask>Frigate</CategoryMask><Space_FOW_Reveal_Range>1000</Space_FOW_Reveal_Range>
</SpaceUnit>
<SpaceUnit Name="Frigate_B"><Variant_Of_Existing_Type>Frigate</Variant_Of_Existing_Type></SpaceUnit>
<SpaceUnit Name="Admiral">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health><CategoryMask>Capital</CategoryMask>
  <Apply_Special_Ability_To_Self_On_Creation>Yes</Apply_Special_Ability_To_Self_On_Creation>
  <Abilities SubObjectList="Yes">
    <Combat_Bonus_Ability Name="Lead"><Damage_Bonus_Percentage>0.5</Damage_Bonus_Percentage>
      <Stacking_Category>1</Stacking_Category><Applicable_Unit_Categories>Frigate, Capital</Applicable_Unit_Categories>
    </Combat_Bonus_Ability>
    <Combat_Bonus_Ability Name="Guard"><Defense_Bonus_Percentage>0.2</Defense_Bonus_Percentage>
      <Stacking_Category>2</Stacking_Category><Applicable_Unit_Categories>Frigate</Applicable_Unit_Categories>
    </Combat_Bonus_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Relay">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health><CategoryMask>Corvette</CategoryMask>
  <Abilities SubObjectList="Yes">
    <Combat_Bonus_Ability Name="Overdrive"><Initially_Enabled>No</Initially_Enabled>
      <Health_Bonus_Percentage>0.5</Health_Bonus_Percentage><Applicable_Unit_Types>Frigate</Applicable_Unit_Types>
    </Combat_Bonus_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Spy">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health><CategoryMask>Corvette | All</CategoryMask>
  <Space_FOW_Reveal_Range>600</Space_FOW_Reveal_Range>
  <Abilities SubObjectList="Yes">
    <Combat_Bonus_Ability Name="Jam"><Specific_Faction>Rebel</Specific_Faction>
      <Damage_Bonus_Percentage>-0.5</Damage_Bonus_Percentage><Applicable_Unit_Categories>Frigate</Applicable_Unit_Categories>
    </Combat_Bonus_Ability>
    <Battlefield_Modifier_Ability Name="Scan"><FOW_Reveal_Range_Multiplier>2</FOW_Reveal_Range_Multiplier>
    </Battlefield_Modifier_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Rogue_Fighter">
  <Behavior>FIGHTER_LOCOMOTOR</Behavior><Tactical_Health>50</Tactical_Health><CategoryMask>Fighter</CategoryMask>
  <Abilities SubObjectList="Yes">
    <Combat_Bonus_Ability Name="Wingmates"><Activation_Style>Space_Automatic</Activation_Style>
      <Damage_Bonus_Percentage>0.25</Damage_Bonus_Percentage><Applicable_Unit_Categories>Fighter</Applicable_Unit_Categories>
    </Combat_Bonus_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Wing_Fighter">
  <Behavior>FIGHTER_LOCOMOTOR</Behavior><Tactical_Health>50</Tactical_Health><CategoryMask>Fighter</CategoryMask>
</SpaceUnit>
<Squadron Name="Rogue_Squadron"><Squadron_Units>Rogue_Fighter, Rogue_Fighter</Squadron_Units></Squadron>
<Squadron Name="Wing_Squadron"><Squadron_Units>Wing_Fighter, Wing_Fighter</Squadron_Units></Squadron>
<UpgradeObject Name="Plating">
  <Abilities SubObjectList="Yes">
    <Combat_Bonus_Ability Name="Plates"><Health_Bonus_Percentage>0.2</Health_Bonus_Percentage>
      <Applicable_Unit_Types>Frigate</Applicable_Unit_Types></Combat_Bonus_Ability>
  </Abilities>
</UpgradeObject>
"#;

fn database() -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", "<GameConstants/>".to_owned()),
        (
            "Factions.xml",
            r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#
                .to_owned(),
        ),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("Units.xml", format!("<Units>{UNITS}</Units>")),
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

fn spawn(world: &mut World, database: &Database, name: &str, player: i32) -> u32 {
    world.spawn(database, &database.object_type(name).unwrap(), player, [0.0; 3]).unwrap()
}

fn kill(world: &mut World, id: u32) {
    let place = world.place_of(id).unwrap();
    world.units[place].dead = true;
}

/// A unit's damage and shield factors, its shield limit and how many modifiers it holds.
fn bonus(world: &World, id: u32) -> (f64, f64, f64, usize) {
    let unit = world.unit(id).unwrap();
    (unit.bonus.damage, unit.bonus.shield, unit.max_shield, unit.combat_mods.len())
}

const COMMANDED: (f64, f64, f64, usize) = (1.25, 1.5, 150.0, 2);
const PLAIN: (f64, f64, f64, usize) = (1.0, 1.0, 100.0, 0);

#[test]
fn a_source_gives_allies_of_its_categories_but_not_its_lone_holder_nor_enemies() {
    let database = database();
    let mut world = world(&database);
    let before = spawn(&mut world, &database, "Frigate", 1);
    let flagship = spawn(&mut world, &database, "Flagship", 1);
    let ally = spawn(&mut world, &database, "Frigate", 3);
    let enemy = spawn(&mut world, &database, "Frigate", 2);
    assert_eq!(bonus(&world, before), COMMANDED);
    assert_eq!(bonus(&world, ally), COMMANDED);
    assert_eq!(bonus(&world, enemy), PLAIN);
    assert_eq!(bonus(&world, flagship), (1.0, 1.0, 200.0, 0));
    let holder = &world.bonus_holders[0];
    assert_eq!((holder.host, holder.hosts.as_ref().map(|hosts| hosts.len())), (None, Some(1)));
    assert_eq!(holder.given.as_ref().unwrap().iter().copied().collect::<Vec<_>>(), [before, ally]);
}

#[test]
fn a_group_gives_its_first_unit_once_a_second_joins_and_lasts_while_any_lives() {
    let database = database();
    let mut world = world(&database);
    let first = spawn(&mut world, &database, "Flagship", 1);
    let second = spawn(&mut world, &database, "Flagship", 1);
    let frigate = spawn(&mut world, &database, "Frigate", 1);
    assert_eq!(world.bonus_holders.len(), 1);
    for id in [first, second] {
        assert_eq!(bonus(&world, id), (1.25, 1.5, 300.0, 2));
    }
    kill(&mut world, first);
    world.tick_bonuses(&database);
    // The lone host left gives back its own kind's bonus; the frigate keeps it.
    assert_eq!(bonus(&world, second), (1.0, 1.0, 200.0, 0));
    assert_eq!(bonus(&world, frigate), COMMANDED);
    kill(&mut world, second);
    // Until the step forgets its dead host, the group still gives.
    let late = spawn(&mut world, &database, "Frigate", 1);
    assert_eq!(bonus(&world, late), COMMANDED);
    world.tick_bonuses(&database);
    assert!(world.bonus_holders.is_empty());
    for id in [frigate, late] {
        assert_eq!(bonus(&world, id), PLAIN);
    }
}

/// The reference's `tools/test-bonus-groups.mjs`: fighters of one type and owner that offer a bonus share one source,
/// however many squadrons bring them, which gives allied fighters and not enemies' and lasts while any of them lives;
/// the last left takes a plain fighter's bonus.
#[test]
fn a_squadrons_fighters_share_one_source_that_lasts_while_any_of_them_lives() {
    let database = database();
    let mut world = world(&database);
    let fighters = |world: &World, squad: u32| world.squad(squad).unwrap().fighters.clone();
    let (wing, other) =
        (spawn(&mut world, &database, "Wing_Squadron", 1), spawn(&mut world, &database, "Wing_Squadron", 2));
    let (ally, enemy) = (fighters(&world, wing)[0], fighters(&world, other)[0]);
    let (plain, enemy_plain) = (bonus(&world, ally), bonus(&world, enemy));
    let mut rogues = vec![spawn(&mut world, &database, "Rogue_Squadron", 1)];
    let boosted = bonus(&world, ally);
    assert_ne!(boosted, plain);
    assert_eq!(bonus(&world, enemy), enemy_plain);
    let sources = world.bonus_holders.len();
    rogues.extend((0..9).map(|_| spawn(&mut world, &database, "Rogue_Squadron", 1)));
    assert_eq!((bonus(&world, ally), world.bonus_holders.len()), (boosted, sources));
    let hosts: Vec<u32> = rogues.iter().flat_map(|&squad| fighters(&world, squad)).collect();
    let survivor = hosts[hosts.len() - 2];
    for &host in hosts.iter().filter(|&&host| host != survivor) {
        world.kill(&database, host, None);
    }
    world.tick_bonuses(&database);
    assert_eq!((bonus(&world, ally), bonus(&world, survivor)), (boosted, enemy_plain));
    world.kill(&database, survivor, None);
    world.tick_bonuses(&database);
    assert_eq!((bonus(&world, ally), world.bonus_holders.len()), (plain, 0));
}

#[test]
fn a_source_that_applies_to_itself_counts_the_highest_of_a_category() {
    let database = database();
    let mut world = world(&database);
    let admiral = spawn(&mut world, &database, "Admiral", 1);
    let flagship = spawn(&mut world, &database, "Flagship", 1);
    let frigate = spawn(&mut world, &database, "Frigate", 1);
    assert_eq!(bonus(&world, admiral), (1.5, 1.5, 0.0, 3));
    assert_eq!(bonus(&world, flagship), (1.5, 1.0, 200.0, 1));
    assert_eq!(bonus(&world, frigate), (1.5, 1.5, 150.0, 4));
    let unit = world.unit(frigate).unwrap();
    assert_eq!((unit.bonus.defense, unit.combat_mods.sum(Mod::Defense, None)), (0.8, 0.2));
}

#[test]
fn a_story_power_switches_a_source_on_and_off_for_one_faction() {
    let database = database();
    let mut world = world(&database);
    spawn(&mut world, &database, "Relay", 1);
    let frigate = spawn(&mut world, &database, "Frigate", 1);
    spawn(&mut world, &database, "Relay", 2);
    let rebel = spawn(&mut world, &database, "Frigate", 2);
    let relay = database.object_type("Relay").unwrap().place();
    let health = |world: &World, id| world.unit(id).map(|unit| (unit.health, unit.max_health)).unwrap();
    assert_eq!(health(&world, frigate), (400.0, 400.0));
    assert!(world.powers.set("Empire", "Relay", "Overdrive", false));
    world.refresh_bonuses(&database, relay);
    assert_eq!(health(&world, frigate), (600.0, 600.0));
    assert_eq!(health(&world, rebel), (400.0, 400.0));
    assert!(world.powers.set("Empire", "Relay", "Overdrive", true));
    world.refresh_bonuses(&database, relay);
    assert_eq!(health(&world, frigate), (400.0, 400.0));
    assert_eq!(world.unit(frigate).unwrap().combat_mods.len(), 0);
}

#[test]
fn an_upgrade_gives_variants_by_alias_and_keeps_no_list_to_take_back() {
    let database = database();
    let mut world = world(&database);
    let frigate = spawn(&mut world, &database, "Frigate", 1);
    let variant = spawn(&mut world, &database, "Frigate_B", 1);
    let plating = database.object_type("Plating").unwrap();
    world.bonus_source(&database, &plating, 1, None, true, false);
    world.bonus_source(&database, &plating, 3, None, false, false);
    let health = |world: &World, id| world.unit(id).map(|unit| (unit.max_health, unit.combat_mods.len())).unwrap();
    assert_eq!(health(&world, frigate), (480.0, 2));
    assert_eq!(health(&world, variant), (480.0, 1));
    assert!(world.powers.set("Empire", "Plating", "Plates", true));
    world.refresh_bonuses(&database, plating.place());
    assert_eq!(health(&world, frigate), (480.0, 2));
    let late = spawn(&mut world, &database, "Frigate", 1);
    assert_eq!(health(&world, late), (400.0, 0));
}

#[test]
fn a_source_for_one_faction_reaches_its_enemies_and_a_sight_modifier_its_holder() {
    let database = database();
    let mut world = world(&database);
    let spy = spawn(&mut world, &database, "Spy", 1);
    let own = spawn(&mut world, &database, "Frigate", 1);
    let rebel = spawn(&mut world, &database, "Frigate", 2);
    let sight = |world: &World| world.unit(spy).map(|spy| (spy.reveal_range, spy.bonus.sight)).unwrap();
    assert_eq!(sight(&world), (1200.0, 2.0));
    assert_eq!(bonus(&world, own), PLAIN);
    assert_eq!(bonus(&world, rebel), (0.5, 1.0, 100.0, 1));
    // The giver's faction switches it, not the faction it reaches.
    assert!(world.powers.set("Empire", "Spy", "Jam", true));
    world.refresh_bonuses(&database, database.object_type("Spy").unwrap().place());
    assert_eq!(bonus(&world, rebel), PLAIN);
    assert_eq!(sight(&world), (1200.0, 2.0));
}

#[test]
fn a_carried_source_gives_its_host_too_and_stops_with_it() {
    let database = database();
    let mut world = world(&database);
    let host = spawn(&mut world, &database, "Frigate", 1);
    let other = spawn(&mut world, &database, "Frigate", 1);
    let flagship = database.object_type("Flagship").unwrap();
    world.bonus_source(&database, &flagship, 1, Some(host), false, true);
    assert_eq!(bonus(&world, host), COMMANDED);
    assert_eq!(bonus(&world, other), COMMANDED);
    kill(&mut world, host);
    // A holder whose unit died gives nothing more, though the step has yet to forget it.
    let late = spawn(&mut world, &database, "Frigate", 1);
    assert_eq!(bonus(&world, late), PLAIN);
    world.tick_bonuses(&database);
    assert!(world.bonus_holders.is_empty());
    assert_eq!(bonus(&world, other), PLAIN);
}

#[test]
fn carried_sources_of_one_type_are_told_apart_by_their_units_and_a_dead_ones_refresh_only_takes_back() {
    let database = database();
    let mut world = world(&database);
    let first = spawn(&mut world, &database, "Frigate", 1);
    let second = spawn(&mut world, &database, "Frigate", 1);
    let third = spawn(&mut world, &database, "Frigate", 1);
    let flagship = database.object_type("Flagship").unwrap();
    world.bonus_source(&database, &flagship, 1, Some(first), false, true);
    world.bonus_source(&database, &flagship, 1, Some(second), false, true);
    assert_eq!(bonus(&world, third), (1.25, 1.5, 150.0, 4));
    kill(&mut world, first);
    world.tick_bonuses(&database);
    for id in [second, third] {
        assert_eq!(bonus(&world, id), COMMANDED);
    }
    kill(&mut world, second);
    assert!(world.powers.set("Empire", "Flagship", "Command", false));
    world.refresh_bonuses(&database, flagship.place());
    assert_eq!(bonus(&world, third), PLAIN);
}

#[test]
fn nothing_is_offered_by_a_type_without_sources_or_to_a_player_the_world_lacks() {
    let database = database();
    let mut world = world(&database);
    spawn(&mut world, &database, "Frigate", 1);
    let flagship = database.object_type("Flagship").unwrap();
    world.bonus_source(&database, &database.object_type("Frigate").unwrap(), 1, None, true, false);
    world.bonus_source(&database, &flagship, 42, None, true, false);
    assert!(world.bonus_holders.is_empty());
}
