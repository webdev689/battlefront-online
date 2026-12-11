//! What the reference's JavaScript does to the values scripts hand the host: `String(value)`, `+value` and `value +
//! number`, as the host reads names, rates and random bounds.

use crate::value::HostValue;

/// `String(value)`: nil as `undefined`, a list joined by commas, an object of any other kind as `[object Object]`.
pub(crate) fn js_string(value: &HostValue) -> Vec<u8> {
    match value {
        HostValue::Nil => b"undefined".to_vec(),
        HostValue::Boolean(boolean) => boolean.to_string().into_bytes(),
        HostValue::Number(number) => js::number_text(*number).into_bytes(),
        HostValue::Text(text) => text.clone(),
        HostValue::List(items) => {
            let parts: Vec<Vec<u8>> =
                items.iter().map(|item| if *item == HostValue::Nil { Vec::new() } else { js_string(item) }).collect();
            parts.join(&b","[..])
        }
        HostValue::Engine(_) => b"function () { [native code] }".to_vec(),
        HostValue::Record(_) | HostValue::Function(_) | HostValue::Object(_) => b"[object Object]".to_vec(),
    }
}

/// `+value`: JavaScript's number of a value; text and lists through their text.
pub(crate) fn js_number(value: &HostValue) -> f64 {
    match value {
        HostValue::Nil => f64::NAN,
        HostValue::Boolean(boolean) => f64::from(u8::from(*boolean)),
        HostValue::Number(number) => *number,
        HostValue::Text(_) | HostValue::List(_) => js::number(&String::from_utf8_lossy(&js_string(value))),
        HostValue::Record(_) | HostValue::Function(_) | HostValue::Object(_) | HostValue::Engine(_) => f64::NAN,
    }
}

/// `value + number`: a sum where the value is a number, a boolean or nil, else the two written one after the other.
pub(crate) fn js_plus(value: &HostValue, number: f64) -> HostValue {
    match value {
        HostValue::Nil | HostValue::Boolean(_) | HostValue::Number(_) => HostValue::Number(js_number(value) + number),
        _ => HostValue::Text([js_string(value), js::number_text(number).into_bytes()].concat()),
    }
}

/// Whether a value is falsy, as `value || fallback` reads it.
pub(crate) fn js_falsy(value: &HostValue) -> bool {
    match value {
        HostValue::Nil => true,
        HostValue::Boolean(boolean) => !boolean,
        HostValue::Number(number) => *number == 0.0 || number.is_nan(),
        HostValue::Text(text) => text.is_empty(),
        _ => false,
    }
}
