//! Reading the reference's cases, written by `reference/common.mjs`, and keeping count of what differs.

use std::collections::BTreeMap;

use serde_json::Value;

/// Differences shown for each kind of check; the rest are counted.
const SHOWN: u64 = 3;

pub fn read(file: &str) -> Result<Vec<Value>, String> {
    let text = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
    match serde_json::from_str(&text).map_err(|error| error.to_string())? {
        Value::Array(cases) => Ok(cases),
        _ => Err("not a list of cases".to_owned()),
    }
}

/// A number as `encode` writes it: not a number, -0 and the infinities as text, true and false as 1 and 0.
pub fn number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or(f64::NAN),
        Value::Bool(flag) => f64::from(u8::from(*flag)),
        Value::String(text) => match text.as_str() {
            "NaN" => f64::NAN,
            "-0" => -0.0,
            "Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            other => panic!("not a number: {other}"),
        },
        other => panic!("not a number: {other}"),
    }
}

pub fn list(value: &Value) -> &[Value] {
    value.as_array().map_or_else(|| panic!("not a list: {value}"), Vec::as_slice)
}

pub fn numbers(value: &Value) -> Vec<f64> {
    list(value).iter().map(number).collect()
}

pub fn pair(value: &Value) -> [f64; 2] {
    match numbers(value).as_slice() {
        &[first, second] => [first, second],
        other => panic!("not a pair: {other:?}"),
    }
}

pub fn flag(value: &Value) -> bool {
    value.as_bool().unwrap_or_else(|| panic!("not true or false: {value}"))
}

pub fn whole(value: &Value) -> usize {
    value
        .as_u64()
        .and_then(|whole| usize::try_from(whole).ok())
        .unwrap_or_else(|| panic!("not a whole number: {value}"))
}

/// The checks made and those that differed, by kind.
#[derive(Debug, Default)]
pub struct Tally {
    checks: u64,
    differences: BTreeMap<String, u64>,
}

impl Tally {
    /// Two numbers the same to the bit, any not a number the same as another.
    pub fn number(&mut self, case: usize, what: &str, port: f64, reference: f64) {
        let same = port.to_bits() == reference.to_bits() || (port.is_nan() && reference.is_nan());
        self.check(case, what, same, || format!("port {port:?}, reference {reference:?}"));
    }

    pub fn text(&mut self, case: usize, what: &str, port: &str, reference: &str) {
        self.check(case, what, port == reference, || format!("port {port}, reference {reference}"));
    }

    fn check(&mut self, case: usize, what: &str, same: bool, shown: impl FnOnce() -> String) {
        self.checks += 1;
        if same {
            return;
        }
        let count = self.differences.entry(what.to_owned()).or_default();
        *count += 1;
        if *count <= SHOWN {
            println!("case {case}, {what}: {}", shown());
        }
    }

    /// Prints the count of checks and of differences by kind; whether none differed.
    pub fn report(&self, name: &str) -> bool {
        let differences: u64 = self.differences.values().sum();
        println!("{name}: {} checks, {differences} differences", self.checks);
        for (what, count) in &self.differences {
            println!("  {what}: {count}");
        }
        differences == 0 && self.checks > 0
    }
}
