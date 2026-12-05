use std::fmt;

use hashbrown::HashTable;

use crate::value::{TableId, Value};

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
    /// How many slots, from the first, hold the keys 1, 2, 3 and on, each in the table or removed since the last new
    /// key: those keys are found by their number, as 5.0 finds those in a table's array.
    listed: usize,
    /// How many keys the table holds.
    count: usize,
    metatable: Option<TableId>,
    /// Kept apart, as most tables are small and lose no key: none until a table has more slots past those listed
    /// than are looked through, or a key is removed.
    lookup: Option<Box<Lookup>>,
}

/// No more slots than this past those listed and a key is found by looking through them, which is quicker than its
/// hash at this size and keeps no index.
const LOOKED_THROUGH: usize = 8;

#[derive(Debug, Clone, Default)]
struct Lookup {
    /// The slot of each key past those listed, in the table or removed since the last new key, by the key's hash,
    /// where there are more such slots than are looked through. Never walked: the order is the slots'.
    places: HashTable<u32>,
    /// The slots of the keys removed since the last new key, which a walk may stand on.
    removed: Vec<u32>,
}

#[derive(Debug, Clone, Copy)]
struct Slot {
    key: Value,
    value: Value,
}

impl Slot {
    const fn is_set(&self) -> bool {
        !self.value.is_nil()
    }
}

/// Whether a value can be a key: not nil, not NaN. Keys are one where values are equal, so 0 and -0 are one key.
const fn is_key(value: Value) -> bool {
    match value {
        Value::Nil => false,
        Value::Number(number) => !number.is_nan(),
        _ => true,
    }
}

/// A key's hash, alike for 0 and -0. Only ever used to find a key, so it may be any that spreads keys well.
fn hash(key: Value) -> u64 {
    let (kind, bits): (u64, u64) = match key {
        Value::Nil => (0, 0),
        Value::Boolean(boolean) => (1, u64::from(boolean)),
        Value::Number(number) => (2, if number == 0.0 { 0 } else { number.to_bits() }),
        Value::String(string) => (3, string.0 as u64),
        Value::Table(table) => (4, table.0 as u64),
        Value::Function(function) => (5, function.0 as u64),
        Value::Userdata(userdata) => (6, userdata.0 as u64),
        Value::Thread(thread) => (7, thread.0 as u64),
    };
    let product = u128::from(bits ^ kind.wrapping_mul(0x9E37_79B9_7F4A_7C15)) * 0xA076_1D64_78BD_642F;
    (product as u64) ^ ((product >> 64) as u64)
}

/// The slot the key `n` takes where it is listed: n - 1, for a whole number n from 1.
fn listed_place(key: Value) -> Option<usize> {
    match key {
        Value::Number(number) if number >= 1.0 && number.fract() == 0.0 && number < usize::MAX as f64 => {
            Some(number as usize - 1)
        }
        _ => None,
    }
}

/// Adds a slot to an index of slots by their keys' hashes.
fn index(places: &mut HashTable<u32>, slots: &[Slot], place: usize) {
    places.insert_unique(hash(slots[place].key), place as u32, |&other| hash(slots[other as usize].key));
}

/// Takes a slot from an index of slots by their keys' hashes.
fn unindex(places: &mut HashTable<u32>, key: Value, place: usize) {
    if let Ok(entry) = places.find_entry(hash(key), |&other| other as usize == place) {
        entry.remove();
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
    pub const fn valid_key(key: Value) -> bool {
        is_key(key)
    }

    /// The value under a key, nil if there is none; a nil or NaN key has none (`rawget`).
    #[must_use]
    pub fn get(&self, key: Value) -> Value {
        if !is_key(key) {
            return Value::Nil;
        }
        self.live(key).map_or(Value::Nil, |place| self.slots[place].value)
    }

    /// Sets the value under a key, and nil removes it (`rawset`). A nil or NaN key is refused, even to set nil. A key
    /// is kept as first set, so -0 stays -0 as in Lua 5.0, where the reference's Fengari keeps it as 0.
    pub fn set(&mut self, key: Value, value: Value) -> Result<(), TableError> {
        if !is_key(key) {
            return Err(if key.is_nil() { TableError::IndexIsNil } else { TableError::IndexIsNaN });
        }
        if let Some(place) = self.live(key) {
            self.slots[place].value = value;
            if value.is_nil() {
                self.count -= 1;
                self.lookup.get_or_insert_default().removed.push(place as u32);
            }
        } else if !value.is_nil() {
            self.add(Slot { key, value });
        }
        Ok(())
    }

    /// The key and value after a key in the table's order, or the first for nil; none after the last (`next`). From
    /// a removed key, the first after it still in the table, until a new key is set.
    pub fn next(&self, key: Value) -> Result<Option<(Value, Value)>, TableError> {
        let start = if key.is_nil() {
            0
        } else {
            let found = if is_key(key) { self.place(key) } else { None };
            found.ok_or(TableError::InvalidKeyForNext)? + 1
        };
        let after = self.slots[start..].iter().find(|slot| slot.is_set());
        Ok(after.map(|slot| (slot.key, slot.value)))
    }

    /// The reference's length of a table, `#t` (`luaH_getn` in Fengari): a whole number n with t[n] set and t[n + 1]
    /// not, found by halving between 0 and one more than the count of keys. In a table with holes it may stop short
    /// of the first hole or go past it.
    #[must_use]
    pub fn border(&self) -> usize {
        let (mut low, mut high) = (0, self.count + 1);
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
        let walkable = self.walkable();
        self.slots.iter().zip(walkable).map(|(slot, walkable)| (slot.key, slot.value, walkable))
    }

    /// A table of slots as [`Table::slots`] gives them. None where a key cannot be one, a key in the table or one
    /// that can be walked on from is there twice, or a slot with a value is marked removed. A slot of a nil key is
    /// one whose key the collector freed, so it has no value and cannot be walked on from.
    pub(crate) fn from_slots(slots: &[(Value, Value, bool)], metatable: Option<TableId>) -> Option<Self> {
        let mut table = Self { metatable, ..Self::default() };
        let mut places = HashTable::new();
        for (place, &(key, value, walkable)) in slots.iter().enumerate() {
            let slot = Slot { key, value };
            table.slots.push(slot);
            if key.is_nil() && value.is_nil() && !walkable {
                continue;
            }
            if !is_key(key) || (walkable && slot.is_set()) {
                return None;
            }
            if !slot.is_set() && !walkable {
                continue;
            }
            if places.find(hash(key), |&other: &u32| table.slots[other as usize].key == key).is_some() {
                return None;
            }
            index(&mut places, &table.slots, place);
            if walkable {
                table.lookup.get_or_insert_default().removed.push(place as u32);
            }
        }
        table.count = table.slots.iter().filter(|slot| slot.is_set()).count();
        let walkable = table.walkable();
        let listed = |(place, slot): &(usize, &Slot)| {
            slot.key == Value::Number((place + 1) as f64) && (slot.is_set() || walkable[*place])
        };
        table.listed = table.slots.iter().enumerate().take_while(listed).count();
        if table.slots.len() - table.listed > LOOKED_THROUGH {
            places.retain(|&mut place| place as usize >= table.listed);
            table.lookup.get_or_insert_default().places = places;
        }
        Some(table)
    }

    /// The slots the table holds, those of removed keys among them, as the collector counts its size.
    pub(crate) const fn slot_count(&self) -> usize {
        self.slots.len()
    }

    /// Each key in the table and its value, in order.
    pub(crate) fn entries(&self) -> impl Iterator<Item = (Value, Value)> + '_ {
        self.slots.iter().filter(|slot| slot.is_set()).map(|slot| (slot.key, slot.value))
    }

    /// Forgets what the collector frees (`cleartablekeys`, `cleartablevalues`): where keys are weak, a key in the
    /// table that is `gone`, with its slot; where values are, the key of a value gone, removed as `t[k] = nil`
    /// removes it. A removed key gone loses its slot too: nothing holds it, so no walk stands on it.
    pub(crate) fn forget(&mut self, gone: impl Fn(Value) -> bool, weak_keys: bool, weak_values: bool) {
        if !weak_keys && !weak_values && self.slots.len() == self.count {
            return;
        }
        let indexed = self.indexed();
        for place in 0..self.slots.len() {
            let slot = self.slots[place];
            if slot.key.is_nil() {
                continue;
            }
            // A key gone is no number, so never listed.
            if (!slot.is_set() || weak_keys) && gone(slot.key) {
                self.count -= usize::from(slot.is_set());
                if let Some(lookup) = self.lookup.as_deref_mut().filter(|_| indexed) {
                    unindex(&mut lookup.places, slot.key, place);
                }
                self.slots[place] = Slot { key: Value::Nil, value: Value::Nil };
            } else if slot.is_set() && weak_values && gone(slot.value) {
                self.slots[place].value = Value::Nil;
                self.count -= 1;
                self.lookup.get_or_insert_default().removed.push(place as u32);
            }
        }
        if let Some(lookup) = self.lookup.as_deref_mut() {
            lookup.removed.retain(|&place| !self.slots[place as usize].key.is_nil());
        }
    }

    /// Whether keys past those listed are found by their hash.
    const fn indexed(&self) -> bool {
        self.slots.len() - self.listed > LOOKED_THROUGH
    }

    /// The slot of a key in the table.
    fn live(&self, key: Value) -> Option<usize> {
        if let Some(place) = listed_place(key).filter(|&place| place < self.listed) {
            return self.slots[place].is_set().then_some(place);
        }
        if self.indexed() {
            return self.place(key).filter(|&place| self.slots[place].is_set());
        }
        let unlisted = self.slots[self.listed..].iter().position(|slot| slot.key == key && slot.is_set());
        unlisted.map(|offset| self.listed + offset)
    }

    /// The slot of a key in the table or removed since the last new key.
    fn place(&self, key: Value) -> Option<usize> {
        if let Some(place) = listed_place(key).filter(|&place| place < self.listed) {
            return Some(place);
        }
        if self.indexed() {
            let places = &self.lookup.as_deref()?.places;
            return places.find(hash(key), |&place| self.slots[place as usize].key == key).map(|&place| place as usize);
        }
        let removed = self.removed();
        let walkable = |place: usize| removed.iter().any(|&other| other as usize == place);
        (self.listed..self.slots.len()).find(|&place| {
            let slot = self.slots[place];
            slot.key == key && (slot.is_set() || walkable(place))
        })
    }

    /// The slots of the keys removed since the last new key.
    fn removed(&self) -> &[u32] {
        self.lookup.as_deref().map_or(&[], |lookup| &lookup.removed)
    }

    /// For each slot, whether it is of a key removed since the last new key.
    fn walkable(&self) -> Vec<bool> {
        let mut walkable = vec![false; self.slots.len()];
        for &place in self.removed() {
            walkable[place as usize] = true;
        }
        walkable
    }

    /// Sets a new key last, once no removed key can be walked on from. The slots of removed keys are dropped once
    /// they outnumber the keys, keeping the order.
    fn add(&mut self, slot: Slot) {
        self.forget_removed();
        if self.slots.len() - self.count > self.count {
            self.compact();
        }
        if self.slots.len() == self.slots.capacity() {
            self.slots.reserve_exact(self.slots.len().max(1));
        }
        let place = self.slots.len();
        self.slots.push(slot);
        self.count += 1;
        if place == self.listed && slot.key == Value::Number((place + 1) as f64) {
            self.listed += 1;
        } else if place - self.listed == LOOKED_THROUGH {
            self.index_unlisted();
        } else if place - self.listed > LOOKED_THROUGH {
            let Self { slots, lookup, .. } = self;
            index(&mut lookup.get_or_insert_default().places, slots, place);
        }
    }

    /// Forgets the keys removed since the last new key, which can no longer be walked on from: a key listed no
    /// longer is, nor are those after it.
    fn forget_removed(&mut self) {
        let indexed = self.indexed();
        let Some(lookup) = self.lookup.as_deref_mut() else { return };
        let mut lowest = self.listed;
        for place in lookup.removed.drain(..).map(|place| place as usize) {
            if place < self.listed {
                lowest = lowest.min(place);
            } else if indexed {
                unindex(&mut lookup.places, self.slots[place].key, place);
            }
        }
        self.unlist(lowest);
        if !self.indexed() {
            self.lookup = None;
        }
    }

    /// Lists only the slots before `lowest`, finding the keys after it by their hash where there are more than are
    /// looked through: only when no removed key can be walked on from.
    fn unlist(&mut self, lowest: usize) {
        if lowest >= self.listed {
            return;
        }
        let first_unindexed = if self.indexed() { self.listed } else { self.slots.len() };
        self.listed = lowest;
        if !self.indexed() {
            return;
        }
        let Self { slots, lookup, .. } = self;
        let places = &mut lookup.get_or_insert_default().places;
        for place in lowest..first_unindexed {
            if slots[place].is_set() {
                index(places, slots, place);
            }
        }
    }

    /// Drops the slots of removed keys, keeping the order, and lists and finds the keys again.
    fn compact(&mut self) {
        self.slots.retain(Slot::is_set);
        self.slots.shrink_to(self.slots.len() * 2);
        let listed = |(place, slot): &(usize, &Slot)| slot.key == Value::Number((place + 1) as f64);
        self.listed = self.slots.iter().enumerate().take_while(listed).count();
        self.lookup = None;
        if self.indexed() {
            self.index_unlisted();
        }
    }

    /// Finds the keys past those listed by their hash, each in the table: only when no removed key can be walked on
    /// from.
    fn index_unlisted(&mut self) {
        let Self { slots, listed, lookup, .. } = self;
        let mut places = HashTable::with_capacity(slots.len() - *listed);
        for place in *listed..slots.len() {
            if slots[place].is_set() {
                index(&mut places, slots, place);
            }
        }
        lookup.get_or_insert_default().places = places;
    }
}
