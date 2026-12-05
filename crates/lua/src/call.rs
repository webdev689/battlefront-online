use std::sync::Arc;

use crate::error::LuaError;
use crate::function::{Function, Outcome, Upvalue, UpvalueId};
use crate::heap::size;
use crate::machine::{MAX_RUNS, Machine, Stop, UnderWay};
use crate::meta::Event;
use crate::thread::{Frame, Returns, Then};
use crate::value::{FunctionId, Value};

/// The most calls of chunks' functions a thread holds at once (`LUA_MAXCALLS`).
const MAX_CALLS: usize = 4096;

impl Machine {
    /// Calls the value at `slot` in the running thread's stack with the `count` values after it (`luaD_precall`). A
    /// chunk's function gets a frame and runs from the next step; a native runs now. Its results go as `returns`
    /// says. The register the value is in, if it is one, names it in an error.
    pub(crate) fn call_at(
        &mut self,
        slot: usize,
        count: usize,
        returns: Returns,
        register: Option<usize>,
    ) -> Result<Option<Stop>, LuaError> {
        let from_native = std::mem::take(&mut self.calling_from_native);
        let boundary = std::mem::take(&mut self.calling_boundary);
        let (function, count) = self.callable(slot, count, register)?;
        match self.heap.function(function) {
            Function::Lua(closure) => {
                let code = Arc::clone(&closure.code);
                let proto = &*code.proto;
                if self.thread().frames.len() >= MAX_CALLS {
                    return Err(self.runtime_error("stack overflow"));
                }
                let base = slot + 1;
                let parameters = proto.parameter_count;
                let mut filled = base + count.min(parameters);
                if proto.is_vararg {
                    let arguments = self.thread().stack[base + parameters.min(count)..base + count].to_vec();
                    let table = self.vararg_table(&arguments);
                    self.ensure_stack(base + proto.registers.max(parameters + 1));
                    let stack = &mut self.thread_mut().stack;
                    stack[filled..base + parameters].fill(Value::Nil);
                    stack[base + parameters] = table;
                    filled = base + parameters + 1;
                }
                let top = base + proto.registers;
                self.ensure_stack(top);
                let thread = self.thread_mut();
                thread.stack[filled.min(top)..top].fill(Value::Nil);
                thread.top = top;
                let called_by_native = from_native;
                let frame =
                    Frame { closure: function, code, base, pc: 0, returns, called_by_native, tail_calls: 0, boundary };
                thread.frames.push(frame);
                Ok(None)
            }
            Function::Native(native) => {
                let native = self.natives[native.native.0].1;
                let arguments = self.thread().stack[slot + 1..slot + 1 + count].to_vec();
                let outer = (self.native_running, self.native_from_lua);
                (self.native_running, self.native_from_lua) = (true, !from_native);
                let under_way = UnderWay { thread: self.current, top: slot + 1 + count, holding: true };
                self.natives_under_way.push(under_way);
                let outcome = native(self, function, arguments);
                self.natives_under_way.pop();
                (self.native_running, self.native_from_lua) = outer;
                self.native_returned(slot, outcome?, returns, boundary)
            }
        }
    }

    /// The function a value calls: itself, or its `__call`, given the value as its first argument (`tryfuncTM`).
    pub(crate) fn callable(
        &mut self,
        slot: usize,
        count: usize,
        register: Option<usize>,
    ) -> Result<(FunctionId, usize), LuaError> {
        let value = self.thread().stack[slot];
        if let Value::Function(function) = value {
            return Ok((function, count));
        }
        let Value::Function(function) = self.metamethod(value, Event::Call) else {
            return Err(self.type_error(value, register, "call"));
        };
        self.ensure_stack(slot + count + 2);
        let stack = &mut self.thread_mut().stack;
        stack.copy_within(slot..=slot + count, slot + 1);
        stack[slot] = Value::Function(function);
        Ok((function, count + 1))
    }

    /// The `arg` table of a function taking `...`: the extra arguments from 1, and their count as `n`
    /// (`adjust_varargs`). Its keys are set in the reference's order, which builds it as `{ n = select("#", ...),
    /// ... }`: `n` first, then the arguments from the last.
    fn vararg_table(&mut self, arguments: &[Value]) -> Value {
        let table = self.heap.new_table();
        let n = self.heap.string(b"n");
        let _ = self.heap.set(table, n, Value::Number(arguments.len() as f64));
        for (index, &argument) in arguments.iter().enumerate().rev() {
            let _ = self.heap.set(table, Value::Number((index + 1) as f64), argument);
        }
        Value::Table(table)
    }

    /// Goes on after a native returned, yielded or asked for a protected call, its function having been at `slot`.
    /// It may yield only where 5.0's `lua_yield` would let it: in a resumed thread, with no boundary below it.
    fn native_returned(
        &mut self,
        slot: usize,
        outcome: Outcome,
        returns: Returns,
        boundary: bool,
    ) -> Result<Option<Stop>, LuaError> {
        match outcome {
            Outcome::Return(results) => {
                self.place(slot, &results);
                self.collect_if_due(slot + results.len());
                self.check_memory(Some(slot + results.len()))?;
                self.finish(returns, slot, results.len())
            }
            Outcome::Yield(values) => {
                if boundary || !self.may_yield() {
                    // Raised in the native, as `lua_yield` raises it: no line of a chunk.
                    let message = self.string("attempt to yield across metamethod/C-call boundary");
                    return Err(LuaError::new(message));
                }
                self.thread_mut().waiting = Some(returns);
                Ok(Some(Stop::Yielded(values)))
            }
            Outcome::CallProtected { function, arguments, handler } => {
                let protected = match returns {
                    Returns::Values { slot, count, then } => {
                        Returns::Protected { slot, count, then, layers: 1, handler: handler.is_some() }
                    }
                    Returns::Protected { slot, count, then, layers, .. } => {
                        Returns::Protected { slot, count, then, layers: layers + 1, handler: handler.is_some() }
                    }
                };
                // `xpcall` keeps its handler in the stack, under the function it calls (`luaB_xpcall`).
                if let Some(handler) = handler {
                    self.place(slot, &[handler]);
                }
                let at = slot + usize::from(handler.is_some());
                self.place(at, &[function]);
                self.place(at + 1, &arguments);
                // As in 5.0, where `pcall` is a call of its own, an error making the call has no line of a chunk.
                (self.calling_from_native, self.calling_boundary) = (true, true);
                let native_running = std::mem::replace(&mut self.native_running, true);
                let called = self.call_at(at, arguments.len(), protected, None);
                self.native_running = native_running;
                match called {
                    Err(error) => {
                        let mut error = self.raised(error);
                        if let Some(handler) = handler
                            && !error.out_of_memory
                        {
                            error = self.handled(handler, error);
                        }
                        self.fail(protected, error)
                    }
                    other => other,
                }
            }
        }
    }

    /// Puts values in the running thread's stack from `slot`.
    pub(crate) fn place(&mut self, slot: usize, values: &[Value]) {
        self.ensure_stack(slot + values.len());
        self.thread_mut().stack[slot..slot + values.len()].copy_from_slice(values);
    }

    /// Gives a call's `count` results, in the stack from `first`, where `returns` says (`luaD_poscall`), and goes on
    /// with what the caller was doing.
    pub(crate) fn finish(&mut self, returns: Returns, first: usize, count: usize) -> Result<Option<Stop>, LuaError> {
        let (slot, wanted, then) = match returns {
            Returns::Values { slot, count, then } => (slot, count, then),
            Returns::Protected { slot, count: wanted, then, layers, .. } => {
                // Moved up before the `true`s go in, as they may begin below where they go.
                self.ensure_stack(slot + layers + count);
                let stack = &mut self.thread_mut().stack;
                stack.copy_within(first..first + count, slot + layers);
                stack[slot..slot + layers].fill(Value::Boolean(true));
                return self.finish(Returns::Values { slot, count: wanted, then }, slot, count + layers);
            }
        };
        let given = wanted.map_or(count, |wanted| wanted.min(count));
        self.ensure_stack(slot + wanted.unwrap_or(count).max(given));
        let thread = self.thread_mut();
        thread.stack.copy_within(first..first + given, slot);
        match wanted {
            Some(wanted) => {
                thread.stack[slot + given..slot + wanted].fill(Value::Nil);
                // As 5.0 after results of a fixed count (`L->top = L->ci->top`): code reading the top with none open
                // reads the frame's, as a damaged chunk may.
                thread.top = thread.frames.last().map_or(thread.top, Frame::top);
            }
            None => thread.top = slot + count,
        }
        if then == Then::Host {
            let results = self.thread().stack[slot..slot + wanted.unwrap_or(count)].to_vec();
            return Ok(Some(Stop::Returned(results)));
        }
        self.then(then)
    }

    /// Goes on with an instruction that called, once the call has returned.
    fn then(&mut self, then: Then) -> Result<Option<Stop>, LuaError> {
        match then {
            Then::Nothing | Then::Host => {}
            Then::Compare { slot, expect, negate } => {
                let answer = is_true(self.thread().stack[slot]) != negate;
                self.jump_if(answer == expect);
            }
            Then::GenericFor { slot } => {
                let more = !self.thread().stack[slot].is_nil();
                self.jump_if(more);
            }
            Then::Concat { a, b, total, last } => return self.concatenate_on(a, b, total, last),
        }
        Ok(None)
    }

    /// After a test, the jump that follows it is taken, or passed over (`dojump`).
    pub(crate) fn jump_if(&mut self, taken: bool) {
        let frame = self.frame_mut();
        let pc = frame.pc;
        frame.pc = if taken { pc.wrapping_add_signed(frame.code.proto.code[pc].sbx()) + 1 } else { pc + 1 };
    }

    /// Catches an error at the latest protected call above `floor`, as `pcall` does (`luaD_pcall`): its handler, if
    /// it has one and the error is not for want of memory, is called while its frames stand; then they are left,
    /// their upvalues closed, and `false` and the error given as its results. None to catch it.
    pub(crate) fn catch(&mut self, floor: usize, error: LuaError) -> Option<Result<Option<Stop>, LuaError>> {
        let frames = &self.thread().frames;
        let found =
            floor + frames[floor..].iter().rposition(|frame| matches!(frame.returns, Returns::Protected { .. }))?;
        let (base, returns) = (frames[found].base, frames[found].returns);
        let error = match returns {
            Returns::Protected { handler: true, .. } if !error.out_of_memory => {
                let handler = self.thread().stack[base - 2];
                self.handled(handler, error)
            }
            _ => error,
        };
        self.close_upvalues(base - 1);
        self.thread_mut().frames.truncate(found);
        Some(self.fail(returns, error))
    }

    /// Gives a protected call's results for an error: `true` for each layer but the innermost, then `false` and the
    /// error, once what an error for want of memory let go is collected.
    fn fail(&mut self, returns: Returns, error: LuaError) -> Result<Option<Stop>, LuaError> {
        let Returns::Protected { slot, count, then, layers, .. } = returns else {
            return Err(error);
        };
        let mut values = vec![Value::Boolean(true); layers - 1];
        values.extend([Value::Boolean(false), error.value]);
        self.place(slot, &values);
        self.check_memory(Some(slot + values.len()))?;
        self.finish(Returns::Values { slot, count, then }, slot, values.len())
    }

    /// What `xpcall`'s handler makes of an error, called where it was raised (`luaG_errormsg`): its first result. A
    /// handler that fails is called on its own error in turn, each call one more of C as 5.0 counts them: at its
    /// limit the error becomes "C stack overflow", and soon past it "error in error handling", as it is at once for
    /// a handler that is no function. A handler that runs out of memory gives that error.
    fn handled(&mut self, handler: Value, mut error: LuaError) -> LuaError {
        let mut calls = self.native_calls();
        loop {
            calls += 1;
            if !matches!(handler, Value::Function(_)) || calls >= MAX_RUNS + MAX_RUNS / 8 {
                return self.message("error in error handling");
            }
            if calls == MAX_RUNS {
                error = self.message("C stack overflow");
                continue;
            }
            match self.call(handler, &[error.value]) {
                Ok(results) => return LuaError::new(results.first().copied().unwrap_or(Value::Nil)),
                Err(again) if again.out_of_memory => return again,
                Err(again) => error = again,
            }
        }
    }

    /// The upvalue of a register of the running thread, the same one each time while it is open (`luaF_findupval`).
    pub(crate) fn find_upvalue(&mut self, slot: usize) -> UpvalueId {
        let open = &self.thread().open;
        let place = open.partition_point(|&(open_slot, _)| open_slot < slot);
        if let Some(&(found, upvalue)) = open.get(place)
            && found == slot
        {
            return upvalue;
        }
        let upvalue = self.heap.new_upvalue(Upvalue::Open { thread: self.current, slot });
        self.thread_mut().open.insert(place, (slot, upvalue));
        upvalue
    }

    /// Closes the running thread's upvalues from a register up: each keeps its value (`luaF_close`).
    pub(crate) fn close_upvalues(&mut self, level: usize) {
        let open = &self.thread().open;
        let from = open.partition_point(|&(slot, _)| slot < level);
        let closing: Vec<_> = self.thread_mut().open.drain(from..).collect();
        for (slot, upvalue) in closing {
            let value = self.thread().stack[slot];
            *self.heap.upvalue_mut(upvalue) = Upvalue::Closed(value);
        }
    }

    /// An upvalue's value, from a thread's register while it is open.
    pub(crate) fn upvalue_value(&self, upvalue: UpvalueId) -> Value {
        match self.heap.upvalue(upvalue) {
            Upvalue::Open { thread, slot } => self.threads[thread.0].stack[slot],
            Upvalue::Closed(value) => value,
        }
    }

    pub(crate) fn set_upvalue_value(&mut self, upvalue: UpvalueId, value: Value) {
        match self.heap.upvalue_mut(upvalue) {
            Upvalue::Open { thread, slot } => {
                let (thread, slot) = (*thread, *slot);
                self.threads[thread.0].stack[slot] = value;
            }
            Upvalue::Closed(closed) => *closed = value,
        }
    }

    /// Makes room in the running thread's stack up to a place.
    pub(crate) fn ensure_stack(&mut self, end: usize) {
        let stack = &mut self.thread_mut().stack;
        if stack.len() < end {
            let grown = end - stack.len();
            stack.resize(end, Value::Nil);
            self.heap.charge(size::STACK_SLOT * grown as u64);
        }
    }
}

/// Whether a value counts as true: all but nil and false.
pub(crate) const fn is_true(value: Value) -> bool {
    !matches!(value, Value::Nil | Value::Boolean(false))
}
