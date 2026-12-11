//! The engine's objects and functions as scripts see them (`lua.js`'s wrapped objects, `fn`, `ret`, `Multi` and
//! `engineLacksMethod`). An object is a userdata of its own, the same each time it is pushed while Lua holds it, read
//! through one metatable: `__index` asks the object for a field or a method, `__call` calls it, `__tostring` names
//! it. A function of the engine's is a native that gives Lua its results, any number of them, or raises its error.

use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use lua::{Function, FunctionId, Kept, LuaError, Machine, NativeId, Outcome, TableId, UserdataId, Value};

use crate::machine::Scripts;
use crate::value::HostValue;

/// What a function of the engine's gives back: its results, as many as it has (`Multi` for more than one, none for
/// `undefined`), or the message of its error.
pub type Returned = Result<Vec<HostValue>, Vec<u8>>;

/// What a function of the engine's runs.
type Body = dyn Fn(&mut Scripts<'_>, Vec<HostValue>) -> Returned;

/// A function of the engine's that scripts call, given the machine, so it may call Lua again, and its arguments.
#[derive(Clone)]
pub struct EngineFunction(Rc<Body>);

impl EngineFunction {
    pub fn new(function: impl Fn(&mut Scripts<'_>, Vec<HostValue>) -> Returned + 'static) -> Self {
        Self(Rc::new(function))
    }
}

impl fmt::Debug for EngineFunction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("EngineFunction")
    }
}

/// The same function, not one that does the same.
impl PartialEq for EngineFunction {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// What an engine object holds under a key.
#[derive(Debug, Clone, PartialEq)]
pub enum Member {
    /// Nothing: Lua reads nil.
    Nothing,
    Value(HostValue),
    /// A method: Lua reads a function, a new one each time, that calls it.
    Method(EngineFunction),
}

/// An object of the engine's that scripts hold (the reference's objects marked `__wrap`).
pub trait EngineObject {
    /// `__name`, which `tostring` writes; none writes "userdata".
    fn name(&self) -> Option<Vec<u8>> {
        None
    }

    /// `object[key]`, where the key is text, with what `__missing` gives for a key the object lacks.
    fn member(&self, key: &[u8]) -> Member;

    /// `__call`: what calling the object calls, if it may be called.
    fn call(&self) -> Option<EngineFunction> {
        None
    }

    /// The object as what it is, for the host to know its own objects again when scripts hand them back.
    fn any(&self) -> Option<&dyn std::any::Any> {
        None
    }
}

/// An engine object held: the same object, not one alike.
#[derive(Clone)]
pub struct EngineRef(pub Rc<dyn EngineObject>);

impl fmt::Debug for EngineRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = self.0.name().unwrap_or_default();
        write!(formatter, "EngineRef({})", String::from_utf8_lossy(&name))
    }
}

impl PartialEq for EngineRef {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// The methods only a force has, which another kind of object lacks rather than has as a method doing nothing
/// (`FORCE_ONLY_METHODS`).
pub const FORCE_ONLY_METHODS: &[&str] =
    &["Get_Unit_Table", "Are_All_Units_On_Free_Store", "Get_Force_Count", "Produce_Force", "Release_Forces"];

/// `engineLacksMethod`: whether an object of a kind lacks a method, where the reference gives a missing method of an
/// object one that does nothing: a force's own methods, and a type's `Get_Type`.
pub fn engine_lacks_method(kind: &str, name: &str) -> bool {
    FORCE_ONLY_METHODS.contains(&name) || (kind == "Type" && name == "Get_Type")
}

/// The natives behind the engine's objects and functions, their metatable, and a table of weak values finding each
/// object's userdata by its place while Lua holds it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct EngineNatives {
    method: NativeId,
    function: NativeId,
    metatable: Kept,
    userdata: Kept,
}

/// The engine's objects and functions Lua has been given, each by its place, found again by what it is.
#[derive(Default)]
pub(crate) struct Objects {
    objects: Vec<EngineRef>,
    object_places: HashMap<*const (), usize>,
    functions: Vec<EngineFunction>,
    function_places: HashMap<*const (), usize>,
}

impl Objects {
    fn object_place(&mut self, object: &EngineRef) -> usize {
        let key = Rc::as_ptr(&object.0).cast::<()>();
        *self.object_places.entry(key).or_insert_with(|| {
            self.objects.push(object.clone());
            self.objects.len() - 1
        })
    }

    fn function_place(&mut self, function: &EngineFunction) -> usize {
        let key = Rc::as_ptr(&function.0).cast::<()>();
        *self.function_places.entry(key).or_insert_with(|| {
            self.functions.push(function.clone());
            self.functions.len() - 1
        })
    }
}

/// Gives the machine the engine's natives and its objects' metatable.
pub(crate) fn open_engine(machine: &mut Machine) -> (EngineNatives, Objects) {
    let natives =
        [("engine index", index as lua::NativeFunction), ("engine call", call), ("engine tostring", to_string)];
    let metatable = machine.heap.new_table();
    for ((name, native), event) in natives.into_iter().zip(["__index", "__call", "__tostring"]) {
        let native = machine.register_native(name, native);
        let function = machine.native_function(native, Vec::new());
        let key = machine.string(event);
        let _ = machine.heap.set(metatable, key, function);
    }
    let method = machine.register_native("engine method", method);
    let function = machine.register_native("engine function", engine_function);
    let userdata = machine.heap.new_table();
    let weak = machine.heap.new_table();
    let (mode, values) = (machine.string("__mode"), machine.string("v"));
    let _ = machine.heap.set(weak, mode, values);
    machine.heap.table_mut(userdata).set_metatable(Some(weak));
    let metatable = machine.keep(Value::Table(metatable));
    let userdata = machine.keep(Value::Table(userdata));
    (EngineNatives { method, function, metatable, userdata }, Objects::default())
}

impl Scripts<'_> {
    fn table_kept(&self, kept: Kept) -> Option<TableId> {
        match self.machine.kept(kept) {
            Value::Table(table) => Some(table),
            _ => None,
        }
    }

    /// An engine object as Lua holds it: its userdata, the same one while Lua holds it.
    pub(crate) fn push_object(&mut self, object: &EngineRef) -> Value {
        let place = self.bridge.objects.borrow_mut().object_place(object);
        let engine = self.bridge.engine;
        let (Some(metatable), Some(userdata)) = (self.table_kept(engine.metatable), self.table_kept(engine.userdata))
        else {
            return Value::Nil;
        };
        let key = Value::Number(place as f64);
        let held = self.machine.heap.table(userdata).get(key);
        if let Value::Userdata(_) = held {
            return held;
        }
        let made = self.machine.new_userdata(place as u64, Some(metatable));
        let _ = self.machine.heap.set(userdata, key, made);
        made
    }

    /// A function of the engine's as Lua holds it: a native calling it.
    pub(crate) fn push_function(&mut self, function: &EngineFunction) -> Value {
        let place = self.bridge.objects.borrow_mut().function_place(function);
        self.machine.native_function(self.bridge.engine.function, vec![Value::Number(place as f64)])
    }

    /// The engine object a userdata is, if it is one.
    pub(crate) fn object_of(&self, userdata: UserdataId) -> Option<EngineRef> {
        let made = self.machine.userdata(userdata);
        let metatable = self.table_kept(self.bridge.engine.metatable)?;
        if made.metatable != Some(metatable) {
            return None;
        }
        let place = usize::try_from(made.host).ok()?;
        self.bridge.objects.borrow().objects.get(place).cloned()
    }

    /// Calls a function of the engine's with Lua's arguments, giving Lua its results or raising its error.
    fn invoke(&mut self, function: &EngineFunction, arguments: &[Value]) -> Result<Outcome, LuaError> {
        let arguments = arguments.iter().map(|&argument| self.get(argument)).collect();
        match (function.0)(self, arguments) {
            Ok(results) => Ok(Outcome::Return(results.iter().map(|result| self.push(result)).collect())),
            Err(message) => Err(self.machine.library_error(message)),
        }
    }
}

fn scripts(machine: &mut Machine) -> Result<Scripts<'_>, LuaError> {
    match machine.host::<crate::machine::Bridge>() {
        Some(bridge) => Ok(Scripts { machine, bridge }),
        None => Err(machine.library_error("the engine is not here")),
    }
}

fn object(scripts: &mut Scripts<'_>, value: Option<&Value>) -> Result<(EngineRef, Value), LuaError> {
    match value {
        Some(&userdata @ Value::Userdata(place)) => match scripts.object_of(place) {
            Some(object) => Ok((object, userdata)),
            None => Err(scripts.machine.library_error("not an object of the engine's")),
        },
        _ => Err(scripts.machine.library_error("not an object of the engine's")),
    }
}

/// `__index(object, key)`: a field's value, a new function calling a method, or nil; a key that is not text is nil.
fn index(machine: &mut Machine, _: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let mut scripts = scripts(machine)?;
    let (object, userdata) = object(&mut scripts, arguments.first())?;
    let Some(&Value::String(key)) = arguments.get(1) else {
        return Ok(Outcome::Return(vec![Value::Nil]));
    };
    let name = scripts.machine.heap.bytes(key).to_vec();
    let found = match object.0.member(&name) {
        Member::Nothing => Value::Nil,
        Member::Value(value) => scripts.push(&value),
        Member::Method(_) => {
            let native = scripts.bridge.engine.method;
            scripts.machine.native_function(native, vec![userdata, Value::String(key)])
        }
    };
    Ok(Outcome::Return(vec![found]))
}

/// A method read from an object, called: it is asked for again by its key, so it is the object's method now.
fn method(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let upvalues = match machine.heap.function(function) {
        Function::Native(native) => native.upvalues.clone(),
        Function::Lua(_) => Vec::new(),
    };
    let mut scripts = scripts(machine)?;
    let (object, _) = object(&mut scripts, upvalues.first())?;
    let name = match upvalues.get(1) {
        Some(&Value::String(key)) => scripts.machine.heap.bytes(key).to_vec(),
        _ => Vec::new(),
    };
    match object.0.member(&name) {
        Member::Method(method) => scripts.invoke(&method, &arguments),
        _ => {
            let message = [b"an engine object has no function ".as_slice(), &name].concat();
            Err(scripts.machine.library_error(message))
        }
    }
}

/// `__call(object, ...)`: what calling the object calls, with the arguments after it.
fn call(machine: &mut Machine, _: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let mut scripts = scripts(machine)?;
    let (object, _) = object(&mut scripts, arguments.first())?;
    match object.0.call() {
        Some(function) => scripts.invoke(&function, arguments.get(1..).unwrap_or_default()),
        None => Err(scripts.machine.library_error("attempt to call something of the engine that cannot be called")),
    }
}

/// `__tostring(object)`: its name, or "userdata".
fn to_string(machine: &mut Machine, _: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let mut scripts = scripts(machine)?;
    let (object, _) = object(&mut scripts, arguments.first())?;
    let name = object.0.name().unwrap_or_else(|| b"userdata".to_vec());
    Ok(Outcome::Return(vec![scripts.machine.string(name)]))
}

/// A function of the engine's, by its place.
fn engine_function(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let place = match machine.heap.function(function) {
        Function::Native(native) => match native.upvalues.first() {
            Some(&Value::Number(place)) => place as usize,
            _ => usize::MAX,
        },
        Function::Lua(_) => usize::MAX,
    };
    let mut scripts = scripts(machine)?;
    let found = scripts.bridge.objects.borrow().functions.get(place).cloned();
    match found {
        Some(engine) => scripts.invoke(&engine, &arguments),
        None => Err(scripts.machine.library_error("a function of the engine's that is not there")),
    }
}
