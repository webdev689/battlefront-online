/// A Lua 5.0 value. Every number is a double, as in 5.0. What is more than a number lives in the [`Heap`](crate::Heap)
/// and is named here by number, so a value is copied freely and equal values compare equal as Lua's `rawequal` has
/// them: numbers by value (0 and -0 are one, NaN is no value's equal), the rest by what they name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    Nil,
    Boolean(bool),
    Number(f64),
    String(StringId),
    Table(TableId),
    Function(FunctionId),
    Userdata(UserdataId),
    Thread(ThreadId),
}

impl Value {
    /// The name `type` gives the value in Lua.
    #[must_use]
    pub const fn type_name(self) -> &'static str {
        match self {
            Self::Nil => "nil",
            Self::Boolean(_) => "boolean",
            Self::Number(_) => "number",
            Self::String(_) => "string",
            Self::Table(_) => "table",
            Self::Function(_) => "function",
            Self::Userdata(_) => "userdata",
            Self::Thread(_) => "thread",
        }
    }

    #[must_use]
    pub const fn is_nil(self) -> bool {
        matches!(self, Self::Nil)
    }
}

/// A string in the heap. Each string is kept once, so two strings are equal exactly when they name the same one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StringId(pub(crate) usize);

/// A table in the heap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TableId(pub(crate) usize);

/// A function in the heap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FunctionId(pub(crate) usize);

/// A userdata in the heap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UserdataId(pub(crate) usize);

/// A thread, a coroutine, in the heap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ThreadId(pub(crate) usize);
