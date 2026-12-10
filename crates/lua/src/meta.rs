use crate::error::LuaError;
use crate::machine::Machine;
use crate::table::{Table, TableError};
use crate::value::{TableId, Value};

/// The most tables a chain of `__index` or `__newindex` passes through (`MAXTAGLOOP`).
const MAX_TAG_LOOP: usize = 100;

/// The events a metatable answers, in 5.0's order (`TMS`), and each one's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Event {
    Index,
    NewIndex,
    Gc,
    Mode,
    Equal,
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    Negate,
    LessThan,
    LessEqual,
    Concatenate,
    Call,
}

impl Event {
    pub const ALL: [Self; 15] = [
        Self::Index,
        Self::NewIndex,
        Self::Gc,
        Self::Mode,
        Self::Equal,
        Self::Add,
        Self::Subtract,
        Self::Multiply,
        Self::Divide,
        Self::Power,
        Self::Negate,
        Self::LessThan,
        Self::LessEqual,
        Self::Concatenate,
        Self::Call,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Index => "__index",
            Self::NewIndex => "__newindex",
            Self::Gc => "__gc",
            Self::Mode => "__mode",
            Self::Equal => "__eq",
            Self::Add => "__add",
            Self::Subtract => "__sub",
            Self::Multiply => "__mul",
            Self::Divide => "__div",
            Self::Power => "__pow",
            Self::Negate => "__unm",
            Self::LessThan => "__lt",
            Self::LessEqual => "__le",
            Self::Concatenate => "__concat",
            Self::Call => "__call",
        }
    }
}

/// A value read or written through metatables: done, or a metamethod to call with these arguments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Reach {
    Value(Value),
    Call(Value, [Value; 3]),
}

impl Machine {
    /// A value's metatable: only tables and userdata have them in 5.0.
    pub(crate) fn metatable_of(&self, value: Value) -> Option<TableId> {
        match value {
            Value::Table(table) => self.heap.table(table).metatable(),
            Value::Userdata(userdata) => self.heap.userdata()[userdata.0].metatable,
            _ => None,
        }
    }

    /// The metamethod of a metatable for an event, if it has one (`fasttm`).
    pub(crate) fn event_in(&self, metatable: Option<TableId>, event: Event) -> Option<Value> {
        let name = self.event_names[event as usize];
        Some(self.heap.table(metatable?).get(name)).filter(|found| !found.is_nil())
    }

    /// A value's metamethod for an event, or nil (`luaT_gettmbyobj`).
    pub(crate) fn metamethod(&self, value: Value, event: Event) -> Value {
        self.event_in(self.metatable_of(value), event).unwrap_or(Value::Nil)
    }

    /// `object[key]` as 5.0 reads it (`luaV_gettable`): a table's own value, or through `__index`, a table to look in
    /// or a function to call. The register holding the object, if it is one, names it in an error.
    pub(crate) fn index(&mut self, object: Value, key: Value, register: Option<usize>) -> Result<Reach, LuaError> {
        let (mut current, mut register) = (object, register);
        for _ in 0..MAX_TAG_LOOP + 2 {
            let metamethod = if let Value::Table(table) = current {
                let found = self.heap.table(table).get(key);
                if !found.is_nil() {
                    return Ok(Reach::Value(found));
                }
                match self.event_in(self.heap.table(table).metatable(), Event::Index) {
                    Some(metamethod) => metamethod,
                    None => return Ok(Reach::Value(Value::Nil)),
                }
            } else {
                let metamethod = self.metamethod(current, Event::Index);
                if metamethod.is_nil() {
                    return Err(self.type_error(current, register, "index"));
                }
                metamethod
            };
            if matches!(metamethod, Value::Function(_)) {
                return Ok(Reach::Call(metamethod, [current, key, Value::Nil]));
            }
            (current, register) = (metamethod, None);
        }
        Err(self.runtime_error("loop in gettable"))
    }

    /// `object[key] = value` as 5.0 writes it (`luaV_settable`): into a table that has the key, or has no
    /// `__newindex`; else through `__newindex`, a table to write in or a function to call.
    pub(crate) fn new_index(
        &mut self,
        object: Value,
        key: Value,
        value: Value,
        register: Option<usize>,
    ) -> Result<Reach, LuaError> {
        let (mut current, mut register) = (object, register);
        for _ in 0..=MAX_TAG_LOOP {
            let metamethod = if let Value::Table(table) = current {
                let found = self.heap.table(table).get(key);
                let metamethod = self.event_in(self.heap.table(table).metatable(), Event::NewIndex);
                match metamethod {
                    // A nil or NaN key is refused before any `__newindex`, as 5.0's `luaH_set` refuses it first.
                    Some(metamethod) if found.is_nil() && Table::valid_key(key) => metamethod,
                    _ => {
                        self.set_raw(table, key, value)?;
                        return Ok(Reach::Value(Value::Nil));
                    }
                }
            } else {
                let metamethod = self.metamethod(current, Event::NewIndex);
                if metamethod.is_nil() {
                    return Err(self.type_error(current, register, "index"));
                }
                metamethod
            };
            if matches!(metamethod, Value::Function(_)) {
                return Ok(Reach::Call(metamethod, [current, key, value]));
            }
            (current, register) = (metamethod, None);
        }
        Err(self.runtime_error("loop in settable"))
    }

    /// `table[key] = value` without metatables, refused in 5.0's words for a nil or NaN key.
    pub(crate) fn set_raw(&mut self, table: TableId, key: Value, value: Value) -> Result<(), LuaError> {
        match self.heap.set(table, key, value) {
            Ok(()) => Ok(()),
            Err(error @ (TableError::IndexIsNil | TableError::IndexIsNaN | TableError::InvalidKeyForNext)) => {
                Err(self.runtime_error(&error.to_string()))
            }
        }
    }
}
