//! The panel's picks, the story's orders, the dialogs a game of humans waits on, and the computer taking over a side:
//! a pick only from an offer made the sender's hero there, at its price.

use std::cell::RefCell;

use galaxy::{Answer, Game, MarketItem, MarketRow, Order, PanelPick, PanelRows, RecordRef, Told, TurnHooks, UnitPlace};

use super::orders::{Heard, setting};

#[derive(Default)]
struct Story {
    heard: RefCell<Vec<String>>,
}

impl TurnHooks for Story {
    fn told(&self, _told: Told) {}

    fn story(&self) -> bool {
        true
    }

    fn signal(&self, _game: &mut Game, seat: Option<usize>, signal: &str, value: &str) {
        self.heard.borrow_mut().push(format!("{signal} {value} {seat:?}"));
    }

    fn story_generic(&self, _game: &mut Game, event: &str) {
        self.heard.borrow_mut().push(event.to_owned());
    }
}

/// The Empire's first cruiser offered the black market's one item at 100 credits at planet 0, and the Empire 1000.
fn market(game: &mut Game) {
    game.galaxy.players[0].credits = 1000.0;
    let rows = PanelRows::Market {
        items: vec![MarketItem { name: "Item_A".to_owned(), ..MarketItem::default() }],
        rows: vec![MarketRow { item: 0, price: 100.0, bought: false }],
        respawn: 0.0,
    };
    assert!(game.offer_panel(UnitPlace::Fleet { fleet: 0, unit: 0 }, 0, Some("Empire"), rows));
}

fn buy(item: &str) -> Order {
    let pick = PanelPick::Market { item: item.to_owned() };
    Order::Panel { record: Some(RecordRef::Fleet(0, 0)), planet: Some(0), pick }
}

#[test]
fn a_hero_buys_what_its_panel_offered_once() {
    let (database, campaign, mut game) = setting();
    market(&mut game);
    let story = Story::default();
    assert_eq!(game.execute((&database, &campaign), &story, 0, buy("item_a")), Answer::Done);
    assert_eq!(game.galaxy.players[0].credits, 900.0);
    assert_eq!(game.galaxy.players[0].black_market, ["Item_A"]);
    assert_eq!(*story.heard.borrow(), ["STORY_BUY_BLACK_MARKET Item_A None"]);
    assert_eq!(game.execute((&database, &campaign), &story, 0, buy("Item_A")), Answer::Nothing);
}

#[test]
fn a_pick_another_side_sends_or_the_panel_never_offered_does_nothing() {
    let (database, campaign, mut game) = setting();
    market(&mut game);
    let heard = Heard::default();
    assert_eq!(game.execute((&database, &campaign), &heard, 1, buy("Item_A")), Answer::Nothing);
    assert_eq!(game.execute((&database, &campaign), &heard, 0, buy("Item_B")), Answer::Nothing);
    let hack = Order::Panel { record: Some(RecordRef::Fleet(0, 0)), planet: Some(0), pick: PanelPick::Hack };
    assert_eq!(game.execute((&database, &campaign), &heard, 0, hack), Answer::Nothing);
    assert_eq!(game.galaxy.players[0].credits, 1000.0);
    assert_eq!(game.panels.iter().count(), 1);
}

#[test]
fn a_planet_selected_is_named_by_the_low_32_bits_of_its_place() {
    let (database, campaign, mut game) = setting();
    game.galaxy.planets[1].name = "Moon".to_owned();
    let story = Story::default();
    let select = Order::Select { planet: Some((1 << 32) + 1) };
    game.execute((&database, &campaign), &story, 0, select);
    game.execute((&database, &campaign), &story, 0, Order::Select { planet: Some(-1) });
    assert_eq!(*story.heard.borrow(), ["STORY_SELECT_PLANET Moon Some(0)"]);
}

#[test]
fn a_dialog_holds_the_galaxy_until_its_readers_have_read_it() {
    let (database, campaign, mut game) = setting();
    let story = Story::default();
    game.hold_for_dialog(1, Some("empire"));
    game.hold_for_dialog(0, Some("Empire"));
    assert!(game.held());
    game.execute((&database, &campaign), &story, 1, Order::Dialog { id: Some(1) });
    assert!(game.held());
    game.execute((&database, &campaign), &story, 0, Order::Dialog { id: Some(1) });
    assert!(!game.held());
    assert_eq!(*story.heard.borrow(), ["close_story_dialog"]);
}

#[test]
fn the_computer_takes_over_a_side_its_last_human_leaves() {
    let (database, _, mut game) = setting();
    game.galaxy.humans = Some(vec!["EMPIRE".to_owned(), "REBEL".to_owned()]);
    let story = Story::default();
    game.hold_for_dialog(2, Some("Rebel"));
    assert!(game.take_over(&database, &story, 1));
    assert!(game.setup.seats[1].left);
    assert_eq!(game.galaxy.humans, Some(vec!["EMPIRE".to_owned()]));
    assert_eq!(game.galaxy.players[1].ai.as_deref(), Some("Rebel_AI"));
    assert!(!game.held());
    assert!(!game.take_over(&database, &story, 0));
}
