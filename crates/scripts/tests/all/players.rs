//! Players as scripts hold them, on the space world, as the reference's `ScriptHost` gives them: found by role and
//! faction, their questions, money, allies and enemies, locked types and types to slice.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use scripts::{HostSetup, Record, ScriptFile, ScriptHost, SpaceBattle};
use space::PlayerSetup;
use xml::Database;

const UNITS: &str = r#"<Units>
    <SpaceUnit Name="Probe"><Affiliation>Empire</Affiliation><Build_Initially_Locked>Yes</Build_Initially_Locked>
        <Build_Can_Be_Unlocked_By_Slicer>Yes</Build_Can_Be_Unlocked_By_Slicer><Slice_Cost_Credits>100</Slice_Cost_Credits></SpaceUnit>
    <SpaceUnit Name="Raider"><Affiliation>Rebel</Affiliation></SpaceUnit>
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
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.as_bytes().to_vec()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// What game scoring's main wrote over a battle of an Empire player (0, human) and a Rebel one (1), each on a team
/// of their own, and the battle after.
fn run(main: &str, campaign: bool) -> (Vec<String>, Rc<RefCell<SpaceBattle>>) {
    let database = Rc::new(database());
    let mut world = space::World::new(&database, [-100.0, -100.0], [100.0, 100.0], 1).unwrap();
    for (id, faction) in [(0, "Empire"), (1, "Rebel")] {
        let team = world.add_team(faction);
        let setup = PlayerSetup { human: id == 0, credits: 1000.0, ..PlayerSetup::default() };
        world.add_player(&database, id, team, &setup).unwrap();
    }
    let battle = Rc::new(RefCell::new(SpaceBattle { world, database }));
    let script = format!("function log(value) _CustomScriptMessage('log', value) end\nfunction main()\n{main}\nend");
    let path = "DATA\\SCRIPTS\\MISCELLANEOUS\\GAMESCORING.LUA".to_owned();
    let files = vec![ScriptFile { path, text: script.into_bytes() }];
    let setup = HostSetup { campaign, net: true, global_values: Record::new(), ..HostSetup::default() };
    let mut host = ScriptHost::new(Rc::clone(&battle), files, setup);
    host.prime();
    battle.borrow_mut().world.time += 1.0;
    host.update();
    let messages = host.messages();
    let lines = messages.first().map(|(_, lines)| lines.clone()).unwrap_or_default();
    let lines = lines.iter().map(|line| String::from_utf8_lossy(line).into_owned()).collect();
    (lines, battle)
}

#[test]
fn players_are_found_by_role_and_by_faction_and_are_the_same_object_each_time() {
    let (lines, _) = run(
        "local me = Find_Player('local')
        log(me.Get_Faction_Name()) log(me.Get_Name()) log(me.Is_Human()) log(me == Find_Player('EMPIRE'))
        log(Find_Player('Neutral').Is_Neutral()) log(Find_Player('Hostile') == Find_Player('Neutral'))
        log(Find_Player('Pirates') == nil) log(me.Get_Enemy().Get_Faction_Name()) log(me.Get_Difficulty())",
        false,
    );
    assert_eq!(lines, ["EMPIRE", "You", "true", "true", "true", "true", "true", "REBEL", "Normal"]);
}

#[test]
fn allies_both_ways_share_a_team_and_an_enemy_leaves_it() {
    let (lines, battle) = run(
        "local empire, rebel = Find_Player('Empire'), Find_Player('Rebel')
        empire.Make_Ally(rebel) log(empire.Is_Ally(rebel))
        rebel.Make_Ally(empire) log(empire.Is_Ally(rebel)) log(empire.Is_Enemy(rebel))
        empire.Make_Enemy(rebel) log(empire.Is_Ally(rebel)) log(empire.Is_Enemy(rebel))",
        false,
    );
    assert_eq!(lines, ["false", "true", "false", "false", "true"]);
    assert_eq!(battle.borrow().world.teams.len(), 3);
}

#[test]
fn money_given_and_types_locked_reach_the_world() {
    let (lines, battle) = run(
        "local empire, probe = Find_Player('Empire'), Find_Object_Type('Probe')
        empire.Give_Money('250') log(empire.Get_Credits())
        log(probe.Is_Build_Locked(empire)) empire.Unlock_Tech(probe) log(probe.Is_Build_Locked(empire))
        empire.Lock_Tech(Find_Object_Type('Raider')) log(probe.Is_Affiliated_With(empire))",
        false,
    );
    assert_eq!(lines, ["1250", "true", "false", "true"]);
    let world = &battle.borrow().world;
    assert_eq!(world.players[0].credits, 1250.0);
    assert_eq!(world.players[0].locked_tech.len(), 1);
}

#[test]
fn a_campaigns_faction_without_a_player_is_found_and_slices_what_it_may() {
    let (lines, _) = run(
        "local pirates = Find_Player('empire ')
        log(pirates.Get_ID()) log(pirates.Get_Credits()) log(pirates.Get_Tech_Level())
        log(pirates == Find_Player(' Empire  ')) log(pirates.Give_Random_Sliceable_Tech().Get_Name())
        log(pirates.Get_Tech_Level())",
        true,
    );
    assert_eq!(lines, ["1000", "0", "0", "true", "PROBE", "1"]);
}
