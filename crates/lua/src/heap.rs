use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

use hashbrown::HashTable;

use crate::function::{Function, Upvalue, UpvalueId};
use crate::table::Table;
use crate::value::{FunctionId, StringId, TableId, Value};

/// Where a Lua state's strings, tables, functions and upvalues live, each named by its place.
#[derive(Debug, Default)]
pub struct Heap {
    strings: Strings,
    tables: Vec<Table>,
    functions: Vec<Function>,
    upvalues: Vec<Upvalue>,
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

    pub fn new_function(&mut self, function: Function) -> FunctionId {
        self.functions.push(function);
        FunctionId(self.functions.len() - 1)
    }

    #[must_use]
    pub fn function(&self, function: FunctionId) -> &Function {
        &self.functions[function.0]
    }

    pub fn function_mut(&mut self, function: FunctionId) -> &mut Function {
        &mut self.functions[function.0]
    }

    /// Each string in its place, as a saved state keeps them, and the tables, functions and upvalues alike.
    pub(crate) fn strings(&self) -> &[Box<[u8]>] {
        &self.strings.texts
    }

    pub(crate) fn tables(&self) -> &[Table] {
        &self.tables
    }

    pub(crate) fn functions(&self) -> &[Function] {
        &self.functions
    }

    pub(crate) fn upvalues(&self) -> &[Upvalue] {
        &self.upvalues
    }

    /// A heap of these strings, each in its place. None where a string is there twice, as each is kept once.
    pub(crate) fn with_strings(strings: &[Box<[u8]>]) -> Option<Self> {
        let mut heap = Self::default();
        for (place, text) in strings.iter().enumerate() {
            if heap.strings.find_or_add(text).0 != place {
                return None;
            }
        }
        Some(heap)
    }

    /// Gives the heap its tables, functions and upvalues, each in its place.
    pub(crate) fn set_parts(&mut self, tables: Vec<Table>, functions: Vec<Function>, upvalues: Vec<Upvalue>) {
        (self.tables, self.functions, self.upvalues) = (tables, functions, upvalues);
    }

    pub(crate) fn new_upvalue(&mut self, upvalue: Upvalue) -> UpvalueId {
        self.upvalues.push(upvalue);
        UpvalueId(self.upvalues.len() - 1)
    }

    pub(crate) fn upvalue(&self, upvalue: UpvalueId) -> Upvalue {
        self.upvalues[upvalue.0]
    }

    pub(crate) fn upvalue_mut(&mut self, upvalue: UpvalueId) -> &mut Upvalue {
        &mut self.upvalues[upvalue.0]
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
