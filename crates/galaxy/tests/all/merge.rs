//! The turn's tidying of fleets: fleets of one owner in one orbit slot become the first, and empty ones in orbit go.

use galaxy::{Fleet, GalacticUnit, Galaxy, Leg, merge_fleets, sweep_empty_fleets};

#[test]
fn fleets_in_one_slot_merge_into_the_first_and_empty_ones_go() {
    let unit = |id: u32| GalacticUnit { id: Some(id), ..GalacticUnit::default() };
    let fleet = |slot: Option<u32>, units: Vec<GalacticUnit>| Fleet {
        owner: Some("Empire".to_owned()),
        slot,
        units,
        ..Fleet::default()
    };
    let mut galaxy = Galaxy {
        fleets: vec![
            fleet(None, vec![unit(1)]),
            fleet(Some(1), Vec::new()),
            fleet(Some(0), vec![unit(2)]),
            Fleet { leg: Some(Leg::default()), ..fleet(None, vec![unit(3)]) },
        ],
        ..Galaxy::default()
    };
    merge_fleets(&mut galaxy);
    assert_eq!(galaxy.fleets.len(), 3);
    assert_eq!(galaxy.fleets[0].units.iter().map(|unit| unit.id).collect::<Vec<_>>(), [Some(1), Some(2)]);
    sweep_empty_fleets(&mut galaxy);
    assert_eq!(galaxy.fleets.len(), 2);
}
