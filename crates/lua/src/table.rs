use std::collections::HashMap;
use std::fmt;
use std::hash::{BuildHasherDefault, DefaultHasher};

use crate::value::{FunctionId, StringId, TableId, ThreadId, UserdataId, Value};

/// A Lua table, keeping its keys in the order they were first set, as the reference's Fengari keeps them
/// (`ltable.js`): `next` walks them in that order, a key set again keeps its place, and a key removed and set again
/// goes last.
///
/// A key removed can still be walked on from, as a loop that clears the key it stands on does, until a new key is
/// set: then only the keys in the table can be (`luaH_next`).
#[derive(Debug, Clone, Default)]
pub struct Table {
    /// Every key in the order first set; a removed key's slot holds nil until the next new key.
    slots: Vec<Slot>,
    places: Places,
    /// The slots of the keys removed since the last new key.
    removed: Places,
    metatable: Option<TableId>,
}

/// Where each key's slot is. Only found by key, never walked: the order is the slots'.
type Places = HashMap<Key, usize, BuildHasherDefault<DefaultHasher>>;

#[derive(Debug, Clone, Copy)]
struct Slot {
    key: Value,
    value: Value,
}

/// A value that can be a key: not nil, not NaN, and 0 and -0 the same key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Boolean(bool),
    Number(u64),
    String(StringId),
    Table(TableId),
    Function(FunctionId),
    Userdata(UserdataId),
    Thread(ThreadId),
}

impl Key {
    fn of(value: Value) -> Option<Self> {
        Some(match value {
            Value::Nil => return None,
            Value::Number(number) if number.is_nan() => return None,
            Value::Number(number) => Self::Number(if number == 0.0 { 0 } else { number.to_bits() }),
            Value::Boolean(boolean) => Self::Boolean(boolean),
            Value::String(string) => Self::String(string),
            Value::Table(table) => Self::Table(table),
            Value::Function(function) => Self::Function(function),
            Value::Userdata(userdata) => Self::Userdata(userdata),
            Value::Thread(thread) => Self::Thread(thread),
        })
    }
}

/// What a table refuses, in Lua 5.0's words (`ltable.c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableError {
    IndexIsNil,
    IndexIsNaN,
    InvalidKeyForNext,
}

impl fmt::Display for TableError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::IndexIsNil => "table index is nil",
            Self::IndexIsNaN => "table index is NaN",
            Self::InvalidKeyForNext => "invalid key for `next'",
        })
    }
}

impl std::error::Error for TableError {}

impl Table {
    /// Whether a value can be a key: any but nil and NaN.
    #[must_use]
    pub fn valid_key(key: Value) -> bool {
        Key::of(key).is_some()
    }

    /// The value under a key, nil if there is none; a nil or NaN key has none (`rawget`).
    #[must_use]
    pub fn get(&self, key: Value) -> Value {
        Key::of(key).and_then(|key| self.places.get(&key)).map_or(Value::Nil, |&slot| self.slots[slot].value)
    }

    /// Sets the value under a key, and nil removes it (`rawset`). A nil or NaN key is refused, even to set nil. A key
    /// is kept as first set, so -0 stays -0 as in Lua 5.0, where the reference's Fengari keeps it as 0.
    pub fn set(&mut self, key: Value, value: Value) -> Result<(), TableError> {
        let Some(found) = Key::of(key) else {
            return Err(if key.is_nil() { TableError::IndexIsNil } else { TableError::IndexIsNaN });
        };
        if value.is_nil() {
            if let Some(slot) = self.places.remove(&found) {
                self.slots[slot].value = Value::Nil;
                self.removed.insert(found, slot);
            }
        } else if let Some(&slot) = self.places.get(&found) {
            self.slots[slot].value = value;
        } else {
            self.removed.clear();
            if self.slots.len() - self.places.len() > self.places.len() {
                self.compact();
            }
            self.places.insert(found, self.slots.len());
            self.slots.push(Slot { key, value });
        }
        Ok(())
    }

    /// The key and value after a key in the table's order, or the first for nil; none after the last (`next`). From
    /// a removed key, the first after it still in the table, until a new key is set.
    pub fn next(&self, key: Value) -> Result<Option<(Value, Value)>, TableError> {
        let start = if key.is_nil() {
            0
        } else {
            let found = Key::of(key).and_then(|key| self.places.get(&key).or_else(|| self.removed.get(&key)));
            found.ok_or(TableError::InvalidKeyForNext)? + 1
        };
        let after = self.slots.iter().skip(start).find(|slot| !slot.value.is_nil());
        Ok(after.map(|slot| (slot.key, slot.value)))
    }

    /// The reference's length of a table, `#t` (`luaH_getn` in Fengari): a whole number n with t[n] set and t[n + 1]
    /// not, found by halving between 0 and one more than the count of keys. In a table with holes it may stop short
    /// of the first hole or go past it.
    #[must_use]
    pub fn border(&self) -> usize {
        let (mut low, mut high) = (0, self.places.len() + 1);
        while high - low > 1 {
            let middle = usize::midpoint(low, high);
            if self.get(Value::Number(middle as f64)).is_nil() {
                high = middle;
            } else {
                low = middle;
            }
        }
        low
    }

    #[must_use]
    pub const fn metatable(&self) -> Option<TableId> {
        self.metatable
    }

    pub const fn set_metatable(&mut self, metatable: Option<TableId>) {
        self.metatable = metatable;
    }

    /// Each slot in order, as a saved state keeps it: its key, its value, and for a removed key whether it can still
    /// be walked on from.
    pub(crate) fn slots(&self) -> impl Iterator<Item = (Value, Value, bool)> + '_ {
        self.slots.iter().enumerate().map(|(place, slot)| {
            let walkable =
                slot.value.is_nil() && Key::of(slot.key).and_then(|key| self.removed.get(&key)) == Some(&place);
            (slot.key, slot.value, walkable)
        })
    }

    /// A table of slots as [`Table::slots`] gives them. None where a key cannot be one, a key in the table or one
    /// that can be walked on from is there twice, or a slot with a value is marked removed. A slot of a nil key is
    /// one whose key the collector freed, so it has no value and cannot be walked on from.
    pub(crate) fn from_slots(slots: &[(Value, Value, bool)], metatable: Option<TableId>) -> Option<Self> {
        let mut table = Self { metatable, ..Self::default() };
        for (place, &(key, value, walkable)) in slots.iter().enumerate() {
            if key.is_nil() && value.is_nil() && !walkable {
                table.slots.push(Slot { key, value });
                continue;
            }
            let found = Key::of(key)?;
            if !value.is_nil() {
                if walkable || table.places.insert(found, place).is_some() {
                    return None;
                }
            } else if walkable && table.removed.insert(found, place).is_some() {
                return None;
            }
            table.slots.push(Slot { key, value });
        }
        table.removed.keys().all(|key| !table.places.contains_key(key)).then_some(table)
    }

    /// The slots the table holds, those of removed keys among them, as the collector counts its size.
    pub(crate) const fn slot_count(&self) -> usize {
        self.slots.len()
    }

    /// Each key in the table and its value, in order.
    pub(crate) fn entries(&self) -> impl Iterator<Item = (Value, Value)> + '_ {
        self.slots.iter().filter(|slot| !slot.value.is_nil()).map(|slot| (slot.key, slot.value))
    }

    /// Forgets what the collector frees (`cleartablekeys`, `cleartablevalues`): where keys are weak, a key in the
    /// table that is `gone`, with its slot; where values are, the key of a value gone, removed as `t[k] = nil`
    /// removes it. A removed key gone loses its slot too: nothing holds it, so no walk stands on it.
    pub(crate) fn forget(&mut self, gone: impl Fn(Value) -> bool, weak_keys: bool, weak_values: bool) {
        if !weak_keys && !weak_values && self.slots.len() == self.places.len() {
            return;
        }
        for place in 0..self.slots.len() {
            let Slot { key, value } = self.slots[place];
            let Some(found) = Key::of(key) else { continue };
            if (value.is_nil() || weak_keys) && gone(key) {
                for places in [&mut self.places, &mut self.removed] {
                    if places.get(&found) == Some(&place) {
                        places.remove(&found);
                    }
                }
                self.slots[place] = Slot { key: Value::Nil, value: Value::Nil };
            } else if !value.is_nil() && weak_values && gone(value) {
                self.places.remove(&found);
                self.slots[place].value = Value::Nil;
                self.removed.insert(found, place);
            }
        }
    }

    /// Drops the slots of removed keys once they outnumber the keys, keeping the order. Only when a new key is set,
    /// when no removed key can be walked on from.
    fn compact(&mut self) {
        self.slots.retain(|slot| !slot.value.is_nil());
        for (place, slot) in self.slots.iter().enumerate() {
            if let Some(key) = Key::of(slot.key) {
                self.places.insert(key, place);
            }
        }
    }
}
