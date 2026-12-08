//! `Number` (`reference/javascript/number.mjs`): each text read as one number, to the bit.

use serde_json::Value;

use crate::cases::{Tally, number};

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let text = case["text"].as_str().unwrap_or_else(|| panic!("case {index}: no text"));
        tally.number(index, "number", js::number(text), number(&case["out"]));
    }
}
