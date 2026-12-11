//! The game's scripts' machine (`lua.js`'s `LuaVM`): the Lua machine with its libraries, each script's globals of its
//! own (`environment`), and the engine's calls into it (`run`, `call`, `callRef`, `ref`, `set`, `read`, `thread`,
//! `resume`, `sameRef`, `free`). The engine reaches them through [`Scripts`], which its own functions are given too,
//! so a function of the engine's that Lua called may call Lua again.

use std::cell::RefCell;
use std::rc::Rc;

use lua::{Kept, LuaError, Machine, Resumed, SIGNATURE, ThreadId, Value, compile, read_chunk};

use crate::engine::{EngineNatives, Objects, open_engine};
use crate::require::open_require;
use crate::value::{HostValue, LuaRef, Record, Released};

/// Where `require` finds a script: its text or compiled chunk by its key (its name in capitals, `/` between
/// folders, without `.lua`), or none.
pub type Source = Box<dyn FnMut(&[u8]) -> Option<Vec<u8>>>;

/// What the bridge keeps beside the machine, which its natives reach through the machine's host value.
pub(crate) struct Bridge {
    pub source: RefCell<Source>,
    pub released: Released,
    /// `function(t, k) return t[k] end`, `function(t, k, v) t[k] = v end` and the base library's `tostring`, for
    /// what the reference does through Fengari's API.
    index: Kept,
    new_index: Kept,
    to_string: Kept,
    pub require: lua::NativeId,
    pub engine: EngineNatives,
    pub objects: RefCell<Objects>,
}

/// A script's globals (`environment`): its own table, falling back to the machine's, and the scripts it has required.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Environment {
    pub(crate) table: Kept,
    pub(crate) loaded: Kept,
}

/// What calling a script's function gave (`call`, `callRef`).
#[derive(Debug, Clone, PartialEq)]
pub enum Called {
    /// It returned this, its first result.
    Returned(HostValue),
    /// The script has no function of that name.
    Missing,
    /// It raised an error, written as `tostring` writes it.
    Failed(Vec<u8>),
}

/// A thread running a script's function (`thread`).
#[derive(Debug)]
pub struct ScriptThread {
    pub(crate) thread: ThreadId,
    pub(crate) kept: Kept,
    pub(crate) started: bool,
}

/// What resuming a thread gave (`resume`).
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// It yielded, with this, the last value it yielded.
    Yielded(HostValue),
    /// It returned.
    Ended,
    /// It raised an error: its message if it was text or a number, else nothing.
    Failed(Vec<u8>),
}

/// The scripts' machine, owning the Lua machine.
#[derive(Debug)]
pub struct ScriptMachine {
    machine: Machine,
}

/// The scripts' machine borrowed, for the engine's calls into it.
#[derive(Debug)]
pub struct Scripts<'machine> {
    pub(crate) machine: &'machine mut Machine,
    pub(crate) bridge: Rc<Bridge>,
}

impl std::fmt::Debug for Bridge {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Bridge")
    }
}

const HELPERS: &[u8] = b"return function(t, k) return t[k] end, function(t, k, v) t[k] = v end, tostring";

impl ScriptMachine {
    /// A machine with the base, table, string and math libraries, `math.random` drawing from `draws` (the room's
    /// stream), and `require` finding scripts through `source`.
    pub fn new(source: Source, draws: impl FnMut() -> f64 + 'static) -> Self {
        let mut machine = Machine::new();
        machine.open_base();
        machine.open_table();
        machine.open_string();
        machine.open_math(draws);
        let require = open_require(&mut machine);
        let (engine, objects) = open_engine(&mut machine);
        let helpers = compile(HELPERS, b"=helpers").map(|proto| machine.load(proto, b"=helpers", None));
        let helpers = helpers.ok().and_then(|chunk| machine.call(chunk, &[]).ok()).unwrap_or_default();
        let mut kept = helpers.into_iter().map(|helper| machine.keep(helper));
        let (index, new_index, to_string) = (kept.next(), kept.next(), kept.next());
        let none = Kept(0);
        machine.set_host(Rc::new(Bridge {
            source: RefCell::new(source),
            released: Rc::default(),
            index: index.unwrap_or(none),
            new_index: new_index.unwrap_or(none),
            to_string: to_string.unwrap_or(none),
            require,
            engine,
            objects: RefCell::new(objects),
        }));
        Self { machine }
    }

    /// The machine, for the engine's calls into it.
    pub fn scripts(&mut self) -> Scripts<'_> {
        Scripts::of(&mut self.machine).unwrap_or_else(|| unreachable!("a script machine has its bridge"))
    }

    /// The Lua machine, for what the bridge does not cover (saving, limits, output).
    pub fn machine(&mut self) -> &mut Machine {
        &mut self.machine
    }
}

impl<'machine> Scripts<'machine> {
    /// The scripts' machine a native runs in; none for a machine without the bridge.
    pub(crate) fn of(machine: &'machine mut Machine) -> Option<Self> {
        let bridge = machine.host::<Bridge>()?;
        Some(Self { machine, bridge })
    }

    /// The Lua machine, for what the bridge does not cover.
    pub fn machine(&mut self) -> &mut Machine {
        self.machine
    }

    /// Gives back the places of references dropped since the last run.
    fn release_dropped(&mut self) {
        let released = std::mem::take(&mut *self.bridge.released.borrow_mut());
        for kept in released {
            self.machine.release(kept);
        }
    }

    /// `t[k]` with metamethods, as `lua_getfield`; nil where it fails.
    pub(crate) fn index(&mut self, table: Value, key: Value) -> Value {
        let index = self.machine.kept(self.bridge.index);
        self.machine.call(index, &[table, key]).ok().and_then(|values| values.first().copied()).unwrap_or(Value::Nil)
    }

    fn new_index(&mut self, table: Value, key: Value, value: Value) {
        let new_index = self.machine.kept(self.bridge.new_index);
        let _ = self.machine.call(new_index, &[table, key, value]);
    }

    /// An error's value as `tostring` writes it (`luaL_tolstring`).
    fn error_text(&mut self, error: LuaError) -> Vec<u8> {
        let to_string = self.machine.kept(self.bridge.to_string);
        match self.machine.call(to_string, &[error.value]).ok().and_then(|values| values.first().copied()) {
            Some(Value::String(text)) => self.machine.heap.bytes(text).to_vec(),
            _ => Vec::new(),
        }
    }

    /// An error's message where it is text or a number (`lua_tojsstring`), else none.
    fn error_message(&mut self, error: LuaError) -> Option<Vec<u8>> {
        match error.value {
            Value::String(text) => Some(self.machine.heap.bytes(text).to_vec()),
            Value::Number(number) => Some(lua::number_to_string(number).into_bytes()),
            _ => None,
        }
    }

    /// `environment`: a script's globals, its own table with `_G` itself, `require` its own and the values given,
    /// finding the rest in the machine's.
    pub fn environment(&mut self, values: &Record) -> Environment {
        self.release_dropped();
        let machine = &mut *self.machine;
        let table = machine.heap.new_table();
        let meta = machine.heap.new_table();
        let key = machine.string("__index");
        let _ = machine.heap.set(meta, key, Value::Table(machine.globals()));
        machine.heap.table_mut(table).set_metatable(Some(meta));
        let key = machine.string("_G");
        let _ = machine.heap.set(table, key, Value::Table(table));
        let kept_table = machine.keep(Value::Table(table));
        let loaded = machine.heap.new_table();
        let kept_loaded = machine.keep(Value::Table(loaded));
        let require = crate::require::require_function(machine, self.bridge.require, table, loaded);
        let key = machine.string("require");
        let _ = machine.heap.set(table, key, require);
        for (name, value) in values.entries() {
            let value = self.push(value);
            let key = self.machine.string(name);
            let _ = self.machine.heap.set(table, key, value);
        }
        Environment { table: kept_table, loaded: kept_loaded }
    }

    /// `run`: a script's text or compiled chunk run in its globals; its error's message, if it raised one as text or
    /// a number. An error of another value reads as none, as in the reference.
    pub fn run(&mut self, source: &[u8], name: &[u8], environment: Environment) -> Option<Vec<u8>> {
        self.release_dropped();
        let table = self.environment_table(environment);
        let chunk = match load_chunk(self.machine, source, name, table) {
            Ok(chunk) => chunk,
            Err(message) => return Some(message),
        };
        match self.machine.call(chunk, &[]) {
            Ok(_) => None,
            Err(error) => self.error_message(error),
        }
    }

    fn environment_table(&self, environment: Environment) -> Option<lua::TableId> {
        match self.machine.kept(environment.table) {
            Value::Table(table) => Some(table),
            _ => None,
        }
    }

    /// `call`: a function of a script's globals called with values, its first result given.
    pub fn call(&mut self, environment: Environment, name: &[u8], arguments: &[HostValue]) -> Called {
        self.release_dropped();
        let table = self.machine.kept(environment.table);
        let key = self.machine.string(name);
        let function = self.index(table, key);
        if !matches!(function, Value::Function(_)) {
            return Called::Missing;
        }
        self.call_value(function, arguments)
    }

    /// `callRef`: a function the engine holds, called with values.
    pub fn call_ref(&mut self, function: &LuaRef, arguments: &[HostValue]) -> Called {
        self.release_dropped();
        let function = function.kept().map_or(Value::Nil, |kept| self.machine.kept(kept));
        self.call_value(function, arguments)
    }

    fn call_value(&mut self, function: Value, arguments: &[HostValue]) -> Called {
        let arguments: Vec<Value> = arguments.iter().map(|argument| self.push(argument)).collect();
        match self.machine.call(function, &arguments) {
            Ok(values) => {
                let first = values.first().copied().unwrap_or(Value::Nil);
                Called::Returned(self.get(first))
            }
            Err(error) => Called::Failed(self.error_text(error)),
        }
    }

    /// `ref`: a function of a script's globals, held; none where the name holds no function.
    pub fn function_ref(&mut self, environment: Environment, name: &[u8]) -> Option<LuaRef> {
        self.release_dropped();
        let table = self.machine.kept(environment.table);
        let key = self.machine.string(name);
        match self.index(table, key) {
            function @ Value::Function(_) => match self.get(function) {
                HostValue::Function(reference) => Some(reference),
                _ => None,
            },
            _ => None,
        }
    }

    /// `set`: a value set in a script's globals.
    pub fn set(&mut self, environment: Environment, name: &[u8], value: &HostValue) {
        self.release_dropped();
        let table = self.machine.kept(environment.table);
        let value = self.push(value);
        let key = self.machine.string(name);
        self.new_index(table, key, value);
    }

    /// `global`: a value set among the machine's globals, which every script's globals fall back to.
    pub fn global(&mut self, name: &[u8], value: &HostValue) {
        self.release_dropped();
        let value = self.push(value);
        let key = self.machine.string(name);
        let globals = self.machine.globals();
        let _ = self.machine.heap.set(globals, key, value);
    }

    /// `read`: a value of a script's globals, or of the machine's where its own have none.
    pub fn read(&mut self, environment: Environment, name: &[u8]) -> HostValue {
        self.release_dropped();
        let table = self.machine.kept(environment.table);
        let key = self.machine.string(name);
        let value = self.index(table, key);
        self.get(value)
    }

    /// `thread`: a thread to run a function of a script's globals; none where the name holds no function.
    pub fn thread(&mut self, environment: Environment, name: &[u8]) -> Option<ScriptThread> {
        self.release_dropped();
        let table = self.machine.kept(environment.table);
        let key = self.machine.string(name);
        let function = self.index(table, key);
        if !matches!(function, Value::Function(_)) {
            return None;
        }
        let thread = self.machine.new_thread(function);
        let kept = self.machine.keep(Value::Thread(thread));
        Some(ScriptThread { thread, kept, started: false })
    }

    /// `resume`: runs a thread until it yields or ends; the values are its function's arguments the first time and
    /// are not given after.
    pub fn resume(&mut self, thread: &mut ScriptThread, arguments: &[HostValue]) -> Step {
        self.release_dropped();
        let arguments: Vec<Value> =
            if thread.started { Vec::new() } else { arguments.iter().map(|argument| self.push(argument)).collect() };
        thread.started = true;
        match self.machine.resume(thread.thread, &arguments) {
            Ok(Resumed::Yielded(values)) => {
                let last = values.last().copied().unwrap_or(Value::Nil);
                Step::Yielded(self.get(last))
            }
            Ok(Resumed::Returned(_)) => Step::Ended,
            Err(error) => Step::Failed(self.error_message(error).unwrap_or_default()),
        }
    }

    /// `sameRef`: whether two references hold the same function.
    pub fn same_ref(&self, first: &LuaRef, second: &LuaRef) -> bool {
        if first == second {
            return true;
        }
        match (first.kept(), second.kept()) {
            (Some(first), Some(second)) => self.machine.kept(first) == self.machine.kept(second),
            _ => false,
        }
    }

    /// `free`: a reference let go now.
    pub fn free(&mut self, reference: &LuaRef) {
        if let Some(kept) = reference.take() {
            self.machine.release(kept);
        }
    }

    /// `free`: a script's globals let go, with the scripts it required.
    pub fn free_environment(&mut self, environment: Environment) {
        self.machine.release(environment.table);
        self.machine.release(environment.loaded);
    }

    /// `free`: a thread let go.
    pub fn free_thread(&mut self, thread: ScriptThread) {
        self.machine.release(thread.kept);
    }
}

/// A script's function, from its compiled chunk or its text, named `@name`, finding its globals in `globals`; 5.0's
/// message where it is refused.
pub(crate) fn load_chunk(
    machine: &mut Machine,
    source: &[u8],
    name: &[u8],
    globals: Option<lua::TableId>,
) -> Result<Value, Vec<u8>> {
    let chunk_name = [b"@", name].concat();
    let proto = if source.first() == SIGNATURE.first() {
        read_chunk(source).map_err(|error| error.describe(&String::from_utf8_lossy(name)).into_bytes())?
    } else {
        compile(source, &chunk_name).map_err(|error| error.0)?
    };
    Ok(machine.load(proto, &chunk_name, globals))
}
