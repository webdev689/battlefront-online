use std::sync::Arc;

use crate::call::is_true;
use crate::error::LuaError;
use crate::function::{Closure, Function};
use crate::machine::{Machine, Stop};
use crate::meta::Reach;
use crate::opcodes::{CONSTANT_BASE, Instruction, LIST_BATCH, Opcode};
use crate::operations::{Compared, Operand};
use crate::thread::{Returns, Then};
use crate::value::{TableId, Value};

impl Machine {
    /// Runs the running thread's frames above `floor` until the call the run began returns or the thread yields,
    /// catching errors at the protected calls among them.
    pub(crate) fn execute(&mut self, floor: usize) -> Result<Stop, LuaError> {
        loop {
            let mut error = match self.run_frames() {
                Ok(stop) => return Ok(stop),
                Err(error) => error,
            };
            loop {
                error = self.raised(error);
                match self.catch(floor, error) {
                    None => return Err(error),
                    Some(Ok(None)) => break,
                    Some(Ok(Some(stop))) => return Ok(stop),
                    Some(Err(again)) => error = again,
                }
            }
        }
    }

    /// Runs instructions of the running frame, and the frames it calls, until a run stops (`luaV_execute`).
    fn run_frames(&mut self) -> Result<Stop, LuaError> {
        loop {
            let (instruction, base) = {
                let frame = self.frame_mut();
                frame.pc += 1;
                (frame.code.proto.code[frame.pc - 1], frame.base)
            };
            self.count_step()?;
            if self.heap.past_limit || self.heap.collect_next {
                let top = self.frame().top().max(self.thread().top);
                self.check_memory(Some(top))?;
            }
            if let Some(stop) = self.step(instruction, base)? {
                return Ok(stop);
            }
        }
    }

    /// One instruction, its frame's registers from `base`.
    #[expect(clippy::too_many_lines, reason = "one arm for each of 5.0's instructions, as its own loop has them")]
    fn step(&mut self, instruction: Instruction, base: usize) -> Result<Option<Stop>, LuaError> {
        let Some(opcode) = instruction.opcode() else {
            return Err(self.runtime_error("bad code"));
        };
        let (a, b, c_argument) = (instruction.a(), instruction.b(), instruction.c());
        match opcode {
            Opcode::Move => self.set(base, a, self.get(base, b)),
            Opcode::LoadConstant => self.set(base, a, self.constant(instruction.bx())),
            Opcode::LoadBoolean => {
                self.set(base, a, Value::Boolean(b != 0));
                if c_argument != 0 {
                    self.frame_mut().pc += 1;
                }
            }
            Opcode::LoadNil => {
                for register in a..=b {
                    self.set(base, register, Value::Nil);
                }
            }
            Opcode::GetUpvalue => {
                let upvalue = self.closure().upvalues[b];
                self.set(base, a, self.upvalue_value(upvalue));
            }
            Opcode::GetGlobal => {
                let environment = Value::Table(self.closure().environment);
                let reach = self.index(environment, self.constant(instruction.bx()), None)?;
                return self.reach_into(reach, base + a);
            }
            Opcode::GetTable => {
                let key = self.operand(base, c_argument).value;
                let reach = self.index(self.get(base, b), key, Some(b))?;
                return self.reach_into(reach, base + a);
            }
            Opcode::SetGlobal => {
                let environment = Value::Table(self.closure().environment);
                let key = self.constant(instruction.bx());
                let reach = self.new_index(environment, key, self.get(base, a), None)?;
                return self.store_through(reach);
            }
            Opcode::SetUpvalue => {
                let upvalue = self.closure().upvalues[b];
                self.set_upvalue_value(upvalue, self.get(base, a));
            }
            Opcode::SetTable => {
                let (key, value) = (self.operand(base, b).value, self.operand(base, c_argument).value);
                let reach = self.new_index(self.get(base, a), key, value, Some(a))?;
                return self.store_through(reach);
            }
            Opcode::NewTable => {
                let table = self.heap.new_table();
                self.set(base, a, Value::Table(table));
                self.collect_if_due(self.frame().top());
            }
            Opcode::Method => {
                let object = self.get(base, b);
                self.set(base, a + 1, object);
                let key = self.operand(base, c_argument).value;
                let reach = self.index(object, key, Some(b))?;
                return self.reach_into(reach, base + a);
            }
            Opcode::Add | Opcode::Subtract | Opcode::Multiply | Opcode::Divide | Opcode::Power => {
                let (left, right) = (self.operand(base, b), self.operand(base, c_argument));
                if let (Value::Number(x), Value::Number(y)) = (left.value, right.value) {
                    let result = match opcode {
                        Opcode::Add => Some(x + y),
                        Opcode::Subtract => Some(x - y),
                        Opcode::Multiply => Some(x * y),
                        Opcode::Divide => Some(x / y),
                        _ => None,
                    };
                    if let Some(result) = result {
                        self.set(base, a, Value::Number(result));
                        return Ok(None);
                    }
                }
                let reach = self.arithmetic(opcode, left, right)?;
                return self.reach_into(reach, base + a);
            }
            Opcode::Negate => {
                let reach = self.negate(Operand { value: self.get(base, b), register: Some(b) })?;
                return self.reach_into(reach, base + a);
            }
            Opcode::Not => self.set(base, a, Value::Boolean(!is_true(self.get(base, b)))),
            Opcode::Concatenate => return self.concatenate_on(a, b, c_argument - b + 1, c_argument),
            Opcode::Jump => self.jump(instruction),
            Opcode::Equal | Opcode::LessThan | Opcode::LessEqual => {
                let (left, right) = (self.operand(base, b).value, self.operand(base, c_argument).value);
                let compared = match opcode {
                    Opcode::Equal => self.equal(left, right),
                    _ => self.less(left, right, opcode == Opcode::LessEqual)?,
                };
                let expect = a != 0;
                match compared {
                    Compared::Answer(answer) => self.jump_if(answer == expect),
                    Compared::Ask { metamethod, left, right, negate } => {
                        let slot = self.frame().top();
                        let then = Then::Compare { slot, expect, negate };
                        let returns = Returns::Values { slot, count: Some(1), then };
                        return self.call_metamethod(metamethod, &[left, right], returns);
                    }
                }
            }
            Opcode::Test => {
                let value = self.get(base, b);
                let taken = is_true(value) == (c_argument != 0);
                if taken {
                    self.set(base, a, value);
                }
                self.jump_if(taken);
            }
            Opcode::Call => {
                let slot = base + a;
                if b != 0 {
                    self.thread_mut().top = slot + b;
                }
                let count = self.open_count(slot + 1);
                let returns = Returns::Values { slot, count: c_argument.checked_sub(1), then: Then::Nothing };
                return self.call_at(slot, count, returns, Some(a));
            }
            Opcode::TailCall => return self.tail_call(base, a, b),
            Opcode::Return => {
                let first = base + a;
                let count = if b == 0 { self.open_count(first) } else { b - 1 };
                self.close_upvalues(base);
                let returns = self.frame().returns;
                self.thread_mut().frames.pop();
                return self.finish(returns, first, count);
            }
            Opcode::ForLoop => self.for_loop(instruction, base)?,
            Opcode::GenericForLoop => {
                let slot = base + a + c_argument + 3;
                let state = [self.get(base, a), self.get(base, a + 1), self.get(base, a + 2)];
                self.place(slot, &state);
                let first = base + a + 2;
                let returns = Returns::Values {
                    slot: first,
                    count: Some(c_argument + 1),
                    then: Then::GenericFor { slot: first },
                };
                self.calling_boundary = true;
                return self.call_at(slot, 2, returns, Some(a + c_argument + 3));
            }
            Opcode::GenericForPrepare => {
                self.jump(instruction);
                // As the reference's `__iter`: a table is walked by the global `pairs`, in the reference's order.
                if let Value::Table(_) = self.get(base, a) {
                    let pairs = self.global("pairs");
                    let returns = Returns::Values { slot: base + a, count: Some(3), then: Then::Nothing };
                    return self.call_metamethod(pairs, &[self.get(base, a)], returns);
                }
            }
            Opcode::SetList | Opcode::SetListOpen => {
                let batch = instruction.bx();
                let count = match opcode {
                    Opcode::SetList => (batch & (LIST_BATCH - 1)) + 1,
                    _ => self.open_count(base + a + 1),
                };
                let table = self.table_in(base, a)?;
                let first = batch & !(LIST_BATCH - 1);
                // From the first item to the last, as the reference sets them, where 5.0 sets them from the last.
                for item in 1..=count {
                    let value = self.get(base, a + item);
                    self.set_raw(table, Value::Number((first + item) as f64), value)?;
                }
            }
            Opcode::Close => self.close_upvalues(base + a),
            Opcode::Closure => {
                self.closure_at(instruction, base);
                self.collect_if_due(self.frame().top());
            }
        }
        Ok(None)
    }

    fn get(&self, base: usize, register: usize) -> Value {
        self.thread().stack[base + register]
    }

    fn set(&mut self, base: usize, register: usize, value: Value) {
        self.thread_mut().stack[base + register] = value;
    }

    fn constant(&self, index: usize) -> Value {
        self.frame().code.constants[index]
    }

    /// A B or C argument: a register, or from 250 a constant (`RKB`, `RKC`).
    fn operand(&self, base: usize, argument: usize) -> Operand {
        match argument.checked_sub(CONSTANT_BASE) {
            Some(index) => Operand { value: self.constant(index), register: None },
            None => Operand { value: self.get(base, argument), register: Some(argument) },
        }
    }

    /// The running frame's closure.
    fn closure(&self) -> &Closure {
        match self.heap.function(self.frame().closure) {
            Function::Lua(closure) => closure,
            Function::Native(_) => unreachable!("a frame runs a chunk's function"),
        }
    }

    fn jump(&mut self, instruction: Instruction) {
        let frame = self.frame_mut();
        frame.pc = frame.pc.wrapping_add_signed(instruction.sbx());
    }

    /// Puts a value reached into a place, or calls the metamethod that gives it there.
    fn reach_into(&mut self, reach: Reach, slot: usize) -> Result<Option<Stop>, LuaError> {
        match reach {
            Reach::Value(value) => {
                self.thread_mut().stack[slot] = value;
                Ok(None)
            }
            Reach::Call(metamethod, arguments) => {
                let returns = Returns::Values { slot, count: Some(1), then: Then::Nothing };
                self.call_metamethod(metamethod, &arguments[..2], returns)
            }
        }
    }

    /// Goes on after a value is written: done, or `__newindex` called with the table, key and value, its results
    /// dropped (`callTM`).
    fn store_through(&mut self, reach: Reach) -> Result<Option<Stop>, LuaError> {
        match reach {
            Reach::Value(_) => Ok(None),
            Reach::Call(metamethod, arguments) => {
                let returns = Returns::Values { slot: self.frame().top(), count: Some(0), then: Then::Nothing };
                self.call_metamethod(metamethod, &arguments, returns)
            }
        }
    }

    /// Calls a function on the running frame's own account, past its registers (`callTMres`, `callTM`).
    fn call_metamethod(
        &mut self,
        function: Value,
        arguments: &[Value],
        returns: Returns,
    ) -> Result<Option<Stop>, LuaError> {
        let top = self.frame().top();
        self.place(top, &[function]);
        self.place(top + 1, arguments);
        self.calling_boundary = true;
        self.call_at(top, arguments.len(), returns, None)
    }

    /// Concatenates registers b to `last`, `total` of them, into a, calling `__concat` as it must (`OP_CONCAT`).
    pub(crate) fn concatenate_on(
        &mut self,
        a: usize,
        b: usize,
        total: usize,
        last: usize,
    ) -> Result<Option<Stop>, LuaError> {
        match self.concatenate(total, last)? {
            Some((total, last, Reach::Call(metamethod, arguments))) => {
                let slot = self.frame().base + last;
                let returns = Returns::Values { slot, count: Some(1), then: Then::Concat { a, b, total, last } };
                self.call_metamethod(metamethod, &arguments[..2], returns)
            }
            _ => {
                self.set_slot(a, self.slot(b));
                self.collect_if_due(self.frame().top());
                Ok(None)
            }
        }
    }

    /// `return f(...)` (`OP_TAILCALL`): a chunk's function takes the frame's place; any other is called as by
    /// `OP_CALL`, its results all kept for the return after it.
    fn tail_call(&mut self, base: usize, a: usize, b: usize) -> Result<Option<Stop>, LuaError> {
        let slot = base + a;
        if b != 0 {
            self.thread_mut().top = slot + b;
        }
        let (function, count) = self.callable(slot, self.open_count(slot + 1), Some(a))?;
        if let Function::Native(_) = self.heap.function(function) {
            let returns = Returns::Values { slot, count: None, then: Then::Nothing };
            return self.call_at(slot, count, returns, Some(a));
        }
        self.close_upvalues(base);
        let (returns, called_by_native, tail_calls, boundary) = {
            let frame = self.frame();
            (frame.returns, frame.called_by_native, frame.tail_calls, frame.boundary)
        };
        let thread = self.thread_mut();
        thread.stack.copy_within(slot..=slot + count, base - 1);
        thread.frames.pop();
        let called = self.call_at(base - 1, count, returns, None)?;
        let frame = self.frame_mut();
        (frame.called_by_native, frame.tail_calls, frame.boundary) = (called_by_native, tail_calls + 1, boundary);
        Ok(called)
    }

    /// A step of a numeric `for` (`OP_FORLOOP`): the limit and step made numbers where they are strings.
    fn for_loop(&mut self, instruction: Instruction, base: usize) -> Result<(), LuaError> {
        let a = instruction.a();
        let Value::Number(index) = self.get(base, a) else {
            return Err(self.runtime_error("`for' initial value must be a number"));
        };
        let Some(limit) = self.to_number(self.get(base, a + 1)) else {
            return Err(self.runtime_error("`for' limit must be a number"));
        };
        self.set(base, a + 1, Value::Number(limit));
        let Some(step) = self.to_number(self.get(base, a + 2)) else {
            return Err(self.runtime_error("`for' step must be a number"));
        };
        self.set(base, a + 2, Value::Number(step));
        let next = index + step;
        if if step > 0.0 { next <= limit } else { next >= limit } {
            self.jump(instruction);
            self.set(base, a, Value::Number(next));
        }
        Ok(())
    }

    /// The table a list constructor fills.
    fn table_in(&mut self, base: usize, register: usize) -> Result<TableId, LuaError> {
        match self.get(base, register) {
            Value::Table(table) => Ok(table),
            other => Err(self.type_error(other, Some(register), "index")),
        }
    }

    /// A closure of one of the frame's functions, its upvalues named by the instructions after (`OP_CLOSURE`).
    fn closure_at(&mut self, instruction: Instruction, base: usize) {
        let code = Arc::clone(&self.frame().code.functions[instruction.bx()]);
        let (environment, count) = (self.closure().environment, code.proto.upvalue_count);
        let mut upvalues = Vec::with_capacity(count);
        for _ in 0..count {
            let pseudo = {
                let frame = self.frame_mut();
                frame.pc += 1;
                frame.code.proto.code[frame.pc - 1]
            };
            upvalues.push(match pseudo.opcode() {
                Some(Opcode::GetUpvalue) => self.closure().upvalues[pseudo.b()],
                _ => self.find_upvalue(base + pseudo.b()),
            });
        }
        let closure = Function::Lua(Closure { code, upvalues, environment });
        let function = self.heap.new_function(closure);
        self.set(base, instruction.a(), Value::Function(function));
    }
}
