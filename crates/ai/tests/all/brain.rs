//! The AI's files: a brain read from the AI's folders, players, difficulty adjustments and hint sets.

use std::collections::BTreeMap;

use ai::{AiData, AiFiles, adjustment_key, difficulty_adjustment, extension, hash_order, read_brain};

use crate::database;

/// Files by key, read by path in any case.
struct Files(BTreeMap<String, String>);

impl Files {
    fn new(files: &[(&str, &str)]) -> Self {
        Self(files.iter().map(|(path, text)| (key(path), (*text).to_owned())).collect())
    }

    fn keys(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }

    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(&key(path)).map(|text| text.as_bytes().to_vec())
    }
}

fn key(path: &str) -> String {
    path.replace('/', "\\").to_uppercase()
}

#[test]
fn a_brain_reads_its_equations_goals_and_templates() {
    let files = Files::new(&[
        (
            "Data/XML/AI/PerceptualEquations/Basic.xml",
            "<Equations><Alpha>1 + 2</Alpha><!-- <Beta>9</Beta> --></Equations>",
        ),
        (
            "Data/XML/AI/PerceptualEquations/Extra.xml",
            "<Alpha>5</Alpha><Beta> < </Beta><Gamma>Function_Alpha.Evaluate</Gamma>",
        ),
        (
            "Data/XML/AI/GoalFunctions/Set.xml",
            "<Goal> Attack </Goal><Function>Alpha</Function><Goal>attack</Goal><Function>Gamma</Function>",
        ),
        (
            "Data/XML/AI/Goals/Land.xml",
            "<Attack_Goal><AIGoalApplicationFlags> Enemy | Global </AIGoalApplicationFlags>\
            <is_like>A, b|c</is_like><Time_Limit>30</Time_Limit></Attack_Goal>",
        ),
        (
            "Data/XML/AI/Templates/T.xml",
            "<Opening><Priority>2</Priority><Budget><Military>High</Military></Budget>\
            <Turn_On><Goals><Category>Land</Category></Goals></Turn_On></Opening>",
        ),
        ("Data/XML/Enum/AIGoalCategoryType.xml", "<Land>1</Land><Space>2</Space><Bad>x</Bad>"),
    ]);
    let (keys, read) = (files.keys(), |path: &str| files.read(path));
    let ai = AiFiles { keys: &keys, read: &read };
    let brain = read_brain(ai, &["Basic".to_owned()], &["Set".to_owned()], None);
    let equations: Vec<&String> = brain.equations.equations.keys().collect();
    assert_eq!(equations, ["ALPHA", "GAMMA"]);
    assert_eq!(brain.equations.functions["ATTACK"], ["ALPHA", "GAMMA"]);
    let goal = &brain.definitions["ATTACK_GOAL"];
    assert_eq!(
        (goal.bits, goal.like.clone(), goal.time_limit, goal.build_delay),
        (0x12, vec!["A".to_owned(), "B".to_owned(), "C".to_owned()], 30.0, 2.0)
    );
    let template = &brain.templates["OPENING"];
    assert_eq!((template.priority, template.budget.clone()), (2.0, vec![("MILITARY".to_owned(), "HIGH".to_owned())]));
    assert_eq!(template.on.categories, ["LAND"]);
    assert_eq!(brain.category_order.len(), 2);
}

#[test]
fn the_engines_hash_order_keeps_the_first_name_of_each_number() {
    let entries: Vec<(f64, String)> =
        [(1.0, "A"), (2.0, "B"), (1.0, "C")].iter().map(|(number, name)| (*number, (*name).to_owned())).collect();
    let order = hash_order(&entries);
    assert_eq!(order.len(), 2);
    assert!(order.contains(&"A".to_owned()) && !order.contains(&"C".to_owned()));
}

#[test]
fn players_and_adjustments_are_read_by_name() {
    let files = Files::new(&[
        (
            "Data/XML/AI/Players/Empire.xml",
            "<P><Name> EmpireAI </Name><GoalProposalFunctionSets> SetA SetB </GoalProposalFunctionSets>\
            <GoalSetExtensionSize>9</GoalSetExtensionSize><Difficulty_Adjustments><Hard>Hard_Custom</Hard></Difficulty_Adjustments>\
            <LandFreeStoreScript>Land</LandFreeStoreScript></P>",
        ),
        ("Data/XML/AI/Players/None.xml", "<P><Name>None</Name></P>"),
        (
            "Data/XML/DifficultyAdjustments.xml",
            "<Difficulty_Adjustment Name=\"Hard_Custom\"><Credit_Multiplier>1.5</Credit_Multiplier>\
            </Difficulty_Adjustment><difficulty_adjustment  name = \"Normal_Default\"></difficulty_adjustment>",
        ),
        ("Data/XML/AI/HintSets/H.xml", "<Sets><Test_Hint_Set><A>2</A></Test_Hint_Set></Sets>"),
    ]);
    let database =
        database("<Faction Name=\"Empire\"><Basic_AI>empireai</Basic_AI></Faction><Faction Name=\"Pirates\"/>", "", "");
    let (keys, read) = (files.keys(), |path: &str| files.read(path));
    let data = AiData::read(AiFiles { keys: &keys, read: &read });
    let empire = data.player(&database, Some("Empire")).unwrap();
    assert_eq!((empire.extension, empire.sets.clone()), (5.0, Some(vec!["SetA".to_owned(), "SetB".to_owned()])));
    assert_eq!(data.player(&database, Some("Pirates")).unwrap().name, "None");
    assert_eq!(adjustment_key(Some(empire), Some("Hard")), "hard_custom");
    assert_eq!(difficulty_adjustment(&data.adjustments, Some(empire), false, Some("hard")).unwrap().credit, 1.5);
    assert_eq!(difficulty_adjustment(&data.adjustments, Some(empire), false, Some("medium")).unwrap().credit, 1.0);
    assert!(difficulty_adjustment(&data.adjustments, Some(empire), true, Some("easy")).is_none());
    assert_eq!(data.free_store(&database, Some("Empire"), None), (String::new(), "Land".to_owned()));
    assert_eq!(data.brain_sets(&database, Some("Pirates"), None).len(), 5);
    assert_eq!(data.hint_sets["TEST_HINT_SET"]["A"], 2.0);
    assert_eq!((extension(None), extension(Some(" 3 ")), extension(Some("-1"))), (2.0, 3.0, 5.0));
}
