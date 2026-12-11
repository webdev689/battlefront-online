//! The game: who is human, whether a battle keeps it busy, acting as a faction, the path a battle waiting takes, and a
//! fleet moved, dropping what it was sent to do on arrival.

use std::collections::BTreeMap;

use galaxy::{
    BattlePath, BattleRequest, Engagement, Fleet, GalacticUnit, Galaxy, Game, Link, MoveHooks, Moved, Planet, Player,
    Seat, Setup,
};
use game::UnitNames;
use xml::{CampaignData, Database};

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    ("Data/XML/GameConstants.xml", "<GameConstants/>"),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Empire\"><Enemies>Rebel</Enemies></Faction><Faction Name=\"Rebel\"><Enemies>Empire</Enemies></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><SpaceUnit Name=\"Main\"/><SpaceUnit Name=\"Cruiser\"><Hyperspace>yes</Hyperspace><Hyperspace_Speed>2</Hyperspace_Speed></SpaceUnit></Units>",
    ),
];

fn setting(net: bool) -> (Database, CampaignData, Game) {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let read = |path: &str| files.get(path).map(|text| text.as_bytes().to_vec());
    let (database, campaign) = (Database::load(&read).unwrap(), CampaignData::load(&read));
    let planet = |index: usize, x: f64| Planet {
        index,
        pos: [x, 0.0, 0.0],
        radius: 2.0,
        owner: Some("Empire".to_owned()),
        ..Planet::default()
    };
    let mut links: Vec<Vec<Link>> = vec![Vec::new(); 2];
    links[0].push(Link { to: 1, route: None, cost: 30.0 });
    links[1].push(Link { to: 0, route: None, cost: 30.0 });
    let cruiser = GalacticUnit {
        kind: database.object_type("Cruiser").unwrap().place(),
        pending_ability: Some(1),
        ..GalacticUnit::default()
    };
    let fleet = Fleet {
        owner: Some("Empire".to_owned()),
        planet: 0,
        units: vec![cruiser],
        dest: -1,
        raid: Some(1),
        ..Fleet::default()
    };
    let player = |faction: &str| Player { faction: faction.to_owned(), ..Player::default() };
    let galaxy = Galaxy {
        planets: vec![planet(0, 0.0), planet(1, 30.0)],
        links,
        fleets: vec![fleet],
        players: vec![player("Empire"), player("Rebel")],
        active: "empire".to_owned(),
        humans: net.then(|| vec!["EMPIRE".to_owned(), "REBEL".to_owned()]),
        ..Galaxy::default()
    };
    let seat = |faction: &str| Seat { faction: faction.to_owned(), human: true, left: false };
    let setup = Setup {
        seats: vec![seat("Empire"), seat("Rebel")],
        single_player_campaign: !net,
        net,
        lone_human: BattlePath::Prompt,
        auto_resolve: None,
        auto_resolve_option: false,
    };
    let main = database.object_type("Main").unwrap();
    let game = Game::new(galaxy, &database, &main, setup, UnitNames::default());
    (database, campaign, game)
}

#[test]
fn the_game_acts_as_the_active_faction_and_knows_its_humans() {
    let (_, _, game) = setting(false);
    assert_eq!(game.me.as_deref(), Some("Empire"));
    assert!(game.is_human(Some("EMPIRE")) && !game.is_human(Some("Rebel")) && !game.is_human(None));
    assert_eq!(game.battle_path(), BattlePath::Prompt);
    let (_, _, game) = setting(true);
    assert!(game.is_human(Some("Rebel")));
    assert_eq!(game.battle_path(), BattlePath::Vote);
    assert!(game.playable(&["Rebel".to_owned()]) && !game.playable(&[]));
}

#[test]
fn a_battle_waiting_or_under_way_keeps_the_game_busy() {
    let (_, _, mut game) = setting(false);
    assert!(!game.busy() && !game.held());
    game.prompt = Some(BattleRequest::default());
    assert!(game.busy());
    game.prompt = None;
    game.battle = Some(Engagement::default());
    assert!(game.busy());
    game.holds = 1;
    assert!(game.held());
}

#[test]
fn acting_as_a_faction_lasts_as_long_as_the_act() {
    let (_, _, mut game) = setting(false);
    let during = game.as_faction(Some("Rebel"), |game| game.me.clone());
    assert_eq!((during.as_deref(), game.me.as_deref()), (Some("Rebel"), Some("Empire")));
    assert_eq!(game.as_faction(None, |game| game.me.clone()), None);
}

#[test]
fn a_fleet_moved_drops_its_raid_and_abilities_waiting_and_not_while_busy() {
    let (database, campaign, mut game) = setting(false);
    let story = |_: usize, _: usize| false;
    let hooks = MoveHooks { story_entry: &story, ai: None };
    game.prompt = Some(BattleRequest::default());
    assert_eq!(game.move_fleet((&database, &campaign), (0, 1), (None, None), &hooks), Moved::Refused);
    assert_eq!(game.galaxy.fleets[0].raid, Some(1));
    game.prompt = None;
    assert_eq!(game.move_fleet((&database, &campaign), (0, 1), (None, None), &hooks), Moved::Moved);
    let fleet = &game.galaxy.fleets[0];
    assert_eq!((fleet.raid, fleet.units[0].pending_ability, fleet.path.as_slice()), (None, None, &[1][..]));
}
