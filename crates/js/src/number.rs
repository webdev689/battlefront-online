//! `Number(text)`: JavaScript reading a whole text as one number (`StringToNumber`), where `parseFloat` reads only the
//! number a text starts with.

use crate::trim;

/// Bits a double holds of a number's size: its 52 stored and the one implied.
const PRECISION: usize = 53;

/// `Number(text)`: the text, its white space trimmed, as one number. Empty is 0. A decimal number may have a sign, a
/// fraction and an exponent, or be `Infinity`; a whole number in hexadecimal, octal or binary after `0x`, `0o` or
/// `0b` has no sign. Each is rounded to the nearest double, halves to even. Anything else is not a number.
pub fn number(text: &str) -> f64 {
    let text = trim(text);
    if text.is_empty() {
        return 0.0;
    }
    let radix = match text.get(..2) {
        Some("0x" | "0X") => 16,
        Some("0o" | "0O") => 8,
        Some("0b" | "0B") => 2,
        _ => 10,
    };
    if radix != 10 {
        return whole(&text[2..], radix);
    }
    let (negative, unsigned) = match text.as_bytes()[0] {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    // Rust reads the same decimal numbers, but for a sign of its own and its words for infinity and not a number,
    // which a first digit or point rules out.
    let size = if unsigned == "Infinity" {
        f64::INFINITY
    } else if unsigned.starts_with(|first: char| first.is_ascii_digit() || first == '.') {
        unsigned.parse().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    };
    if negative { -size } else { size }
}

/// A whole number in a radix that is a power of two, rounded to the nearest double, halves to even.
fn whole(digits: &str, radix: u32) -> f64 {
    let width = radix.trailing_zeros();
    let mut bits = Vec::new();
    for character in digits.chars() {
        let Some(digit) = character.to_digit(radix) else {
            return f64::NAN;
        };
        bits.extend((0..width).rev().map(|place| digit >> place & 1 == 1));
    }
    if bits.is_empty() {
        return f64::NAN;
    }
    let Some(first) = bits.iter().position(|bit| *bit) else {
        return 0.0;
    };
    let bits = &bits[first..];
    let kept = bits.len().min(PRECISION);
    let mut size = bits[..kept].iter().fold(0_u64, |size, bit| size << 1 | u64::from(*bit));
    if bits.len() <= PRECISION {
        return size as f64;
    }
    let mut scale = bits.len() - PRECISION;
    let beyond_half = bits[PRECISION + 1..].iter().any(|bit| *bit);
    if bits[PRECISION] && (beyond_half || size & 1 == 1) {
        size += 1;
        if size == 1 << PRECISION {
            size >>= 1;
            scale += 1;
        }
    }
    // The size has its top bit set, so its double is built from its bits: past the largest exponent it is infinite.
    let exponent = 1023 + (PRECISION - 1) + scale;
    if exponent >= 2047 {
        return f64::INFINITY;
    }
    f64::from_bits((exponent as u64) << (PRECISION - 1) | size & ((1 << (PRECISION - 1)) - 1))
}
