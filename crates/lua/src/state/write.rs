//! A machine's state written as bytes, in the order its parts are read back: what is named before what names it.

use std::collections::HashMap;
use std::sync::Arc;

use super::{FALSE, FUNCTION, NIL, NUMBER, SIGNATURE, STRING, StateError, TABLE, THREAD, TRUE, USERDATA, Writer};
use crate::chunk::Constant;
use crate::function::{Code, Function, NativeId, Upvalue};
use crate::machine::Machine;
use crate::thread::{Frame, Returns, Status, Then, Thread};
use crate::value::Value;

impl Machine {
    /// The machine's whole state as bytes, to be given to [`Machine::restore`]: its heap, every thread, the running
    /// one and the rest, suspended ones in the middle of their calls, and each native named by its name. The same
    /// state is written as the same bytes. What no longer reaches is written too, until collected: a host wanting
    /// the least collects garbage first.
    ///
    /// # Errors
    ///
    /// During a run, as from a native, or where two natives share a name a function calls by.
    pub fn save(&self) -> Result<Vec<u8>, StateError> {
        if self.run_under_way() {
            return Err(StateError::RunUnderway);
        }
        let heap = &self.heap;
        let (strings, tables, functions, upvalues) = (heap.strings(), heap.tables(), heap.functions(), heap.upvalues());
        let mut saving = Saving::default();
        for (_, function) in functions.live() {
            match function {
                Function::Lua(closure) => {
                    saving.code(&closure.code);
                }
                Function::Native(native) => saving.native(self, native.native)?,
            }
        }
        let mut writer = Writer::default();
        writer.bytes.extend_from_slice(SIGNATURE);
        for count in [strings.len(), saving.codes.len(), upvalues.len(), tables.len(), functions.len()] {
            writer.count(count);
        }
        writer.count(self.threads.len());
        writer.count(heap.userdata().len());
        let free: [Vec<usize>; 6] = [
            strings.free().collect(),
            upvalues.free().collect(),
            tables.free().collect(),
            functions.free().collect(),
            self.threads.free().collect(),
            heap.userdata().free().collect(),
        ];
        for places in free {
            writer.count(places.len());
            for place in places {
                writer.count(place);
            }
        }
        writer.count(saving.natives.len());
        for &native in &saving.natives {
            writer.text(self.natives[native.0].0.as_bytes());
        }
        for (_, text) in strings.live() {
            writer.text(text);
        }
        for (code, inner) in &saving.codes {
            write_code(&mut writer, code, inner);
        }
        for (_, upvalue) in upvalues.live() {
            match *upvalue {
                Upvalue::Closed(value) => {
                    writer.byte(0);
                    write_value(&mut writer, value);
                }
                Upvalue::Open { thread, slot } => {
                    writer.byte(1);
                    writer.count(thread.0);
                    writer.count(slot);
                }
            }
        }
        for (_, table) in tables.live() {
            writer.optional(table.metatable().map(|metatable| metatable.0));
            let slots: Vec<_> = table.slots().collect();
            writer.count(slots.len());
            for (key, value, walkable) in slots {
                write_value(&mut writer, key);
                write_value(&mut writer, value);
                if value.is_nil() {
                    writer.flag(walkable);
                }
            }
        }
        for (_, userdata) in heap.userdata().live() {
            writer.big(userdata.host);
            writer.optional(userdata.metatable.map(|metatable| metatable.0));
        }
        for (_, function) in functions.live() {
            write_function(&mut writer, &saving, function);
        }
        for (_, thread) in self.threads.live() {
            write_thread(&mut writer, thread);
        }
        for place in [self.current.0, self.sizes.0, self.registry.0] {
            writer.count(place);
        }
        writer.big(heap.in_use);
        writer.big(heap.threshold);
        Ok(writer.bytes)
    }
}

/// What the state names by place of its own: each native it calls, and each function's code, the code inside a
/// function before it.
#[derive(Default)]
struct Saving {
    natives: Vec<NativeId>,
    native_places: HashMap<NativeId, usize>,
    /// Each code, with the places of the codes inside it.
    codes: Vec<(Arc<Code>, Vec<usize>)>,
    code_places: HashMap<*const Code, usize>,
}

impl Saving {
    fn native(&mut self, machine: &Machine, native: NativeId) -> Result<(), StateError> {
        if self.native_places.contains_key(&native) {
            return Ok(());
        }
        let name = machine.natives[native.0].0;
        if machine.natives.iter().filter(|&&(other, _)| other == name).count() > 1 {
            return Err(StateError::SharedName(name.to_string()));
        }
        self.native_places.insert(native, self.natives.len());
        self.natives.push(native);
        Ok(())
    }

    /// The place of a function's code, the codes inside it placed first. Code nests as deeply as a chunk's functions
    /// may, so going down it on Rust's stack is bounded.
    fn code(&mut self, code: &Arc<Code>) -> usize {
        if let Some(&place) = self.code_places.get(&Arc::as_ptr(code)) {
            return place;
        }
        let inner = code.functions.iter().map(|inner| self.code(inner)).collect();
        let place = self.codes.len();
        self.codes.push((Arc::clone(code), inner));
        self.code_places.insert(Arc::as_ptr(code), place);
        place
    }
}

fn write_value(writer: &mut Writer, value: Value) {
    match value {
        Value::Nil => writer.byte(NIL),
        Value::Boolean(false) => writer.byte(FALSE),
        Value::Boolean(true) => writer.byte(TRUE),
        Value::Number(number) => {
            writer.byte(NUMBER);
            writer.number(number);
        }
        Value::String(string) => {
            writer.byte(STRING);
            writer.count(string.0);
        }
        Value::Table(table) => {
            writer.byte(TABLE);
            writer.count(table.0);
        }
        Value::Function(function) => {
            writer.byte(FUNCTION);
            writer.count(function.0);
        }
        Value::Thread(thread) => {
            writer.byte(THREAD);
            writer.count(thread.0);
        }
        Value::Userdata(userdata) => {
            writer.byte(USERDATA);
            writer.count(userdata.0);
        }
    }
}

/// A function's code: its function as compiled, but for the functions inside it, which are named by place.
fn write_code(writer: &mut Writer, code: &Code, inner: &[usize]) {
    let proto = &*code.proto;
    match &proto.source {
        None => writer.byte(0),
        Some(source) => {
            writer.byte(1);
            writer.text(source);
        }
    }
    for count in [proto.line_defined, proto.upvalue_count, proto.parameter_count, proto.max_stack] {
        writer.count(count);
    }
    writer.flag(proto.is_vararg);
    writer.count(proto.lines.len());
    for &line in &proto.lines {
        writer.count(line.cast_unsigned() as usize);
    }
    writer.count(proto.locals.len());
    for local in &proto.locals {
        writer.text(&local.name);
        writer.count(local.start);
        writer.count(local.end);
    }
    writer.count(proto.upvalue_names.len());
    for name in &proto.upvalue_names {
        writer.text(name);
    }
    writer.count(proto.constants.len());
    for constant in &proto.constants {
        match constant {
            Constant::Nil => writer.byte(NIL),
            Constant::Boolean(false) => writer.byte(FALSE),
            Constant::Boolean(true) => writer.byte(TRUE),
            Constant::Number(number) => {
                writer.byte(NUMBER);
                writer.number(*number);
            }
            Constant::String(text) => {
                writer.byte(STRING);
                writer.text(text);
            }
        }
    }
    writer.count(inner.len());
    for &place in inner {
        writer.count(place);
    }
    writer.count(proto.code.len());
    for instruction in &proto.code {
        writer.bytes.extend_from_slice(&instruction.0.to_le_bytes());
    }
}

fn write_function(writer: &mut Writer, saving: &Saving, function: &Function) {
    match function {
        Function::Lua(closure) => {
            writer.byte(0);
            writer.count(saving.code_places[&Arc::as_ptr(&closure.code)]);
            writer.count(closure.environment.0);
            writer.count(closure.upvalues.len());
            for upvalue in &closure.upvalues {
                writer.count(upvalue.0);
            }
        }
        Function::Native(native) => {
            writer.byte(1);
            writer.count(saving.native_places[&native.native]);
            writer.count(native.upvalues.len());
            for &value in &native.upvalues {
                write_value(writer, value);
            }
        }
    }
}

fn write_thread(writer: &mut Writer, thread: &Thread) {
    writer.count(thread.globals.0);
    writer.byte(match thread.status {
        Status::Suspended => 0,
        Status::Running => 1,
        Status::Normal => 2,
        Status::Dead => 3,
    });
    writer.count(thread.top);
    writer.count(thread.stack.len());
    for &value in &thread.stack {
        write_value(writer, value);
    }
    writer.count(thread.open.len());
    for &(slot, upvalue) in &thread.open {
        writer.count(slot);
        writer.count(upvalue.0);
    }
    match thread.waiting {
        None => writer.byte(0),
        Some(returns) => {
            writer.byte(1);
            write_returns(writer, returns);
        }
    }
    writer.count(thread.frames.len());
    for frame in &thread.frames {
        write_frame(writer, frame);
    }
}

/// A frame's call: its code is its closure's, and is not written again.
fn write_frame(writer: &mut Writer, frame: &Frame) {
    writer.count(frame.closure.0);
    writer.count(frame.base);
    writer.count(frame.pc);
    write_returns(writer, frame.returns);
    writer.flag(frame.called_by_native);
    writer.count(frame.tail_calls);
    writer.flag(frame.boundary);
}

fn write_returns(writer: &mut Writer, returns: Returns) {
    let (slot, count, then) = match returns {
        Returns::Values { slot, count, then } => {
            writer.byte(0);
            (slot, count, then)
        }
        Returns::Protected { slot, count, then, layers, handler } => {
            writer.byte(1);
            writer.count(layers);
            writer.flag(handler);
            (slot, count, then)
        }
    };
    writer.count(slot);
    writer.optional(count);
    match then {
        Then::Nothing => writer.byte(0),
        Then::Host => writer.byte(1),
        Then::Compare { slot, expect, negate } => {
            writer.byte(2);
            writer.count(slot);
            writer.flag(expect);
            writer.flag(negate);
        }
        Then::GenericFor { slot } => {
            writer.byte(3);
            writer.count(slot);
        }
        Then::Concat { a, b, total, last } => {
            writer.byte(4);
            for part in [a, b, total, last] {
                writer.count(part);
            }
        }
    }
}
