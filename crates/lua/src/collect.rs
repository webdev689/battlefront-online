//! Garbage collection as Lua 5.0 does it (`lgc.c`): what the running threads, the registry and the machine's own
//! tables reach is marked, weak tables lose what only they reach, and the rest is freed, its places given to what is
//! made next. It runs whole, never part-way, at moments the run decides alone, so every machine collects alike.

use std::collections::HashSet;
use std::mem::replace;

use crate::function::{Code, Function, Upvalue, UpvalueId};
use crate::heap::{Heap, Marks, function_size, size};
use crate::machine::Machine;
use crate::memory::next_threshold;
use crate::meta::Event;
use crate::thread::{Frame, Returns, Status, Thread};
use crate::value::{FunctionId, TableId, ThreadId, Value};

impl Machine {
    /// Collects garbage once enough has been made since the last collection (`luaC_checkGC`), where nothing is held
    /// but in the machine: no native is under way, as a native holds values of its own. The running thread's values
    /// end at `top`.
    pub(crate) fn collect_if_due(&mut self, top: usize) {
        let holding = self.natives_under_way.iter().any(|native| native.holding);
        if !holding && self.heap.in_use >= self.heap.threshold {
            self.collect(Some(top));
        }
    }

    /// Collects garbage now, or during a run as soon as no native is under way, as `collectgarbage(0)` does. What
    /// the host holds is not seen: a value kept with [`Machine::keep`] is held across runs, and any other may be
    /// freed in the next.
    pub fn collect_garbage(&mut self) {
        self.heap.threshold = 0;
        if !self.run_under_way() {
            self.collect(None);
        }
    }

    /// Marks, clears weak tables and sweeps (`luaC_collectgarbage`); the next collection is set off once the bytes in
    /// use are twice what is live, or sooner under a limit ([`next_threshold`]).
    pub(crate) fn collect(&mut self, top: Option<usize>) {
        self.trim_stacks(top);
        let mut marking = Marking::new(&self.heap, self.threads.items(), self.event_names[Event::Mode as usize]);
        for (place, thread) in self.threads.items().iter().enumerate() {
            if matches!(thread.status, Status::Running | Status::Normal) {
                marking.value(Value::Thread(ThreadId(place)));
            }
        }
        let machine_roots = [Value::Table(self.sizes), Value::Table(self.registry), self.memory_message];
        for root in machine_roots.iter().chain(&self.event_names).chain(&self.held) {
            marking.value(*root);
        }
        marking.propagate();
        let Marking { strings, tables, functions, upvalues, threads, userdata, weak, live, .. } = marking;
        let gone = |value: Value| match value {
            Value::String(string) => !strings[string.0],
            Value::Table(table) => !tables[table.0],
            Value::Function(function) => !functions[function.0],
            Value::Thread(thread) => !threads[thread.0],
            Value::Userdata(place) => !userdata[place.0],
            _ => false,
        };
        for (place, table) in self.heap.tables_mut().iter_mut().enumerate() {
            if tables[place] {
                let (weak_keys, weak_values) = weak[place];
                table.forget(gone, weak_keys, weak_values);
            }
        }
        self.close_freed(&threads, &upvalues);
        self.heap.sweep(&Marks { strings, tables, functions, upvalues, userdata });
        let free_thread = || Thread { status: Status::Dead, ..Thread::new(TableId(usize::MAX)) };
        self.threads.sweep(&threads, free_thread);
        (self.heap.in_use, self.heap.threshold) = (live, next_threshold(live, self.heap.memory_limit));
        self.heap.collect_next = false;
        if live <= self.heap.memory_limit - self.heap.memory_limit / 16 {
            self.heap.allowed = self.heap.memory_limit;
        }
    }

    /// Clears what no thread's calls can read again from the top of each stack (`traversestack`): above the running
    /// thread's `top`, above the arguments of a native running in a thread, above where a suspended thread's
    /// results will go, all of one idle or dead. Open upvalues' registers are kept, which a damaged chunk may put
    /// above the rest. A thread not running gives up the room past its calls' registers too.
    fn trim_stacks(&mut self, top: Option<usize>) {
        let current = self.current.0;
        let mut natives = vec![None; self.threads.len()];
        for native in &self.natives_under_way {
            natives[native.thread.0] = Some(native.top);
        }
        for (place, thread) in self.threads.items_mut().iter_mut().enumerate() {
            let running = top.filter(|_| place == current).or(natives[place]);
            let length = thread.stack.len();
            let open = thread.open.last().map_or(0, |&(slot, _)| slot + 1);
            let live = running.unwrap_or_else(|| live_extent(thread)).max(open).min(length);
            let registers = thread.frames.iter().map(Frame::top).max().unwrap_or(0);
            let room = if running.is_some() { length } else { live.max(registers).min(length) };
            thread.stack[live..room].fill(Value::Nil);
            thread.stack.truncate(room);
            thread.top = thread.top.min(room);
        }
    }

    /// A thread freed leaves its open upvalues that closures hold closed on their values (`luaE_freethread`); a
    /// thread kept forgets those no closure holds, which are freed.
    fn close_freed(&mut self, threads: &[bool], upvalues: &[bool]) {
        for (place, thread) in self.threads.items_mut().iter_mut().enumerate() {
            if threads[place] {
                thread.open.retain(|&(_, upvalue)| upvalues[upvalue.0]);
                continue;
            }
            for &(slot, upvalue) in &thread.open {
                if upvalues[upvalue.0] {
                    self.heap.upvalues_mut()[upvalue.0] = Upvalue::Closed(thread.stack[slot]);
                }
            }
        }
    }
}

/// Where a thread not running has values a call may read: below where a suspended call's results go, below the top
/// of one not begun, and nowhere in one idle or dead.
fn live_extent(thread: &Thread) -> usize {
    match thread.waiting {
        Some(Returns::Values { slot, .. } | Returns::Protected { slot, .. }) => slot,
        None if !thread.frames.is_empty() => thread.frames.iter().map(Frame::top).max().unwrap_or(0).max(thread.top),
        None if thread.status == Status::Suspended => thread.top,
        None => 0,
    }
}

/// A part reached and still to be looked into.
enum Gray<'heap> {
    Table(TableId),
    Function(FunctionId),
    Thread(ThreadId),
    Code(&'heap Code),
}

/// What is reached, and the bytes it takes.
struct Marking<'heap> {
    heap: &'heap Heap,
    all_threads: &'heap [Thread],
    mode: Value,
    strings: Vec<bool>,
    tables: Vec<bool>,
    functions: Vec<bool>,
    upvalues: Vec<bool>,
    threads: Vec<bool>,
    userdata: Vec<bool>,
    codes: HashSet<*const Code>,
    gray: Vec<Gray<'heap>>,
    /// Whether each table's keys and values are weak.
    weak: Vec<(bool, bool)>,
    live: u64,
}

impl<'heap> Marking<'heap> {
    fn new(heap: &'heap Heap, all_threads: &'heap [Thread], mode: Value) -> Self {
        Self {
            heap,
            all_threads,
            mode,
            strings: vec![false; heap.strings().len()],
            tables: vec![false; heap.tables().len()],
            functions: vec![false; heap.functions().len()],
            upvalues: vec![false; heap.upvalues().len()],
            threads: vec![false; all_threads.len()],
            userdata: vec![false; heap.userdata().len()],
            codes: HashSet::new(),
            gray: Vec::new(),
            weak: vec![(false, false); heap.tables().len()],
            live: 0,
        }
    }

    fn value(&mut self, value: Value) {
        match value {
            Value::String(string) if !replace(&mut self.strings[string.0], true) => {
                self.live += size::STRING + self.heap.bytes(string).len() as u64;
            }
            Value::Table(table) if !replace(&mut self.tables[table.0], true) => self.gray.push(Gray::Table(table)),
            Value::Function(function) if !replace(&mut self.functions[function.0], true) => {
                self.gray.push(Gray::Function(function));
            }
            Value::Thread(thread) if !replace(&mut self.threads[thread.0], true) => {
                self.gray.push(Gray::Thread(thread));
            }
            // A userdata keeps its metatable (`markudata`).
            Value::Userdata(place) if !replace(&mut self.userdata[place.0], true) => {
                self.live += size::USERDATA;
                if let Some(metatable) = self.heap.userdata()[place.0].metatable {
                    self.value(Value::Table(metatable));
                }
            }
            _ => {}
        }
    }

    /// Looks into each part reached until none is left, without going down Rust's stack.
    fn propagate(&mut self) {
        while let Some(gray) = self.gray.pop() {
            match gray {
                Gray::Table(table) => self.table(table),
                Gray::Function(function) => self.function(function),
                Gray::Thread(thread) => self.thread(thread),
                Gray::Code(code) => self.code(code),
            }
        }
    }

    /// A table's metatable, keys and values (`traversetable`), but not the keys or values its metatable's `__mode`
    /// makes weak, as a string holding `k` or `v` before any NUL, as C reads it. Strings are never weak.
    fn table(&mut self, place: TableId) {
        let table = self.heap.table(place);
        self.live += size::TABLE + size::ENTRY * table.slot_count() as u64;
        let mut weakness = (false, false);
        if let Some(metatable) = table.metatable() {
            self.value(Value::Table(metatable));
            if let Value::String(mode) = self.heap.table(metatable).get(self.mode) {
                let mode = self.heap.bytes(mode).split(|&byte| byte == 0).next().unwrap_or_default();
                weakness = (mode.contains(&b'k'), mode.contains(&b'v'));
            }
        }
        self.weak[place.0] = weakness;
        for (key, value) in table.entries() {
            for (part, weak) in [(key, weakness.0), (value, weakness.1)] {
                if !weak || matches!(part, Value::String(_)) {
                    self.value(part);
                }
            }
        }
    }

    fn function(&mut self, place: FunctionId) {
        let function = self.heap.function(place);
        self.live += function_size(function);
        match function {
            Function::Lua(closure) => {
                self.value(Value::Table(closure.environment));
                for &upvalue in &closure.upvalues {
                    self.upvalue(upvalue);
                }
                self.gray.push(Gray::Code(&closure.code));
            }
            Function::Native(native) => {
                for &value in &native.upvalues {
                    self.value(value);
                }
            }
        }
    }

    /// An upvalue and its value: while open, the register it stands for, whose thread is not reached by it.
    fn upvalue(&mut self, upvalue: UpvalueId) {
        if replace(&mut self.upvalues[upvalue.0], true) {
            return;
        }
        self.live += size::UPVALUE;
        let value = match self.heap.upvalue(upvalue) {
            Upvalue::Open { thread, slot } => self.all_threads[thread.0].stack[slot],
            Upvalue::Closed(value) => value,
        };
        self.value(value);
    }

    /// A function's code, once, and the code of the functions inside it, which it may make closures of
    /// (`traverseproto`).
    fn code(&mut self, code: &'heap Code) {
        if !self.codes.insert(std::ptr::from_ref(code)) {
            return;
        }
        self.live += code_size(code);
        for &constant in &code.constants {
            self.value(constant);
        }
        for inner in &code.functions {
            self.gray.push(Gray::Code(inner));
        }
    }

    /// A thread's globals, its stack as trimmed, and the functions it is calling.
    fn thread(&mut self, place: ThreadId) {
        let thread = &self.all_threads[place.0];
        let (slots, calls) = (thread.stack.len() as u64, thread.frames.len() as u64);
        self.live += size::THREAD + size::STACK_SLOT * slots + size::CALL * calls;
        self.value(Value::Table(thread.globals));
        for &value in &thread.stack {
            self.value(value);
        }
        for frame in &thread.frames {
            self.value(Value::Function(frame.closure));
        }
    }
}

/// The bytes a function's code takes, as [`size`] counts them.
pub(crate) fn code_size(code: &Code) -> u64 {
    let proto = &*code.proto;
    let words = proto.code.len() + proto.lines.len() + proto.functions.len() + proto.upvalue_names.len();
    size::CODE + size::WORD * words as u64 + size::CONSTANT * (proto.constants.len() + proto.locals.len()) as u64
}
