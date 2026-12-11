//! Units and squadrons as scripts hold them, on the space world, as the reference's `unitWrap` answers: their owner,
//! type, place, health, categories, orders, what holds them and what they hold.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use scripts::{HostSetup, ScriptFile, ScriptHost, SpaceBattle};
use space::{Hit, Order, OrderKind, PlayerSetup};
use xml::Database;

const UNITS: &str = r#"<Units>
    <SpaceUnit Name="Cruiser"><Behavior>SELECTABLE, STARSHIP_LOCOMOTOR</Behavior><Max_Speed>2</Max_Speed>
        <Tactical_Health>400</Tactical_Health><Shield_Points>100</Shield_Points><CategoryMask>Frigate</CategoryMask>
        <AI_Combat_Power>80</AI_Combat_Power><Property_Flags>Leader | Big</Property_Flags></SpaceUnit>
    <StarBase Name="Base"><Behavior>SELECTABLE</Behavior><Tactical_Health>1000</Tactical_Health></StarBase>
    <SpaceUnit Name="Ace"><Behavior>SELECTABLE, FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
        <Tactical_Health>20</Tactical_Health><Is_Named_Hero>Yes</Is_Named_Hero></SpaceUnit>
    <SpaceUnit Name="Wingman"><Behavior>SELECTABLE, FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
        <Tactical_Health>20</Tactical_Health></SpaceUnit>
    <Squadron Name="Flight"><Squadron_Units>Ace, Wingman</Squadron_Units></Squadron>
</Units>"#;

fn database() -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", "<GameConstants/>"),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        (
            "Factions.xml",
            r#"<Factions><Faction Name="Neutral"/><Faction Name="Empire"/><Faction Name="Rebel"/></Factions>"#,
        ),
        ("Units.xml", UNITS),
        ("Enum/GameObjectCategoryType.xml", "<Categories><Frigate>8</Frigate><Corvette>8</Corvette></Categories>"),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.as_bytes().to_vec()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// A battle of an Empire player (0) and a Rebel one (1): the Empire's cruiser at (100, 0) and base, and the Rebels'
/// flight, its numbers in that order.
fn battle() -> (Rc<RefCell<SpaceBattle>>, [u32; 3]) {
    let database = Rc::new(database());
    let mut world = space::World::new(&database, [-1000.0, -1000.0], [1000.0, 1000.0], 1).unwrap();
    for (id, faction) in [(0, "Empire"), (1, "Rebel")] {
        let team = world.add_team(faction);
        world.add_player(&database, id, team, &PlayerSetup::default()).unwrap();
    }
    let spawn = |world: &mut space::World, name: &str, player: i32, x: f64| {
        world.spawn(&database, &database.object_type(name).unwrap(), player, [x, 0.0, 0.0]).unwrap()
    };
    let made = [
        spawn(&mut world, "Cruiser", 0, 100.0),
        spawn(&mut world, "Base", 0, -300.0),
        spawn(&mut world, "Flight", 1, 400.0),
    ];
    (Rc::new(RefCell::new(SpaceBattle { world, database })), made)
}

/// The host of a battle, its game scoring script handed its units as `units` and running `main` once.
fn host(battle: &Rc<RefCell<SpaceBattle>>, made: [u32; 3], main: &str) -> ScriptHost<SpaceBattle> {
    let script = format!(
        "units = {{}}\nfunction Given(u) units[table.getn(units) + 1] = u end\n\
         function log(value) _CustomScriptMessage('log', value) end\nfunction main()\n{main}\nend"
    );
    let path = "DATA\\SCRIPTS\\MISCELLANEOUS\\GAMESCORING.LUA".to_owned();
    let files = vec![ScriptFile { path, text: script.into_bytes() }];
    let mut host = ScriptHost::new(Rc::clone(battle), files, HostSetup::default());
    for id in made {
        let object = host.object(id).unwrap();
        host.tell(b"Given", vec![object]);
    }
    host.prime();
    host
}

fn step(battle: &Rc<RefCell<SpaceBattle>>, host: &mut ScriptHost<SpaceBattle>, seconds: f64) {
    battle.borrow_mut().world.time += seconds;
    host.update();
}

fn lines(host: &ScriptHost<SpaceBattle>) -> Vec<String> {
    let messages = host.messages();
    let lines = messages.first().map(|(_, lines)| lines.clone()).unwrap_or_default();
    lines.iter().map(|line| String::from_utf8_lossy(line).into_owned()).collect()
}

#[test]
fn a_unit_answers_its_owner_type_place_and_health_and_is_the_same_object_each_time() {
    let (battle, made) = battle();
    let main = "local c = units[1]\nlog(c.Get_Owner().Get_Faction_Name())\nlog(c.Get_Type().Get_Name())\n\
                log(c.Get_Position().Get_XYZ())\nlog(c.Get_Health())\nlog(c.Get_Shield())\n\
                log(c == c.Get_Game_Object())\nlog(c.Get_Distance(units[2]))\nlog(c.Get_Parent_Mode_Object_ID())";
    let mut host = host(&battle, made, main);
    let database = battle.borrow().database.clone();
    battle.borrow_mut().world.damage(&database, made[0], 100.0, &Hit::default());
    step(&battle, &mut host, 1.0);
    let id = made[0].to_string();
    assert_eq!(lines(&host), ["EMPIRE", "CRUISER", "100", "1", "0", "true", "400", id.as_str()]);
}

#[test]
fn categories_are_read_with_the_categories_sharing_their_bits_and_split_at_bars() {
    let (battle, made) = battle();
    let main = "local c = units[1]\nlog(c.Is_Category('corvette'))\nlog(c.Is_Category('Fighter | Frigate'))\n\
                log(c.Is_Category(' Frigate'))\nlog(c.Has_Property(' big '))\nlog(units[3].Has_Property('Big'))";
    let mut host = host(&battle, made, main);
    step(&battle, &mut host, 1.0);
    assert_eq!(lines(&host), ["true", "true", "false", "true", "false"]);
}

#[test]
fn a_squadron_is_read_through_its_fighters_and_holds_its_heroes() {
    let (battle, made) = battle();
    let main = "local f = units[3]\nlog(f.Get_Contained_Object_Count())\nlog(f.Contains_Hero())\n\
                local heroes = f.Get_Contained_Heroes()\nlog(table.getn(heroes))\n\
                log(heroes[1].Get_Parent_Object() == f)\nlog(table.getn(units[1].Get_Contained_Heroes()))\n\
                log(units[2].Get_Contained_Object_Count())\nlog(f.Can_Move())\nlog(units[2].Can_Move())";
    let mut host = host(&battle, made, main);
    step(&battle, &mut host, 1.0);
    assert_eq!(lines(&host), ["2", "true", "1", "true", "0", "0", "true", "false"]);
}

#[test]
fn an_attack_on_a_fighter_names_its_squadron_while_it_lives() {
    let (battle, made) = battle();
    let fighter = battle.borrow().world.squad(made[2]).unwrap().fighters[0];
    {
        let world = &mut battle.borrow_mut().world;
        let place = world.place_of(made[0]).unwrap();
        world.units[place].order = Order { kind: OrderKind::Attack, target: Some(fighter), ..Order::default() };
    }
    let main = "local c = units[1]\nlog(c.Has_Active_Orders())\nlog(c.Get_Attack_Target() == units[3])\n\
                coroutine.yield()\nlog(c.Get_Attack_Target())\nlog(units[3].Is_Valid())";
    let mut host = host(&battle, made, main);
    step(&battle, &mut host, 1.0);
    let database = battle.borrow().database.clone();
    let fighters = battle.borrow().world.squad(made[2]).unwrap().fighters.clone();
    for id in fighters {
        battle.borrow_mut().world.kill(&database, id, None);
    }
    step(&battle, &mut host, 1.0);
    assert_eq!(lines(&host), ["true", "true", "undefined", "false"]);
}

#[test]
fn damage_is_measured_between_calls_and_time_till_dead_from_the_damage_taken() {
    let (battle, made) = battle();
    let main = "local c = units[1]\nlog(c.Get_Rate_Of_Damage_Taken())\nlog(c.Get_Time_Till_Dead())\n\
                coroutine.yield()\nlog(c.Get_Rate_Of_Damage_Taken())\nlog(c.Get_Time_Till_Dead())";
    let mut host = host(&battle, made, main);
    step(&battle, &mut host, 1.0);
    let database = battle.borrow().database.clone();
    battle.borrow_mut().world.damage(&database, made[0], 150.0, &Hit::default());
    step(&battle, &mut host, 1.0);
    let lines = lines(&host);
    assert_eq!(lines[..3], ["0", "1000000", "150"]);
    // 350 hull left once the shields took 100, over the 75 a second the hit left, faded by e every 2 seconds:
    // e to the -0.5 after the 1 second since.
    let left: f64 = lines[3].parse().unwrap();
    let expected = 350.0 / (75.0 * 0.606_530_659_712_633_4);
    assert!((left - expected).abs() < 1e-9 * expected, "{left} against {expected}");
}

#[test]
fn a_player_is_given_their_station_while_it_lives() {
    let (battle, made) = battle();
    let main = "log(Find_Player('Empire').Get_Space_Station() == units[2])\nlog(Find_Player('Rebel').Get_Space_Station())\n\
                coroutine.yield()\nlog(Find_Player('Empire').Get_Space_Station())";
    let mut host = host(&battle, made, main);
    step(&battle, &mut host, 1.0);
    let database = battle.borrow().database.clone();
    battle.borrow_mut().world.kill(&database, made[1], None);
    step(&battle, &mut host, 1.0);
    assert_eq!(lines(&host), ["true", "undefined", "undefined"]);
}
