#![cfg(test)]
use js::{
    finite, hypot, is_array_index, max, min, number, number_text, parse_big_int, parse_float, parse_int, sort_by,
    to_int32, trim, utf8, utf16, windows_1252,
};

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
fn a_whole_text_is_read_as_one_number_as_number_reads_it() {
    let read = [
        ("", 0.0),
        (" \n\t ", 0.0),
        ("  -3.5  ", -3.5),
        ("+7", 7.0),
        ("-0", -0.0),
        (".5", 0.5),
        ("5.", 5.0),
        ("5.e3", 5000.0),
        ("\u{a0}12\u{feff}", 12.0),
        ("0x10", 16.0),
        ("0X1f", 31.0),
        ("0o17", 15.0),
        ("0b101", 5.0),
        ("-Infinity", f64::NEG_INFINITY),
        ("+Infinity", f64::INFINITY),
        ("1e400", f64::INFINITY),
        ("1e-400", 0.0),
    ];
    for (text, size) in read {
        assert_eq!(number(text).to_bits(), size.to_bits(), "{text:?}");
    }
    let not_numbers =
        ["1e", "1e+", "1e+2x", "-0x10", "0x", "0b2", "00x1", "1_000", "infinity", "Infinityx", "+-1", "-"];
    for text in not_numbers.into_iter().chain([".", "e5", "1,5", "\u{200b}12"]) {
        assert!(number(text).is_nan(), "{text:?}");
    }
}

#[test]
fn a_number_past_a_double_s_bits_is_rounded_halves_to_even_in_every_radix() {
    let read: [(&str, f64); 6] = [
        ("9007199254740993", 9_007_199_254_740_992.0),
        ("0x20000000000001", 9_007_199_254_740_992.0),
        ("0x20000000000003", 9_007_199_254_740_996.0),
        ("0x20000000000001000000001", 6.189_700_196_426_903e26),
        ("0x1fffffffffffff8", 144_115_188_075_855_870.0),
        ("0b111111111111111111111111111111111111111111111111111111", 18_014_398_509_481_984.0),
    ];
    for (text, size) in read {
        assert_eq!(number(text).to_bits(), size.to_bits(), "{text}");
    }
    assert_eq!(number(&format!("0x{}", "f".repeat(256))), f64::INFINITY);
}

#[test]
fn a_whole_number_is_read_as_parse_int_reads_it() {
    assert_eq!(parse_int(" 42abc"), 42.0);
    assert_eq!(parse_int("-3.9"), -3.0);
    assert_eq!(parse_int("+0").to_bits(), 0.0_f64.to_bits());
    assert_eq!(parse_int("-00").to_bits(), (-0.0_f64).to_bits());
    assert!(parse_int("x1").is_nan() && parse_int("-").is_nan() && parse_int("").is_nan());
    assert_eq!(parse_int("99999999999999999999"), 1e20);
    assert_eq!(parse_int("9007199254740993"), 9_007_199_254_740_992.0);
    assert_eq!(parse_int(&"9".repeat(309)), f64::INFINITY);
}

#[test]
fn a_number_is_taken_to_32_bits_as_bitwise_operators_take_it() {
    assert_eq!(
        [to_int32(3.9), to_int32(-3.9), to_int32(2_147_483_648.0), to_int32(4_294_967_297.0)],
        [3, -3, i32::MIN, 1]
    );
    assert_eq!([to_int32(f64::NAN), to_int32(f64::INFINITY), to_int32(-0.0), to_int32(1e21)], [0, 0, 0, -559_939_584]);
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

#[test]
fn round_takes_halves_up_and_keeps_negative_zero_as_javascript_does() {
    let rounded = |value: f64| format!("{:?}", js::round(value));
    assert_eq!(rounded(2.5), "3.0");
    assert_eq!(rounded(-2.5), "-2.0");
    assert_eq!(rounded(-0.6), "-1.0");
    assert_eq!(rounded(-0.5), "-0.0");
    assert_eq!(rounded(-0.3), "-0.0");
    assert_eq!(rounded(0.49999999999999994), "0.0");
    assert_eq!(rounded(4503599627370495.5), "4503599627370496.0");
    assert_eq!(rounded(-4503599627370495.5), "-4503599627370495.0");
    assert_eq!(rounded(f64::NAN), "NaN");
    assert_eq!(rounded(f64::NEG_INFINITY), "-inf");
}

/// Each as node gives it: V8's own sum, whose last bit C's `hypot` gives otherwise for these two.
#[test]
fn hypot_is_worked_out_as_v8_works_it_out() {
    assert_eq!(hypot(&[0.1, 0.2]), 0.223_606_797_749_979);
    assert_eq!(hypot(&[0.1, 0.8]), 0.806_225_774_829_854_9);
    assert_eq!(hypot(&[3.0, 4.0]), 5.0);
    assert_eq!(hypot(&[]), 0.0);
    assert!(hypot(&[-0.0]).is_sign_positive());
    assert_eq!(hypot(&[f64::NAN, f64::NEG_INFINITY]), f64::INFINITY);
    assert!(hypot(&[f64::NAN, 1.0]).is_nan());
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

#[test]
fn a_long_list_sorts_as_v8_sorts_it_against_nan() {
    let values: Vec<f64> =
        (0..64).map(|place| if place * 13 % 23 == 0 { f64::NAN } else { f64::from(place * 37 % 101) }).collect();
    let v8 = [
        0, 41, 11, 52, 22, 63, 33, 3, 44, 14, 55, 25, 36, 6, 47, 17, 58, 28, 39, 9, 50, 20, 61, 31, 1, 42, 12, 53, 34,
        4, 45, 15, 56, 26, 37, 7, 48, 18, 59, 29, 40, 10, 51, 21, 62, 32, 2, 43, 13, 24, 35, 5, 16, 27, 38, 8, 19, 23,
        46, 54, 57, 49, 60, 30,
    ];
    assert_eq!(sorted(&values), v8);
}

/// A comparison that is no order at all, answering by a hash of the pair, so that every gallop and merge V8 makes
/// shows in where the items end.
#[test]
fn a_comparison_that_is_no_order_merges_and_gallops_as_v8_does() {
    let pair = |first: &u32, second: &u32| {
        let mut hash = first.wrapping_mul(0x9e37_79b1) ^ second.wrapping_add(0x7f4a_7c15).wrapping_mul(0x85eb_ca6b);
        hash ^= hash >> 13;
        hash = hash.wrapping_mul(0xc2b2_ae35);
        hash ^= hash >> 16;
        f64::from(hash % 3) - 1.0
    };
    let mut items: Vec<u32> = (0..300).collect();
    sort_by(&mut items, pair);
    let v8 = [
        152, 45, 2, 5, 8, 0, 7, 38, 10, 33, 39, 53, 34, 40, 12, 36, 72, 42, 16, 55, 26, 13, 18, 48, 23, 1, 25, 4, 41,
        49, 43, 9, 3, 66, 24, 37, 47, 14, 15, 11, 6, 17, 19, 20, 21, 22, 28, 27, 76, 29, 31, 35, 30, 69, 64, 52, 73,
        44, 57, 58, 46, 60, 74, 50, 56, 75, 70, 67, 61, 51, 54, 59, 71, 63, 62, 65, 78, 95, 100, 86, 68, 96, 77, 112,
        32, 83, 90, 85, 97, 88, 115, 128, 117, 102, 110, 98, 107, 113, 79, 118, 80, 89, 84, 114, 108, 130, 81, 147, 91,
        125, 153, 132, 154, 116, 167, 103, 155, 243, 229, 156, 232, 236, 182, 200, 228, 190, 187, 178, 230, 197, 168,
        157, 245, 158, 231, 159, 192, 209, 237, 160, 202, 203, 161, 226, 177, 191, 162, 211, 169, 171, 173, 206, 214,
        235, 163, 244, 174, 204, 208, 246, 201, 252, 164, 234, 166, 165, 240, 233, 199, 179, 170, 242, 185, 253, 172,
        256, 175, 251, 131, 137, 193, 180, 183, 176, 247, 184, 194, 238, 224, 94, 210, 195, 181, 239, 186, 188, 198,
        120, 129, 92, 223, 207, 99, 218, 220, 87, 82, 196, 216, 133, 205, 105, 241, 93, 254, 101, 123, 213, 121, 249,
        219, 212, 146, 221, 217, 104, 151, 248, 134, 106, 250, 258, 222, 135, 255, 189, 259, 145, 227, 257, 111, 119,
        139, 262, 140, 215, 263, 122, 124, 264, 260, 265, 261, 149, 272, 271, 269, 290, 273, 276, 150, 270, 297, 283,
        267, 278, 280, 126, 266, 274, 293, 127, 136, 268, 138, 144, 277, 141, 285, 288, 275, 279, 142, 281, 299, 294,
        295, 284, 291, 289, 143, 292, 282, 286, 298, 109, 296, 287, 225, 148,
    ];
    assert_eq!(items, v8);
}

#[test]
fn numbers_are_written_as_string_writes_them() {
    let written =
        [1.0, 1.5, -0.0, 1e21, 1e20, 123_456_789_012_345_680_000.0, 1e-6, 1e-7, 0.1, 5e-324, f64::MAX, -2.5e-10]
            .map(number_text);
    let expected = [
        "1",
        "1.5",
        "0",
        "1e+21",
        "100000000000000000000",
        "123456789012345680000",
        "0.000001",
        "1e-7",
        "0.1",
        "5e-324",
        "1.7976931348623157e+308",
        "-2.5e-10",
    ];
    assert_eq!(written, expected);
    assert_eq!([number_text(f64::NAN), number_text(f64::NEG_INFINITY)], ["NaN", "-Infinity"]);
}

#[test]
fn array_indices_are_whole_numbers_written_plainly_below_2_to_the_32_less_1() {
    assert!(is_array_index(b"0") && is_array_index(b"7") && is_array_index(b"4294967294"));
    assert!(!is_array_index(b"4294967295") && !is_array_index(b"01") && !is_array_index(b"-1"));
    assert!(
        !is_array_index(b"1.5") && !is_array_index(b"") && !is_array_index(b"1e3") && !is_array_index(b"99999999999")
    );
}
