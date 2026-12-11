//! Types and positions as scripts hold them, on the space world, as the reference's `ScriptHost` gives them: types
//! found by name, their questions, positions made and measured, and weighted lists of types.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use game::RuleMode;
use scripts::{HostSetup, Record, ScriptFile, ScriptHost, SpaceBattle};
use xml::Database;

const UNITS: &str = r#"<Units>
    <SpaceUnit Name="Tie_Fighter"><CategoryMask>Fighter</CategoryMask><AI_Combat_Power>12</AI_Combat_Power>
        <Max_Attack_Distance>600</Max_Attack_Distance><Tactical_Build_Cost_Multiplayer>150</Tactical_Build_Cost_Multiplayer>
        <Tactical_Build_Cost_Campaign>90</Tactical_Build_Cost_Campaign><Projectile_Category> Rocket </Projectile_Category>
    </SpaceUnit>
    <SpaceUnit Name="Vader_Ship"><CategoryMask>Fighter | SpaceHero</CategoryMask><Build_Cost_Credits>500</Build_Cost_Credits>
        <Build_Initially_Locked>Yes</Build_Initially_Locked><Projectile_Category>Missile</Projectile_Category></SpaceUnit>
</Units>"#;

fn database() -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", "<GameConstants/>"),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        ("Factions.xml", r#"<Factions><Faction Name="Neutral"/></Factions>"#),
        ("Units.xml", UNITS),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.as_bytes().to_vec()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// What game scoring's main wrote, run on a space world by these rules.
fn written(main: &str, rules: RuleMode) -> Vec<String> {
    let database = Rc::new(database());
    let mut world = space::World::new(&database, [-100.0, -100.0], [100.0, 100.0], 1).unwrap();
    world.rules = rules;
    let battle = Rc::new(RefCell::new(SpaceBattle { world, database }));
    let script = format!("function log(value) _CustomScriptMessage('log', value) end\nfunction main()\n{main}\nend");
    let path = "DATA\\SCRIPTS\\MISCELLANEOUS\\GAMESCORING.LUA".to_owned();
    let files = vec![ScriptFile { path, text: script.into_bytes() }];
    let setup = HostSetup { map_file: String::new(), global_values: Record::new(), ..HostSetup::default() };
    let mut host = ScriptHost::new(Rc::clone(&battle), files, setup);
    host.prime();
    battle.borrow_mut().world.time += 1.0;
    host.update();
    assert_eq!(host.errors(), Vec::new());
    let messages = host.messages();
    let lines = messages.first().map(|(_, lines)| lines.clone()).unwrap_or_default();
    lines.iter().map(|line| String::from_utf8_lossy(line).into_owned()).collect()
}

#[test]
fn a_type_is_found_by_name_in_any_case_and_is_the_same_object_each_time() {
    let lines = written(
        "local tie = Find_Object_Type(' tie_FIGHTER ')
        log(tostring(tie)) log(tie.Get_Name()) log(tie == Find_Object_Type('Tie_Fighter'))
        log(Find_Object_Type(tie) == tie) log(Find_Object_Type('Missing') == nil) log(Find_Object_Type(0) == nil)",
        RuleMode::default(),
    );
    assert_eq!(lines, ["Tie_Fighter", "TIE_FIGHTER", "true", "true", "true", "true"]);
}

#[test]
fn a_type_answers_from_its_data_with_the_references_fallbacks() {
    let lines = written(
        "local tie, vader = Find_Object_Type('Tie_Fighter'), Find_Object_Type('Vader_Ship')
        log(tie.Get_Combat_Rating()) log(tie.Get_Max_Range()) log(vader.Get_Max_Range())
        log(tie.Get_Build_Cost()) log(vader.Get_Build_Cost()) log(tie.Is_Hero()) log(vader.Is_Hero())
        log(tie.Is_Affected_By_Missile_Shield()) log(vader.Is_Affected_By_Missile_Shield())
        log(vader.Is_Affected_By_Laser_Defense()) log(tie.Is_Build_Locked()) log(vader.Is_Build_Locked())",
        RuleMode::default(),
    );
    assert_eq!(lines, ["12", "600", "800", "150", "500", "false", "true", "true", "false", "true", "false", "true"]);
}

#[test]
fn a_types_price_in_battle_follows_the_rules() {
    let main = "log(Find_Object_Type('Tie_Fighter').Get_Tactical_Build_Cost())";
    assert_eq!(written(main, RuleMode::default()), ["150"]);
    assert_eq!(written(main, RuleMode { campaign: true, ..RuleMode::default() }), ["90"]);
    assert_eq!(written(main, RuleMode { campaign: true, skirmish: true, corrupted: false }), ["150"]);
}

#[test]
fn a_type_lacks_get_type_but_answers_other_missing_methods_with_nothing() {
    let lines = written(
        "local tie = Find_Object_Type('Tie_Fighter')
        log(type(tie.Get_Type)) log(type(tie.Change_Owner)) log(type(tie.lower)) log(tie.Change_Owner())",
        RuleMode::default(),
    );
    assert_eq!(lines, ["nil", "function", "nil", "undefined"]);
}

#[test]
fn a_position_keeps_numbers_as_given_and_reads_what_is_no_number_as_zero() {
    let lines = written(
        "local here = Create_Position(3, '4', 'x')
        log(here.x) log(here.y) log(here.z) log(tostring(here))
        local x, y, z = here.Get_XYZ() log(x + y + z)
        log(here.Get_Distance(Create_Position(0, 0, 99))) log(here.Get_Distance(Find_Object_Type('Tie_Fighter')))
        log(here.Get_Game_Object() == nil)",
        RuleMode::default(),
    );
    assert_eq!(lines, ["3", "4", "0", "Position", "7", "5", "1000000000", "true"]);
}

#[test]
fn a_weighted_list_holds_the_types_it_is_given_with_their_weights() {
    let lines = written(
        "local list = WeightedTypeList.Create()
        list.Parse('Tie_Fighter, 2, Missing, 3, Vader_Ship, x')
        list.Add_Type(Find_Object_Type('Tie_Fighter'), '5')
        list.Parse({ 'Vader_Ship', 'Tie_Fighter' }, { 7 })
        log(list.Get_Count()) log(list.Get_Weight('tie_fighter')) log(list.Get_Weight('Vader_Ship'))
        log(list.Get_Type_At(2).Get_Name()) log(list.Get_Type_At(1.5) == nil) log(list.Get_Type_At(0) == nil)",
        RuleMode::default(),
    );
    assert_eq!(lines, ["5", "2", "0", "VADER_SHIP", "true", "true"]);
}
