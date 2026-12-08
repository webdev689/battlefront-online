//! `Number`, `parseFloat` and `parseInt` (`reference/javascript/number.mjs`): each text read as one number, and the
//! number and the whole number it starts with, to the bit.

use serde_json::Value;

use crate::cases::{Tally, number};

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let text = case["text"].as_str().unwrap_or_else(|| panic!("case {index}: no text"));
        tally.number(index, "number", js::number(text), number(&case["out"]));
        tally.number(index, "parseFloat", js::parse_float(text), number(&case["float"]));
        tally.number(index, "parseInt", js::parse_int(text), number(&case["whole"]));
    }
}
