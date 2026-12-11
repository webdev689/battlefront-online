//! Players' orders as the room runs them: each run as its seat's faction, refused for another's fleet or a unit that
//! is gone, the drop between fleets making a lone unit lead, markers, sales and the host's pop caps.

use std::cell::RefCell;
use std::collections::BTreeMap;

use galaxy::{
    Answer, BattlePath, Fleet, FleetRef, GalacticUnit, Galaxy, Game, Link, Order, Planet, Player, RecordRef, Seat,
    Setup, Side, SideKind, Told, TurnHooks, stamp_ids,
};
use game::UnitNames;
use xml::{CampaignData, Database};

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    ("Data/XML/GameConstants.xml", "<GameConstants/>"),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Empire\"><Enemies>Rebel</Enemies></Faction><Faction Name=\"Rebel\"><Enemies>Empire</Enemies><Basic_AI>Rebel_AI</Basic_AI></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><SpaceUnit Name=\"Main\"/><SpaceUnit Name=\"Cruiser\"><Build_Cost_Credits>300</Build_Cost_Credits></SpaceUnit><Planet Name=\"Moon\"/></Units>",
    ),
];

#[derive(Default)]
pub(super) struct Heard(pub RefCell<Vec<Told>>);

impl TurnHooks for Heard {
    fn told(&self, told: Told) {
        self.0.borrow_mut().push(told);
    }
}

/// Two planets, the Empire's and the Rebels', and at the first two Empire fleets of two cruisers each, in slots 0 and
/// 1; the Empire seated first, the Rebels second.
pub(super) fn setting() -> (Database, CampaignData, Game) {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let read = |path: &str| files.get(path).map(|text| text.as_bytes().to_vec());
    let (database, campaign) = (Database::load(&read).unwrap(), CampaignData::load(&read));
    let cruiser = GalacticUnit { kind: database.object_type("Cruiser").unwrap().place(), ..GalacticUnit::default() };
    let moon = database.object_type("Moon").unwrap().place();
    let planet =
        |index: usize, owner: &str| Planet { index, kind: moon, owner: Some(owner.to_owned()), ..Planet::default() };
    let fleet = |slot: u32| Fleet {
        owner: Some("Empire".to_owned()),
        units: vec![cruiser.clone(), cruiser.clone()],
        dest: -1,
        slot: Some(slot),
        ..Fleet::default()
    };
    let player = |faction: &str| Player { faction: faction.to_owned(), ..Player::default() };
    let mut galaxy = Galaxy {
        planets: vec![planet(0, "Empire"), planet(1, "Rebel")],
        links: vec![vec![Link { to: 1, route: None, cost: 20.0 }], vec![Link { to: 0, route: None, cost: 20.0 }]],
        fleets: vec![fleet(0), fleet(1)],
        players: vec![player("Empire"), player("Rebel")],
        active: "Empire".to_owned(),
        ..Galaxy::default()
    };
    stamp_ids(&mut galaxy);
    let seat = |faction: &str| Seat { faction: faction.to_owned(), human: true, left: false };
    let setup = Setup {
        seats: vec![seat("Empire"), seat("Rebel")],
        single_player_campaign: false,
        net: true,
        lone_human: BattlePath::Prompt,
        auto_resolve: None,
        auto_resolve_option: false,
    };
    let main = database.object_type("Main").unwrap();
    let game = Game::new(galaxy, &database, &main, setup, UnitNames::default());
    (database, campaign, game)
}

fn transfer(fleet: FleetRef, records: Option<Vec<RecordRef>>) -> Order {
    Order::Transfer { fleet: Some(fleet), slot: Some(2), records, target: None }
}

#[test]
fn an_order_for_another_factions_fleet_does_nothing() {
    let (database, campaign, mut game) = setting();
    let heard = Heard::default();
    let answer = game.execute((&database, &campaign), &heard, 1, transfer(FleetRef::Index(0), None));
    assert_eq!(answer, Answer::Nothing);
    assert_eq!(game.galaxy.fleets.len(), 2);
}

#[test]
fn units_move_to_a_slot_of_their_own() {
    let (database, campaign, mut game) = setting();
    let heard = Heard::default();
    let one = Some(vec![RecordRef::Fleet(0, 1)]);
    game.execute((&database, &campaign), &heard, 0, transfer(FleetRef::Index(0), one));
    let sizes: Vec<(Option<u32>, usize)> =
        game.galaxy.fleets.iter().map(|fleet| (fleet.slot, fleet.units.len())).collect();
    assert_eq!(sizes, [(Some(0), 1), (Some(1), 2), (Some(2), 1)]);
}

#[test]
fn an_order_naming_a_unit_that_is_gone_is_dropped() {
    let (database, campaign, mut game) = setting();
    let heard = Heard::default();
    let gone = Some(vec![RecordRef::Fleet(0, 1), RecordRef::Id(999)]);
    game.execute((&database, &campaign), &heard, 0, transfer(FleetRef::Index(0), gone));
    assert_eq!(game.galaxy.fleets.len(), 2);
}

#[test]
fn a_lone_unit_dropped_into_the_pathfinders_cell_leads_its_fleet() {
    let (database, campaign, mut game) = setting();
    let heard = Heard::default();
    let side = |fleet: i64, records: Option<Vec<RecordRef>>, pathfinder: bool| Side {
        kind: SideKind::Fleet,
        planet: 0,
        fleet: Some(FleetRef::Index(fleet)),
        records,
        slot: Some(1),
        pathfinder,
    };
    let order = Order::Drop {
        source: Some(side(0, Some(vec![RecordRef::Fleet(0, 0)]), false)),
        target: Some(side(1, None, true)),
    };
    game.execute((&database, &campaign), &heard, 0, order);
    let leads: Vec<Vec<bool>> =
        game.galaxy.fleets.iter().map(|fleet| fleet.units.iter().map(|unit| unit.pathfinder).collect()).collect();
    assert_eq!(leads, [vec![false], vec![false, false, true]]);
}

#[test]
fn a_marker_is_set_only_on_the_senders_own_planet() {
    let (database, campaign, mut game) = setting();
    let heard = Heard::default();
    game.galaxy.planets[0].garrison.push(GalacticUnit {
        kind: 0,
        owner: Some("Empire".to_owned()),
        ..GalacticUnit::default()
    });
    let marker = |planet: i64| Order::Marker { record: Some(RecordRef::Garrison(0, 0)), planet: Some(planet), id: 4 };
    assert_eq!(game.execute((&database, &campaign), &heard, 0, marker(1)), Answer::Nothing);
    assert_eq!(game.execute((&database, &campaign), &heard, 0, marker(0)), Answer::Done);
    assert_eq!(game.galaxy.planets[0].garrison[0].marker_id, Some(4));
}

#[test]
fn a_unit_sold_pays_and_tells_the_story() {
    let (database, campaign, mut game) = setting();
    let heard = Heard::default();
    let answer = game.execute((&database, &campaign), &heard, 0, Order::Sell { record: Some(RecordRef::Fleet(0, 0)) });
    assert_eq!(answer, Answer::Done);
    assert_eq!(game.galaxy.players[0].credits, 150.0);
    assert!(heard.0.borrow().iter().any(|told| matches!(told, Told::Sold(_))));
}

#[test]
fn only_the_hosts_pop_caps_count_among_humans() {
    let (database, campaign, mut game) = setting();
    let heard = Heard::default();
    game.host = Some(0);
    let caps = || Order::PopCaps { land: Some(40.0), space: None };
    assert_eq!(game.execute((&database, &campaign), &heard, 1, caps()), Answer::Nothing);
    assert_eq!(game.execute((&database, &campaign), &heard, 0, caps()), Answer::Done);
    assert_eq!(game.galaxy.land_pop_cap, 40.0);
}
