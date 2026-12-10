//! Politics: who holds a planet by presence, its owner's goal, effects, captures and control moving.

use std::collections::BTreeMap;

use galaxy::{
    GalacticUnit, Galaxy, Planet, Player, PoliticalEffect, Presence, add_political_effect, faction_political_max,
    political_goal, presence_controller, step_politics,
};
use xml::{CampaignData, Database};

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    (
        "Data/XML/GameConstants.xml",
        "<GameConstants><Political_Control_Change_Time_Seconds>2</Political_Control_Change_Time_Seconds></GameConstants>",
    ),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Empire\"><Is_Playable>yes</Is_Playable><Force_Alignment>Dark</Force_Alignment></Faction><Faction Name=\"Rebel\"><Is_Playable>yes</Is_Playable></Faction><Faction Name=\"Neutral\"><Is_Neutral>yes</Is_Neutral></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><Planet Name=\"Kuat\"><Political_Control>2</Political_Control><Force_Strength>1</Force_Strength><The_Force>Dark</The_Force><Planet_Capture_Bonus_Reward>150.9</Planet_Capture_Bonus_Reward><Planet_Max_Political_Control_For_Faction>Empire, 4</Planet_Max_Political_Control_For_Faction></Planet><Planet Name=\"Moon\"><Planet_Retains_Residual_Influence>no</Planet_Retains_Residual_Influence><Political_Control>1</Political_Control><Political_Faction>Rebel</Political_Faction></Planet><SpaceUnit Name=\"Hero\"><Abilities><Political_Control_Bonus_Ability Name=\"Rally\"><Political_Change>2</Political_Change></Political_Control_Bonus_Ability><Sabotage_Political_Control_Ability Name=\"Riot\"><Political_Change>0.5</Political_Change><Change_Duration_In_Seconds>10</Change_Duration_In_Seconds></Sabotage_Political_Control_Ability></Abilities></SpaceUnit><SpaceUnit Name=\"Builder\"><Political_Control>1</Political_Control><Abilities><Political_Transition_Bonus_Ability><Time_Reduction_Percentage>0.5</Time_Reduction_Percentage></Political_Transition_Bonus_Ability><Political_Control_Protection_Ability/></Abilities></SpaceUnit><SpaceUnit Name=\"Plain\"/></Units>",
    ),
];

fn data() -> (Database, CampaignData) {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let read = |path: &str| files.get(path).map(|text| text.as_bytes().to_vec());
    (Database::load(&read).unwrap(), CampaignData::load(&read))
}

fn galaxy(database: &Database) -> Galaxy {
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let unit = |name: &str, owner: &str, dead: bool| GalacticUnit {
        kind: kind(name),
        owner: Some(owner.to_owned()),
        dead,
        ..GalacticUnit::default()
    };
    let planet = |name: &str, index: usize, owner: Option<&str>| Planet {
        kind: kind(name),
        index,
        owner: owner.map(str::to_owned),
        ..Planet::default()
    };
    let mut planets = vec![
        planet("Kuat", 0, Some("Empire")),
        planet("Kuat", 1, Some("Empire")),
        planet("Moon", 2, Some("Empire")),
        planet("Moon", 3, None),
    ];
    planets[0].garrison = vec![unit("Hero", "Rebel", true), unit("Hero", "Rebel", false)];
    planets[1].ground_structures = vec![unit("Builder", "Empire", false)];
    planets[1].station = Some(kind("Plain"));
    planets[1].space_level = 2.0;
    let player = |faction: &str, credits: f64| Player { faction: faction.to_owned(), credits, ..Player::default() };
    Galaxy { planets, players: vec![player("Rebel", 100.0), player("Empire", 0.0)], ..Galaxy::default() }
}

#[test]
fn presence_holds_by_base_troops_and_leaning() {
    let (database, campaign) = data();
    let mut galaxy = galaxy(&database);
    let claims: Vec<(Option<String>, Presence)> = (0..4)
        .map(|at| presence_controller(&galaxy, &database, &galaxy.planets[at], &[]))
        .map(|claim| (claim.owner, claim.by))
        .collect();
    let rebel = Some("Rebel".to_owned());
    assert_eq!(
        claims,
        [
            (rebel.clone(), Presence::Troops),
            (Some("Empire".to_owned()), Presence::Base),
            (rebel.clone(), Presence::Leaning),
            (rebel, Presence::Leaning)
        ]
    );
    let goal = political_goal(&mut galaxy, (&database, &campaign), 1, &[], None);
    assert_eq!((goal.target, goal.rate, goal.protect), (4.0, 0.25, true));
    let goal = political_goal(&mut galaxy, (&database, &campaign), 2, &[], Some(Presence::Leaning));
    assert_eq!((goal.target, goal.rate, goal.protect), (0.0, 1.0, false));
    let kuat = database.object_type("Kuat").unwrap();
    assert_eq!((faction_political_max(&kuat, Some("empire")), faction_political_max(&kuat, Some("Rebel"))), (4.0, 5.0));
}

#[test]
fn a_planet_taken_where_politics_has_run_is_a_capture_and_pays_once() {
    let (database, campaign) = data();
    let mut galaxy = galaxy(&database);
    // Where politics has not run, presence takes a planet outright.
    assert!(step_politics(&mut galaxy, (&database, &campaign), 1.0).is_empty());
    let held = |galaxy: &Galaxy| -> Vec<(Option<String>, Option<f64>, Option<f64>)> {
        galaxy
            .planets
            .iter()
            .map(|planet| (planet.owner.clone(), planet.political_value, planet.political_target))
            .collect()
    };
    let owner = |name: &str| Some(name.to_owned());
    assert_eq!(
        held(&galaxy),
        [
            (owner("Rebel"), Some(5.0), Some(5.0)),
            (owner("Empire"), Some(4.0), Some(4.0)),
            (owner("Rebel"), Some(1.0), Some(1.0)),
            (owner("Rebel"), Some(1.0), Some(1.0))
        ]
    );
    assert_eq!((galaxy.planets[1].political_rate, galaxy.planets[1].political_protected), (Some(0.25), true));
    galaxy.planets[0].owner = owner("Empire");
    galaxy.planets[0].political_value = Some(2.0);
    galaxy.planets[0].political_checked = Some(-1.0);
    let captured = step_politics(&mut galaxy, (&database, &campaign), 1.0);
    assert_eq!(captured.len(), 1);
    assert_eq!((captured[0].planet, captured[0].old.as_deref(), captured[0].by), (0, Some("Empire"), Presence::Troops));
    assert_eq!(galaxy.planets[0].political_value, Some(0.5));
    assert_eq!(
        (galaxy.players[0].credits, galaxy.players[0].capture_rewards.as_slice()),
        (250.0, ["Kuat".to_owned()].as_slice())
    );
}

#[test]
fn one_sabotage_at_a_time_and_protection_holds_control() {
    let (database, campaign) = data();
    let mut galaxy = galaxy(&database);
    step_politics(&mut galaxy, (&database, &campaign), 1.0);
    let hero = database.object_type("Hero").unwrap();
    let riot = &hero.sub("Abilities")[0].children[1];
    assert!(add_political_effect(&mut galaxy, &database, 1, riot, Some(hero.place()), (14, -1.0)));
    assert!(!add_political_effect(&mut galaxy, &database, 1, riot, None, (14, -1.0)));
    let riot = PoliticalEffect { group: 14, value: -1.0, until: 10.0, source: "RIOT".to_owned() };
    assert_eq!(galaxy.planets[1].political_effects, [riot]);
    galaxy.time = 1.0;
    step_politics(&mut galaxy, (&database, &campaign), 0.5);
    let planet = &galaxy.planets[1];
    assert_eq!(
        (planet.political_value, planet.political_target, planet.political_checked),
        (Some(4.0), Some(4.0), Some(1.0))
    );
}
