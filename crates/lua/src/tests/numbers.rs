//! Numbers read from strings and written as strings, each as Lua 5.0 gives it, its C library's answers as glibc
//! gives them unless it says otherwise.

use crate::{number_to_string, string_to_number};

#[test]
fn a_string_is_a_number_as_strtod_reads_one_with_spaces_around() {
    let read = |text: &[u8]| string_to_number(text);
    assert_eq!(read(b" 12.5e2 "), Some(1250.0));
    assert_eq!(read(b"\t-3\n"), Some(-3.0));
    assert_eq!(read(b"+.5"), Some(0.5));
    assert_eq!(read(b"5."), Some(5.0));
    assert_eq!(read(b"1e400"), Some(f64::INFINITY));
    for text in [&b""[..], b" ", b".", b"-", b"1e", b"1 2", b"x1", b"1x"] {
        assert_eq!(read(text), None, "{text:?}");
    }
}

/// As on the game's 32-bit Windows, whose `strtod` read none of these, where glibc's reads them all.
#[test]
fn a_string_in_hexadecimal_or_naming_infinity_is_no_number() {
    for text in [&b"0x10"[..], b"0X1p4", b"inf", b"-infinity", b"nan"] {
        assert_eq!(string_to_number(text), None, "{text:?}");
    }
}

#[test]
fn a_string_ends_at_its_first_zero_byte() {
    assert_eq!(string_to_number(b"1\0junk"), Some(1.0));
    assert_eq!(string_to_number(b"\x001"), None);
}

#[test]
fn a_number_is_written_as_printf_writes_it_with_14_digits() {
    let cases = [
        (7.0, "7"),
        (-1.5, "-1.5"),
        (0.1, "0.1"),
        (99_999_999_999_999.0, "99999999999999"),
        (1e15, "1e+15"),
        (123_456_789_012_345_680.0, "1.2345678901235e+17"),
        (0.0001, "0.0001"),
        (1e-5, "1e-05"),
        (1e100, "1e+100"),
        (2.5e-310, "2.5e-310"),
        (-0.0, "-0"),
    ];
    for (number, text) in cases {
        assert_eq!(number_to_string(number), text);
    }
}

/// Every whole number short enough is written as itself, of either sign, and one a digit longer in exponent form.
#[test]
fn a_whole_number_of_14_digits_is_written_as_itself() {
    let mut state: u64 = 1;
    for _ in 0..100_000 {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let whole = ((state >> 11) as i64 % 100_000_000_000_000) >> (state % 47);
        for number in [whole, -whole] {
            assert_eq!(number_to_string(number as f64), number.to_string());
        }
    }
    assert_eq!(number_to_string(1e14), "1e+14");
    assert_eq!(number_to_string(-100_000_000_000_001.0), "-1e+14");
    assert_eq!(number_to_string(0.0), "0");
}

/// A last digit exactly halfway goes to the even one, as glibc writes it.
#[test]
fn a_number_halfway_between_two_of_14_digits_goes_to_the_even() {
    assert_eq!(number_to_string(123_456_789_012_345.0), "1.2345678901234e+14");
    assert_eq!(number_to_string(123_456_789_012_355.0), "1.2345678901236e+14");
}

/// Claude's call: these as glibc writes them, a NaN of either sign alike.
#[test]
fn infinities_and_nan_are_written_by_name() {
    assert_eq!(number_to_string(f64::INFINITY), "inf");
    assert_eq!(number_to_string(f64::NEG_INFINITY), "-inf");
    assert_eq!(number_to_string(f64::NAN), "nan");
    assert_eq!(number_to_string(-f64::NAN), "nan");
}
