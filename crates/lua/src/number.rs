//! Numbers read from strings and written as strings, as 5.0 reads and writes them (`luaO_str2d`, `lua_number2str`).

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
    // Rust gives the digits correctly rounded, halfway to even: "d.ddddddddddddde<exponent>".
    let scientific = format!("{number:.13e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let negative = mantissa.starts_with('-');
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let sign = if negative { "-" } else { "" };
    if (-4..14).contains(&exponent) {
        let point = usize::try_from(exponent + 1).unwrap_or(0);
        let text = if exponent < 0 {
            let zeros = "0".repeat(exponent.unsigned_abs() as usize - 1);
            format!("0.{zeros}{digits}")
        } else {
            format!("{}.{}", &digits[..point], &digits[point..])
        };
        format!("{sign}{}", trim_zeros(&text))
    } else {
        let text = format!("{}.{}", &digits[..1], &digits[1..]);
        let exponent_sign = if exponent < 0 { '-' } else { '+' };
        format!("{sign}{}e{exponent_sign}{:02}", trim_zeros(&text), exponent.unsigned_abs())
    }
}

fn trim_zeros(text: &str) -> &str {
    text.trim_end_matches('0').trim_end_matches('.')
}
