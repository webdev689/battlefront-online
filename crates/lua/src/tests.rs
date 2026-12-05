//! Tables built in memory, each expectation as the reference's Fengari gives it unless it says Lua 5.0.

mod chunks;
mod pairs;
mod tables;

use crate::{Heap, Table, Value};

fn number(number: f64) -> Value {
    Value::Number(number)
}

/// A table holding each key with its place in the list as its value.
fn table_of(keys: &[Value]) -> Table {
    let mut table = Table::default();
    for (place, &key) in keys.iter().enumerate() {
        table.set(key, number(place as f64 + 1.0)).unwrap();
    }
    table
}

/// The keys `next` walks, from the first.
fn walked(table: &Table) -> Vec<Value> {
    let mut keys = Vec::new();
    let mut key = Value::Nil;
    while let Some((found, _)) = table.next(key).unwrap() {
        keys.push(found);
        key = found;
    }
    keys
}

fn strings(heap: &mut Heap, texts: &[&str]) -> Vec<Value> {
    texts.iter().map(|text| heap.string(text.as_bytes())).collect()
}
