//! Victory: a share of the galaxy won, a leader's death counted, the campaign ending once the frames run out, and the
//! notice of a share short of its target.

use std::collections::BTreeMap;

use galaxy::{Galaxy, Planet, Player, Victory, Winner};
use game::Random;
use xml::Database;

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    (
        "Data/XML/GameConstants.xml",
        "<GameConstants><Default_Hero_Respawn_Time>30</Default_Hero_Respawn_Time></GameConstants>",
    ),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Rebel\"><Is_Playable>yes</Is_Playable><Enemies>Empire</Enemies></Faction><Faction Name=\"Empire\"><Is_Playable>yes</Is_Playable><Enemies>Rebel</Enemies><Faction_Leader>Emperor</Faction_Leader><Faction_Leader_Company>Emperor_Team</Faction_Leader_Company></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><SpaceUnit Name=\"Main\"><Human_Victory_Conditions>Galactic_Percentage_Control, Galactic_Kill_Enemy_Leader</Human_Victory_Conditions><Human_Victory_Galactic_Control>0.6</Human_Victory_Galactic_Control></SpaceUnit><SpaceUnit Name=\"Emperor\"><Is_Named_Hero>yes</Is_Named_Hero></SpaceUnit><GroundCompany Name=\"Emperor_Team\"><Company_Units>Emperor</Company_Units></GroundCompany><Planet Name=\"World\"><Behavior>PLANET</Behavior></Planet></Units>",
    ),
];

fn setup() -> (Database, Galaxy) {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let world = database.object_type("World").unwrap().place();
    let planet = |index: usize, owner: &str| Planet {
        index,
        name: format!("P{index}"),
        kind: world,
        owner: Some(owner.to_owned()),
        ..Planet::default()
    };
    let player = |faction: &str| Player { faction: faction.to_owned(), ..Player::default() };
    let galaxy = Galaxy {
        planets: vec![planet(0, "Rebel"), planet(1, "Rebel"), planet(2, "Empire")],
        players: vec![player("Rebel"), player("Empire")],
        active: "Rebel".to_owned(),
        time: 2.0,
        random: Random::seeded(3),
        ..Galaxy::default()
    };
    (database, galaxy)
}

#[test]
fn a_share_of_the_galaxy_wins_and_the_campaign_ends() {
    let (database, mut galaxy) = setup();
    let campaign = database.object_type("Main").unwrap();
    let mut victory = Victory::new(&galaxy, &database, &campaign, None);
    let records: Vec<_> =
        victory.records.iter().map(|record| (record.kind, record.player.as_str(), record.value)).collect();
    assert_eq!(
        records,
        [
            (4, "Rebel", 0.6),
            (8, "Rebel", 0.0),
            (0, "Rebel", 0.0),
            (6, "Rebel", 0.0),
            (0, "Empire", 0.0),
            (6, "Empire", 0.0),
            (1, "Empire", 0.0)
        ]
    );
    victory.ownership_changed(&galaxy, &database);
    let won = Winner { kind: 4, player: "Rebel".to_owned(), frames: 30.0, suppress_notice: false };
    assert_eq!(victory.winner, Some(won));
    let team =
        galaxy::GalacticUnit { kind: database.object_type("Emperor_Team").unwrap().place(), ..Default::default() };
    victory.hero_killed(&mut galaxy, &database, (&team, 2), (Some("Empire"), Some("Rebel")));
    let dead = &victory.dead_leaders;
    assert_eq!((dead.len(), dead[0].kind.as_str(), dead[0].killer.as_deref()), (1, "Emperor", Some("Rebel")));
    let killed = &galaxy.planets[2].killed_heroes[0];
    assert_eq!((killed.kind.as_str(), killed.start, killed.due), ("Emperor_Team", 60.0, 960.0));
    galaxy.time = 2.5;
    assert_eq!(victory.update(&mut galaxy, &database).1, None);
    assert_eq!(victory.winner.as_ref().map(|winner| winner.frames), Some(15.0));
    galaxy.time = 3.1;
    let ended = victory.update(&mut galaxy, &database).1;
    assert_eq!(ended.map(|winner| (winner.kind, winner.frames)), Some((4, -3.0)));
    assert!(victory.finished);
}

#[test]
fn a_share_short_of_its_target_is_noticed() {
    let (database, galaxy) = setup();
    let campaign = database.object_type("Main").unwrap();
    let mut victory = Victory::new(&galaxy, &database, &campaign, None);
    victory.me = Some("Rebel".to_owned());
    victory.records[0].value = 0.7;
    victory.ownership_changed(&galaxy, &database);
    assert_eq!(victory.winner, None);
    let (share, target) = victory.percentage_notice.unwrap();
    assert_eq!(((share * 100.0).round(), (target * 100.0).round()), (67.0, 70.0));
}

#[test]
fn a_share_is_measured_at_a_singles_precision() {
    let (database, mut galaxy) = setup();
    galaxy.planets[1].owner = Some("Empire".to_owned());
    let campaign = database.object_type("Main").unwrap();
    let mut victory = Victory::new(&galaxy, &database, &campaign, None);
    victory.records[0].value = 0.333_333_35;
    victory.ownership_changed(&galaxy, &database);
    assert_eq!(victory.winner.map(|winner| winner.kind), Some(4));
}
