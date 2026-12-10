//! The stream and the deal, against values the reference gives.

#![cfg(test)]

use game::{DealState, ListState, Named, Random, UnitNames, roman_numeral};

#[test]
fn a_seeded_stream_draws_as_the_reference_draws() {
    let mut random = Random::seeded(0);
    let drawn = [random.draw(), random.draw(), random.draw()];
    assert_eq!(drawn, [0.011_128_023_499_622_941, 0.571_429_402_334_615_6, 0.909_170_027_589_425_4]);
    assert_eq!((random.state(), random.draws()), ([3_643_351_505, 2_270_031_684, 2_907_433_390, 18], 3));
    assert_eq!(Random::seeded(u32::MAX).draw(), 0.159_071_117_406_710_98);
}

#[test]
fn a_state_set_goes_on_from_there_keeping_the_count_and_seed() {
    let mut random = Random::seeded(u32::MAX);
    random.draw();
    random.set_state([1, 2, 3, 4]);
    assert_eq!(random.draw(), 1.629_814_505_577_087_4e-9);
    assert_eq!((random.state(), random.draws(), random.seed()), ([2, 27, 6_291_463, 5], 2, u32::MAX));
}

/// Two types sharing a file named two ways, a third with a file of one name, and a type without a file.
fn fleet() -> UnitNames {
    let tuples = [
        vec!["Corvette", "Data\\ShipNames\\Ships.txt", "Frigate", "data/shipnames/ships.TXT"],
        vec!["Tie", "Fighters.txt", "Odd"],
    ];
    UnitNames::new(&tuples, |file| {
        let names: &[&str] = match file {
            "Data/ShipNames/Ships.txt" => &["Acclamator", "Brilliant", "Courage", "Dauntless"],
            "Fighters.txt" => &["Red"],
            _ => &[],
        };
        names.iter().map(|&name| name.into()).collect()
    })
}

#[test]
fn names_are_dealt_from_shuffled_shared_lists_with_numerals_once_they_run_out() {
    let mut names = fleet();
    names.start(7);
    let random = Random::seeded(0);
    let dealt: Vec<Option<String>> = ["Corvette", "FRIGATE", "Corvette", "Tie", "Corvette", "Tie", "Frigate", "Odd"]
        .iter()
        .map(|type_name| names.name_for(type_name, &random))
        .collect();
    let expected = ["Dauntless", "Acclamator", "Brilliant", "Red", "Courage", "Red I", "Dauntless I"];
    assert_eq!(dealt[..7], expected.map(|name| Some(name.into())));
    assert_eq!(dealt[7], None);
    let lists = vec![
        ListState { file: "DATA/SHIPNAMES/SHIPS.TXT".into(), next: 1, round: 1 },
        ListState { file: "FIGHTERS.TXT".into(), next: 0, round: 2 },
    ];
    assert_eq!(names.state(), Some(DealState { seed: 7, lists }));
}

#[test]
fn a_deal_starts_with_the_room_s_seed_and_a_restored_one_goes_on() {
    let mut names = fleet();
    assert_eq!(names.state(), None);
    let mut started = fleet();
    started.start(42);
    let random = Random::seeded(42);
    assert_eq!(names.name_for("Corvette", &random), started.name_for("Corvette", &random));
    let mut restored = fleet();
    restored.restore(&names.state().unwrap());
    assert_eq!(restored.name_for("Frigate", &random), names.name_for("Frigate", &random));
    // A place past the list's end is held at its last name.
    let past = ListState { file: "DATA/SHIPNAMES/SHIPS.TXT".into(), next: 99, round: -3 };
    restored.restore(&DealState { seed: 7, lists: vec![past] });
    assert_eq!(restored.name_for("Corvette", &random).as_deref(), Some("Courage"));
}

#[test]
fn a_name_taken_from_a_record_gives_the_dealt_names_back_newest_first() {
    let mut names = fleet();
    names.start(7);
    let random = Random::seeded(0);
    for type_name in ["Corvette", "Frigate", "Corvette", "Tie", "Corvette", "Tie"] {
        names.name_for(type_name, &random);
    }
    let courage = Named { type_name: Some("Frigate".into()), name: Some("Courage".into()) };
    let dauntless = names.name_for("Corvette", &random);
    let mut parts = [Named { type_name: Some("Corvette".into()), name: dauntless }, courage];
    names.take_name(&mut parts, "Kept");
    assert!(parts.iter().all(|part| part.name.as_deref() == Some("Kept")));
    assert_eq!(names.name_for("Corvette", &random).as_deref(), Some("Courage"));
}

#[test]
fn roman_numerals_stop_at_30_letters() {
    assert_eq!(roman_numeral(1994), "MCMXCIV");
    assert_eq!(roman_numeral(4000), "MMMM");
    assert_eq!(roman_numeral(30_000).len(), 30);
}
