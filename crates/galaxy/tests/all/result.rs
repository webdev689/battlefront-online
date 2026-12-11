//! A fought space battle's result applied: the ships lost taken out and their fleets with them, a station lowered by
//! its previous levels, the orbital structures lost with a station, and the story and the log told.

use std::cell::RefCell;
use std::collections::BTreeMap;

use galaxy::{
    BattlePath, Fleet, Fought, GalacticUnit, Galaxy, Game, Planet, Player, Seat, Setup, SpaceResult, Told, TurnHooks,
};
use game::UnitNames;
use xml::{CampaignData, Database};

const UNITS: &str = "<Units><SpaceUnit Name=\"Main\"/><SpaceUnit Name=\"Cruiser\"/><SpaceUnit Name=\"Guard\"/>\
<SpaceUnit Name=\"Star_1\"><Base_Level>1</Base_Level></SpaceUnit>\
<SpaceUnit Name=\"Star_3\"><Base_Level>3</Base_Level><Prev_Level_Base>Star_2</Prev_Level_Base></SpaceUnit>\
<SpaceUnit Name=\"Star_2\"><Base_Level>2</Base_Level><Prev_Level_Base>Star_1</Prev_Level_Base></SpaceUnit></Units>";

#[derive(Default)]
struct Heard(RefCell<Vec<Told>>);

impl TurnHooks for Heard {
    fn told(&self, told: Told) {
        self.0.borrow_mut().push(told);
    }
}

fn setting() -> (Database, CampaignData, Game) {
    let files: BTreeMap<&str, String> = [
        ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("Data/XML/GameConstants.xml", "<GameConstants/>".to_owned()),
        (
            "Data/XML/Factions.xml",
            "<Factions><Faction Name=\"Empire\"/><Faction Name=\"Rebel\"/></Factions>".to_owned(),
        ),
        ("Data/XML/Units.xml", UNITS.to_owned()),
    ]
    .into_iter()
    .collect();
    let read = |path: &str| files.get(path).map(|text| text.as_bytes().to_vec());
    let (database, campaign) = (Database::load(&read).unwrap(), CampaignData::load(&read));
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let cruiser = || GalacticUnit { kind: kind("Cruiser"), ..GalacticUnit::default() };
    let fleet = |owner: &str, units: usize| Fleet {
        owner: Some(owner.to_owned()),
        planet: 0,
        dest: -1,
        units: (0..units).map(|_| cruiser()).collect(),
        ..Fleet::default()
    };
    let guard = GalacticUnit { kind: kind("Guard"), owner: Some("Rebel".to_owned()), ..GalacticUnit::default() };
    let planet = Planet {
        kind: kind("Main"),
        owner: Some("Rebel".to_owned()),
        station: Some(kind("Star_3")),
        space_level: 3.0,
        orbital_structures: vec![guard.clone(), guard],
        ..Planet::default()
    };
    let player = |faction: &str| Player { faction: faction.to_owned(), ..Player::default() };
    let galaxy = Galaxy {
        planets: vec![planet],
        links: vec![Vec::new()],
        fleets: vec![fleet("Empire", 2), fleet("Rebel", 1)],
        players: vec![player("Empire"), player("Rebel")],
        active: "Empire".to_owned(),
        ..Galaxy::default()
    };
    let seat = |faction: &str| Seat { faction: faction.to_owned(), human: true, left: false };
    let setup = Setup {
        seats: vec![seat("Empire"), seat("Rebel")],
        single_player_campaign: false,
        net: false,
        lone_human: BattlePath::Prompt,
        auto_resolve: None,
        auto_resolve_option: false,
    };
    let main = database.object_type("Main").unwrap();
    let mut game = Game::new(galaxy, &database, &main, setup, UnitNames::default());
    game.me = Some("Rebel".to_owned());
    (database, campaign, game)
}

fn result(level: f64) -> SpaceResult {
    SpaceResult {
        planet: 0,
        sides: Some([Some("Empire".to_owned()), Some("Rebel".to_owned())]),
        winner: Some(0),
        alive: vec!["0:1".to_owned(), "o:1".to_owned()],
        station: true,
        station_level: Some(level),
        orbital_fought: vec!["o:0".to_owned()],
        ..SpaceResult::default()
    }
}

#[test]
fn ships_lost_leave_and_a_station_falls_back_a_level_at_a_time() {
    let (database, campaign, mut game) = setting();
    let heard = Heard::default();
    game.apply_space_result((&database, &campaign), &heard, &result(1.0));
    let galaxy = &game.galaxy;
    assert_eq!(galaxy.fleets.len(), 1);
    assert_eq!(galaxy.fleets[0].units.len(), 1);
    let at = &galaxy.planets[0];
    assert_eq!(at.station, Some(database.object_type("Star_1").unwrap().place()));
    assert_eq!(at.space_level, 1.0);
    assert_eq!(at.orbital_structures.len(), 1);
    let told = heard.0.borrow();
    let deaths = told.iter().filter(|told| matches!(told, Told::Fought { event: Fought::CombatDeath { .. }, .. }));
    assert_eq!(deaths.count(), 3);
    let logged = told.iter().find_map(|told| if let Told::Logged(tally) = told { Some(tally.clone()) } else { None });
    let tally = logged.unwrap();
    assert_eq!((tally.side.as_deref(), tally.mine, tally.theirs, tally.won), (Some("Rebel"), 1, 1, false));
}

#[test]
fn a_station_lost_takes_its_orbital_structures_and_its_owner() {
    let (database, campaign, mut game) = setting();
    game.galaxy.planets[0].station_owner = Some("Rebel".to_owned());
    game.apply_space_result((&database, &campaign), &Heard::default(), &result(0.0));
    let at = &game.galaxy.planets[0];
    assert_eq!((at.station, at.station_owner.as_deref(), at.space_level), (None, None, 0.0));
    assert!(at.orbital_structures.is_empty());
}
