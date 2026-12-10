use std::sync::Arc;

use crate::chunk::Proto;
use crate::collect::code_size;
use crate::error::{LuaError, position, register_name};
use crate::function::{Closure, Code, Function, NativeClosure, NativeFunction, NativeId};
use crate::heap::{Heap, size};
use crate::host::Host;
use crate::library::Draws;
use crate::memory::MEMORY_MESSAGE;
use crate::meta::Event;
use crate::slots::Slots;
use crate::thread::{Frame, Resumed, Returns, Status, Then, Thread};
use crate::value::{TableId, ThreadId, Value};

/// How many steps a call from the host may run, counted in 5.0's instructions: the reference's 50 million.
pub const RUN_LIMIT: u64 = 50_000_000;

/// The reference's words when a run passes its limit (`TOO_LONG` in `lua.js`).
const TOO_LONG: &str = "script ran too long without yielding (a loop that never ends?)";

/// The most runs one inside another: a native calling Lua, which calls a native calling Lua, and so on
/// (`LUA_MAXCCALLS`).
pub(crate) const MAX_RUNS: usize = 200;

/// A Lua state: its heap, its threads, its globals and the natives it may call.
#[derive(Debug)]
pub struct Machine {
    pub heap: Heap,
    pub(crate) threads: Slots<Thread>,
    /// The thread running, or last to run.
    pub(crate) current: ThreadId,
    /// The length `table.setn` gave each table without an `n` (5.0's `sizes`, held in its registry): its keys
    /// weak, so a table is not kept by its length.
    pub(crate) sizes: TableId,
    /// The values the host keeps (5.0's registry, `LUA_REGISTRYINDEX`).
    pub(crate) registry: TableId,
    /// What `print` wrote, until the host takes it.
    pub(crate) output: Vec<u8>,
    /// Where `math.random` takes its numbers, once the math library is opened.
    pub(crate) draws: Option<Draws>,
    pub(crate) natives: Vec<(&'static str, NativeFunction)>,
    /// The names of the metatables' events, as strings, by [`Event`].
    pub(crate) event_names: [Value; Event::ALL.len()],
    /// What a script meets for want of memory, as a string.
    pub(crate) memory_message: Value,
    /// The runs under way, the latest last: the frame each began above, and whether it may yield.
    runs: Vec<Run>,
    steps: u64,
    limit: u64,
    /// Over its limit, a run fails at every step, so a `pcall` that catches the error cannot run on.
    tripped: bool,
    /// A native is running, not a chunk's function: in 5.0 it is a call of its own, so an error it raises has no
    /// line of a chunk.
    pub(crate) native_running: bool,
    /// The running native was called by a chunk's function, not by another native or the host.
    pub(crate) native_from_lua: bool,
    /// The next function called is called by a native or the host.
    pub(crate) calling_from_native: bool,
    /// The next function called is called as 5.0 calls through `luaD_call` (see [`Frame::boundary`]).
    pub(crate) calling_boundary: bool,
    /// The natives running, the latest last.
    pub(crate) natives_under_way: Vec<UnderWay>,
    /// What the host's calls and resumes under way were given, held for the collector until each returns.
    pub(crate) held: Vec<Value>,
    /// What the host gives its natives.
    pub(crate) host: Host,
}

/// A native running: the thread it runs in, where its arguments end there, and whether it holds values on Rust's
/// stack that the collector does not see, as most do.
#[derive(Debug, Clone, Copy)]
pub(crate) struct UnderWay {
    pub thread: ThreadId,
    pub top: usize,
    pub holding: bool,
}

#[derive(Debug, Clone, Copy)]
struct Run {
    floor: usize,
    resumable: bool,
}

/// How a run stopped.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Stop {
    Returned(Vec<Value>),
    Yielded(Vec<Value>),
}

impl Default for Machine {
    fn default() -> Self {
        Self::new()
    }
}

impl Machine {
    /// A machine with empty globals and its main thread.
    #[must_use]
    pub fn new() -> Self {
        let mut heap = Heap::new();
        let globals = heap.new_table();
        let event_names = Event::ALL.map(|event| heap.string(event.name().as_bytes()));
        let memory_message = heap.string(MEMORY_MESSAGE);
        let sizes = heap.new_table();
        let (mode, keys) = (heap.string(b"__mode"), heap.string(b"k"));
        let _ = heap.set(sizes, mode, keys);
        heap.table_mut(sizes).set_metatable(Some(sizes));
        let registry = heap.new_table();
        let _ = heap.set(registry, Value::Number(0.0), Value::Number(0.0));
        let mut threads = Slots::default();
        threads.add(Thread { status: Status::Running, ..Thread::new(globals) });
        heap.charge(size::THREAD);
        heap.threshold = 4 * heap.in_use;
        Self {
            heap,
            threads,
            current: ThreadId(0),
            sizes,
            registry,
            output: Vec::new(),
            draws: None,
            natives: Vec::new(),
            event_names,
            memory_message,
            runs: Vec::new(),
            steps: 0,
            limit: RUN_LIMIT,
            tripped: false,
            native_running: false,
            native_from_lua: false,
            calling_from_native: false,
            calling_boundary: false,
            natives_under_way: Vec::new(),
            held: Vec::new(),
            host: Host::default(),
        }
    }

    /// The running thread's table of globals.
    #[must_use]
    pub fn globals(&self) -> TableId {
        self.thread().globals
    }

    /// What `print` wrote since last taken.
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.output)
    }

    /// The string of these bytes.
    pub fn string(&mut self, bytes: impl AsRef<[u8]>) -> Value {
        self.heap.string(bytes.as_ref())
    }

    /// Sets a global, without metatables.
    pub fn set_global(&mut self, name: &str, value: Value) {
        let key = self.string(name);
        let _ = self.heap.table_mut(self.globals()).set(key, value);
    }

    /// A global, without metatables.
    pub fn global(&mut self, name: &str) -> Value {
        let key = self.string(name);
        self.heap.table(self.globals()).get(key)
    }

    /// Gives Lua a native, by a name for whoever reads a saved state.
    pub fn register_native(&mut self, name: &'static str, function: NativeFunction) -> NativeId {
        self.natives.push((name, function));
        NativeId(self.natives.len() - 1)
    }

    /// A native as a function value, with values of its own.
    pub fn native_function(&mut self, native: NativeId, upvalues: Vec<Value>) -> Value {
        Value::Function(self.heap.new_function(Function::Native(NativeClosure { native, upvalues })))
    }

    /// The native a function value runs. A native that makes functions of another keeps the other as a function
    /// among its values, not by its place among the natives, which a machine a state is restored into may not share.
    pub(crate) fn native_of(&self, value: Value) -> Option<NativeId> {
        match value {
            Value::Function(function) => match self.heap.function(function) {
                Function::Native(native) => Some(native.native),
                Function::Lua(_) => None,
            },
            _ => None,
        }
    }

    /// Sets how many steps a call from the host may run.
    pub const fn set_run_limit(&mut self, steps: u64) {
        self.limit = steps;
    }

    /// A chunk's function, ready to call, finding its globals in `environment` or else the machine's. A chunk that
    /// names no source takes `name`.
    pub fn load(&mut self, mut proto: Proto, name: &[u8], environment: Option<TableId>) -> Value {
        if proto.source.is_none() {
            name_functions(&mut proto, &Arc::from(name));
        }
        let code = self.ready(Arc::new(proto));
        let environment = environment.unwrap_or_else(|| self.globals());
        let closure = Closure { code, upvalues: Vec::new(), environment };
        Value::Function(self.heap.new_function(Function::Lua(closure)))
    }

    /// A chunk's function with its constants made values, and its functions alike.
    fn ready(&mut self, proto: Arc<Proto>) -> Arc<Code> {
        let constants = proto.constants.iter().map(|constant| self.constant_value(constant)).collect();
        let functions = proto.functions.iter().map(|inner| self.ready(Arc::clone(inner))).collect();
        let code = Code { proto, constants, functions };
        self.heap.charge(code_size(&code));
        Arc::new(code)
    }

    fn constant_value(&mut self, constant: &crate::chunk::Constant) -> Value {
        use crate::chunk::Constant;
        match constant {
            Constant::Nil => Value::Nil,
            Constant::Boolean(boolean) => Value::Boolean(*boolean),
            Constant::Number(number) => Value::Number(*number),
            Constant::String(bytes) => self.heap.string(bytes),
        }
    }

    /// Calls a function from the host on the running thread, and gives its results (`lua_pcall`). An error leaves
    /// the thread as it was before the call. The function and arguments are held from the collector until it
    /// returns, and what it gives until the next run: a value held longer is kept with [`Machine::keep`].
    pub fn call(&mut self, function: Value, arguments: &[Value]) -> Result<Vec<Value>, LuaError> {
        self.begin_run()?;
        let held = self.held.len();
        self.held.push(function);
        self.held.extend_from_slice(arguments);
        let slot = self.thread().frames.last().map_or(0, Frame::top);
        let floor = self.thread().frames.len();
        self.place(slot, &[function]);
        self.place(slot + 1, arguments);
        self.runs.push(Run { floor, resumable: false });
        let native_running = std::mem::replace(&mut self.native_running, false);
        self.calling_from_native = true;
        let result =
            match self.call_at(slot, arguments.len(), Returns::Values { slot, count: None, then: Then::Host }, None) {
                Ok(None) => self.execute(floor),
                Ok(Some(stop)) => Ok(stop),
                Err(error) => Err(error),
            };
        self.native_running = native_running;
        self.runs.pop();
        let result = self.ended(result);
        self.held.truncate(held);
        match result {
            Ok(Stop::Returned(values)) => Ok(values),
            Ok(Stop::Yielded(_)) => Err(self.message("attempt to yield across metamethod/C-call boundary")),
            Err(error) => {
                self.close_upvalues(slot);
                self.thread_mut().frames.truncate(floor);
                Err(error)
            }
        }
    }

    /// A new thread, to run a function when first resumed, finding globals where the running thread does
    /// (`lua_newthread`). Kept by nothing until Lua holds it: the host keeps one with [`Machine::keep`].
    pub fn new_thread(&mut self, function: Value) -> ThreadId {
        let globals = self.globals();
        self.heap.charge(size::THREAD + size::STACK_SLOT);
        ThreadId(self.threads.add(Thread { stack: vec![function], top: 1, ..Thread::new(globals) }))
    }

    /// Where a thread stands.
    #[must_use]
    pub fn status(&self, thread: ThreadId) -> Status {
        self.threads[thread.0].status
    }

    /// The thread running, or last to run.
    #[must_use]
    pub const fn running(&self) -> ThreadId {
        self.current
    }

    /// Runs a thread until it yields or ends (`lua_resume`): its function is called with the arguments the first
    /// time, and later they are what its yield returns. An error ends the thread. The arguments are held as
    /// [`Machine::call`] holds them.
    pub fn resume(&mut self, thread: ThreadId, arguments: &[Value]) -> Result<Resumed, LuaError> {
        match self.threads[thread.0].status {
            Status::Dead => return Err(self.message("cannot resume dead coroutine")),
            Status::Running | Status::Normal => return Err(self.message("cannot resume non-suspended coroutine")),
            Status::Suspended => {}
        }
        self.begin_run()?;
        let held = self.held.len();
        self.held.extend_from_slice(arguments);
        let previous = self.current;
        self.threads[previous.0].status = Status::Normal;
        self.current = thread;
        self.thread_mut().status = Status::Running;
        self.runs.push(Run { floor: 0, resumable: true });
        let native_running = std::mem::replace(&mut self.native_running, false);
        let waiting = self.thread_mut().waiting.take();
        let started = match waiting {
            None => {
                self.calling_from_native = true;
                self.place(1, arguments);
                self.call_at(0, arguments.len(), Returns::Values { slot: 0, count: None, then: Then::Host }, None)
            }
            Some(returns) => {
                let slot = self.thread().frames.last().map_or(0, Frame::top);
                self.place(slot, arguments);
                self.finish(returns, slot, arguments.len())
            }
        };
        let result = match started {
            Ok(None) => self.execute(0),
            Ok(Some(stop)) => Ok(stop),
            Err(error) => Err(error),
        };
        self.native_running = native_running;
        self.runs.pop();
        let result = self.ended(result);
        self.held.truncate(held);
        let status = if matches!(result, Ok(Stop::Yielded(_))) { Status::Suspended } else { Status::Dead };
        if status == Status::Dead {
            self.close_upvalues(0);
            self.thread_mut().frames.clear();
        }
        self.thread_mut().status = status;
        self.current = previous;
        self.threads[previous.0].status = Status::Running;
        match result? {
            Stop::Yielded(values) => Ok(Resumed::Yielded(values)),
            Stop::Returned(values) => Ok(Resumed::Returned(values)),
        }
    }

    /// Whether a run is under way: a native is running, or the host's call has not returned.
    pub(crate) fn run_under_way(&self) -> bool {
        !self.runs.is_empty()
    }

    /// Starts a run from the host, or one inside another: the outermost starts the count of steps.
    fn begin_run(&mut self) -> Result<(), LuaError> {
        if self.runs.is_empty() {
            (self.steps, self.tripped) = (0, false);
            self.heap.past_limit = false;
            self.heap.collect_next = self.heap.in_use > self.heap.memory_limit;
            self.heap.allowed = self.heap.memory_limit;
            if self.heap.collect_next {
                self.heap.open_reserve();
            }
        }
        if self.runs.len() >= MAX_RUNS {
            return Err(self.runtime_error("C stack overflow"));
        }
        Ok(())
    }

    /// The calls of C under way in the running thread, as 5.0 counts them (`nCcalls`): the runs since it was
    /// resumed, natives calling into the machine, and the calls it made as 5.0 makes them through `luaD_call`.
    pub(crate) fn native_calls(&self) -> usize {
        let runs = self.runs.iter().rev().take_while(|run| !run.resumable).count();
        runs + self.thread().frames.iter().filter(|frame| frame.boundary).count()
    }

    /// Counts a step of the run, failing once past its limit.
    pub(crate) fn count_step(&mut self) -> Result<(), LuaError> {
        self.count_steps(1)
    }

    /// The steps the run may take before its limit.
    pub(crate) const fn steps_left(&self) -> u64 {
        if self.tripped { 0 } else { self.limit.saturating_sub(self.steps) }
    }

    /// Counts steps a native took at once, failing once past the limit.
    pub(crate) fn count_steps(&mut self, steps: u64) -> Result<(), LuaError> {
        self.steps = self.steps.saturating_add(steps);
        if self.tripped || self.steps > self.limit {
            self.tripped = true;
            return Err(self.runtime_error(TOO_LONG));
        }
        Ok(())
    }

    /// Whether a native may yield: only in a run resuming its thread, not one a native began, and with none of the
    /// thread's calls a boundary.
    pub(crate) fn may_yield(&self) -> bool {
        self.runs.last().is_some_and(|run| run.resumable) && !self.thread().frames.iter().any(|frame| frame.boundary)
    }

    /// The values from a place to the top, which an instruction before left open. None where the top is below the
    /// place, as damaged code can leave it: 5.0 reads outside its stack there.
    pub(crate) fn open_count(&self, from: usize) -> usize {
        self.thread().top.saturating_sub(from)
    }

    pub(crate) fn thread(&self) -> &Thread {
        &self.threads[self.current.0]
    }

    pub(crate) fn thread_mut(&mut self) -> &mut Thread {
        &mut self.threads[self.current.0]
    }

    /// The running frame. Only called while one runs.
    pub(crate) fn frame(&self) -> &Frame {
        let frames = &self.thread().frames;
        &frames[frames.len() - 1]
    }

    pub(crate) fn frame_mut(&mut self) -> &mut Frame {
        let frames = &mut self.thread_mut().frames;
        let last = frames.len() - 1;
        &mut frames[last]
    }

    /// A register of the running frame.
    pub(crate) fn slot(&self, register: usize) -> Value {
        self.thread().stack[self.frame().base + register]
    }

    pub(crate) fn set_slot(&mut self, register: usize, value: Value) {
        let slot = self.frame().base + register;
        self.thread_mut().stack[slot] = value;
    }

    /// The frame the latest run began above.
    pub(crate) fn run_floor(&self) -> usize {
        self.runs.last().map_or(0, |run| run.floor)
    }

    /// The running frame of the latest run, if it has begun one.
    fn running_frame(&self) -> Option<&Frame> {
        self.thread().frames.get(self.run_floor()..)?.last()
    }

    /// An error with a message as it is.
    pub(crate) fn message(&mut self, message: &str) -> LuaError {
        LuaError::new(self.string(message))
    }

    /// An error with a message, after where the running frame stands (`luaG_runerror`).
    pub(crate) fn runtime_error(&mut self, message: &str) -> LuaError {
        self.runtime_error_bytes(message.as_bytes())
    }

    fn runtime_error_bytes(&mut self, message: &[u8]) -> LuaError {
        let frame = self.running_frame().filter(|_| !self.native_running);
        let at = frame.map(|frame| position(&frame.code.proto, frame.pc - 1)).unwrap_or_default();
        LuaError::new(self.string([&at, message].concat()))
    }

    /// An error for a value that cannot be used so, naming the register holding it if that tells what it is
    /// (`luaG_typeerror`).
    pub(crate) fn type_error(&mut self, value: Value, register: Option<usize>, operation: &str) -> LuaError {
        let type_name = value.type_name();
        let named = register
            .zip(self.running_frame())
            .and_then(|(register, frame)| register_name(&frame.code.proto, frame.pc - 1, register));
        let message = match named {
            Some((kind, name)) => {
                let (before, after) = (format!("attempt to {operation} {kind} `"), format!("' (a {type_name} value)"));
                [before.as_bytes(), &name, after.as_bytes()].concat()
            }
            None => format!("attempt to {operation} a {type_name} value").into_bytes(),
        };
        self.runtime_error_bytes(&message)
    }
}

/// Gives a chunk without a source, and the functions inside it, a name.
fn name_functions(proto: &mut Proto, name: &Arc<[u8]>) {
    proto.source = Some(Arc::clone(name));
    for inner in &mut proto.functions {
        name_functions(Arc::make_mut(inner), name);
    }
}
