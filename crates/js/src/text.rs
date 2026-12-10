//! Numbers written as JavaScript writes them (`Number::toString`), as they become an object's keys.

/// `String(number)`: the fewest digits that read back as the number, plainly from 1e-6 up to 1e21, else with an
/// exponent.
pub fn number_text(number: f64) -> String {
    if number.is_nan() {
        return "NaN".to_owned();
    }
    if number == 0.0 {
        return "0".to_owned();
    }
    if number.is_infinite() {
        return if number > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    if number < 0.0 {
        return format!("-{}", number_text(-number));
    }
    let shortest = format!("{number:e}");
    let (mantissa, exponent) = shortest.split_once('e').unwrap_or((&shortest, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let count = digits.len() as i64;
    let point = exponent.parse::<i64>().unwrap_or(0) + 1;
    if count <= point && point <= 21 {
        format!("{digits}{}", "0".repeat((point - count) as usize))
    } else if 0 < point && point <= 21 {
        let (whole, fraction) = digits.split_at(point as usize);
        format!("{whole}.{fraction}")
    } else if -6 < point && point <= 0 {
        format!("0.{}{digits}", "0".repeat((-point) as usize))
    } else {
        let sign = if point - 1 < 0 { '-' } else { '+' };
        let (first, rest) = digits.split_at(1);
        let rest = if rest.is_empty() { String::new() } else { format!(".{rest}") };
        format!("{first}{rest}e{sign}{}", (point - 1).abs())
    }
}

/// Whether text is an array index (a whole number from 0 to 2^32 - 2, written as `String` writes it), which an
/// object keeps ahead of its other keys, in ascending order.
pub fn is_array_index(text: &[u8]) -> bool {
    let canonical = match text {
        [b'0'] => true,
        [b'1'..=b'9', rest @ ..] => rest.iter().all(u8::is_ascii_digit),
        _ => false,
    };
    canonical
        && text.len() <= 10
        && std::str::from_utf8(text)
            .ok()
            .and_then(|text| text.parse::<u64>().ok())
            .is_some_and(|index| index < 4_294_967_295)
}
