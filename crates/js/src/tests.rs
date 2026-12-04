use crate::{finite, max, min, parse_big_int, parse_float, parse_int, sort_by, trim, utf8, utf16, windows_1252};

#[test]
fn a_number_is_read_from_the_start_of_its_text_as_parse_float_reads_it() {
    let read = [
        ("12", 12.0),
        ("  -3.5 tons", -3.5),
        ("\u{a0}\t.5", 0.5),
        ("5.", 5.0),
        ("5.e3", 5000.0),
        ("1e", 1.0),
        ("1e+2x", 100.0),
        ("+7", 7.0),
        ("0x10", 0.0),
        ("1,5", 1.0),
        ("-Infinity", f64::NEG_INFINITY),
    ];
    for (text, number) in read {
        assert_eq!(parse_float(text).to_bits(), number.to_bits(), "{text}");
    }
    for text in ["", ".", "-", "e5", "abc", "infinity"] {
        assert!(parse_float(text).is_nan(), "{text}");
    }
    assert_eq!(parse_float("-0").to_bits(), (-0.0_f64).to_bits());
    assert_eq!(finite(parse_float("Infinity")), None);
}

#[test]
fn a_whole_number_is_read_as_parse_int_reads_it() {
    assert_eq!(parse_int(" 42abc"), Some(42));
    assert_eq!(parse_int("-3.9"), Some(-3));
    assert_eq!(parse_int("+0"), Some(0));
    assert_eq!(parse_int("x1"), None);
    assert_eq!(parse_int("99999999999999999999"), Some(i64::MAX));
}

#[test]
fn a_big_int_is_read_where_javascript_reads_one() {
    assert_eq!(parse_big_int(" 4 "), Some(4));
    assert_eq!(parse_big_int(""), Some(0));
    assert_eq!(parse_big_int("-8"), Some(-8));
    assert_eq!(parse_big_int("0x10"), Some(16));
    assert_eq!(parse_big_int("0B101"), Some(5));
    for text in ["1.0", "1e3", "-0x10", "0x", "ten"] {
        assert_eq!(parse_big_int(text), None, "{text}");
    }
}

#[test]
fn bytes_are_read_as_windows_1252() {
    assert_eq!(windows_1252(b"Ackbar\x92s \x80 caf\xe9"), "Ackbar\u{2019}s \u{20ac} caf\u{e9}");
    assert_eq!(windows_1252(b"\x81\x9d"), "\u{81}\u{9d}");
}

#[test]
fn trimming_takes_javascript_s_white_space() {
    assert_eq!(trim("\u{a0}\u{feff} x \u{3000}"), "x");
    assert_eq!(trim("\u{85}x"), "\u{85}x");
}

#[test]
fn utf16_is_read_with_its_mark_dropped_and_broken_halves_replaced() {
    assert_eq!(utf16(&[0xff, 0xfe, b'h', 0, b'i', 0], true), "hi");
    assert_eq!(utf16(&[0, b'h', 0xd8, 0x3d, 0xde, 0x00], false), "h\u{1f600}");
    assert_eq!(utf16(&[0x00, 0xdc, b'x', 0], true), "\u{fffd}x");
    assert_eq!(utf16(&[0x3d, 0xd8, b'x', 0], true), "\u{fffd}x");
    assert_eq!(utf16(&[b'x', 0, 0x3d, 0xd8, 7], true), "x\u{fffd}");
    assert_eq!(utf16(&[b'x', 0, 7], true), "x\u{fffd}");
    assert_eq!(utf16(&[b'a', 0, 0xff, 0xfe], true), "a\u{feff}");
}

#[test]
fn utf8_is_read_with_its_mark_dropped_and_broken_sequences_replaced() {
    assert_eq!(utf8(b"\xef\xbb\xbfcaf\xc3\xa9"), "caf\u{e9}");
    assert_eq!(utf8(b"a\xe2\x82b"), "a\u{fffd}b");
}

#[test]
fn min_and_max_spread_nan_and_order_the_zeros_as_javascript_does() {
    assert!(min(1.0, f64::NAN).is_nan() && max(f64::NAN, 1.0).is_nan());
    assert!(min(0.0, -0.0).is_sign_negative() && min(-0.0, 0.0).is_sign_negative());
    assert!(max(-0.0, 0.0).is_sign_positive() && max(0.0, -0.0).is_sign_positive());
    assert_eq!((min(2.0, -3.0), max(2.0, -3.0)), (-3.0, 2.0));
}

fn sorted(values: &[f64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..values.len()).collect();
    sort_by(&mut order, |&first, &second| values[first] - values[second]);
    order
}

#[test]
fn a_short_list_sorts_as_v8_sorts_it_even_against_nan() {
    assert_eq!(sorted(&[2.0, 1.0, 2.0, 1.0]), [1, 3, 0, 2]);
    assert_eq!(sorted(&[3.0, f64::NAN, 1.0, 2.0, 0.0]), [0, 1, 4, 2, 3]);
    assert_eq!(sorted(&[5.0, 4.0, 3.0, f64::NAN, 1.0, 2.0]), [4, 5, 2, 1, 0, 3]);
    assert_eq!(sorted(&[]), [0; 0]);
}

#[test]
fn a_long_list_sorts_stably() {
    let values: Vec<f64> = (0..100).rev().map(|place| f64::from(place % 7)).collect();
    let mut stable: Vec<usize> = (0..values.len()).collect();
    stable.sort_by(|&first, &second| values[first].total_cmp(&values[second]));
    assert_eq!(sorted(&values), stable);
}
