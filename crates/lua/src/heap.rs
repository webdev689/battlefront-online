use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

use hashbrown::HashTable;

use crate::table::Table;
use crate::value::{StringId, TableId, Value};

/// Where a Lua state's strings and tables live, each named by its place.
#[derive(Debug, Default)]
pub struct Heap {
    strings: Strings,
    tables: Vec<Table>,
}

impl Heap {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The string of these bytes, the same one each time, as Lua 5.0 keeps each string once.
    pub fn string(&mut self, bytes: &[u8]) -> Value {
        Value::String(self.strings.find_or_add(bytes))
    }

    /// The bytes of a string.
    #[must_use]
    pub fn bytes(&self, string: StringId) -> &[u8] {
        &self.strings.texts[string.0]
    }

    /// A new, empty table.
    pub fn new_table(&mut self) -> TableId {
        self.tables.push(Table::default());
        TableId(self.tables.len() - 1)
    }

    #[must_use]
    pub fn table(&self, table: TableId) -> &Table {
        &self.tables[table.0]
    }

    pub fn table_mut(&mut self, table: TableId) -> &mut Table {
        &mut self.tables[table.0]
    }
}

/// Each string once, found by its bytes. The hash only finds; nothing is ever walked in its order.
#[derive(Debug, Default)]
struct Strings {
    texts: Vec<Box<[u8]>>,
    places: HashTable<usize>,
    hashing: BuildHasherDefault<DefaultHasher>,
}

impl Strings {
    fn find_or_add(&mut self, bytes: &[u8]) -> StringId {
        let hash = self.hashing.hash_one(bytes);
        let texts = &self.texts;
        if let Some(&place) = self.places.find(hash, |&place| *texts[place] == *bytes) {
            return StringId(place);
        }
        let place = self.texts.len();
        self.texts.push(bytes.into());
        let (texts, hashing) = (&self.texts, &self.hashing);
        self.places.insert_unique(hash, place, |&place| hashing.hash_one(&*texts[place]));
        StringId(place)
    }
}
