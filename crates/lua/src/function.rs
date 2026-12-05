use std::sync::Arc;

use crate::chunk::Proto;
use crate::error::LuaError;
use crate::machine::Machine;
use crate::value::{FunctionId, TableId, ThreadId, Value};

/// A function: one of a chunk's, closed over its upvalues, or one of Rust's given to Lua.
#[derive(Debug, Clone)]
pub enum Function {
    Lua(Closure),
    Native(NativeClosure),
}

/// A function of a chunk with its upvalues and the table it finds globals in (`LClosure`).
#[derive(Debug, Clone)]
pub struct Closure {
    pub code: Arc<Code>,
    pub upvalues: Vec<UpvalueId>,
    pub environment: TableId,
}

/// A function of a chunk made ready to run: its constants as values, and the functions inside it alike.
#[derive(Debug)]
pub struct Code {
    pub proto: Arc<Proto>,
    pub constants: Box<[Value]>,
    pub functions: Box<[Arc<Code>]>,
}

/// A Rust function given to Lua, named by its place among the machine's natives, so a saved state names it the same
/// way, with values of its own (`CClosure`).
#[derive(Debug, Clone)]
pub struct NativeClosure {
    pub native: NativeId,
    pub upvalues: Vec<Value>,
}

/// A Rust function Lua can call: given the machine, the function called and its arguments, it returns its results, or
/// yields them.
pub type NativeFunction = fn(&mut Machine, FunctionId, Vec<Value>) -> Result<Outcome, LuaError>;

/// What a native does on its return.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Returns these results to its caller.
    Return(Vec<Value>),
    /// Suspends the thread running it, giving these values to whoever resumed it; the values the thread is resumed
    /// with become the native's results.
    Yield(Vec<Value>),
    /// Calls a function with these arguments, protected: its results come back after `true`, or an error as `false`
    /// and the error, as `pcall` gives them. With a handler, as `xpcall` has, the error is what the handler returns
    /// for it.
    CallProtected { function: Value, arguments: Vec<Value>, handler: Option<Value> },
}

/// A native among the machine's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NativeId(pub(crate) usize);

/// A local variable a closure has kept: while its function runs, its register; then its own value (`UpVal`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Upvalue {
    Open { thread: ThreadId, slot: usize },
    Closed(Value),
}

/// An upvalue in the heap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UpvalueId(pub(crate) usize);
