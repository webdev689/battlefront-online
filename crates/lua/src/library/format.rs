//! `string.format` (`str_format`), C's `sprintf` written out: each item as glibc writes it, so that every machine
//! writes numbers alike, and cut at its first zero byte, as 5.0 adds the item by its `strlen`.

use crate::error::LuaError;
use crate::function::Outcome;
use crate::machine::Machine;
use crate::value::{FunctionId, Value};

/// The room for an item's format, `%`, its letter and C's terminator (`MAX_FORMAT`).
const MAX_FORMAT: usize = 20;

/// An item's flags, width and precision (`scanformat`).
#[derive(Default)]
struct Item {
    left: bool,
    plus: bool,
    space: bool,
    alternate: bool,
    zero: bool,
    width: usize,
    precision: Option<usize>,
}

/// `string.format(format, ...)` (`str_format`).
pub(super) fn format(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let format = machine.check_string(function, &arguments, 1)?;
    let text = machine.heap.bytes(format).to_vec();
    let (mut written, mut argument, mut place) = (Vec::new(), 1, 0);
    while place < text.len() {
        let at = |place: usize| text.get(place).copied().unwrap_or(0);
        if at(place) != b'%' {
            written.push(at(place));
            place += 1;
            continue;
        }
        place += 1;
        if at(place) == b'%' {
            written.push(b'%');
            place += 1;
            continue;
        }
        if at(place).is_ascii_digit() && at(place + 1) == b'$' {
            return Err(machine.library_error("obsolete option (d$) to `format'"));
        }
        argument += 1;
        let (item, letter) = scan(machine, &text, place)?;
        place = letter + 1;
        let piece = match at(letter) {
            letter @ (b'c' | b'd' | b'i') => {
                let number = machine.check_integer(function, &arguments, argument)?;
                if letter == b'c' { padded(&item, b"", &[number as u8], false) } else { signed(&item, number) }
            }
            letter @ (b'o' | b'u' | b'x' | b'X') => {
                unsigned(&item, letter, c_unsigned(machine.check_number(function, &arguments, argument)?))
            }
            letter @ (b'e' | b'E' | b'f' | b'g' | b'G') => {
                floating(&item, letter, machine.check_number(function, &arguments, argument)?)
            }
            b'q' => {
                let string = machine.check_string(function, &arguments, argument)?;
                quote(machine.heap.bytes(string), &mut written);
                machine.room_for(written.len())?;
                continue;
            }
            b's' => {
                let string = machine.check_string(function, &arguments, argument)?;
                let bytes = machine.heap.bytes(string);
                if item.precision.is_none() && bytes.len() >= 100 {
                    written.extend_from_slice(bytes);
                    machine.room_for(written.len())?;
                    continue;
                }
                let end = bytes.iter().position(|&byte| byte == 0).unwrap_or(bytes.len());
                let shown = item.precision.map_or(end, |precision| precision.min(end));
                padded(&item, b"", &bytes[..shown], false)
            }
            _ => return Err(machine.library_error("invalid option to `format'")),
        };
        let end = piece.iter().position(|&byte| byte == 0).unwrap_or(piece.len());
        written.extend_from_slice(&piece[..end]);
        machine.room_for(written.len())?;
    }
    Ok(Outcome::Return(vec![machine.string(written)]))
}

/// An item's flags, width and precision, and where its letter is (`scanformat`): at most two digits each.
///
/// Claude's call: the flags end at the format's end or a zero byte, as 5.1 mended it; 5.0's `strchr` finds C's
/// terminator among the flags and reads on past the string.
fn scan(machine: &mut Machine, text: &[u8], start: usize) -> Result<(Item, usize), LuaError> {
    let at = |place: usize| text.get(place).copied().unwrap_or(0);
    let (mut item, mut place) = (Item::default(), start);
    loop {
        match at(place) {
            b'-' => item.left = true,
            b'+' => item.plus = true,
            b' ' => item.space = true,
            b'#' => item.alternate = true,
            b'0' => item.zero = true,
            _ => break,
        }
        place += 1;
    }
    let digits = |place: &mut usize| {
        let mut number = 0;
        for _ in 0..2 {
            if at(*place).is_ascii_digit() {
                number = number * 10 + usize::from(at(*place) - b'0');
                *place += 1;
            }
        }
        number
    };
    item.width = digits(&mut place);
    if at(place) == b'.' {
        place += 1;
        item.precision = Some(digits(&mut place));
    }
    if at(place).is_ascii_digit() {
        return Err(machine.library_error("invalid format (width or precision too long)"));
    }
    if place - start + 2 > MAX_FORMAT {
        return Err(machine.library_error("invalid format (too long)"));
    }
    Ok((item, place))
}

/// A number cast to C's `unsigned int` as 32-bit Windows and x86-64 both do: through a 64-bit integer, whose low
/// bits are 0 where the number is past its range.
fn c_unsigned(number: f64) -> u32 {
    const LIMIT: f64 = 9_223_372_036_854_775_808.0;
    if number.is_nan() || !(-LIMIT..LIMIT).contains(&number) { 0 } else { number as i64 as u32 }
}

/// The prefix and body within the item's width: spaces before, zeros between where they may be, or spaces after.
fn padded(item: &Item, prefix: &[u8], body: &[u8], zeros: bool) -> Vec<u8> {
    let fill = item.width.saturating_sub(prefix.len() + body.len());
    let mut piece = Vec::with_capacity(prefix.len() + body.len() + fill);
    if !item.left && !(zeros && item.zero) {
        piece.resize(fill, b' ');
    }
    piece.extend_from_slice(prefix);
    if !item.left && zeros && item.zero {
        piece.resize(piece.len() + fill, b'0');
    }
    piece.extend_from_slice(body);
    if item.left {
        piece.resize(piece.len() + fill, b' ');
    }
    piece
}

/// The digits of a whole number, at least `precision` of them: none for 0 at a precision of 0.
fn whole_digits(digits: String, precision: Option<usize>) -> Vec<u8> {
    match precision {
        Some(0) if digits == "0" => Vec::new(),
        Some(precision) => format!("{digits:0>precision$}").into_bytes(),
        None => digits.into_bytes(),
    }
}

/// The sign C writes before a number: `-`, or `+` or a space where the flags ask.
fn sign(item: &Item, negative: bool) -> &'static [u8] {
    match () {
        () if negative => b"-",
        () if item.plus => b"+",
        () if item.space => b" ",
        () => b"",
    }
}

/// `%d` and `%i`.
fn signed(item: &Item, number: i32) -> Vec<u8> {
    let digits = whole_digits(number.unsigned_abs().to_string(), item.precision);
    padded(item, sign(item, number < 0), &digits, item.precision.is_none())
}

/// `%o`, `%u`, `%x` and `%X`; `#` puts a 0 before octal and `0x` before hexadecimal but 0.
fn unsigned(item: &Item, letter: u8, number: u32) -> Vec<u8> {
    let digits = match letter {
        b'o' => format!("{number:o}"),
        b'x' => format!("{number:x}"),
        b'X' => format!("{number:X}"),
        _ => number.to_string(),
    };
    let mut digits = whole_digits(digits, item.precision);
    if item.alternate && letter == b'o' && digits.first() != Some(&b'0') {
        digits.insert(0, b'0');
    }
    let prefix: &[u8] = match letter {
        b'x' if item.alternate && number != 0 => b"0x",
        b'X' if item.alternate && number != 0 => b"0X",
        _ => b"",
    };
    padded(item, prefix, &digits, item.precision.is_none())
}

/// `%e`, `%E`, `%f`, `%g` and `%G`, correctly rounded, a tie to the even digit, as glibc writes them; infinity is
/// `inf`. Claude's call: NaN is `nan` whatever its sign, as `tostring` writes it, where glibc writes `-nan` for
/// one with its sign set.
fn floating(item: &Item, letter: u8, number: f64) -> Vec<u8> {
    let upper = letter.is_ascii_uppercase();
    if !number.is_finite() {
        let word = if number.is_nan() { "nan" } else { "inf" };
        let word = if upper { word.to_ascii_uppercase() } else { word.to_owned() };
        return padded(item, sign(item, number < 0.0), word.as_bytes(), false);
    }
    let magnitude = number.abs();
    let precision = item.precision.unwrap_or(6);
    let body = match letter.to_ascii_lowercase() {
        b'f' => fixed(magnitude, precision, item.alternate),
        b'e' => scientific(magnitude, precision, item.alternate, upper),
        _ => general(magnitude, precision.max(1), item.alternate, upper),
    };
    padded(item, sign(item, number.is_sign_negative()), body.as_bytes(), true)
}

fn fixed(magnitude: f64, precision: usize, alternate: bool) -> String {
    let written = format!("{magnitude:.precision$}");
    if alternate && precision == 0 { written + "." } else { written }
}

/// The digits and exponent `%e` writes, the exponent of at least two digits.
fn scientific(magnitude: f64, precision: usize, alternate: bool, upper: bool) -> String {
    let written = format!("{magnitude:.precision$e}");
    let (digits, exponent) = written.split_once('e').unwrap_or((&written, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let point = if alternate && precision == 0 { "." } else { "" };
    let letter = if upper { 'E' } else { 'e' };
    let exponent_sign = if exponent < 0 { '-' } else { '+' };
    format!("{digits}{point}{letter}{exponent_sign}{:02}", exponent.unsigned_abs())
}

/// `%g`: fixed where the exponent is from -4 to below the precision, else scientific, trailing zeros taken off
/// but under `#`.
fn general(magnitude: f64, precision: usize, alternate: bool, upper: bool) -> String {
    let rounded = format!("{magnitude:.*e}", precision - 1);
    let exponent: i32 = rounded.split_once('e').and_then(|(_, exponent)| exponent.parse().ok()).unwrap_or(0);
    let precision = i32::try_from(precision).unwrap_or(i32::MAX);
    let written = if (-4..precision).contains(&exponent) {
        fixed(magnitude, usize::try_from(precision - 1 - exponent).unwrap_or(0), alternate)
    } else {
        scientific(magnitude, usize::try_from(precision - 1).unwrap_or(0), alternate, upper)
    };
    if alternate {
        return written;
    }
    let (digits, exponent) = match written.find(['e', 'E']) {
        Some(at) => written.split_at(at),
        None => (written.as_str(), ""),
    };
    let digits = if digits.contains('.') { digits.trim_end_matches('0').trim_end_matches('.') } else { digits };
    format!("{digits}{exponent}")
}

/// `%q` (`luaI_addquoted`): the string in double quotes, `"`, `\` and newlines escaped and zero bytes `\000`.
fn quote(bytes: &[u8], written: &mut Vec<u8>) {
    written.push(b'"');
    for &byte in bytes {
        match byte {
            b'"' | b'\\' | b'\n' => written.extend_from_slice(&[b'\\', byte]),
            0 => written.extend_from_slice(b"\\000"),
            _ => written.push(byte),
        }
    }
    written.push(b'"');
}
