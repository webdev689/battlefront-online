use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

use hashbrown::HashTable;

use crate::function::{Function, NativeClosure, NativeId, Upvalue, UpvalueId};
use crate::slots::Slots;
use crate::table::{Table, TableError};
use crate::userdata::Userdata;
use crate::value::{FunctionId, StringId, TableId, Value};

/// About the bytes Lua 5.0 built for 32 bits takes for each part (`sizestring`, `sizeof(Table)`, `sizeof(Node)`,
/// `sizeLclosure`, ...): the collector counts these, not what Rust allocates, so it collects at the same moments on
/// every machine.
pub(crate) mod size {
    pub const STRING: u64 = 17;
    pub const TABLE: u64 = 32;
    pub const ENTRY: u64 = 28;
    pub const CLOSURE: u64 = 28;
    pub const CLOSURE_UPVALUE: u64 = 4;
    pub const NATIVE: u64 = 16;
    pub const NATIVE_VALUE: u64 = 12;
    pub const UPVALUE: u64 = 24;
    pub const THREAD: u64 = 100;
    pub const STACK_SLOT: u64 = 12;
    pub const CALL: u64 = 24;
    pub const CODE: u64 = 72;
    pub const WORD: u64 = 4;
    pub const CONSTANT: u64 = 12;
    /// A userdata's header with the host's pointer, 32 bits on the game's Windows.
    pub const USERDATA: u64 = 20;
}

/// Where a Lua state's strings, tables, functions and upvalues live, each named by its place.
#[derive(Debug)]
pub struct Heap {
    strings: Strings,
    tables: Slots<Table>,
    functions: Slots<Function>,
    upvalues: Slots<Upvalue>,
    userdata: Slots<Userdata>,
    /// The bytes in use, as [`size`] counts them: what was live at the last collection and all made since
    /// (`nblocks`).
    pub(crate) in_use: u64,
    /// The bytes in use that set off the next collection (`GCthreshold`).
    pub(crate) threshold: u64,
    /// The most bytes in use the host lets a run reach.
    pub(crate) memory_limit: u64,
    /// The most bytes in use a run may reach now: the limit, or the reserve past it once the run has met the limit,
    /// until a collection leaves a sixteenth of the limit free.
    pub(crate) allowed: u64,
    /// The bytes in use passed those allowed since the run last looked.
    pub(crate) past_limit: bool,
    /// The run met the limit since the last collection, so values its error let go are collected at the next chance.
    pub(crate) collect_next: bool,
}

impl Default for Heap {
    fn default() -> Self {
        Self {
            strings: Strings::default(),
            tables: Slots::default(),
            functions: Slots::default(),
            upvalues: Slots::default(),
            userdata: Slots::default(),
            in_use: 0,
            threshold: 0,
            memory_limit: u64::MAX,
            allowed: u64::MAX,
            past_limit: false,
            collect_next: false,
        }
    }
}

impl Heap {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The string of these bytes, the same one each time, as Lua 5.0 keeps each string once.
    pub fn string(&mut self, bytes: &[u8]) -> Value {
        let (string, made) = self.strings.find_or_add(bytes);
        if made {
            self.charge(size::STRING + bytes.len() as u64);
        }
        Value::String(string)
    }

    /// The string of these bytes where one is held, made by nothing.
    pub(crate) fn held_string(&self, bytes: &[u8]) -> Option<Value> {
        self.strings.find(bytes).map(Value::String)
    }

    /// The bytes of a string.
    #[must_use]
    pub fn bytes(&self, string: StringId) -> &[u8] {
        &self.strings.texts[string.0]
    }

    /// A new, empty table.
    pub fn new_table(&mut self) -> TableId {
        self.charge(size::TABLE);
        TableId(self.tables.add(Table::default()))
    }

    #[must_use]
    pub fn table(&self, table: TableId) -> &Table {
        &self.tables[table.0]
    }

    /// A table to change. A key set through [`Heap::set`] is counted as the collector counts what is made.
    pub fn table_mut(&mut self, table: TableId) -> &mut Table {
        &mut self.tables[table.0]
    }

    /// Sets a table's value under a key, as [`Table::set`] does, counting the slot a new key takes.
    ///
    /// # Errors
    ///
    /// Where the key is nil or NaN.
    pub fn set(&mut self, table: TableId, key: Value, value: Value) -> Result<(), TableError> {
        let table = &mut self.tables[table.0];
        let before = table.slot_count();
        table.set(key, value)?;
        let grown = table.slot_count().saturating_sub(before);
        self.charge(size::ENTRY * grown as u64);
        Ok(())
    }

    pub fn new_function(&mut self, function: Function) -> FunctionId {
        self.charge(function_size(&function));
        FunctionId(self.functions.add(function))
    }

    #[must_use]
    pub fn function(&self, function: FunctionId) -> &Function {
        &self.functions[function.0]
    }

    pub fn function_mut(&mut self, function: FunctionId) -> &mut Function {
        &mut self.functions[function.0]
    }

    pub(crate) fn new_upvalue(&mut self, upvalue: Upvalue) -> UpvalueId {
        self.charge(size::UPVALUE);
        UpvalueId(self.upvalues.add(upvalue))
    }

    pub(crate) fn upvalue(&self, upvalue: UpvalueId) -> Upvalue {
        self.upvalues[upvalue.0]
    }

    pub(crate) fn upvalue_mut(&mut self, upvalue: UpvalueId) -> &mut Upvalue {
        &mut self.upvalues[upvalue.0]
    }

    /// Counts bytes made since the last collection, marking where they pass the limit.
    pub(crate) const fn charge(&mut self, bytes: u64) {
        self.in_use = self.in_use.saturating_add(bytes);
        if self.in_use > self.allowed {
            self.past_limit = true;
        }
    }

    /// Each string in its place, as a saved state keeps them, and the tables, functions and upvalues alike.
    pub(crate) const fn strings(&self) -> &Slots<Box<[u8]>> {
        &self.strings.texts
    }

    pub(crate) const fn tables(&self) -> &Slots<Table> {
        &self.tables
    }

    pub(crate) const fn functions(&self) -> &Slots<Function> {
        &self.functions
    }

    pub(crate) const fn upvalues(&self) -> &Slots<Upvalue> {
        &self.upvalues
    }

    pub(crate) const fn userdata(&self) -> &Slots<Userdata> {
        &self.userdata
    }

    pub(crate) const fn userdata_mut(&mut self) -> &mut Slots<Userdata> {
        &mut self.userdata
    }

    /// A heap of these strings, each in its place. None where a string is there twice, as each is kept once.
    pub(crate) fn with_strings(texts: Slots<Box<[u8]>>) -> Option<Self> {
        let mut strings = Strings { texts, ..Strings::default() };
        for (place, text) in strings.texts.live() {
            let hash = strings.hashing.hash_one(text);
            let texts = &strings.texts;
            if strings.places.find(hash, |&other| *texts[other] == **text).is_some() {
                return None;
            }
            let hashing = &strings.hashing;
            strings.places.insert_unique(hash, place, |&place| hashing.hash_one(&*texts[place]));
        }
        Some(Self { strings, ..Self::default() })
    }

    /// Gives the heap its tables, functions, upvalues and userdata, each in its place.
    pub(crate) fn set_parts(&mut self, parts: (Slots<Table>, Slots<Function>, Slots<Upvalue>, Slots<Userdata>)) {
        (self.tables, self.functions, self.upvalues, self.userdata) = parts;
    }

    pub(crate) fn tables_mut(&mut self) -> &mut [Table] {
        self.tables.items_mut()
    }

    pub(crate) fn upvalues_mut(&mut self) -> &mut [Upvalue] {
        self.upvalues.items_mut()
    }

    /// Frees each part not marked, its place given to the next made of its kind.
    pub(crate) fn sweep(&mut self, marks: &Marks) {
        self.strings.sweep(&marks.strings);
        self.tables.sweep(&marks.tables, Table::default);
        self.functions.sweep(&marks.functions, free_function);
        self.upvalues.sweep(&marks.upvalues, || Upvalue::Closed(Value::Nil));
        self.userdata.sweep(&marks.userdata, Userdata::default);
    }
}

/// Which parts of each kind a collection found live, by place.
#[derive(Debug, Default)]
pub(crate) struct Marks {
    pub strings: Vec<bool>,
    pub tables: Vec<bool>,
    pub functions: Vec<bool>,
    pub upvalues: Vec<bool>,
    pub userdata: Vec<bool>,
}

/// What a freed function's place holds: a native that is none, never called, as nothing names the place.
pub(crate) fn free_function() -> Function {
    Function::Native(NativeClosure { native: NativeId(usize::MAX), upvalues: Vec::new() })
}

/// The bytes a function takes, as [`size`] counts them.
pub(crate) fn function_size(function: &Function) -> u64 {
    match function {
        Function::Lua(closure) => size::CLOSURE + size::CLOSURE_UPVALUE * closure.upvalues.len() as u64,
        Function::Native(native) => size::NATIVE + size::NATIVE_VALUE * native.upvalues.len() as u64,
    }
}

/// Each string once, found by its bytes. The hash only finds; nothing is ever walked in its order.
#[derive(Debug, Default)]
struct Strings {
    texts: Slots<Box<[u8]>>,
    places: HashTable<usize>,
    hashing: BuildHasherDefault<DefaultHasher>,
}

impl Strings {
    /// The string of these bytes, if there is one.
    fn find(&self, bytes: &[u8]) -> Option<StringId> {
        self.find_hashed(self.hashing.hash_one(bytes), bytes)
    }

    fn find_hashed(&self, hash: u64, bytes: &[u8]) -> Option<StringId> {
        let texts = &self.texts;
        self.places.find(hash, |&place| *texts[place] == *bytes).map(|&place| StringId(place))
    }

    /// The string of these bytes, and whether it was made now.
    fn find_or_add(&mut self, bytes: &[u8]) -> (StringId, bool) {
        let hash = self.hashing.hash_one(bytes);
        if let Some(string) = self.find_hashed(hash, bytes) {
            return (string, false);
        }
        let place = self.texts.add(bytes.into());
        let (texts, hashing) = (&self.texts, &self.hashing);
        self.places.insert_unique(hash, place, |&place| hashing.hash_one(&*texts[place]));
        (StringId(place), true)
    }

    /// Frees each string not marked, no longer found by its bytes.
    fn sweep(&mut self, kept: &[bool]) {
        for (place, text) in self.texts.items().iter().enumerate() {
            if !kept[place]
                && let Ok(found) = self.places.find_entry(self.hashing.hash_one(text), |&other| other == place)
            {
                found.remove();
            }
        }
        self.texts.sweep(kept, Box::default);
    }
}
