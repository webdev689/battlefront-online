//! Values as the engine holds them on its side of the bridge: what the reference's JavaScript holds (`undefined`, a
//! boolean, a number, a string, an array, a plain object, a `LuaRef`, an engine object, a function).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use indexmap::IndexMap;
use lua::Kept;

use crate::engine::{EngineFunction, EngineRef};

/// A value on the engine's side.
#[derive(Debug, Clone, PartialEq)]
pub enum HostValue {
    /// `undefined` and `null`.
    Nil,
    Boolean(bool),
    Number(f64),
    /// Text, as Lua's bytes (see [`Record`]).
    Text(Vec<u8>),
    List(Vec<HostValue>),
    Record(Record),
    /// A Lua function the engine holds (`LuaRef`).
    Function(LuaRef),
    /// An object of the engine's (one marked `__wrap`).
    Object(EngineRef),
    /// A function of the engine's.
    Engine(EngineFunction),
}

impl HostValue {
    pub fn text(text: impl AsRef<[u8]>) -> Self {
        Self::Text(text.as_ref().to_vec())
    }
}

/// A plain object: values by text, kept in the order JavaScript keeps an object's keys, its array indices first in
/// ascending order and the rest in the order each was first set.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Record {
    entries: IndexMap<Vec<u8>, HostValue>,
}

impl Record {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a key's value; a key set again keeps its place.
    pub fn insert(&mut self, key: impl AsRef<[u8]>, value: HostValue) {
        self.entries.insert(key.as_ref().to_vec(), value);
    }

    pub fn get(&self, key: impl AsRef<[u8]>) -> Option<&HostValue> {
        self.entries.get(key.as_ref())
    }

    pub fn contains(&self, key: impl AsRef<[u8]>) -> bool {
        self.entries.contains_key(key.as_ref())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The keys and values in JavaScript's order (`Object.keys`).
    pub fn entries(&self) -> Vec<(&[u8], &HostValue)> {
        let mut indices: Vec<(u64, &[u8], &HostValue)> = Vec::new();
        let mut rest = Vec::new();
        for (key, value) in &self.entries {
            if js::is_array_index(key) {
                let index = std::str::from_utf8(key).ok().and_then(|text| text.parse().ok()).unwrap_or(0);
                indices.push((index, key, value));
            } else {
                rest.push((key.as_slice(), value));
            }
        }
        indices.sort_by_key(|&(index, _, _)| index);
        indices.into_iter().map(|(_, key, value)| (key, value)).chain(rest).collect()
    }
}

impl<Key: AsRef<[u8]>> FromIterator<(Key, HostValue)> for Record {
    fn from_iter<Entries: IntoIterator<Item = (Key, HostValue)>>(entries: Entries) -> Self {
        let mut record = Self::new();
        for (key, value) in entries {
            record.insert(key, value);
        }
        record
    }
}

/// A Lua function the engine holds, kept in the machine's registry (`LuaRef`). Copies share it; once the last is
/// dropped, or it is freed, its place is given back at the machine's next run, where the reference gives it back
/// when JavaScript collects it.
#[derive(Debug, Clone)]
pub struct LuaRef(Rc<Held>);

#[derive(Debug)]
struct Held {
    kept: Cell<Option<Kept>>,
    released: Released,
}

/// The places given back, until the machine next runs.
pub(crate) type Released = Rc<RefCell<Vec<Kept>>>;

impl LuaRef {
    pub(crate) fn new(kept: Kept, released: &Released) -> Self {
        Self(Rc::new(Held { kept: Cell::new(Some(kept)), released: Rc::clone(released) }))
    }

    /// Its place in the registry; none once freed.
    pub(crate) fn kept(&self) -> Option<Kept> {
        self.0.kept.get()
    }

    /// Gives its place back now.
    pub(crate) fn take(&self) -> Option<Kept> {
        self.0.kept.take()
    }
}

/// The same reference (`===`), not the same function: [`crate::ScriptMachine::same_ref`] compares functions.
impl PartialEq for LuaRef {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(kept) = self.kept.take() {
            self.released.borrow_mut().push(kept);
        }
    }
}
