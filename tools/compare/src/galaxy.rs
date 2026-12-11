//! The galaxy comparisons (`reference/galaxy/`).

pub mod autoresolve;
pub mod battles;
pub mod corruption;
pub mod destruction;
pub mod detect;
pub mod economy;
pub mod fight;
pub mod fleets;
pub mod fog;
pub mod hack;
pub mod history;
pub mod invasion;
pub mod land_setup;
pub mod landing;
pub mod layout;
pub mod leaves;
pub mod market;
pub mod merge;
pub mod obliterate;
pub mod orbit;
pub mod orders;
pub mod pause;
pub mod pending;
pub mod politics;
pub mod production;
pub mod respawn;
pub mod result;
pub mod sabotage;
pub mod sell;
pub mod settings;
pub mod setup;
pub mod simulate;
pub mod slicer;
pub mod slots;
pub mod start;
pub mod stealth;
pub mod turn;
pub mod victory;
pub mod waiting;

use serde_json::{Value, json};

use crate::cases::{Tally, number};
use xml::Database;

pub fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("not a text: {value}"))
}

/// A name the case may leave out (null).
pub fn name(value: &Value) -> Option<&str> {
    (!value.is_null()).then(|| text(value))
}

/// The case's database, from its files' texts, which are of windows-1252's characters at and above 160, where it
/// agrees with Unicode.
pub fn database(texts: &Value) -> Database {
    let bytes = |text: &str| -> Vec<u8> {
        text.chars()
            .map(|character| u8::try_from(character).unwrap_or_else(|_| panic!("not windows-1252: {character}")))
            .collect()
    };
    let read = |path: &str| texts.get(path).map(|text| bytes(self::text(text)));
    Database::load(&read).unwrap_or_else(|error| panic!("not loaded: {error}"))
}

/// A name the case may leave out, owned.
pub fn owned(value: &Value) -> Option<String> {
    name(value).map(str::to_owned)
}

/// A number the case may leave out.
pub fn optional(value: &Value) -> Option<f64> {
    (!value.is_null()).then(|| number(value))
}

/// A number as `encode` writes it.
pub fn encoded(value: f64) -> Value {
    if value.is_nan() {
        json!("NaN")
    } else if value.is_infinite() {
        json!(if value > 0.0 { "Infinity" } else { "-Infinity" })
    } else if value == 0.0 && value.is_sign_negative() {
        json!("-0")
    } else {
        json!(value)
    }
}

fn normalised(value: &Value) -> Value {
    match value {
        Value::Number(number) => number
            .as_f64()
            .filter(|value| value.fract() == 0.0 && value.abs() < 1e15)
            .map_or_else(|| value.clone(), |value| json!(value as i64)),
        Value::Array(items) => Value::Array(items.iter().map(normalised).collect()),
        Value::Object(fields) => {
            Value::Object(fields.iter().map(|(key, value)| (key.clone(), normalised(value))).collect())
        }
        other => other.clone(),
    }
}

/// Compares the port's answer with the reference's as JSON, whole numbers alike however written.
pub fn same(tally: &mut Tally, index: usize, what: &str, port: &Value, expected: &Value) {
    let normal = |value: &Value| serde_json::to_string(&normalised(value)).expect("written");
    tally.text(index, what, &normal(port), &normal(expected));
}
