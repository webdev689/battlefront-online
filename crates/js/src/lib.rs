//! Text and numbers read as the reference's JavaScript reads them: bytes decoded as its `TextDecoder` decodes them,
//! its white space (`\s`, `trim`), `Number`, `parseFloat`, `parseInt` and `BigInt`, and its `Math.min`, `Math.max`,
//! `Math.hypot`, `Math.round` and `sort`, its bitwise operators' `ToInt32`, numbers written as `String` writes them
//! and the order an object keeps its keys in.
//! Rust's own differ at the edges, and the rules must read every value the same.

mod decode;
mod math;
mod number;
mod sort;
mod text;

pub use decode::{utf8, utf16, windows_1252};
pub use math::{hypot, max, min, round};
pub use number::number;
pub use sort::sort_by;
pub use text::{is_array_index, number_text};

/// Whether JavaScript counts a character as white space.
pub fn is_space(character: char) -> bool {
    matches!(
        character,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

/// Whether a byte of windows-1252 text is white space: the six of ASCII and the no-break space.
pub fn is_space_byte(byte: u8) -> bool {
    matches!(byte, b'\t' | b'\n' | 0x0b | 0x0c | b'\r' | b' ' | 0xa0)
}

pub fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// `parseFloat`: the number its text starts with, after white space; NaN when it starts with none.
pub fn parse_float(text: &str) -> f64 {
    let text = text.trim_start_matches(is_space);
    let bytes = text.as_bytes();
    let mut end = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    if text[end..].starts_with("Infinity") {
        return if bytes[0] == b'-' { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    let digits = |from: usize| bytes[from..].iter().take_while(|byte| byte.is_ascii_digit()).count();
    let whole = digits(end);
    end += whole;
    let mut fraction = 0;
    if bytes.get(end) == Some(&b'.') {
        fraction = digits(end + 1);
        if whole + fraction > 0 {
            end += 1 + fraction;
        }
    }
    if whole + fraction == 0 {
        return f64::NAN;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let signed = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let power = digits(end + 1 + signed);
        if power > 0 {
            end += 1 + signed + power;
        }
    }
    text[..end].parse().unwrap_or(f64::NAN)
}

/// A number as JavaScript's `Number.isFinite` would keep it.
pub fn finite(number: f64) -> Option<f64> {
    number.is_finite().then_some(number)
}

/// `parseInt(text, 10)`: the whole number its text starts with, after white space, as JavaScript's number: rounded
/// to the nearest double, infinite past the largest, -0 for a sign and zeros; NaN for none.
pub fn parse_int(text: &str) -> f64 {
    let text = text.trim_start_matches(is_space);
    let (negative, rest) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let digits = &rest[..rest.bytes().take_while(u8::is_ascii_digit).count()];
    // Digits alone always read, rounded as V8 rounds them.
    let size: f64 = if digits.is_empty() { f64::NAN } else { digits.parse().unwrap_or(f64::NAN) };
    if negative { -size } else { size }
}

/// `BigInt(text)`: a whole number, in decimal with a sign or in hexadecimal, octal or binary after `0x`, `0o` or `0b`;
/// empty text is 0. `None` where JavaScript throws, and for a number past 128 bits.
pub fn parse_big_int(text: &str) -> Option<i128> {
    let text = trim(text);
    if text.is_empty() {
        return Some(0);
    }
    let radix = match text.get(..2).map(str::to_ascii_lowercase).as_deref() {
        Some("0x") => 16,
        Some("0o") => 8,
        Some("0b") => 2,
        _ => 10,
    };
    let digits = if radix == 10 { text } else { &text[2..] };
    let unsigned = if radix == 10 { digits.strip_prefix(['+', '-']).unwrap_or(digits) } else { digits };
    if unsigned.is_empty() || !unsigned.chars().all(|character| character.is_digit(radix)) {
        return None;
    }
    i128::from_str_radix(digits, radix).ok()
}

/// A number as JavaScript's bitwise operators read it (`ToInt32`): whole, modulo 2^32, with not a number and the
/// infinities as 0.
pub fn to_int32(number: f64) -> i32 {
    if !number.is_finite() {
        return 0;
    }
    number.trunc().rem_euclid(4_294_967_296.0) as u32 as i32
}
