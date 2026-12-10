//! The galaxy comparisons (`reference/galaxy/`).

pub mod economy;
pub mod fleets;
pub mod leaves;
pub mod politics;
pub mod production;
pub mod start;
pub mod stealth;

use serde_json::Value;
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
