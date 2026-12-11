//! Building on a database built here: what each builder offers and to whom, why a type cannot be built, starting and
//! cancelling, and the queues. Every value expected is the reference's own: its `World`'s `buildOptions`,
//! `buildersOf`, `ownedCount`, `cantBuild`, `startBuild`, `cancelBuild`, `queuedCount`, `queuedPop` and `queuesOf`, and
//! `sim.js`'s `buildCost`, `buildTime` and `isUpgradeType`, on the same files and steps; where the port departs on
//! purpose, the test says so.

use std::collections::BTreeMap;

use tactical::Mod;
use xml::Database;

use space::{
    Adjust, Construction, Event, ModSource, PlayerEntry, PlayerSetup, Setup, TeamSetup, Unbuildable, UpgradeObject,
    World, build_cost, build_time, is_upgrade_type,
};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Yard"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health>
<Tactical_Buildable_Objects_Multiplayer>Empire, Frigate, Corvette, Cruiser, Shield_Tech, Armor_Tech, Hero,
Lifer, Ally_Lifer, Escort_Company, Gunship, Wing_Squadron, Rebel, Corvette</Tactical_Buildable_Objects_Multiplayer>
</SpaceUnit>
<SpaceUnit Name="Frigate"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>400</Tactical_Health>
<Population_Value>2</Population_Value><Build_Cost_Credits>500</Build_Cost_Credits>
<Space_Model_Name>F.alo</Space_Model_Name>
<Tactical_Build_Time_Seconds>3</Tactical_Build_Time_Seconds><Build_Time_Seconds>8</Build_Time_Seconds>
</SpaceUnit>
<SpaceUnit Name="Corvette"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Population_Value>1</Population_Value><Build_Cost_Credits>200</Build_Cost_Credits>
<Build_Time_Seconds>4</Build_Time_Seconds><Tactical_Production_Queue>Small_Ships</Tactical_Production_Queue>
</SpaceUnit>
<SpaceUnit Name="Gunship"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>200</Tactical_Health>
<Population_Value>1</Population_Value><Tactical_Build_Cost_Multiplayer>250.7</Tactical_Build_Cost_Multiplayer>
</SpaceUnit>
<SpaceUnit Name="Cruiser"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>900</Tactical_Health>
<Population_Value>3</Population_Value><Build_Cost_Credits>900</Build_Cost_Credits>
<Tactical_Build_Prerequisites>frigate</Tactical_Build_Prerequisites>
<Build_Limit_Current_Per_Player>1</Build_Limit_Current_Per_Player></SpaceUnit>
<SpaceUnit Name="Hero"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>700</Tactical_Health>
<Build_Cost_Credits>100</Build_Cost_Credits>
<Build_Limit_Current_For_All_Allies>1</Build_Limit_Current_For_All_Allies>
</SpaceUnit>
<SpaceUnit Name="Lifer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Build_Cost_Credits>100</Build_Cost_Credits><Build_Limit_Lifetime_Per_Player>1</Build_Limit_Lifetime_Per_Player>
</SpaceUnit>
<SpaceUnit Name="Ally_Lifer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Build_Cost_Credits>100</Build_Cost_Credits>
<Build_Limit_Lifetime_For_All_Allies>2</Build_Limit_Lifetime_For_All_Allies></SpaceUnit>
<SpaceUnit Name="Escort_Company"><Company_Units>Frigate, Frigate</Company_Units>
<Build_Cost_Credits>100</Build_Cost_Credits>
<Build_Limit_Current_Per_Player>2</Build_Limit_Current_Per_Player></SpaceUnit>
<UpgradeObject Name="Shield_Tech"><Text_ID>TEXT_SHIELD_TECH</Text_ID>
<Build_Cost_Credits>300</Build_Cost_Credits>
<Tactical_Build_Time_Seconds>5</Tactical_Build_Time_Seconds><Lua_Script> Shield_Script </Lua_Script>
</UpgradeObject>
<UpgradeObject Name="Armor_Tech"><Build_Cost_Credits>300</Build_Cost_Credits>
<Tactical_Build_Prerequisites>Shield_Tech</Tactical_Build_Prerequisites></UpgradeObject>
<UpgradeObject Name="Station_Upgrade"><Build_Cost_Credits>100</Build_Cost_Credits>
<Tactical_Build_Time_Seconds>2</Tactical_Build_Time_Seconds><Abilities SubObjectList="Yes">
<Starbase_Upgrade_Ability/>
<Income_Stream_Mod_Ability><Income_Multiplier>3</Income_Multiplier></Income_Stream_Mod_Ability></Abilities>
</UpgradeObject>
<StarBase Name="Station"><Tactical_Health>1000</Tactical_Health><Next_Level_Base>Station_2</Next_Level_Base>
<Tactical_Buildable_Objects_Multiplayer>Empire, Frigate, Station_Upgrade, Shield_Tech
</Tactical_Buildable_Objects_Multiplayer>
<Starting_Spawned_Units_Tech_1>Wing_Squadron, 1, Frigate, 1</Starting_Spawned_Units_Tech_1></StarBase>
<StarBase Name="Station_2"><Tactical_Health>2000</Tactical_Health><HardPoints>HP_Gen</HardPoints>
<Tactical_Buildable_Objects_Multiplayer>Empire, Frigate</Tactical_Buildable_Objects_Multiplayer>
<Starting_Spawned_Units_Tech_1>Frigate, 2</Starting_Spawned_Units_Tech_1></StarBase>
<StarBase Name="Squad_Station"><Tactical_Health>500</Tactical_Health>
<Next_Level_Base>Wing_Squadron</Next_Level_Base>
</StarBase>
<SpaceUnit Name="Depot"><Tactical_Health>300</Tactical_Health><Is_Community_Property>Yes</Is_Community_Property>
<Tactical_Buildable_Objects_Multiplayer>Empire, Corvette</Tactical_Buildable_Objects_Multiplayer></SpaceUnit>
<SpaceUnit Name="Mine_Pad"><Behavior>CAPTURE_POINT</Behavior>
<Destroy_When_Child_Dies>Yes</Destroy_When_Child_Dies>
<Tactical_Respawn_Time_In_Secs>20</Tactical_Respawn_Time_In_Secs>
<Tactical_Buildable_Objects_Multiplayer>Empire, Mine_Frame, Wing_Squadron, Gunship, Rebel, Mine_Frame
</Tactical_Buildable_Objects_Multiplayer></SpaceUnit>
<SpaceUnit Name="Mine_Frame"><Tactical_Health>100</Tactical_Health><Build_Cost_Credits>150</Build_Cost_Credits>
<Tactical_Buildable_Constructed>Mine</Tactical_Buildable_Constructed>
<Tactical_Build_Time_Seconds>0.25</Tactical_Build_Time_Seconds></SpaceUnit>
<SpaceUnit Name="Mine"><Tactical_Health>300</Tactical_Health></SpaceUnit>
<SpaceUnit Name="Hollow_Pad"><Behavior>CAPTURE_POINT</Behavior>
<Tactical_Buildable_Objects_Multiplayer>Empire, Hollow_Company</Tactical_Buildable_Objects_Multiplayer></SpaceUnit>
<SpaceUnit Name="Hollow_Company"><Company_Units>Mine, Mine</Company_Units><Build_Cost_Credits>70</Build_Cost_Credits>
</SpaceUnit>
<SpaceUnit Name="Wing"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Tactical_Health>10</Tactical_Health></SpaceUnit>
<Squadron Name="Wing_Squadron"><Squadron_Units>Wing</Squadron_Units><Population_Value>1</Population_Value>
<Build_Cost_Credits>50</Build_Cost_Credits></Squadron>
<SpaceUnit Name="Works"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health>
<Tactical_Buildable_Objects_Multiplayer>Empire, Frigate, Crew_Tech, Loud_Tech</Tactical_Buildable_Objects_Multiplayer>
</SpaceUnit>
<UpgradeObject Name="Crew_Tech"><Population_Value>3</Population_Value><Build_Cost_Credits>10</Build_Cost_Credits>
</UpgradeObject>
<UPGRADEOBJECT Name="Loud_Tech"><Build_Cost_Credits>10</Build_Cost_Credits></UPGRADEOBJECT>
<SpaceUnit Name="Mixed_Company"><Company_Units>Frigate, Wing_Squadron, Frigate</Company_Units></SpaceUnit>
<SpaceUnit Name="Ferry"><Company_Transport_Unit>Frigate</Company_Transport_Unit></SpaceUnit>
<SpaceUnit Name="Ace"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Tactical_Health>10</Tactical_Health>
<Create_Team>Yes</Create_Team><Create_Team_Type> ace_squadron </Create_Team_Type></SpaceUnit>
<Squadron Name="Ace_Squadron"><Squadron_Units>Ace, Wing</Squadron_Units></Squadron>
<StarBase Name="Tier_1"><Tactical_Health>500</Tactical_Health><Next_Level_Base>Tier_2</Next_Level_Base>
<Tactical_Buildable_Objects_Multiplayer>Empire, Station_Upgrade, Rise_Tech</Tactical_Buildable_Objects_Multiplayer>
</StarBase>
<StarBase Name="Tier_2"><Tactical_Health>500</Tactical_Health><Next_Level_Base>Tier_3</Next_Level_Base></StarBase>
<StarBase Name="Tier_3"><Tactical_Health>500</Tactical_Health></StarBase>
<UpgradeObject Name="Rise_Tech"><Build_Cost_Credits>100</Build_Cost_Credits>
<Tactical_Build_Time_Seconds>2</Tactical_Build_Time_Seconds>
<Tactical_Production_Queue>Upgrades</Tactical_Production_Queue>
<Abilities SubObjectList="Yes"><Starbase_Upgrade_Ability/></Abilities></UpgradeObject>
<SpaceUnit Name="Plain_Pad"><Behavior>CAPTURE_POINT</Behavior>
<Tactical_Respawn_Time_In_Secs>20</Tactical_Respawn_Time_In_Secs>
<Tactical_Buildable_Objects_Multiplayer>Empire, Mine_Frame</Tactical_Buildable_Objects_Multiplayer></SpaceUnit>
<SpaceUnit Name="Outpost"><Behavior>CAPTURE_POINT</Behavior><Tactical_Health>500</Tactical_Health>
<Capture_Point_Transition_Time_Seconds>1</Capture_Point_Transition_Time_Seconds>
<Tactical_Buildable_Objects_Multiplayer>Empire, Frigate</Tactical_Buildable_Objects_Multiplayer></SpaceUnit>
</Units>"#;

const HARDPOINTS: &str = r#"<HardPoints><HardPoint Name="HP_Gen"><Type>HARD_POINT_SHIELD_GENERATOR</Type>
<Health>100</Health></HardPoint></HardPoints>"#;

pub(super) fn database_with(constants: &str) -> Database {
    let factions = r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#;
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
        ("Factions.xml", factions.to_owned()),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>".to_owned()),
        ("Units.xml", UNITS.to_owned()),
        ("HardPoints.xml", HARDPOINTS.to_owned()),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

pub(super) fn database() -> Database {
    database_with("")
}

/// The Empire's players 1 and 3, allies, and the Rebels' player 2, each with room for 20 and 6,000 credits; player 1
/// human where said.
pub(super) fn world(database: &Database, human: bool) -> World {
    let player = |id, team| {
        let setup = PlayerSetup { human: human && id == 1, pop_cap: 20.0, ..PlayerSetup::default() };
        PlayerEntry { id, team, setup, ..PlayerEntry::default() }
    };
    let setup = Setup {
        seed: 7,
        min: [-20_000.0; 2],
        max: [20_000.0; 2],
        teams: vec![
            TeamSetup { faction: "Empire".to_owned(), ..TeamSetup::default() },
            TeamSetup { faction: "Rebel".to_owned(), ..TeamSetup::default() },
        ],
        players: vec![player(1, 0), player(2, 1), player(3, 0)],
        ..Setup::default()
    };
    World::set_up(database, &setup).unwrap()
}

/// A unit of a type for a player where it stands and heads, by its place.
pub(super) fn unit(world: &mut World, database: &Database, name: &str, player: i32, at: [f64; 3]) -> usize {
    let id = world.spawn(database, &database.object_type(name).unwrap(), player, at).unwrap();
    let place = world.place_of(id).unwrap();
    world.units[place].z = 0.0;
    place
}

pub(super) fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap().place()
}

/// The names of types by their places, joined by commas.
pub(super) fn names(database: &Database, kinds: &[usize]) -> String {
    kinds.iter().map(|&kind| database.types.at(kind).unwrap().name().to_owned()).collect::<Vec<_>>().join(",")
}

/// A builder's queues as the reference script prints them.
pub(super) fn queues(world: &World, place: usize, database: &Database) -> String {
    let queue = |items: &[space::Queued]| {
        let item = |item: &space::Queued| {
            let name = database.types.at(item.kind).unwrap().name().to_owned();
            format!("{name} {:?} {:?} {}", item.total, item.left, item.player)
        };
        items.iter().map(item).collect::<Vec<_>>().join("; ")
    };
    let all = world.units[place].building.queues.iter().map(|(name, items)| format!("{name}=[{}]", queue(items)));
    all.collect::<Vec<_>>().join(" ")
}

#[test]
fn a_type_costs_its_credits_else_its_tactical_price_by_its_pad_s_and_takes_its_tactical_time_else_its_time_else_10() {
    let database = database();
    let world = world(&database, false);
    let cost =
        |name: &str, faction: &str| build_cost(world.rules, &database, &database.object_type(name).unwrap(), faction);
    let costs = [cost("Frigate", "Empire"), cost("Gunship", "Empire"), cost("Gunship", ""), cost("Wing_Squadron", "")];
    assert_eq!(costs, [500.0, 250.0, 250.7, 50.0]);
    let time = |name: &str| build_time(&database.object_type(name).unwrap());
    assert_eq!([time("Frigate"), time("Corvette"), time("Gunship")], [3.0, 4.0, 10.0]);
    let upgrade = |name: &str| is_upgrade_type(&database.object_type(name).unwrap());
    assert_eq!([upgrade("Shield_Tech"), upgrade("Frigate")], [true, false]);
}

#[test]
fn a_builder_offers_its_list_to_its_player_a_station_s_or_community_property_s_to_its_team_and_a_pad_to_its_holder() {
    let database = database();
    let mut world = world(&database, false);
    let at = |x: f64| [x, 0.0, 0.0];
    let yard1 = unit(&mut world, &database, "Yard", 1, at(0.0));
    let yard3 = unit(&mut world, &database, "Yard", 3, at(1000.0));
    let station3 = unit(&mut world, &database, "Station", 3, at(2000.0));
    world.team_mut(0).unwrap().station = Some(world.units[station3].id);
    let depot3 = unit(&mut world, &database, "Depot", 3, at(3000.0));
    let depot2 = unit(&mut world, &database, "Depot", 2, at(4000.0));
    let pad = unit(&mut world, &database, "Mine_Pad", -1, at(5000.0));
    world.units[pad].pad_owner = Some(1);
    let dead = unit(&mut world, &database, "Yard", 1, at(6000.0));
    world.units[dead].dead = true;
    let rising = unit(&mut world, &database, "Yard", 1, at(7000.0));
    world.units[rising].building.construction = Some(Construction { left: 1.0, total: 1.0, result: None });
    let yard2 = unit(&mut world, &database, "Yard", 2, at(8000.0));
    let ids: Vec<u32> = [yard1, yard3, station3, depot3, depot2, pad, dead, rising, yard2]
        .iter()
        .map(|&place| world.units[place].id)
        .collect();
    assert_eq!(ids, [1, 2, 3, 4, 5, 6, 7, 8, 9]);
    let offers = |place: usize, player: i32| names(&database, &world.build_options(&database, place, player));
    let yard =
        "Frigate,Corvette,Cruiser,Shield_Tech,Armor_Tech,Hero,Lifer,Ally_Lifer,Escort_Company,Gunship,Wing_Squadron";
    assert_eq!([offers(yard1, 1), offers(yard1, 3)], [yard, ""]);
    assert_eq!([offers(station3, 1), offers(station3, 2)], ["Frigate,Station_Upgrade,Shield_Tech", ""]);
    assert_eq!([offers(depot3, 1), offers(depot2, 1), offers(yard2, 2)], ["Corvette", "", "Corvette"]);
    assert_eq!([offers(pad, 1), offers(pad, 2)], ["Mine_Frame,Wing_Squadron,Gunship", ""]);
    let builders = [1, 2, 3].map(|player| world.builders_of(&database, player));
    assert_eq!(builders, [vec![1, 3, 4], vec![9], vec![2, 3, 4]]);
    let squad = world.spawn(&database, &database.object_type("Wing_Squadron").unwrap(), 1, [0.0, 3000.0, 0.0]);
    let owned = [(1, "yard"), (1, "STATION"), (2, "station"), (1, "wing_squadron"), (1, "Wing"), (3, "Depot")]
        .map(|(player, name)| world.owned_count(&database, player, name));
    assert_eq!((owned, squad), ([2, 1, 0, 1, 0, 1], Some(10)));
}

#[test]
fn a_type_cannot_be_built_for_each_reason_in_the_reference_s_order() {
    let database = database();
    let mut world = world(&database, false);
    let yard1 = unit(&mut world, &database, "Yard", 1, [0.0; 3]);
    let yard3 = unit(&mut world, &database, "Yard", 3, [1000.0, 0.0, 0.0]);
    let pad = unit(&mut world, &database, "Mine_Pad", -1, [5000.0, 0.0, 0.0]);
    let why = |world: &mut World, place: usize, name: &str, player: Option<i32>| {
        world.cant_build(&database, place, kind(&database, name), player)
    };
    assert_eq!(why(&mut world, pad, "Mine_Frame", None), Some(Unbuildable::NotYours));
    world.units[pad].pad_owner = Some(1);
    world.units[pad].building.pad_locked = true;
    assert_eq!(why(&mut world, pad, "Mine_Frame", None), Some(Unbuildable::Locked));
    world.units[pad].building.pad_locked = false;
    assert_eq!(why(&mut world, pad, "Mine_Frame", None), None);
    assert_eq!(why(&mut world, yard1, "Mine_Frame", None), Some(Unbuildable::NotAvailable));
    assert_eq!(why(&mut world, yard1, "Frigate", Some(2)), Some(Unbuildable::NotAvailable));
    world.team_mut(0).unwrap().upgrades.insert("SHIELD_TECH".to_owned());
    assert_eq!(why(&mut world, yard1, "Shield_Tech", None), Some(Unbuildable::AlreadyResearched));
    assert_eq!(why(&mut world, yard1, "Armor_Tech", None), None);
    world.team_mut(0).unwrap().upgrades.clear();
    // What is required is named by its text's key, which the reference words ("Requires SHIELD TECH"): Claude's call.
    let requires = |key: &str| Some(Unbuildable::Requires(key.to_owned()));
    assert_eq!(why(&mut world, yard1, "Armor_Tech", None), requires("TEXT_SHIELD_TECH"));
    assert_eq!(why(&mut world, yard1, "Cruiser", None), requires("frigate"));
    assert_eq!(world.start_build(&database, yard1, kind(&database, "Shield_Tech"), None), None);
    assert_eq!(why(&mut world, yard1, "Shield_Tech", None), Some(Unbuildable::InProgress));
    assert_eq!(why(&mut world, yard3, "Shield_Tech", None), Some(Unbuildable::AllyResearching));
    assert_eq!(why(&mut world, yard3, "Shield_Tech", Some(1)), Some(Unbuildable::NotAvailable));
    unit(&mut world, &database, "Frigate", 1, [0.0, 500.0, 0.0]);
    assert_eq!(why(&mut world, yard1, "Cruiser", None), None);
    unit(&mut world, &database, "Cruiser", 1, [0.0, 1000.0, 0.0]);
    assert_eq!(why(&mut world, yard1, "Cruiser", None), Some(Unbuildable::LimitReached));
    assert_eq!(why(&mut world, yard1, "Escort_Company", None), None);
    unit(&mut world, &database, "Frigate", 1, [0.0, 700.0, 0.0]);
    assert_eq!(why(&mut world, yard1, "Escort_Company", None), Some(Unbuildable::LimitReached));
    unit(&mut world, &database, "Hero", 3, [0.0, 1500.0, 0.0]);
    assert_eq!(why(&mut world, yard1, "Hero", None), Some(Unbuildable::LimitReached));
    let bought = |world: &mut World, player: i32, name: &str, count: f64| {
        world.player_mut(player).unwrap().ever_bought.insert(kind(&database, name), count);
    };
    bought(&mut world, 1, "Lifer", 1.0);
    assert_eq!(why(&mut world, yard1, "Lifer", None), Some(Unbuildable::LimitReached));
    assert_eq!(why(&mut world, yard1, "Ally_Lifer", None), None);
    bought(&mut world, 3, "Ally_Lifer", 1.0);
    bought(&mut world, 1, "Ally_Lifer", 1.0);
    assert_eq!(why(&mut world, yard1, "Ally_Lifer", None), Some(Unbuildable::LimitReached));
    bought(&mut world, 1, "Lifer", 0.0);
    assert_eq!(why(&mut world, yard1, "Lifer", None), None);
    let owner = world.player(1).unwrap();
    assert_eq!((owner.pop, owner.pop_cap, world.queued_pop(&database, 1)), (7.0, 20.0, 0.0));
    world.player_mut(1).unwrap().pop_cap_fixed = 9.5;
    world.recount_pop(&database);
    assert_eq!(why(&mut world, yard1, "Frigate", None), None);
    assert_eq!(world.start_build(&database, yard1, kind(&database, "Corvette"), None), None);
    assert_eq!(world.queued_pop(&database, 1), 1.0);
    assert_eq!(why(&mut world, yard1, "Frigate", None), Some(Unbuildable::PopulationCap));
    assert_eq!(why(&mut world, yard1, "Armor_Tech", None), requires("TEXT_SHIELD_TECH"));
    assert_eq!(why(&mut world, yard1, "Corvette", None), None);
    world.player_mut(1).unwrap().pop_cap_fixed = 20.0;
    world.recount_pop(&database);
    world.player_mut(1).unwrap().locked_tech.insert(kind(&database, "Corvette"));
    assert_eq!(why(&mut world, yard1, "Corvette", None), Some(Unbuildable::NotAvailable));
    assert_eq!(why(&mut world, yard1, "Frigate", None), None);
    world.player_mut(1).unwrap().credits = 499.0;
    assert_eq!(why(&mut world, yard1, "Frigate", None), Some(Unbuildable::NoCredits));
    assert_eq!(why(&mut world, yard1, "Gunship", None), None);
}

#[test]
fn a_human_s_queue_at_a_builder_fills_at_the_queue_limit_but_an_ai_s_does_not() {
    let full = Some(Unbuildable::QueueFull);
    for (constants, human, filled, credits) in [
        ("", true, 5, 4500.0),
        ("", false, 6, 4300.0),
        ("<Max_Build_Queue>2</Max_Build_Queue>", true, 2, 5100.0),
        ("<Max_Build_Queue>2</Max_Build_Queue>", false, 6, 4300.0),
    ] {
        let database = database_with(constants);
        let mut world = world(&database, human);
        let yard1 = unit(&mut world, &database, "Yard", 1, [0.0; 3]);
        let corvettes: Vec<_> =
            (0..6).map(|_| world.start_build(&database, yard1, kind(&database, "Corvette"), None)).collect();
        let expected: Vec<_> = (0..6).map(|at| if at < filled { None } else { full.clone() }).collect();
        let frigate = world.start_build(&database, yard1, kind(&database, "Frigate"), None);
        let credits_left = world.player(1).unwrap().credits;
        assert_eq!((constants, human, corvettes, frigate, credits_left), (constants, human, expected, None, credits));
    }
}

#[test]
fn starting_pays_counts_it_bought_and_queues_it_for_its_time_by_the_adjustment_and_the_builder_s_modifier() {
    let database = database();
    let mut world = world(&database, false);
    let adjust = Adjust { health: 1.0, shield: 1.0, damage: 1.0, credit: 1.0, build_space: 2.0 };
    world.player_mut(1).unwrap().adjust = Some(adjust);
    let yard1 = unit(&mut world, &database, "Yard", 1, [0.0; 3]);
    let station3 = unit(&mut world, &database, "Station", 3, [2000.0, 0.0, 0.0]);
    world.units[yard1].combat_mods.set(Mod::Build, 0.0, ModSource::Projectile(0), 0.5);
    let (frigate, corvette, gunship) =
        (kind(&database, "Frigate"), kind(&database, "Corvette"), kind(&database, "Gunship"));
    let started = [
        world.start_build(&database, yard1, frigate, None),
        world.start_build(&database, yard1, corvette, None),
        world.start_build(&database, yard1, frigate, None),
        world.start_build(&database, station3, frigate, Some(1)),
        world.start_build(&database, station3, frigate, None),
        world.start_build(&database, yard1, gunship, None),
    ];
    assert_eq!(started, [None, None, None, None, None, None]);
    let small = "1:Small_Ships=[Corvette 12.0 12.0 1]";
    let started = format!("1:Tactical_Units=[Frigate 9.0 9.0 1; Frigate 9.0 9.0 1; Gunship 30.0 30.0 1] {small}");
    assert_eq!(queues(&world, yard1, &database), started);
    assert_eq!(
        queues(&world, station3, &database),
        "1:Tactical_Units=[Frigate 6.0 6.0 1] 3:Tactical_Units=[Frigate 3.0 3.0 3]"
    );
    let bought = |world: &World| {
        world.player(1).unwrap().ever_bought.iter().map(|(&kind, &count)| (kind, count)).collect::<Vec<_>>()
    };
    assert_eq!((world.player(1).unwrap().credits, world.player(3).unwrap().credits), (4050.0, 5500.0));
    assert_eq!(bought(&world), [(frigate, 3.0), (corvette, 1.0), (gunship, 1.0)]);
    assert_eq!(world.queue_holders.iter().copied().collect::<Vec<_>>(), [1, 2]);
    let counted = [
        world.queued_count(1, frigate, false),
        world.queued_count(1, frigate, true),
        world.queued_count(2, frigate, true),
    ];
    assert_eq!(counted, [3, 4, 0]);
    assert_eq!([world.queued_pop(&database, 1), world.queued_pop(&database, 3)], [8.0, 2.0]);
    let named: Vec<&str> = world.queues_of(station3, 1).iter().map(|(name, _)| *name).collect();
    assert_eq!(named, ["1:Tactical_Units"]);
    world.cancel_build(&database, yard1, "1:Tactical_Units", 1);
    world.cancel_build(&database, yard1, "1:Tactical_Units", 5);
    world.cancel_build(&database, yard1, "nothing", 0);
    let cancelled = format!("1:Tactical_Units=[Frigate 9.0 9.0 1; Gunship 30.0 30.0 1] {small}");
    assert_eq!(queues(&world, yard1, &database), cancelled);
    assert_eq!(
        (world.player(1).unwrap().credits, bought(&world)),
        (4550.0, vec![(frigate, 2.0), (corvette, 1.0), (gunship, 1.0)])
    );
    world.units[station3].dead = true;
    assert_eq!(world.queued_count(1, frigate, false), 1);
    assert_eq!(world.queue_holders.iter().copied().collect::<Vec<_>>(), [1]);
}

/// Turns of the units, a second each, as the step takes them.
pub(super) fn turns(world: &mut World, database: &Database, count: usize, step: f64) {
    for _ in 0..count {
        world.time += step;
        world.update_units(database, step);
    }
}

fn jump(world: &World, id: u32) -> Option<([f64; 2], f64)> {
    world.unit(id).and_then(|unit| unit.hyper).map(|jump| (jump.to, jump.heading))
}

#[test]
fn an_ai_s_queues_tick_in_its_builder_s_turns_and_what_is_built_comes_in_at_the_spawn_points_by_the_count_built() {
    let database = database();
    let mut world = world(&database, false);
    world.team_mut(0).unwrap().spawn_points.extend([[1000.0, 500.0, 1.0], [-1000.0, 0.0, 2.0]]);
    let yard1 = unit(&mut world, &database, "Yard", 1, [0.0, 0.0, 0.5]);
    let kinds = ["Frigate", "Corvette", "Shield_Tech"].map(|name| kind(&database, name));
    for kind in kinds {
        assert_eq!(world.start_build(&database, yard1, kind, None), None);
    }
    let mut seen = Vec::new();
    for step in 1..=8 {
        turns(&mut world, &database, 1, 1.0);
        if [1, 3, 4, 7, 8].contains(&step) {
            let built = world.player(1).unwrap().stats.built;
            seen.push((step, queues(&world, yard1, &database), world.units.len(), built));
        }
    }
    let expected = [
        (1, "1:Tactical_Units=[Frigate 3.0 2.0 1; Shield_Tech 5.0 5.0 1] 1:Small_Ships=[Corvette 4.0 3.0 1]", 1, 0.0),
        (3, "1:Tactical_Units=[Shield_Tech 5.0 5.0 1] 1:Small_Ships=[Corvette 4.0 1.0 1]", 2, 1.0),
        (4, "1:Tactical_Units=[Shield_Tech 5.0 4.0 1] 1:Small_Ships=[]", 3, 2.0),
        (7, "1:Tactical_Units=[Shield_Tech 5.0 1.0 1] 1:Small_Ships=[]", 3, 2.0),
        (8, "1:Tactical_Units=[] 1:Small_Ships=[]", 3, 3.0),
    ];
    assert_eq!(seen, expected.map(|(step, queues, units, built)| (step, queues.to_owned(), units, built)));
    let landed: Vec<_> = world.units[1..].iter().map(|unit| (unit.id, [unit.x, unit.y, unit.heading])).collect();
    assert_eq!(
        landed,
        [
            (2, [-888.486_810_848_116_9, -61.075_431_928_038_6, 2.0]),
            (3, [914.583_356_231_451, 618.634_799_644_351, 1.0])
        ]
    );
    let [frigate, corvette, shield] = kinds;
    assert_eq!(
        world.events,
        [
            Event::Built { player: 1, kind: frigate, unit: Some(2), unit_kind: Some(frigate), replaced: None },
            Event::Built { player: 1, kind: corvette, unit: Some(3), unit_kind: Some(corvette), replaced: None },
            Event::Upgrade { player: 1, kind: shield },
        ]
    );
    assert_eq!(world.teams[0].upgrades.iter().collect::<Vec<_>>(), ["SHIELD_TECH"]);
    let object = UpgradeObject { id: 4, kind: shield, player: 1, place: [0.0; 3], heading: 0.5 };
    assert_eq!((world.upgrade_objects.as_slice(), world.next_id), (&[object][..], 5));
}

#[test]
fn with_no_spawn_points_it_comes_in_400_beyond_the_unit_it_was_built_at_facing_its_way_else_beyond_the_centre() {
    let database = database();
    let mut world = world(&database, false);
    let yard1 = unit(&mut world, &database, "Yard", 1, [100.0, 200.0, 0.7]);
    let (frigate, corvette) = (kind(&database, "Frigate"), kind(&database, "Corvette"));
    world.complete_build(&database, yard1, frigate, None);
    // The reference's own default, its player's station, is never used: the port takes the unit it was built at.
    assert_eq!(world.arrive(&database, 3, corvette, 999), Some(3));
    assert_eq!(jump(&world, 2), Some(([611.513_189_151_883_1, 138.924_568_071_961_4], 0.7)));
    assert_eq!(jump(&world, 3), Some(([314.583_356_231_451_03, 118.634_799_644_351], 0.0)));
    assert_eq!((world.unit(3).unwrap().player, world.player(1).unwrap().stats.built), (3, 1.0));
    assert_eq!(world.player(3).unwrap().stats.built, 0.0);
    assert_eq!(
        world.events,
        [
            Event::Built { player: 1, kind: frigate, unit: Some(2), unit_kind: Some(frigate), replaced: None },
            Event::Built { player: 3, kind: corvette, unit: Some(3), unit_kind: Some(corvette), replaced: None },
        ]
    );
}

#[test]
fn a_spawn_point_that_heads_no_way_is_faced_as_0() {
    // The reference comes in facing no way, its jump's start not a number: Claude's call.
    let database = database();
    let mut world = world(&database, false);
    world.team_mut(0).unwrap().spawn_points.push([1000.0, 500.0, f64::NAN]);
    let yard1 = unit(&mut world, &database, "Yard", 1, [0.0; 3]);
    world.complete_build(&database, yard1, kind(&database, "Frigate"), None);
    assert_eq!(jump(&world, 2), Some(([1_111.513_189_151_883_1, 438.924_568_071_961_4], 0.0)));
}

#[test]
fn what_a_human_builds_waits_to_be_called_in() {
    let database = database();
    let mut world = world(&database, true);
    let yard1 = unit(&mut world, &database, "Yard", 1, [0.0; 3]);
    let frigate = kind(&database, "Frigate");
    assert_eq!(world.start_build(&database, yard1, frigate, None), None);
    turns(&mut world, &database, 3, 1.0);
    let owner = world.player(1).unwrap();
    assert_eq!(
        (owner.reinforcements.as_slice(), owner.pop, owner.stats.built, owner.credits),
        (&[frigate][..], 2.0, 1.0, 5500.0)
    );
    assert_eq!(
        (world.units.len(), world.events.as_slice()),
        (1, &[Event::ReinforcementReady { player: 1, kind: frigate }][..])
    );
}

#[test]
fn an_upgrade_s_own_object_stands_at_the_live_unit_it_was_built_at_else_the_station_else_the_centre() {
    let database = database();
    let mut world = world(&database, false);
    let station = unit(&mut world, &database, "Station", 1, [300.0, 400.0, 1.2]);
    world.team_mut(0).unwrap().station = Some(world.units[station].id);
    let yard = unit(&mut world, &database, "Yard", 1, [0.0, 0.0, 0.3]);
    world.units[yard].z = 50.0;
    let (shield, armor) = (kind(&database, "Shield_Tech"), kind(&database, "Armor_Tech"));
    world.complete_build(&database, yard, shield, None);
    world.units[yard].dead = true;
    world.complete_build(&database, yard, shield, None);
    world.team_mut(0).unwrap().station = None;
    world.complete_build(&database, yard, shield, None);
    world.complete_build(&database, yard, armor, None);
    let objects: Vec<_> =
        world.upgrade_objects.iter().map(|object| (object.id, object.place, object.heading)).collect();
    assert_eq!(
        objects,
        [
            (3, [0.0, 0.0, 50.0], 0.299_999_999_999_999_93),
            (4, [300.0, 400.0, 0.0], 1.199_999_999_999_999_7),
            (5, [0.0; 3], 0.0)
        ]
    );
    let upgrades = [shield, shield, shield, armor].map(|kind| Event::Upgrade { player: 1, kind });
    assert_eq!(world.events, upgrades);
    assert_eq!(world.teams[0].upgrades.iter().collect::<Vec<_>>(), ["SHIELD_TECH", "ARMOR_TECH"]);
    assert_eq!(world.player(1).unwrap().stats.built, 4.0);
}
