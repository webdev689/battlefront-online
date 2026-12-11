//! Landing as the game does it: companies joining their own garrison, a planet nobody defends taken at once, a
//! defended one waiting for its player, landings refused, and raids that arrive landing or ending.

use std::cell::RefCell;
use std::collections::BTreeMap;

use galaxy::{
    BattlePath, Choice, Fleet, Fought, GalacticUnit, Galaxy, Game, Link, Planet, Player, Seat, Setup, Told, TurnHooks,
    UnitPlace, stamp_ids,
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
        "<Units><SpaceUnit Name=\"Main\"/><GroundCompany Name=\"Troopers\"><Behavior>DUMMY_GROUND_COMPANY</Behavior><Company_Transport_Unit>Transport</Company_Transport_Unit></GroundCompany><SpaceUnit Name=\"Transport\"/><Planet Name=\"Moon\"><Land_Tactical_Map>moon.ted</Land_Tactical_Map></Planet><Planet Name=\"Rock\"/></Units>",
    ),
];

#[derive(Default)]
struct Heard(RefCell<Vec<Told>>);

impl TurnHooks for Heard {
    fn told(&self, told: Told) {
        self.0.borrow_mut().push(told);
    }
}

impl Heard {
    fn fought(&self) -> Vec<Fought> {
        let told = self.0.borrow();
        told.iter()
            .filter_map(|told| if let Told::Fought { event, .. } = told { Some(event.clone()) } else { None })
            .collect()
    }
}

/// Two planets, the Empire's and the Rebels', each of the given type and garrison, and an Empire fleet of two
/// transports carrying troopers in orbit at the first given.
fn setting(planet_types: [&str; 2], defended: bool, at: i64) -> (Database, CampaignData, Game) {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let read = |path: &str| files.get(path).map(|text| text.as_bytes().to_vec());
    let (database, campaign) = (Database::load(&read).unwrap(), CampaignData::load(&read));
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let company =
        |owner: &str| GalacticUnit { kind: kind("Troopers"), owner: Some(owner.to_owned()), ..GalacticUnit::default() };
    let transport =
        || GalacticUnit { kind: kind("Transport"), carries: Some(kind("Troopers")), ..GalacticUnit::default() };
    let planet = |index: usize, owner: &str| Planet {
        index,
        kind: kind(planet_types[index]),
        owner: Some(owner.to_owned()),
        garrison: if defended && index == 1 { vec![company(owner)] } else { Vec::new() },
        ..Planet::default()
    };
    let fleet = Fleet {
        owner: Some("Empire".to_owned()),
        planet: at,
        units: vec![transport(), transport()],
        dest: -1,
        ..Fleet::default()
    };
    let player = |faction: &str| Player { faction: faction.to_owned(), ..Player::default() };
    let mut galaxy = Galaxy {
        planets: vec![planet(0, "Empire"), planet(1, "Rebel")],
        links: vec![vec![Link { to: 1, route: None, cost: 20.0 }], vec![Link { to: 0, route: None, cost: 20.0 }]],
        fleets: vec![fleet],
        players: vec![player("Empire"), player("Rebel")],
        active: "Empire".to_owned(),
        humans: Some(vec!["EMPIRE".to_owned(), "REBEL".to_owned()]),
        ..Galaxy::default()
    };
    stamp_ids(&mut galaxy);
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
    let game = Game::new(galaxy, &database, &main, setup, UnitNames::default());
    (database, campaign, game)
}

#[test]
fn companies_landing_at_home_join_the_garrison() {
    let (database, campaign, mut game) = setting(["Moon", "Moon"], false, 0);
    let heard = Heard::default();
    assert!(game.land((&database, &campaign), &heard, (0, 0), Some(&[1]), false));
    assert_eq!(game.galaxy.planets[0].garrison.len(), 1);
    assert_eq!(game.galaxy.fleets[0].units.len(), 1);
}

#[test]
fn a_planet_nobody_defends_is_taken_at_once() {
    let (database, campaign, mut game) = setting(["Moon", "Moon"], false, 1);
    let heard = Heard::default();
    assert!(game.land((&database, &campaign), &heard, (0, 1), None, false));
    assert_eq!(game.galaxy.planets[1].owner.as_deref(), Some("Empire"));
    assert_eq!(game.galaxy.planets[1].garrison.len(), 2);
    let fought = heard.fought();
    assert_eq!(fought.first(), Some(&Fought::CaptureBaseCleanup));
    assert!(fought.contains(&Fought::PlanetCaptured { old: Some("Rebel".to_owned()) }));
    assert!(fought.ends_with(&[Fought::Conflict { begin: false }, Fought::Finished { winner: 0 }]));
    assert_eq!(heard.0.borrow().last(), Some(&Told::Invalidated));
}

#[test]
fn a_defended_planet_waits_for_its_player_where_it_has_a_land_map() {
    let (database, campaign, mut game) = setting(["Moon", "Moon"], true, 1);
    let heard = Heard::default();
    assert!(game.land((&database, &campaign), &heard, (0, 1), None, false));
    assert!(game.waiting.as_ref().is_some_and(|waiting| waiting.land && waiting.planet == 1));
    let (database, campaign, mut game) = setting(["Moon", "Rock"], true, 1);
    assert!(!game.land((&database, &campaign), &heard, (0, 1), None, false));
}

#[test]
fn a_landing_waiting_keeps_its_companies_as_the_fleets_shift() {
    let (database, campaign, mut game) = setting(["Moon", "Moon"], true, 1);
    let heard = Heard::default();
    assert!(game.land((&database, &campaign), &heard, (0, 1), None, false));
    let rebels = Fleet { owner: Some("Rebel".to_owned()), planet: 0, dest: -1, ..Fleet::default() };
    game.galaxy.fleets.insert(0, rebels);
    let held = game.waiting.as_ref().and_then(|waiting| waiting.records.clone()).unwrap_or_default();
    let places = game.galaxy.held_places(&held);
    assert_eq!(places, [UnitPlace::Fleet { fleet: 1, unit: 0 }, UnitPlace::Fleet { fleet: 1, unit: 1 }]);
    assert!(game.choose((&database, &campaign), &heard, Choice::Resolve));
    assert!(heard.0.borrow().iter().any(|told| matches!(told, Told::Presented { .. })));
}

#[test]
fn only_the_turns_faction_lands_and_not_while_busy() {
    let (database, campaign, mut game) = setting(["Moon", "Moon"], false, 1);
    let heard = Heard::default();
    game.me = Some("Rebel".to_owned());
    assert!(!game.land((&database, &campaign), &heard, (0, 1), None, false));
    game.me = Some("Empire".to_owned());
    game.battle = Some(galaxy::Engagement::default());
    assert!(!game.land((&database, &campaign), &heard, (0, 1), None, false));
    assert_eq!(game.galaxy.planets[1].owner.as_deref(), Some("Rebel"));
}

#[test]
fn a_raid_lands_as_its_faction_or_raids_no_longer() {
    let (database, campaign, mut game) = setting(["Moon", "Moon"], false, 1);
    let heard = Heard::default();
    let ids: Vec<u32> = game.galaxy.fleets[0].units.iter().filter_map(|unit| unit.id).collect();
    game.me = Some("Rebel".to_owned());
    game.raid_landing((&database, &campaign), &heard, &ids, 1);
    assert_eq!(game.galaxy.planets[1].owner.as_deref(), Some("Empire"));
    assert_eq!(game.me.as_deref(), Some("Rebel"));

    let (database, campaign, mut game) = setting(["Moon", "Moon"], false, 1);
    game.over = true;
    game.galaxy.humans = Some(Vec::new());
    for unit in &mut game.galaxy.fleets[0].units {
        unit.raiding = true;
    }
    game.raid_landing((&database, &campaign), &heard, &ids, 1);
    assert!(game.galaxy.fleets[0].units.iter().all(|unit| !unit.raiding));
}
