//! The script API's tables (`reference/scripts/tables.mjs`): CRCs of random text, engine hashes and story flags run
//! step for step, and the story parameters looked up by name.

use scripts::{EngineHash, STORY_PARAMETERS, StoryFlags, crc32, story_parameter};
use serde_json::Value;

use crate::cases::{Tally, flag, list, number};

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("not a text: {value}"))
}

fn whole(value: &Value) -> u32 {
    value.as_u64().and_then(|whole| u32::try_from(whole).ok()).unwrap_or_else(|| panic!("not 32 bits: {value}"))
}

fn signed(value: &Value) -> i32 {
    value.as_i64().and_then(|whole| i32::try_from(whole).ok()).unwrap_or_else(|| panic!("not 32 bits: {value}"))
}

fn optional(tally: &mut Tally, case: usize, what: &str, port: Option<i32>, reference: &Value) {
    let shown = |found: Option<i32>| found.map_or_else(|| "none".to_owned(), |found| found.to_string());
    let expected = if reference.is_null() { None } else { Some(signed(reference)) };
    tally.text(case, what, &shown(port), &shown(expected));
}

fn compare_hash(case: usize, run: &Value, tally: &mut Tally) {
    let mut hash = EngineHash::new();
    hash.set_buckets(whole(&run["start"]));
    for step in list(&run["steps"]) {
        let id = text(&step["id"]).to_owned();
        let done = match text(&step["kind"]) {
            "add" => hash.add(id, whole(&step["crc"])),
            "delete" => hash.delete(&id),
            "buckets" => {
                hash.set_buckets(whole(&step["buckets"]));
                true
            }
            other => panic!("no step {other}"),
        };
        tally.number(case, "hash step done", f64::from(u8::from(done)), f64::from(u8::from(flag(&step["done"]))));
        tally.number(case, "hash buckets", f64::from(hash.buckets()), number(&step["buckets"]));
        if let Some(order) = step["order"].as_array() {
            let expected: Vec<&str> = order.iter().map(text).collect();
            tally.text(case, "hash order", &hash.order().join(","), &expected.join(","));
        }
    }
}

fn compare_flags(case: usize, run: &Value, tally: &mut Tally) {
    let saved: Vec<(u32, i32)> = list(&run["saved"]).iter().map(|pair| (whole(&pair[0]), signed(&pair[1]))).collect();
    let mut flags = StoryFlags::restore(&saved);
    for step in list(&run["steps"]) {
        let name = text(&step["name"]);
        match text(&step["kind"]) {
            "set" => flags.set(name, text(&step["value"])),
            "get" => optional(tally, case, "flag got", flags.get(name), &step["got"]),
            "increment" => {
                let done = flags.increment(name, text(&step["value"]));
                tally.number(
                    case,
                    "flag incremented",
                    f64::from(u8::from(done)),
                    f64::from(u8::from(flag(&step["done"]))),
                );
            }
            other => panic!("no step {other}"),
        }
    }
    let expected: Vec<(u32, i32)> =
        list(&run["snapshot"]).iter().map(|pair| (whole(&pair[0]), signed(&pair[1]))).collect();
    tally.text(case, "flags snapshot", &format!("{:?}", flags.snapshot()), &format!("{expected:?}"));
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        for pair in list(&case["crcs"]) {
            tally.number(index, "crc32", f64::from(crc32(text(&pair[0]))), number(&pair[1]));
        }
        compare_hash(index, &case["hash"], tally);
        compare_flags(index, &case["flags"], tally);
        for pair in list(&case["parameters"]) {
            optional(tally, index, "story parameter", story_parameter(text(&pair[0])), &pair[1]);
        }
        if let Some(table) = case["table"].as_array() {
            let expected: Vec<(&str, i32)> = table.iter().map(|pair| (text(&pair[0]), signed(&pair[1]))).collect();
            tally.text(index, "story parameters", &format!("{STORY_PARAMETERS:?}"), &format!("{expected:?}"));
        }
    }
}
