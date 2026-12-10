//! Values carried across the bridge (`lua.js`'s `push` and `get`).

use lua::{TableId, Value};

use crate::machine::Scripts;
use crate::value::{HostValue, LuaRef, Record};

/// How deep `get` reads tables in tables: one deeper reads as nil.
const DEEPEST: usize = 6;

impl Scripts<'_> {
    /// `push`: a value of the engine's made Lua's. A list becomes a table numbered from 1, a record a table by its
    /// keys as text, in its order; nil in either sets nothing. A function freed is nil; an engine object is its
    /// userdata and an engine function a native calling it.
    pub fn push(&mut self, value: &HostValue) -> Value {
        match value {
            HostValue::Nil => Value::Nil,
            HostValue::Boolean(boolean) => Value::Boolean(*boolean),
            HostValue::Number(number) => Value::Number(*number),
            HostValue::Text(text) => self.machine.string(text),
            HostValue::Function(reference) => reference.kept().map_or(Value::Nil, |kept| self.machine.kept(kept)),
            HostValue::Object(object) => self.push_object(object),
            HostValue::Engine(function) => self.push_function(function),
            HostValue::List(items) => {
                let table = self.machine.heap.new_table();
                for (index, item) in items.iter().enumerate() {
                    let item = self.push(item);
                    let _ = self.machine.heap.set(table, Value::Number(index as f64 + 1.0), item);
                }
                Value::Table(table)
            }
            HostValue::Record(record) => {
                let table = self.machine.heap.new_table();
                for (key, item) in record.entries() {
                    let item = self.push(item);
                    let key = self.machine.string(key);
                    let _ = self.machine.heap.set(table, key, item);
                }
                Value::Table(table)
            }
        }
    }

    /// `get`: a value of Lua's made the engine's. A function is held as a [`LuaRef`], a userdata of the engine's is its
    /// object; threads and other userdata are nil.
    pub fn get(&mut self, value: Value) -> HostValue {
        self.get_at(value, 0)
    }

    fn get_at(&mut self, value: Value, depth: usize) -> HostValue {
        match value {
            Value::Nil => HostValue::Nil,
            Value::Boolean(boolean) => HostValue::Boolean(boolean),
            Value::Number(number) => HostValue::Number(number),
            Value::String(text) => HostValue::Text(self.machine.heap.bytes(text).to_vec()),
            Value::Function(_) => {
                let kept = self.machine.keep(value);
                HostValue::Function(LuaRef::new(kept, &self.bridge.released))
            }
            Value::Table(table) if depth <= DEEPEST => self.table(table, depth),
            Value::Userdata(userdata) => self.object_of(userdata).map_or(HostValue::Nil, HostValue::Object),
            _ => HostValue::Nil,
        }
    }

    /// A table as `get` reads it: a list where its keys are the numbers 1 to their count, else a record by its keys
    /// as JavaScript writes them. Values under other keys (game objects, tables) follow a list's numbered values in
    /// the table's order, and are dropped from a record.
    fn table(&mut self, table: TableId, depth: usize) -> HostValue {
        let mut entries = Vec::new();
        let mut key = Value::Nil;
        while let Ok(Some((next_key, value))) = self.machine.heap.table(table).next(key) {
            entries.push((next_key, value));
            key = next_key;
        }
        let mut record = Record::new();
        let mut numbered: Vec<(f64, HostValue)> = Vec::new();
        let mut other = Vec::new();
        let (mut count, mut list) = (0_u32, true);
        for (key, value) in entries {
            let text = match key {
                Value::Number(number) => Some((js::number_text(number).into_bytes(), Some(number))),
                Value::String(text) => Some((self.machine.heap.bytes(text).to_vec(), None)),
                _ => None,
            };
            let value = self.get_at(value, depth + 1);
            match text {
                Some((text, number)) => {
                    count += 1;
                    match number {
                        Some(number) => numbered.push((number, value.clone())),
                        None => list = false,
                    }
                    record.insert(text, value);
                }
                None => other.push(value),
            }
        }
        if !other.is_empty() {
            if !list {
                return HostValue::Record(record);
            }
            numbered.sort_by(|first, second| first.0.total_cmp(&second.0));
            return HostValue::List(numbered.into_iter().map(|(_, value)| value).chain(other).collect());
        }
        if !list || count == 0 {
            return if count == 0 { HostValue::List(Vec::new()) } else { HostValue::Record(record) };
        }
        let mut items = Vec::new();
        for index in 1..=count {
            match record.get(js::number_text(f64::from(index))) {
                Some(item) => items.push(item.clone()),
                None => return HostValue::Record(record),
            }
        }
        HostValue::List(items)
    }
}
