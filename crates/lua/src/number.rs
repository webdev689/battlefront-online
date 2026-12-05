//! Numbers read from strings and written as strings, as 5.0 reads and writes them (`luaO_str2d`, `lua_number2str`).

use core::fmt::Write;

/// A string read as a number, as 5.0 reads one for arithmetic (`luaO_str2d`): a decimal number as C's `strtod`
/// reads it, with spaces around it. The string ends at its first zero byte, as a C string does.
///
/// Claude's calls, as 5.0 read numbers on the game's own machine, a 32-bit Windows: no `inf`, `nan` or
/// hexadecimal, which `strtod` there did not read. 5.0 has no reading of hexadecimal of its own; 5.1 added one.
#[must_use]
pub fn string_to_number(bytes: &[u8]) -> Option<f64> {
    let end = bytes.iter().position(|&byte| byte == 0).unwrap_or(bytes.len());
    let (number, rest) = decimal(&bytes[..end])?;
    rest.iter().all(|&byte| is_space(byte)).then_some(number)
}

/// What `strtod` reads from the start of the text, and the rest; none when it reads nothing.
fn decimal(text: &[u8]) -> Option<(f64, &[u8])> {
    let start = skip_spaces(text);
    let mut at = start;
    if matches!(text.get(at), Some(b'+' | b'-')) {
        at += 1;
    }
    let whole = digits(text, at);
    let mut end = at + whole;
    let mut fraction = 0;
    if text.get(end) == Some(&b'.') {
        fraction = digits(text, end + 1);
        if whole + fraction > 0 {
            end += 1 + fraction;
        }
    }
    if whole + fraction == 0 {
        return None;
    }
    if matches!(text.get(end), Some(b'e' | b'E')) {
        let mut exponent = end + 1;
        if matches!(text.get(exponent), Some(b'+' | b'-')) {
            exponent += 1;
        }
        let count = digits(text, exponent);
        if count > 0 {
            end = exponent + count;
        }
    }
    // The text is ASCII digits, signs, a point and an exponent here, which Rust reads as `strtod` does.
    let number = core::str::from_utf8(&text[start..end]).ok()?.parse().ok()?;
    Some((number, &text[end..]))
}

fn digits(text: &[u8], from: usize) -> usize {
    text.get(from..).map_or(0, |rest| rest.iter().take_while(|byte| byte.is_ascii_digit()).count())
}

fn skip_spaces(text: &[u8]) -> usize {
    text.iter().take_while(|&&byte| is_space(byte)).count()
}

/// C's `isspace` in its own locale.
const fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// A number written as 5.0 writes it (`"%.14g"`): 14 significant digits, the shorter of fixed and exponent form,
/// without trailing zeros, the exponent of at least two digits.
///
/// Claude's calls: a value halfway between two of 14 digits goes to the even one, as on the C library the checks
/// ran against, and every NaN is written `nan`, whatever its sign, which machines do not agree on.
#[must_use]
pub fn number_to_string(number: f64) -> String {
    if number.is_nan() {
        return "nan".into();
    }
    if number.is_infinite() {
        return if number > 0.0 { "inf" } else { "-inf" }.into();
    }
    // A whole number of 14 digits or fewer is written as itself; zero takes the longer way, which keeps its sign.
    if number.trunc() == number && number.abs() < 1e14 && number != 0.0 {
        return (number as i64).to_string();
    }
    let mut digits = Scientific::default();
    // Rust gives the digits correctly rounded, halfway to even: "d.ddddddddddddde<exponent>".
    let _ = write!(digits, "{:.13e}", number.abs());
    let (mantissa, exponent) = digits.parts();
    let mut digits = [b'0'; 14];
    for (digit, &byte) in digits.iter_mut().zip(mantissa.iter().filter(|byte| byte.is_ascii_digit())) {
        *digit = byte;
    }
    let mut text = String::with_capacity(24);
    if number.is_sign_negative() {
        text.push('-');
    }
    let push = |text: &mut String, bytes: &[u8]| text.extend(bytes.iter().map(|&byte| char::from(byte)));
    if (-4..14).contains(&exponent) {
        let point = usize::try_from(exponent + 1).unwrap_or(0);
        if exponent < 0 {
            text.push_str("0.");
            text.extend(std::iter::repeat_n('0', exponent.unsigned_abs() as usize - 1));
        }
        push(&mut text, &digits[..point]);
        let fraction = trim_zeros(&digits[point..]);
        if !fraction.is_empty() {
            if exponent >= 0 {
                text.push('.');
            }
            push(&mut text, fraction);
        }
    } else {
        push(&mut text, &digits[..1]);
        let fraction = trim_zeros(&digits[1..]);
        if !fraction.is_empty() {
            text.push('.');
            push(&mut text, fraction);
        }
        let _ = write!(text, "e{}{:02}", if exponent < 0 { '-' } else { '+' }, exponent.unsigned_abs());
    }
    text
}

fn trim_zeros(digits: &[u8]) -> &[u8] {
    let end = digits.iter().rposition(|&digit| digit != b'0').map_or(0, |last| last + 1);
    &digits[..end]
}

/// A number in Rust's exponent form, written where it stands rather than in a string of its own.
#[derive(Default)]
struct Scientific {
    bytes: [u8; 32],
    length: usize,
}

impl Scientific {
    /// The digits before the exponent, and the exponent.
    fn parts(&self) -> (&[u8], i32) {
        let written = &self.bytes[..self.length];
        let at = written.iter().position(|&byte| byte == b'e').unwrap_or(written.len());
        let exponent =
            core::str::from_utf8(&written[(at + 1).min(written.len())..]).ok().and_then(|text| text.parse().ok());
        (&written[..at], exponent.unwrap_or(0))
    }
}

impl Write for Scientific {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let end = self.length + text.len();
        self.bytes.get_mut(self.length..end).ok_or(core::fmt::Error)?.copy_from_slice(text.as_bytes());
        self.length = end;
        Ok(())
    }
}
