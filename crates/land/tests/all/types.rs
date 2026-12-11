use std::collections::BTreeMap;

use game::RuleMode;
use land::{
    builds_for, cost_of, income_split, is_hero_company, is_upgrade, land_health, land_pop, member_pop_share, pass_bits,
    time_of,
};
use xml::{Database, terrain};

const UNITS: &str = r#"<Units>
    <SpecialStructure Name="Barracks">
        <Tactical_Buildable_Objects_Multiplayer>Rebel, Trooper, empire, Stormtrooper, Walker</Tactical_Buildable_Objects_Multiplayer>
        <Tactical_Buildable_Objects_Campaign>EMPIRE, Walker</Tactical_Buildable_Objects_Campaign>
    </SpecialStructure>
    <GroundInfantry Name="Trooper"><Tactical_Health>80</Tactical_Health><Population_Value>1</Population_Value></GroundInfantry>
    <GroundInfantry Name="Stormtrooper"><Tactical_Build_Time_Seconds>6</Tactical_Build_Time_Seconds>
        <Tactical_Build_Cost_Multiplayer>120</Tactical_Build_Cost_Multiplayer><Tactical_Build_Cost_Campaign>200</Tactical_Build_Cost_Campaign></GroundInfantry>
    <GroundVehicle Name="Walker"><Land_Override_Population_Value>3</Land_Override_Population_Value><Population_Value>5</Population_Value></GroundVehicle>
    <GroundCompany Name="Squad"><Company_Units>Trooper, Trooper, Hero</Company_Units><Population_Value>6</Population_Value></GroundCompany>
    <GroundInfantry Name="Hero"><CategoryMask>Infantry | LandHero</CategoryMask></GroundInfantry>
    <Ground_upgrade Name="Armour"/>
</Units>"#;

fn database() -> Database {
    let files: BTreeMap<&str, &str> = [
        ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        (
            "Data/XML/GameConstants.xml",
            "<GameConstants><Object_Max_Health_Multiplier_Land>1.5</Object_Max_Health_Multiplier_Land></GameConstants>",
        ),
        ("Data/XML/Factions.xml", r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/></Factions>"#),
        ("Data/XML/Units.xml", UNITS),
    ]
    .into_iter()
    .collect();
    Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap()
}

const SKIRMISH: RuleMode = RuleMode { campaign: false, skirmish: true, corrupted: false };
const CAMPAIGN: RuleMode = RuleMode { campaign: true, skirmish: false, corrupted: false };

#[test]
fn health_is_the_type_s_times_the_land_multiplier() {
    let db = database();
    assert_eq!(land_health(&db, &db.object_type("Trooper").unwrap(), 50.0), 120.0);
    assert_eq!(land_health(&db, &db.object_type("Walker").unwrap(), 50.0), 75.0);
}

#[test]
fn a_structure_builds_what_its_list_names_after_the_faction() {
    let db = database();
    let barracks = db.object_type("Barracks").unwrap();
    let names = |mode: RuleMode, faction: Option<&str>, campaign: bool| -> Vec<String> {
        builds_for(&db, mode, &barracks, faction, campaign).iter().map(|built| built.name().to_owned()).collect()
    };
    assert_eq!(names(SKIRMISH, Some("EMPIRE"), false), ["Stormtrooper", "Walker"]);
    assert_eq!(names(SKIRMISH, Some("Rebel"), false), ["Trooper"]);
    assert_eq!(names(CAMPAIGN, Some("Empire"), true), ["Walker"]);
    assert_eq!(names(SKIRMISH, Some("Empire"), true), ["Stormtrooper", "Walker"]);
    assert!(names(SKIRMISH, None, false).is_empty());
}

#[test]
fn a_company_with_a_land_hero_is_a_hero_company() {
    let db = database();
    assert!(is_hero_company(&db, &db.object_type("Squad").unwrap()));
    assert!(!is_hero_company(&db, &db.object_type("Trooper").unwrap()));
    assert!(is_upgrade(&db.object_type("Armour").unwrap()));
}

#[test]
fn population_prices_and_build_times() {
    let db = database();
    let (squad, trooper, walker) =
        (db.object_type("Squad").unwrap(), db.object_type("Trooper").unwrap(), db.object_type("Walker").unwrap());
    assert_eq!(land_pop(&walker), 3.0);
    assert_eq!(member_pop_share(&squad, &trooper), 2.0);
    assert_eq!(member_pop_share(&squad, &squad), 6.0);
    let stormtrooper = db.object_type("Stormtrooper").unwrap();
    assert_eq!(cost_of(&db, SKIRMISH, &stormtrooper, None), 120.0);
    assert_eq!(cost_of(&db, CAMPAIGN, &stormtrooper, Some("Empire")), 200.0);
    assert_eq!((time_of(&stormtrooper), time_of(&walker)), (6.0, 10.0));
}

#[test]
fn a_wall_closes_the_kinds_of_ground_it_names() {
    assert_eq!(pass_bits("Obstacle | water,Clear"), terrain::OBSTACLE | terrain::WATER | terrain::CLEAR);
    assert_eq!(pass_bits("nothing"), 0);
}

#[test]
fn an_income_ability_shares_only_where_it_says_whether_it_splits() {
    let tree = xml::parse(
        b"<A><Split_Income_With_Allies> Yes </Split_Income_With_Allies><Owner_Income_Percentage>x</Owner_Income_Percentage></A>",
    );
    let split = income_split(&tree.children[0]).unwrap();
    assert!(split.split && !split.full && !split.favors);
    assert_eq!(split.owner_share, Some(0.0));
    assert_eq!(income_split(&xml::parse(b"<A><Split_Favors_Owner>yes</Split_Favors_Owner></A>").children[0]), None);
}
