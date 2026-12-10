//! Squadrons and what units keep, on a database built here: squadrons made of their types in their slots, sharing
//! the abilities that say most, a lone fighter and a team's leader flying as squadrons, a company's units and the
//! bonuses its last carries, a squadron dying with its last fighter, and units setting down what they keep, launching
//! squadrons and ships from their bays, waiting their delay, and launching by hand. Every value expected is the
//! reference's own: its `World`'s `spawn`, `kill`, `updateGarrison`, `deploySquad` and `useAbility` on the same units,
//! and its unit names dealt from the same lists.

use std::collections::BTreeMap;

use game::UnitNames;
use xml::Database;

use super::moving::world;
use crate::{Event, Order, OrderKind, Refusal, World, definitions};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Tie"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Population_Value>1</Population_Value>
<Unit_Abilities_Data SubObjectList="Yes">
<Unit_Ability><Type>TURBO</Type><Mod_Multiplier>SPEED_MULTIPLIER, 2</Mod_Multiplier></Unit_Ability>
<Unit_Ability><Type> Replenish_Wingmen </Type><Recharge_Seconds>0</Recharge_Seconds></Unit_Ability>
</Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Bomber_Craft"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>3</Max_Speed></SpaceUnit>
<Squadron Name="Tie_Squadron"><Squadron_Units>Tie, Bomber_Craft, Missing, Tie</Squadron_Units>
<Squadron_Offsets>0, 0, 10</Squadron_Offsets><Squadron_Offsets>30, -30</Squadron_Offsets>
<Squadron_Offsets>5, 5</Squadron_Offsets><Squadron_Offsets>x</Squadron_Offsets>
<Is_Bomber>Yes</Is_Bomber><Population_Value>4</Population_Value><Create_Team_Type>Tie_Team</Create_Team_Type>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>TURBO</Type>
<Mod_Multiplier>SPEED_MULTIPLIER, 3</Mod_Multiplier><Recharge_Seconds>5</Recharge_Seconds></Unit_Ability>
</Unit_Abilities_Data></Squadron>
<SpaceUnit Name="Tie_Team"><Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>DEFEND</Type>
<Mod_Multiplier>TAKE_DAMAGE_MULTIPLIER, 0.5</Mod_Multiplier></Unit_Ability></Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Ace"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>6</Max_Speed><Create_Team>Yes</Create_Team>
<Create_Team_Type>ace_squadron</Create_Team_Type></SpaceUnit>
<Squadron Name="Ace_Squadron"><Squadron_Units>Tie, Ace</Squadron_Units></Squadron>
<SpaceUnit Name="Frigate"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Space_Model_Name>Frigate.alo</Space_Model_Name>
<Space_Layer>Frigate</Space_Layer><Custom_Hard_XExtent>50</Custom_Hard_XExtent>
<Custom_Hard_YExtent>50</Custom_Hard_YExtent>
<CategoryMask>Corvette</CategoryMask><Population_Value>2</Population_Value></SpaceUnit>
<HeroUnit Name="Hero"><Unique_Space_Unit>Frigate</Unique_Space_Unit></HeroUnit>
<GroundCompany Name="Company"><Company_Units>Hero, Tie_Squadron, Missing, Frigate</Company_Units>
<Abilities SubObjectList="Yes"><Combat_Bonus_Ability Name="Boost">
<Damage_Bonus_Percentage>0.5</Damage_Bonus_Percentage><Activation_Style>Space_Automatic</Activation_Style>
<Applicable_Unit_Categories>Corvette</Applicable_Unit_Categories></Combat_Bonus_Ability></Abilities></GroundCompany>
<SpaceUnit Name="Carrier"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Bay, HP_Bay</HardPoints>
<Starting_Spawned_Units_Tech_1>Tie_Squadron, 2, Frigate, 1</Starting_Spawned_Units_Tech_1>
<Reserve_Spawned_Units_Tech_1>Tie_Squadron, 1</Reserve_Spawned_Units_Tech_1>
<Spawned_Squadron_Delay_Seconds>4</Spawned_Squadron_Delay_Seconds>
<Custom_Hard_XExtent>100</Custom_Hard_XExtent><Custom_Hard_YExtent>60</Custom_Hard_YExtent>
<Spawned_Squadron_Location_Flyout_Distances>250</Spawned_Squadron_Location_Flyout_Distances></SpaceUnit>
<SpaceStructure Name="Station"><HardPoints>HP_Bay</HardPoints>
<Starting_Spawned_Units_Tech_1>Tie_Squadron, 1</Starting_Spawned_Units_Tech_1>
<Spawned_Squadron_Delay_Seconds>2</Spawned_Squadron_Delay_Seconds></SpaceStructure>
<SpaceStructure Name="Dock"><HardPoints>HP_Bay</HardPoints>
<Starting_Spawned_Units_Tech_1>Frigate, 3</Starting_Spawned_Units_Tech_1>
<Reserve_Spawned_Units_Tech_1>Frigate, -1</Reserve_Spawned_Units_Tech_1></SpaceStructure>
<SpaceUnit Name="Deployer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Bay</HardPoints>
<Starting_Spawned_Units_Tech_1>Tie_Squadron, 1</Starting_Spawned_Units_Tech_1>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>DEPLOY_SQUAD</Type></Unit_Ability>
</Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Solo"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Create_Team_Type>Solo</Create_Team_Type></SpaceUnit>
<SpaceUnit Name="Big"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Space_Layer>SuperCapital</Space_Layer>
<Custom_Hard_XExtent>50</Custom_Hard_XExtent><Custom_Hard_YExtent>50</Custom_Hard_YExtent></SpaceUnit>
<Squadron Name="Frigate_Wing"><Squadron_Units>Frigate</Squadron_Units></Squadron>
<SpaceUnit Name="Pod_A"><Behavior>STARSHIP_LOCOMOTOR</Behavior></SpaceUnit>
<SpaceUnit Name="Pod_B"><Behavior>STARSHIP_LOCOMOTOR</Behavior></SpaceUnit>
<SpaceUnit Name="Pod_C"><Behavior>STARSHIP_LOCOMOTOR</Behavior></SpaceUnit>
<SpaceStructure Name="Keeper"><Starting_Spawned_Units_Tech_1>Pod_A, 2, Pod_B, 1, Pod_C, 1</Starting_Spawned_Units_Tech_1>
<Spawned_Squadron_Delay_Seconds>4</Spawned_Squadron_Delay_Seconds></SpaceStructure>
<SpaceUnit Name="Huge"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Space_Layer>Frigate</Space_Layer>
<Custom_Hard_XExtent>700</Custom_Hard_XExtent><Custom_Hard_YExtent>700</Custom_Hard_YExtent></SpaceUnit>
<SpaceUnit Name="Colossal"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Space_Layer>Frigate</Space_Layer>
<Custom_Hard_XExtent>900</Custom_Hard_XExtent><Custom_Hard_YExtent>900</Custom_Hard_YExtent></SpaceUnit>
<SpaceStructure Name="Yard"><HardPoints>HP_Plain</HardPoints>
<Starting_Spawned_Units_Tech_1>Huge, 1</Starting_Spawned_Units_Tech_1>
<Reserve_Spawned_Units_Tech_1>Huge, -1</Reserve_Spawned_Units_Tech_1></SpaceStructure>
<SpaceStructure Name="Big_Yard"><HardPoints>HP_Plain</HardPoints>
<Starting_Spawned_Units_Tech_1>Colossal, 1</Starting_Spawned_Units_Tech_1>
<Reserve_Spawned_Units_Tech_1>Colossal, -1</Reserve_Spawned_Units_Tech_1>
<Spawned_Squadron_Delay_Seconds>3</Spawned_Squadron_Delay_Seconds></SpaceStructure>
<SpaceStructure Name="Slip"><HardPoints>HP_Plain</HardPoints>
<Starting_Spawned_Units_Tech_1>Frigate, 1</Starting_Spawned_Units_Tech_1>
<Reserve_Spawned_Units_Tech_1>Frigate, -1</Reserve_Spawned_Units_Tech_1></SpaceStructure>
<SpaceStructure Name="Hive"><HardPoints>HP_Bay</HardPoints><Starting_Spawned_Units_Tech_1>Tie, 1</Starting_Spawned_Units_Tech_1>
<Spawned_Squadron_Location_Flyout_Distances>Infinity</Spawned_Squadron_Location_Flyout_Distances></SpaceStructure>
<HeroUnit Name="Hero2"><Unique_Space_Unit>Frigate</Unique_Space_Unit><Space_Model_Name>Hero2.alo</Space_Model_Name>
</HeroUnit>
<GroundCompany Name="Company2"><Company_Units>Hero2</Company_Units></GroundCompany>
<SpaceUnit Name="Gui_Tie"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Unit_Abilities_Data SubObjectList="Yes">
<Unit_Ability><Type>TURBO</Type><GUI_Activated_Ability_Name>Turbo_Gui</GUI_Activated_Ability_Name>
<Mod_Multiplier>SPEED_MULTIPLIER, 2</Mod_Multiplier></Unit_Ability>
</Unit_Abilities_Data></SpaceUnit>
<Squadron Name="Gui_Squadron"><Squadron_Units>Gui_Tie, Gui_Tie</Squadron_Units></Squadron>
<SpaceUnit Name="Focuser"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Unit_Abilities_Data SubObjectList="Yes">
<Unit_Ability><Type>CONCENTRATE_FIRE</Type><Effective_Radius>300</Effective_Radius></Unit_Ability>
<Unit_Ability><Type>SUPER_LASER</Type><Effective_Radius>300</Effective_Radius></Unit_Ability>
</Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Lurer"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Unit_Abilities_Data SubObjectList="Yes">
<Unit_Ability><Type>LURE</Type></Unit_Ability></Unit_Abilities_Data></SpaceUnit>
<Squadron Name="Lure_Squadron"><Squadron_Units>Lurer</Squadron_Units></Squadron>
<SpaceUnit Name="Guard_Ship"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Max_Speed>50</Max_Speed></SpaceUnit>
</Units>"#;

const HARDPOINTS: &str = r#"<HardPoints>
<HardPoint Name="HP_Bay"><Type>HARD_POINT_FIGHTER_BAY</Type><Health>50</Health>
<Fighter_Bay_Flyout_Distance>200</Fighter_Bay_Flyout_Distance></HardPoint>
<HardPoint Name="HP_Plain"><Type>HARD_POINT_FIGHTER_BAY</Type><Health>50</Health></HardPoint>
</HardPoints>"#;

pub(super) fn database() -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", "<GameConstants/>"),
        (
            "Factions.xml",
            r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#,
        ),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>"),
        ("Units.xml", UNITS),
        ("HardPoints.xml", HARDPOINTS),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.as_bytes().to_vec()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

pub(super) fn spawn(world: &mut World, database: &Database, name: &str, player: i32, at: [f64; 3]) -> u32 {
    world.spawn(database, &database.object_type(name).unwrap(), player, at).unwrap()
}

/// What a unit keeps: each kind's type, want, those left, those launched and those launched still alive.
pub(super) fn kept(world: &World, database: &Database, place: usize) -> Vec<(String, f64, f64, f64, Vec<u32>)> {
    let kept = world.units[place].garrison.iter();
    let name = |kind: usize| database.types.at(kind).unwrap().name().to_owned();
    kept.map(|kept| (name(kept.kind), kept.want, kept.remaining, kept.spawned, kept.live.clone())).collect()
}

pub(super) fn kept_of(
    name: &str,
    want: f64,
    left: f64,
    launched: f64,
    live: &[u32],
) -> (String, f64, f64, f64, Vec<u32>) {
    (name.to_owned(), want, left, launched, live.to_vec())
}

/// A step's turn for what a unit keeps, the step's launches counted afresh.
pub(super) fn launch_step(world: &mut World, database: &Database, place: usize, dt: f64) {
    world.launches = 0;
    world.update_garrison(database, place, dt, false);
}

fn kill_squad(world: &mut World, database: &Database, squad: usize) {
    for fighter in world.squads[squad].fighters.clone() {
        world.kill(database, fighter, None);
    }
}

#[test]
fn a_squadron_is_made_of_its_types_in_its_slots_sharing_the_abilities_that_say_most() {
    let database = database();
    let mut world = world(&database);
    let id = spawn(&mut world, &database, "Tie_Squadron", 1, [100.0, 200.0, 0.5]);
    let squad = world.squad(id).unwrap();
    assert_eq!((id, squad.fighters.as_slice()), (1, &[2, 3, 4][..]));
    assert_eq!(squad.members, ["Tie", "Bomber_Craft", "Missing", "Tie"]);
    assert_eq!((squad.size, squad.speed, squad.is_bomber, squad.stacked, squad.pop), (4.0, 90.0, true, true, 4.0));
    let team_type = squad.team_type.and_then(|place| database.types.at(place)).map(|kind| kind.name().to_owned());
    assert_eq!((squad.team_of, team_type.as_deref(), squad.size_class), (None, Some("Tie_Team"), "FRIGATE"));
    assert_eq!((squad.scan_timer, squad.alone, squad.order.kind), (0.044_493_563_007_563_35, true, OrderKind::Idle));
    let replenish = squad.replenish.unwrap();
    assert_eq!((replenish.leader, replenish.every, replenish.timer), (2, 60.0, 60.0));
    let fighter = |id: u32| world.unit(id).unwrap();
    let place = |id: u32| [fighter(id).x, fighter(id).y, fighter(id).z, fighter(id).speed];
    assert_eq!(place(2), [100.0, 200.0, 45.0, 120.0]);
    assert_eq!(place(3), [140.710_243_014_837_3, 188.055_289_301_414_92, 35.0, 72.0]);
    let missing = place(4);
    assert!(missing[0].is_nan() && missing[1].is_nan());
    assert_eq!(missing[2..], [35.0, 120.0]);
    let wings: Vec<_> = [2, 3, 4].iter().map(|&id| fighter(id).wing.unwrap()).collect();
    assert_eq!((wings[0].slot, wings[1].slot, wings[2].member), ([0.0, 0.0, 10.0], [30.0, -30.0, 0.0], 3));
    assert!(wings[2].slot[0].is_nan() && wings[2].slot[1].is_nan() && wings[2].slot[2] == 0.0);
    for id in [2, 3, 4] {
        let shared = definitions(&database, fighter(id));
        let shared: Vec<_> =
            shared.iter().map(|ability| (ability.kind.as_str(), ability.mods.clone(), ability.recharge)).collect();
        let turbo = ("TURBO", vec![("SPEED_MULTIPLIER".to_owned(), 3.0)], 5.0);
        assert_eq!(shared, [turbo, ("DEFEND", vec![("TAKE_DAMAGE_MULTIPLIER".to_owned(), 0.5)], 0.0)]);
    }
    world.recount_pop(&database);
    assert_eq!((world.units.len(), world.player(1).unwrap().pop), (3, 4.0));
}

#[test]
fn a_lone_fighter_flies_as_a_squadron_of_itself_and_a_team_leader_as_its_team() {
    let database = database();
    let mut world = world(&database);
    let lone = spawn(&mut world, &database, "Tie", 2, [-50.0, 30.0, 1.0]);
    let squad = world.squad(lone).unwrap();
    assert_eq!((squad.members.clone(), squad.fighters.as_slice()), (vec!["Tie".to_owned()], &[2][..]));
    assert_eq!((squad.size, squad.speed), (1.0, 150.0));
    assert_eq!((squad.stacked, squad.pop, squad.replenish.map(|replenish| replenish.leader)), (false, 1.0, Some(2)));
    let fighter = world.unit(2).unwrap();
    let slot = fighter.wing.unwrap().slot;
    assert_eq!(([fighter.x, fighter.y, fighter.z], slot), ([-50.0, 30.0, 0.0], [0.0, 0.0, 0.0]));
    assert!(slot[0].is_sign_negative() && slot[1].is_sign_negative());
    let only: Vec<_> =
        definitions(&database, fighter).iter().map(|ability| (ability.kind.clone(), ability.mods.clone())).collect();
    assert_eq!(only, [("TURBO".to_owned(), vec![("SPEED_MULTIPLIER".to_owned(), 2.0)])]);
    let ace = spawn(&mut world, &database, "Ace", 1, [0.0, 0.0, 0.0]);
    let squad = world.squad(ace).unwrap();
    let name =
        |place: Option<usize>| place.and_then(|place| database.types.at(place)).map(|kind| kind.name().to_owned());
    assert_eq!(
        (ace, name(Some(squad.kind)).as_deref(), name(squad.team_of).as_deref()),
        (3, Some("Ace_Squadron"), Some("Ace"))
    );
    assert_eq!((squad.fighters.as_slice(), squad.pop), (&[4, 5][..], 0.0));
    assert_eq!(squad.members, ["Tie", "Ace"]);
    assert_eq!(squad.scan_timer, 0.309_139_275_224_879_4);
}

#[test]
fn a_squadron_is_named_from_its_type_s_list_before_its_fighters_and_a_team_of_itself_is_none() {
    let database = database();
    let mut world = world(&database);
    let lists = [vec!["Tie_Squadron", "Names.txt", "Tie", "Fighters.txt"]];
    world.names = Some(UnitNames::new(&lists, |file| match file {
        "Names.txt" => vec!["Red".to_owned()],
        "Fighters.txt" => vec!["Blue".to_owned()],
        _ => Vec::new(),
    }));
    let named = |world: &World, id: u32| {
        let squad = world.squad(id).unwrap();
        let fighters = squad.fighters.iter().map(|&fighter| world.unit(fighter).unwrap().unit_name.clone());
        (squad.unit_name.clone(), fighters.collect::<Vec<_>>())
    };
    let first = spawn(&mut world, &database, "Tie_Squadron", 1, [0.0, 0.0, 0.0]);
    let second = spawn(&mut world, &database, "Tie_Squadron", 1, [500.0, 0.0, 0.0]);
    let name = |text: &str| Some(text.to_owned());
    assert_eq!(named(&world, first), (name("Red"), vec![name("Blue"), None, name("Blue I")]));
    assert_eq!(named(&world, second), (name("Red I"), vec![name("Blue II"), None, name("Blue III")]));
    let solo = spawn(&mut world, &database, "Solo", 2, [0.0, 0.0, 0.0]);
    let squad = world.squad(solo).unwrap();
    assert_eq!((solo, squad.team_type, squad.team_of, squad.unit_name.clone()), (9, None, None, None));
}

#[test]
fn a_company_sets_down_its_space_units_and_the_last_carries_its_bonuses() {
    let database = database();
    let mut world = world(&database);
    let last = spawn(&mut world, &database, "Company", 1, [300.0, -300.0, 0.0]);
    assert_eq!((last, world.squad(last).map(|squad| squad.fighters.clone())), (2, Some(vec![3, 4, 5])));
    let units: Vec<_> = world.units.iter().map(|unit| (unit.id, unit.wing.map(|wing| wing.squad))).collect();
    assert_eq!(units, [(1, None), (3, Some(2)), (4, Some(2)), (5, Some(2))]);
    let holders: Vec<_> =
        world.bonus_holders.iter().map(|holder| (holder.host, holder.carried, holder.given.clone())).collect();
    assert_eq!(holders, [(Some(2), true, Some([1].into_iter().collect()))]);
    assert_eq!(world.units[0].bonus.damage, 1.5);
}

#[test]
fn a_squadron_dies_with_its_last_fighter_and_no_longer_counts() {
    let database = database();
    let mut world = world(&database);
    let id = spawn(&mut world, &database, "Tie_Squadron", 1, [0.0, 0.0, 0.0]);
    world.recount_pop(&database);
    assert_eq!(world.player(1).unwrap().pop, 4.0);
    world.events.clear();
    world.kill(&database, 3, Some(2));
    assert_eq!((world.squads[0].fighters.as_slice(), world.squads[0].dead), (&[2, 4][..], false));
    world.kill(&database, 2, None);
    world.kill(&database, 4, None);
    assert!(world.squads[0].fighters.is_empty() && world.squads[0].dead && world.gone(id));
    let died = world.events.iter().filter_map(|event| match event {
        Event::Killed { unit, .. } => Some((*unit, false)),
        Event::Died { unit } => Some((*unit, true)),
        _ => None,
    });
    assert_eq!(died.collect::<Vec<_>>(), [(3, false), (2, false), (4, false), (1, true)]);
    world.recount_pop(&database);
    assert_eq!(world.player(1).unwrap().pop, 0.0);
}

#[test]
fn a_carrier_sets_down_its_ships_then_launches_its_squadrons_from_its_bays_one_a_delay() {
    let database = database();
    let mut world = world(&database);
    let carrier = spawn(&mut world, &database, "Carrier", 1, [0.0, 0.0, 0.0]);
    let carrier = world.place_of(carrier).unwrap();
    world.units[carrier].z = 40.0;
    let unit = &world.units[carrier];
    assert_eq!((unit.spawn_timer, unit.spawn_delay, unit.radius), (0.0625, Some(4.0), 30.0));
    let mut seen = Vec::new();
    for _ in 0..9 {
        launch_step(&mut world, &database, carrier, 1.0);
        let unit = &world.units[carrier];
        seen.push((unit.spawn_timer, world.squads.len(), world.units.len(), unit.garrison_placed));
    }
    let at = |timer, squads, units| (timer, squads, units, true);
    let launched_twice = [at(4.0, 1, 5), at(3.0, 1, 5), at(2.0, 1, 5), at(1.0, 1, 5), at(4.0, 2, 8)];
    assert_eq!(seen[..5], launched_twice);
    assert_eq!(seen[5..], [at(3.0, 2, 8), at(2.0, 2, 8), at(1.0, 2, 8), at(0.0, 2, 8)]);
    let full = [kept_of("Tie_Squadron", 2.0, 1.0, 2.0, &[3, 7]), kept_of("Frigate", 1.0, 0.0, 1.0, &[2])];
    assert_eq!(kept(&world, &database, carrier), full);
    let frigate = world.unit(2).unwrap();
    let frigate = (frigate.x, frigate.y, frigate.heading, frigate.carrier);
    assert_eq!(frigate, (201.471_851_639_291_69, -84.852_813_742_385_69, 0.0, Some(1)));
    let squad = &world.squads[0];
    assert_eq!(
        (squad.id, squad.carrier, squad.alone, squad.order.kind, squad.order.target),
        (3, Some(1), false, OrderKind::Guard, Some(1))
    );
    let fighter = world.unit(4).unwrap();
    assert_eq!(([fighter.x, fighter.y, fighter.z], fighter.wing.unwrap().launched), ([0.0, 0.0, 40.0], true));
    world.recount_pop(&database);
    assert_eq!(world.player(1).unwrap().pop, 2.0);
}

#[test]
fn a_carrier_that_loses_a_squadron_waits_its_delay_and_launches_while_it_has_any_left() {
    let database = database();
    let mut world = world(&database);
    let carrier = spawn(&mut world, &database, "Carrier", 1, [0.0, 0.0, 0.0]);
    let carrier = world.place_of(carrier).unwrap();
    for _ in 0..9 {
        launch_step(&mut world, &database, carrier, 1.0);
    }
    kill_squad(&mut world, &database, 0);
    launch_step(&mut world, &database, carrier, 0.5);
    let left_one = [kept_of("Tie_Squadron", 2.0, 1.0, 2.0, &[7]), kept_of("Frigate", 1.0, 0.0, 1.0, &[2])];
    assert_eq!((world.units[carrier].spawn_timer, kept(&world, &database, carrier)), (3.5, left_one.to_vec()));
    let mut timers = Vec::new();
    for _ in 0..5 {
        launch_step(&mut world, &database, carrier, 1.0);
        timers.push((world.units[carrier].spawn_timer, world.squads.len()));
    }
    assert_eq!(timers, [(2.5, 2), (1.5, 2), (0.5, 2), (4.0, 3), (3.0, 3)]);
    assert_eq!(kept(&world, &database, carrier)[0], kept_of("Tie_Squadron", 2.0, 0.0, 3.0, &[7, 11]));
    kill_squad(&mut world, &database, 1);
    let mut timers = Vec::new();
    for _ in 0..6 {
        launch_step(&mut world, &database, carrier, 1.0);
        timers.push((world.units[carrier].spawn_timer, world.squads.len()));
    }
    assert_eq!(timers, [(3.0, 3), (2.0, 3), (1.0, 3), (0.0, 3), (-1.0, 3), (-2.0, 3)]);
    world.launches = 2;
    world.update_garrison(&database, carrier, 1.0, false);
    assert_eq!((world.squads.len(), world.units[carrier].spawn_timer), (3, -3.0));
}

#[test]
fn a_station_launches_a_squadron_to_its_flyout_point_held_within_the_map() {
    let database = database();
    let mut world = world(&database);
    let station = spawn(&mut world, &database, "Station", 2, [19_900.0, 100.0, 0.2]);
    let station = world.place_of(station).unwrap();
    assert_eq!((world.units[station].radius, world.units[station].is_mobile), (30.0, false));
    launch_step(&mut world, &database, station, 1.0);
    assert_eq!(kept(&world, &database, station), [kept_of("Tie_Squadron", 1.0, 0.0, 1.0, &[2])]);
    let squad = &world.squads[0];
    assert_eq!(
        (squad.order.kind, squad.order.point, squad.order.target),
        (OrderKind::Move, Some([19_900.0, 105.960_079_923_851_84]), None)
    );
    assert_eq!((squad.carrier, world.units[station].spawn_timer, world.unit(3).unwrap().z), (Some(1), 2.0, 0.0));
}

#[test]
fn a_dock_sets_down_its_ships_round_it_and_launches_one_lost_where_its_bay_finds_room() {
    let database = database();
    let mut world = world(&database);
    let dock = spawn(&mut world, &database, "Dock", 1, [0.0, 0.0, 0.3]);
    let dock = world.place_of(dock).unwrap();
    launch_step(&mut world, &database, dock, 0.01);
    assert_eq!(
        (kept(&world, &database, dock), world.units[dock].spawn_timer),
        (vec![kept_of("Frigate", 3.0, -1.0, 3.0, &[2, 3, 4])], 0.0525)
    );
    let placed: Vec<_> =
        world.units[1..].iter().map(|unit| (unit.id, unit.x, unit.y, unit.heading, unit.carrier)).collect();
    assert_eq!(
        placed,
        [
            (2, 106.138_710_226_025_71, -55.987_268_120_133_75, 0.3, Some(1)),
            (3, 92.343_017_033_512_41, 76.633_982_052_014_22, 0.3, Some(1)),
            (4, -35.462_424_799_360_75, 114.640_378_695_072_71, 0.3, Some(1)),
        ]
    );
    world.kill(&database, 2, None);
    let mut timers = Vec::new();
    for _ in 0..6 {
        launch_step(&mut world, &database, dock, 1.0);
        timers.push((world.units[dock].spawn_timer, world.units.len()));
    }
    assert_eq!(timers, [(4.0, 4), (3.0, 4), (2.0, 4), (1.0, 4), (5.0, 5), (4.0, 5)]);
    assert_eq!(kept(&world, &database, dock), [kept_of("Frigate", 3.0, -1.0, 4.0, &[3, 4, 5])]);
    let launched = world.unit(5).unwrap();
    let launched = (launched.x, launched.y, launched.heading, launched.carrier);
    assert_eq!(launched, (382.134_595_650_242_4, 118.208_082_664_535_82, 0.3, Some(1)));
}

#[test]
fn a_dock_sets_its_ships_down_over_a_squadron_s_ships_and_a_supercapital() {
    let database = database();
    let mut world = world(&database);
    let big = spawn(&mut world, &database, "Big", 2, [106.138_710_226_025_71, -55.987_268_120_133_75, 0.0]);
    let wing = spawn(&mut world, &database, "Frigate_Wing", 2, [92.343_017_033_512_41, 76.633_982_052_014_22, 0.0]);
    assert_eq!(
        (big, world.unit(big).unwrap().layer, wing, world.squad(wing).unwrap().fighters.as_slice()),
        (1, 8, 2, &[3][..])
    );
    assert!(!world.unit(3).unwrap().is_fighter);
    let dock = spawn(&mut world, &database, "Dock", 1, [0.0, 0.0, 0.3]);
    let dock = world.place_of(dock).unwrap();
    launch_step(&mut world, &database, dock, 0.01);
    let placed = world.units.iter().filter(|unit| unit.carrier == Some(4));
    let placed: Vec<_> = placed.map(|unit| (unit.id, unit.x, unit.y, unit.heading)).collect();
    assert_eq!(
        placed,
        [
            (5, 106.138_710_226_025_71, -55.987_268_120_133_75, 0.3),
            (6, 92.343_017_033_512_41, 76.633_982_052_014_22, 0.3),
            (7, -35.462_424_799_360_75, 114.640_378_695_072_71, 0.3),
        ]
    );
}

#[test]
fn a_unit_that_deploys_by_hand_launches_only_when_told_and_a_loss_still_makes_it_wait() {
    let database = database();
    let mut world = world(&database);
    let deployer = spawn(&mut world, &database, "Deployer", 1, [0.0, 0.0, 0.0]);
    let deployer = world.place_of(deployer).unwrap();
    launch_step(&mut world, &database, deployer, 10.0);
    let waiting = vec![kept_of("Tie_Squadron", 1.0, 1.0, 0.0, &[])];
    assert_eq!(
        (world.units[deployer].garrison_placed, kept(&world, &database, deployer), world.squads.len()),
        (false, waiting, 0)
    );
    assert!(world.deploy_squad(&database, deployer));
    let launched = vec![kept_of("Tie_Squadron", 1.0, 0.0, 1.0, &[2])];
    assert_eq!((kept(&world, &database, deployer), world.units[deployer].spawn_timer), (launched.clone(), 5.0));
    assert_eq!((world.squads[0].order.kind, world.squads[0].order.target), (OrderKind::Guard, Some(1)));
    assert!(!world.deploy_squad(&database, deployer));
    assert_eq!(kept(&world, &database, deployer), launched);
    kill_squad(&mut world, &database, 0);
    assert_eq!(world.use_ability(&database, 1, "DEPLOY_SQUAD", true, None), Ok(()));
    let state = &world.units[deployer].abilities[0];
    assert_eq!(
        (kept(&world, &database, deployer), world.squads.len(), state.active, state.cooldown),
        (vec![kept_of("Tie_Squadron", 1.0, 0.0, 1.0, &[])], 1, false, 0.0)
    );
}

#[test]
fn a_squadron_uses_its_abilities_through_every_fighter_and_takes_orders_as_one() {
    let database = database();
    let mut world = world(&database);
    let squad = spawn(&mut world, &database, "Tie_Squadron", 1, [0.0, 0.0, 0.0]);
    let frigate = spawn(&mut world, &database, "Frigate", 2, [400.0, 0.0, 0.0]);
    let states = |world: &World| -> Vec<Vec<(bool, f64, f64)>> {
        let fighters = world.squads[0].fighters.iter().map(|&id| world.unit(id).unwrap());
        fighters
            .map(|unit| unit.abilities.iter().map(|state| (state.active, state.timer, state.cooldown)).collect())
            .collect()
    };
    assert_eq!(world.use_ability(&database, squad, "TURBO", true, None), Ok(()));
    assert_eq!(states(&world), vec![vec![(true, 0.0, 0.0), (false, 0.0, 0.0)]; 3]);
    assert_eq!(world.use_ability(&database, squad, "TURBO", true, None), Ok(()));
    assert_eq!(world.use_ability(&database, squad, "TURBO", false, None), Ok(()));
    assert!(states(&world).iter().all(|states| !states[0].0));
    assert_eq!(
        world.use_ability(&database, squad, "BLAST", true, None).map_err(Refusal::message),
        Err("No such ability".to_owned())
    );
    world.set_squad_order(0, Order { target: Some(frigate), ..Order::of(OrderKind::Attack) }, false);
    assert_eq!((world.squads[0].target, world.squads[0].alone), (Some(frigate), false));
    world.set_squad_order(0, Order { point: Some([50_000.0, 10.0]), ..Order::of(OrderKind::Move) }, true);
    let order = world.squads[0].order;
    assert_eq!((order.kind, order.point, world.squads[0].target), (OrderKind::Move, Some([19_900.0, 10.0]), None));
}
