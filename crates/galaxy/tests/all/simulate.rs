//! The galaxy's step: a fleet arriving told, and landing on its own planet where it was sent, a raid landing as it arrives, abilities
//! waiting for an arrival dropped, an auto-resolved outcome keeping the game busy until presented, and the room's step.

use std::cell::RefCell;
use std::collections::BTreeMap;

use galaxy::{
    BattlePath, Engagement, Fleet, GalacticUnit, Galaxy, Game, Leg, Link, Planet, Player, Seat, Setup, Told, TurnHooks,
};
use game::UnitNames;
use xml::{CampaignData, Database};

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    (
        "Data/XML/GameConstants.xml",
        "<GameConstants><Raid_Force_Limited_Object_Category_Mask>Infantry</Raid_Force_Limited_Object_Category_Mask><Raid_Force_Max_Limited_Objects>3</Raid_Force_Max_Limited_Objects></GameConstants>",
    ),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Empire\"><Enemies>Rebel</Enemies></Faction><Faction Name=\"Rebel\"><Enemies>Empire</Enemies></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><SpaceUnit Name=\"Main\"/><GroundCompany Name=\"Troopers\"><Behavior>DUMMY_GROUND_COMPANY</Behavior><CategoryMask>Infantry</CategoryMask><Company_Transport_Unit>Transport</Company_Transport_Unit></GroundCompany><SpaceUnit Name=\"Transport\"/><Planet Name=\"Moon\"><Land_Tactical_Map>moon.ted</Land_Tactical_Map></Planet></Units>",
    ),
];

#[derive(Default)]
struct Heard(RefCell<Vec<Told>>);

impl TurnHooks for Heard {
    fn told(&self, told: Told) {
        self.0.borrow_mut().push(told);
    }
}

/// The Empire's planet and the Rebels', nobody defending either, and an Empire fleet of a transport carrying troopers
/// jumping from the first to the second, its unit waiting to use an ability there.
fn setting(sent: impl FnOnce(&mut Fleet)) -> (Database, CampaignData, Game) {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let read = |path: &str| files.get(path).map(|text| text.as_bytes().to_vec());
    let (database, campaign) = (Database::load(&read).unwrap(), CampaignData::load(&read));
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let planet = |index: usize, owner: &str| Planet {
        index,
        kind: kind("Moon"),
        owner: Some(owner.to_owned()),
        ..Planet::default()
    };
    let transport = GalacticUnit {
        kind: kind("Transport"),
        carries: Some(kind("Troopers")),
        pending_ability: Some(1),
        ..GalacticUnit::default()
    };
    let leg = Leg { a: 0, b: 1, to: [1.0, 0.0, 0.0], dir: [1.0, 0.0, 0.0], speed: 1.0, t: Some(0.0), ..Leg::default() };
    let mut fleet = Fleet {
        owner: Some("Empire".to_owned()),
        planet: -1,
        units: vec![transport],
        dest: 1,
        leg: Some(leg),
        ..Fleet::default()
    };
    sent(&mut fleet);
    let player = |faction: &str| Player { faction: faction.to_owned(), ..Player::default() };
    let galaxy = Galaxy {
        planets: vec![planet(0, "Empire"), planet(1, "Rebel")],
        links: vec![vec![Link { to: 1, route: None, cost: 20.0 }], vec![Link { to: 0, route: None, cost: 20.0 }]],
        fleets: vec![fleet],
        players: vec![player("Empire"), player("Rebel")],
        active: "Empire".to_owned(),
        humans: Some(vec!["EMPIRE".to_owned()]),
        ..Galaxy::default()
    };
    let seat = |faction: &str, human: bool| Seat { faction: faction.to_owned(), human, left: false };
    let setup = Setup {
        seats: vec![seat("Empire", true), seat("Rebel", false)],
        single_player_campaign: false,
        net: false,
        lone_human: BattlePath::Prompt,
        auto_resolve: None,
        auto_resolve_option: false,
    };
    let main = database.object_type("Main").unwrap();
    let mut game = Game::new(galaxy, &database, &main, setup, UnitNames::default());
    game.battles.dirty.clear();
    (database, campaign, game)
}

#[test]
fn a_fleet_arriving_is_told_and_its_abilities_wait_no_longer() {
    let (database, campaign, mut game) = setting(|_| {});
    let heard = Heard::default();
    game.simulate((&database, &campaign), &heard, 1.0);
    assert_eq!(game.galaxy.fleets[0].planet, 1);
    assert_eq!(game.galaxy.fleets[0].units[0].pending_ability, None);
    let entered = heard.0.borrow().iter().any(|told| matches!(told, Told::Entered { planet: 1, raid: None, .. }));
    assert!(entered);
    assert!(game.galaxy.fleets.iter().all(|fleet| fleet.id.is_some()));
}

#[test]
fn a_fleet_sent_to_land_on_its_own_planet_lands_as_it_arrives() {
    let (database, campaign, mut game) = setting(|fleet| fleet.land_on = Some(1));
    game.galaxy.planets[1].owner = Some("Empire".to_owned());
    let heard = Heard::default();
    game.simulate((&database, &campaign), &heard, 1.0);
    assert_eq!(game.galaxy.planets[1].garrison.len(), 1);
    assert!(game.galaxy.fleets.is_empty());
}

#[test]
fn a_raid_lands_as_it_arrives() {
    let (database, campaign, mut game) = setting(|fleet| fleet.raid = Some(1));
    let heard = Heard::default();
    game.simulate((&database, &campaign), &heard, 1.0);
    let raided = heard.0.borrow().iter().any(|told| matches!(told, Told::Entered { planet: 1, raid: Some(1), .. }));
    assert!(raided);
    assert_eq!(game.galaxy.planets[1].owner.as_deref(), Some("Empire"));
}

#[test]
fn an_outcome_keeps_the_game_busy_until_presented() {
    let (_, _, mut game) = setting(|_| {});
    game.presenting = true;
    game.pause.pause(true);
    assert!(game.busy());
    game.presented();
    assert!(!game.busy());
    assert!(!game.pause.paused);
    game.battle = Some(Engagement::default());
    assert!(game.busy());
}

#[test]
fn the_rooms_step_flies_fleets_unless_the_story_holds_the_galaxy() {
    let (database, campaign, mut game) = setting(|_| {});
    game.holds = 1;
    game.step((&database, &campaign), &Heard::default(), 1.0);
    assert_eq!(game.galaxy.fleets[0].planet, -1);
    game.holds = 0;
    game.step((&database, &campaign), &Heard::default(), 1.0);
    assert_eq!(game.galaxy.fleets[0].planet, 1);
}

#[test]
fn the_rooms_step_presents_an_outcome_but_steps_no_paused_game_of_humans() {
    let (database, campaign, mut game) = setting(|_| {});
    game.presenting = true;
    game.pause.pause(true);
    game.step((&database, &campaign), &Heard::default(), 1.0);
    assert!(!game.busy() && !game.pause.paused);
    assert_eq!(game.galaxy.fleets[0].planet, -1);
    game.setup.net = true;
    game.presenting = true;
    game.pause.pause(true);
    game.step((&database, &campaign), &Heard::default(), 1.0);
    assert!(game.presenting);
}
