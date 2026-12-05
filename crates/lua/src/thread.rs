use std::sync::Arc;

use crate::function::{Code, UpvalueId};
use crate::value::{FunctionId, Value};

/// A thread of Lua, a coroutine: its stack of values and its calls, each a record rather than Rust's own stack, so a
/// thread can stop anywhere and be saved.
#[derive(Debug, Default)]
pub struct Thread {
    pub(crate) stack: Vec<Value>,
    /// Where values of a count known only when run end: a call's arguments or results (`L->top`).
    pub(crate) top: usize,
    pub(crate) frames: Vec<Frame>,
    /// The upvalues still in this thread's registers, by register, lowest first (`L->openupval`).
    pub(crate) open: Vec<(usize, UpvalueId)>,
    pub(crate) status: Status,
    /// Where the values the thread is resumed with go: the results of the native that yielded.
    pub(crate) waiting: Option<Returns>,
}

/// Where a thread stands, as `coroutine.status` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    /// Not yet started, or yielded: it may be resumed.
    #[default]
    Suspended,
    Running,
    /// It resumed another, and waits on it.
    Normal,
    /// It returned or failed: it runs no more.
    Dead,
}

/// A call of a chunk's function, running or waiting on one it made (`CallInfo`).
#[derive(Debug, Clone)]
pub(crate) struct Frame {
    pub closure: FunctionId,
    pub code: Arc<Code>,
    /// Where register 0 is in the stack; the function called sits just below.
    pub base: usize,
    /// The next instruction.
    pub pc: usize,
    pub returns: Returns,
    /// A native or the host called it, not a chunk's function: in 5.0 a call of its own lies below it.
    pub called_by_native: bool,
    /// The calls it took the place of by `return f(...)` (`tailcalls`).
    pub tail_calls: usize,
    /// Called as 5.0 calls through `luaD_call`, which counts a call of C (`nCcalls`): a metamethod, a protected call
    /// or a step of `for ... in`. No thread yields from beneath one.
    pub boundary: bool,
}

impl Frame {
    /// The first place past the frame's registers, where it puts what it calls on its own account.
    pub fn top(&self) -> usize {
        self.base + self.code.proto.registers
    }
}

/// Where a call's results go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Returns {
    /// Into the caller's stack from this place: as many as given, filled with nil, or all of them, the thread's top
    /// set after them; then the caller goes on as `then` says.
    Values { slot: usize, count: Option<usize>, then: Then },
    /// To the host, ending its run.
    Host,
    /// As `pcall` gives them: true, then the results from this place, as many as given or all; then as `then` says.
    Protected { slot: usize, count: Option<usize>, then: Then },
}

/// What the caller does once a call it made for an instruction has returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Then {
    Nothing,
    /// A comparison's metamethod answered at this place: the jump after it is taken when the answer's truth, turned
    /// over if `negate`, is `expect` (`OP_EQ`, `OP_LT`, `OP_LE`).
    Compare {
        slot: usize,
        expect: bool,
        negate: bool,
    },
    /// A `for ... in` step: the loop ends when the first variable, at this place, is nil (`OP_TFORLOOP`).
    GenericFor {
        slot: usize,
    },
    /// A concatenation goes on over the registers b to `last`, `total` values, its result then put in a
    /// (`luaV_concat`, `OP_CONCAT`).
    Concat {
        a: usize,
        b: usize,
        total: usize,
        last: usize,
    },
}

/// How a resumed thread stopped.
#[derive(Debug, Clone, PartialEq)]
pub enum Resumed {
    Yielded(Vec<Value>),
    Returned(Vec<Value>),
}
