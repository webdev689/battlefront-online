//! The campaign's one GlobalValue table (`globalvalues.js`): what the galaxy's scripts set is there for a battle's
//! scripts, and what a battle's scripts set is there for the galaxy's afterwards. Numbers, text, true and false, and
//! lists and records of them nested at most eight deep, cross between the two; functions and the engine's objects
//! stay where they are.

use indexmap::IndexMap;

use crate::value::{HostValue, Record};

/// How deep lists and records may nest and still cross (`MAX_DEPTH`).
const DEEPEST: usize = 8;

/// `plainValue`: whether a value crosses: a number, text or boolean, or a list or record of such values within the
/// depth. Nil does not, nor a list or record holding it.
pub fn is_plain(value: &HostValue) -> bool {
    plain(value, 0)
}

fn plain(value: &HostValue, depth: usize) -> bool {
    match value {
        HostValue::Boolean(_) | HostValue::Number(_) | HostValue::Text(_) => true,
        HostValue::List(items) => depth < DEEPEST && items.iter().all(|item| plain(item, depth + 1)),
        HostValue::Record(record) => depth < DEEPEST && record.entries().iter().all(|(_, item)| plain(item, depth + 1)),
        HostValue::Nil | HostValue::Function(_) | HostValue::Object(_) | HostValue::Engine(_) => false,
    }
}

/// `plainGlobalValues`: the values that cross, copied, as a record by their names.
pub fn plain_global_values(values: &IndexMap<Vec<u8>, HostValue>) -> Record {
    let mut record = Record::new();
    for (name, value) in values {
        if is_plain(value) {
            record.insert(name, value.clone());
        }
    }
    record
}

/// `takeBattleGlobalValues`: a battle's values that cross set in the galaxy's story's, each in its place there or
/// after the rest.
pub fn take_battle_global_values(story: &mut IndexMap<Vec<u8>, HostValue>, values: &Record) {
    for (name, value) in values.entries() {
        if is_plain(value) {
            story.insert(name.to_vec(), value.clone());
        }
    }
}
