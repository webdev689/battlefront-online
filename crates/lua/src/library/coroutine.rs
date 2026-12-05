//! 5.0's coroutine library, a part of its base library (`lbaselib.c`): threads made from functions of chunks,
//! resumed, and yielding back to whoever resumed them.

use super::auxiliary::MAX_NATIVE_STACK;
use crate::error::LuaError;
use crate::function::{Function, NativeFunction, Outcome};
use crate::machine::Machine;
use crate::thread::{Resumed, Status};
use crate::value::{FunctionId, ThreadId, Value};

impl Machine {
    /// Gives Lua the table `coroutine`, its functions in 5.0's order (`co_funcs`).
    pub(crate) fn open_coroutine(&mut self) {
        let library = self.heap.new_table();
        let wrapped = self.register_native("coroutine wrapped", wrapped);
        let natives: [(&'static str, NativeFunction); 5] =
            [("create", create), ("wrap", wrap), ("resume", resume), ("yield", yield_values), ("status", status)];
        for (name, function) in natives {
            let native = self.register_native(name, function);
            let upvalues = if name == "wrap" { vec![self.native_function(wrapped, Vec::new())] } else { Vec::new() };
            let value = self.native_function(native, upvalues);
            let key = self.string(name);
            let _ = self.heap.table_mut(library).set(key, value);
        }
        self.set_global("coroutine", Value::Table(library));
    }

    /// The thread a native's argument is, else an error that a coroutine was expected.
    fn check_thread(&mut self, function: FunctionId, arguments: &[Value], number: usize) -> Result<ThreadId, LuaError> {
        match arguments.get(number - 1) {
            Some(&Value::Thread(thread)) => Ok(thread),
            _ => Err(self.argument_error(function, number, "coroutine expected")),
        }
    }

    /// Resumes a thread for a native (`auxresume`): what it yielded or returned, or its error. A thread takes and
    /// gives as many values as a native may hold, less the function it starts with or the thread resumed.
    fn resume_for(
        &mut self,
        thread: ThreadId,
        arguments: &[Value],
        held: usize,
    ) -> Result<Result<Vec<Value>, LuaError>, LuaError> {
        let waiting = &self.threads[thread.0];
        let fresh = waiting.status == Status::Suspended && waiting.frames.is_empty() && waiting.waiting.is_none();
        if usize::from(fresh) + arguments.len() > MAX_NATIVE_STACK {
            return Err(self.library_error("too many arguments to resume"));
        }
        // While the thread runs the native holds nothing the collector does not see: the thread is running, and what
        // it is resumed with is held. So collection goes on inside it, as in 5.0.
        let under_way = self.natives_under_way.len() - 1;
        self.natives_under_way[under_way].holding = false;
        let resumed = self.resume(thread, arguments);
        self.natives_under_way[under_way].holding = true;
        let values = match resumed {
            Ok(Resumed::Yielded(values) | Resumed::Returned(values)) => values,
            Err(error) => return Ok(Err(error)),
        };
        if held + values.len() > MAX_NATIVE_STACK {
            return Err(self.library_error("too many results to resume"));
        }
        Ok(Ok(values))
    }
}

/// `coroutine.create(f)` (`luaB_cocreate`): a thread to run a function of a chunk.
fn create(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    match arguments.first() {
        Some(&Value::Function(body)) if matches!(machine.heap.function(body), Function::Lua(_)) => {
            Ok(Outcome::Return(vec![Value::Thread(machine.new_thread(Value::Function(body)))]))
        }
        _ => Err(machine.argument_error(function, 1, "Lua function expected")),
    }
}

/// `coroutine.wrap(f)` (`luaB_cowrap`): a function that resumes a new thread with its arguments, giving what it
/// yields or returns, and raising its error.
fn wrap(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let Outcome::Return(created) = create(machine, function, arguments)? else {
        return Err(machine.library_error("coroutine.create returns"));
    };
    let Function::Native(native) = machine.heap.function(function) else {
        return Err(machine.library_error("coroutine.wrap is a native"));
    };
    let Some(wrapped) = native.upvalues.first().and_then(|&wrapped| machine.native_of(wrapped)) else {
        return Err(machine.library_error("coroutine.wrap is a native"));
    };
    Ok(Outcome::Return(vec![machine.native_function(wrapped, created)]))
}

/// A function `coroutine.wrap` made (`luaB_auxwrap`): an error of its thread is raised again, a string or number
/// first given where the caller stands.
fn wrapped(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let Function::Native(native) = machine.heap.function(function) else {
        return Err(machine.library_error("a wrapped thread is a native"));
    };
    let [Value::Thread(thread)] = native.upvalues[..] else {
        return Err(machine.library_error("a wrapped thread is a native"));
    };
    match machine.resume_for(thread, &arguments, 0)? {
        Ok(values) => Ok(Outcome::Return(values)),
        Err(error) => match machine.coerce_to_string(error.value) {
            Some(Value::String(text)) => {
                let at = machine.where_at(1);
                let message = [&at, machine.heap.bytes(text)].concat();
                Err(LuaError { value: machine.string(message) })
            }
            _ => Err(error),
        },
    }
}

/// `coroutine.resume(co, ...)` (`luaB_coresume`): `true` and what the thread yielded or returned, or `false` and its
/// error.
fn resume(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let thread = machine.check_thread(function, &arguments, 1)?;
    match machine.resume_for(thread, &arguments[1..], 1)? {
        Ok(values) => Ok(Outcome::Return([Value::Boolean(true)].into_iter().chain(values).collect())),
        Err(error) => Ok(Outcome::Return(vec![Value::Boolean(false), error.value])),
    }
}

/// `coroutine.yield(...)` (`luaB_yield`): the running thread stops, giving its resumer the values.
fn yield_values(_: &mut Machine, _: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    Ok(Outcome::Yield(arguments))
}

/// `coroutine.status(co)` (`luaB_costatus`): "running" for the running thread, "dead" for one that returned or
/// failed, and "suspended" for the rest, those waiting on a thread they resumed among them.
fn status(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let thread = machine.check_thread(function, &arguments, 1)?;
    let name = match machine.status(thread) {
        _ if thread == machine.running() => "running",
        Status::Dead => "dead",
        Status::Suspended | Status::Running | Status::Normal => "suspended",
    };
    Ok(Outcome::Return(vec![machine.string(name)]))
}
