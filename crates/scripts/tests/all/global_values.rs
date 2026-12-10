//! The campaign's global values, as the reference's `globalvalues.js` lets them cross.

use indexmap::IndexMap;
use scripts::{HostValue, Record, is_plain, plain_global_values, take_battle_global_values};

fn number(number: f64) -> HostValue {
    HostValue::Number(number)
}

/// A value nested in this many lists.
fn nested(depth: usize) -> HostValue {
    (0..depth).fold(number(1.0), |inner, _| HostValue::List(vec![inner]))
}

#[test]
fn numbers_text_booleans_and_lists_and_records_of_them_cross_eight_deep() {
    assert!(is_plain(&number(f64::NAN)) && is_plain(&HostValue::text("")) && is_plain(&HostValue::Boolean(false)));
    assert!(is_plain(&nested(8)) && !is_plain(&nested(9)));
    assert!(!is_plain(&HostValue::Nil) && !is_plain(&HostValue::List(vec![number(1.0), HostValue::Nil])));
    let record: Record = [("a", HostValue::Nil)].into_iter().collect();
    assert!(!is_plain(&HostValue::Record(record)));
}

#[test]
fn the_values_that_cross_keep_their_names_in_javascript_s_order() {
    let values: IndexMap<Vec<u8>, HostValue> = [
        (b"Katanas".to_vec(), number(12.0)),
        (b"2".to_vec(), HostValue::text("second")),
        (b"Gone".to_vec(), HostValue::Nil),
        (b"1".to_vec(), HostValue::Boolean(true)),
    ]
    .into_iter()
    .collect();
    let crossed = plain_global_values(&values);
    let names: Vec<&[u8]> = crossed.entries().iter().map(|(name, _)| *name).collect();
    assert_eq!(names, [b"1".as_slice(), b"2", b"Katanas"]);
}

#[test]
fn a_battle_s_values_join_the_galaxy_s_in_their_places_or_after() {
    let mut story: IndexMap<Vec<u8>, HostValue> =
        [(b"a".to_vec(), number(1.0)), (b"b".to_vec(), number(2.0))].into_iter().collect();
    let battle: Record = [("c", number(3.0)), ("a", number(9.0)), ("b", HostValue::Nil)].into_iter().collect();
    take_battle_global_values(&mut story, &battle);
    let taken: Vec<(&[u8], &HostValue)> = story.iter().map(|(name, value)| (name.as_slice(), value)).collect();
    assert_eq!(taken, [(b"a".as_slice(), &number(9.0)), (b"b", &number(2.0)), (b"c", &number(3.0))]);
}
