//! A saved state read back, every part checked before the machine takes any of it.

use std::sync::Arc;

use super::{FALSE, FUNCTION, NIL, NUMBER, Read, Reader, SIGNATURE, STRING, StateError, TABLE, THREAD, TRUE};
use crate::check::check_code;
use crate::chunk::{Constant, Local, MAX_DEPTH, Proto};
use crate::function::{Closure, Code, Function, NativeClosure, NativeId, Upvalue, UpvalueId};
use crate::heap::Heap;
use crate::machine::Machine;
use crate::meta::Event;
use crate::opcodes::Instruction;
use crate::table::Table;
use crate::thread::{Frame, Returns, Status, Then, Thread};
use crate::value::{FunctionId, StringId, TableId, ThreadId, Value};

impl Machine {
    /// Replaces the machine's state with one [`Machine::save`] wrote. The natives it calls are found by name among
    /// this machine's, so the host opens the same libraries first; the machine keeps its own natives, `math.random`'s
    /// source, run limit and output. Nothing changes unless the whole state is restored.
    ///
    /// # Errors
    ///
    /// During a run, where the state calls a native this machine lacks or has twice, and where the bytes are not a
    /// saved state, or one damaged: every place, count and thread is checked, as a state may come from anywhere.
    pub fn restore(&mut self, bytes: &[u8]) -> Result<(), StateError> {
        if self.run_under_way() {
            return Err(StateError::RunUnderway);
        }
        let mut reader = Reader { bytes, at: 0 };
        if reader.take(SIGNATURE.len()).ok() != Some(SIGNATURE) {
            return Err(StateError::Damaged("its signature"));
        }
        let counts = Counts {
            strings: reader.length()?,
            codes: reader.length()?,
            upvalues: reader.length()?,
            tables: reader.length()?,
            functions: reader.length()?,
            threads: reader.length()?,
        };
        let natives = self.read_natives(&mut reader)?;
        let mut reading = Reading { reader, counts };
        let strings = (0..counts.strings).map(|_| reading.reader.text()).collect::<Read<Vec<_>>>()?;
        let mut heap = Heap::with_strings(&strings).ok_or(StateError::Damaged("a string twice"))?;
        let mut codes: Vec<(Arc<Code>, usize)> = Vec::new();
        for place in 0..counts.codes {
            let code = reading.code(&mut heap, &codes, place)?;
            codes.push(code);
        }
        let upvalues = (0..counts.upvalues).map(|_| reading.upvalue()).collect::<Read<Vec<_>>>()?;
        let tables = (0..counts.tables).map(|_| reading.table()).collect::<Read<Vec<_>>>()?;
        let functions = (0..counts.functions).map(|_| reading.function(&codes, &natives)).collect::<Read<Vec<_>>>()?;
        let threads = (0..counts.threads).map(|_| reading.thread(&functions)).collect::<Read<Vec<_>>>()?;
        let current = ThreadId(reading.reader.place(counts.threads)?);
        let sizes = TableId(reading.reader.place(counts.tables)?);
        if reading.reader.at != bytes.len() {
            return Err(StateError::Damaged("bytes after its end"));
        }
        heap.set_parts(tables, functions, upvalues);
        super::threads::check(&heap, &threads, current)?;
        self.event_names = Event::ALL.map(|event| heap.string(event.name().as_bytes()));
        (self.heap, self.threads, self.current, self.sizes) = (heap, threads, current, sizes);
        Ok(())
    }

    /// The natives the state calls, each found by its name among the machine's.
    fn read_natives(&self, reader: &mut Reader) -> Read<Vec<NativeId>> {
        let count = reader.length()?;
        let mut natives = Vec::new();
        for _ in 0..count {
            let name = reader.text()?;
            let mut found = self.natives.iter().enumerate().filter(|(_, (other, _))| other.as_bytes() == &*name);
            let shown = || String::from_utf8_lossy(&name).into_owned();
            match (found.next(), found.next()) {
                (Some((place, _)), None) => natives.push(NativeId(place)),
                (None, _) => return Err(StateError::UnknownNative(shown())),
                (Some(_), Some(_)) => return Err(StateError::SharedName(shown())),
            }
        }
        Ok(natives)
    }
}

/// How many of each part the state holds, so a place can be checked before the part it names is read.
#[derive(Clone, Copy)]
struct Counts {
    strings: usize,
    codes: usize,
    upvalues: usize,
    tables: usize,
    functions: usize,
    threads: usize,
}

struct Reading<'bytes> {
    reader: Reader<'bytes>,
    counts: Counts,
}

impl Reading<'_> {
    fn value(&mut self) -> Read<Value> {
        let counts = self.counts;
        Ok(match self.reader.byte()? {
            NIL => Value::Nil,
            FALSE => Value::Boolean(false),
            TRUE => Value::Boolean(true),
            NUMBER => Value::Number(self.reader.number()?),
            STRING => Value::String(StringId(self.reader.place(counts.strings)?)),
            TABLE => Value::Table(TableId(self.reader.place(counts.tables)?)),
            FUNCTION => Value::Function(FunctionId(self.reader.place(counts.functions)?)),
            THREAD => Value::Thread(ThreadId(self.reader.place(counts.threads)?)),
            _ => return Err(StateError::Damaged("a value of no kind")),
        })
    }

    /// A function's code and how deeply functions nest in it, the codes inside it read before it. Checked as a
    /// chunk read is (`luaG_checkcode`); its constants made values in the heap.
    fn code(&mut self, heap: &mut Heap, codes: &[(Arc<Code>, usize)], place: usize) -> Read<(Arc<Code>, usize)> {
        let reader = &mut self.reader;
        let source = if reader.flag()? { Some(Arc::from(reader.text()?)) } else { None };
        let (line_defined, upvalue_count) = (reader.count()?, reader.count()?);
        let (parameter_count, max_stack, is_vararg) = (reader.count()?, reader.count()?, reader.flag()?);
        let count = reader.length()?;
        let line = |reader: &mut Reader| {
            let line = u32::try_from(reader.count()?).map_err(|_| StateError::Damaged("a line too large"))?;
            Ok(line.cast_signed())
        };
        let lines = (0..count).map(|_| line(reader)).collect::<Read<_>>()?;
        let count = reader.length()?;
        let local =
            |reader: &mut Reader| Ok(Local { name: reader.text()?, start: reader.count()?, end: reader.count()? });
        let locals = (0..count).map(|_| local(reader)).collect::<Read<_>>()?;
        let count = reader.length()?;
        let upvalue_names = (0..count).map(|_| reader.text()).collect::<Read<_>>()?;
        let count = reader.length()?;
        let constants = (0..count).map(|_| constant(reader)).collect::<Read<Vec<_>>>()?;
        let count = reader.length()?;
        let inner = (0..count).map(|_| reader.place(place).map(|inner| &codes[inner])).collect::<Read<Vec<_>>>()?;
        let depth = 1 + inner.iter().map(|&(_, depth)| *depth).max().unwrap_or(0);
        if depth > MAX_DEPTH {
            return Err(StateError::Damaged("functions nested too deeply"));
        }
        let count = reader.length()?;
        let mut code = Vec::new();
        for _ in 0..count {
            let mut word = [0; 4];
            word.copy_from_slice(reader.take(4)?);
            code.push(Instruction(u32::from_le_bytes(word)));
        }
        let mut proto = Proto {
            source,
            line_defined,
            upvalue_count,
            parameter_count,
            is_vararg,
            max_stack,
            registers: max_stack,
            lines,
            locals,
            upvalue_names,
            constants,
            functions: inner.iter().map(|(code, _)| Arc::clone(&code.proto)).collect(),
            code,
        };
        if !proto.upvalue_names.is_empty() && proto.upvalue_names.len() != upvalue_count {
            return Err(StateError::Damaged("upvalue names not one for each upvalue"));
        }
        proto.registers = check_code(&proto).ok_or(StateError::Damaged("code 5.0 refuses"))?;
        let values = proto.constants.iter().map(|constant| constant_value(heap, constant)).collect();
        let functions = inner.iter().map(|(code, _)| Arc::clone(code)).collect();
        Ok((Arc::new(Code { proto: Arc::new(proto), constants: values, functions }), depth))
    }

    fn upvalue(&mut self) -> Read<Upvalue> {
        Ok(match self.reader.byte()? {
            0 => Upvalue::Closed(self.value()?),
            1 => {
                let thread = ThreadId(self.reader.place(self.counts.threads)?);
                Upvalue::Open { thread, slot: self.reader.count()? }
            }
            _ => return Err(StateError::Damaged("an upvalue neither open nor closed")),
        })
    }

    fn table(&mut self) -> Read<Table> {
        let metatable = self.optional_place(self.counts.tables)?.map(TableId);
        let count = self.reader.length()?;
        let mut slots = Vec::new();
        for _ in 0..count {
            let (key, value) = (self.value()?, self.value()?);
            let walkable = value.is_nil() && self.reader.flag()?;
            slots.push((key, value, walkable));
        }
        Table::from_slots(&slots, metatable).ok_or(StateError::Damaged("a table's keys"))
    }

    fn function(&mut self, codes: &[(Arc<Code>, usize)], natives: &[NativeId]) -> Read<Function> {
        Ok(match self.reader.byte()? {
            0 => {
                let code = Arc::clone(&codes[self.reader.place(codes.len())?].0);
                let environment = TableId(self.reader.place(self.counts.tables)?);
                let count = self.reader.length()?;
                if count != code.proto.upvalue_count {
                    return Err(StateError::Damaged("a function's upvalues not as its code counts them"));
                }
                let upvalues =
                    (0..count).map(|_| self.reader.place(self.counts.upvalues).map(UpvalueId)).collect::<Read<_>>()?;
                Function::Lua(Closure { code, upvalues, environment })
            }
            1 => {
                let native = natives[self.reader.place(natives.len())?];
                let count = self.reader.length()?;
                let upvalues = (0..count).map(|_| self.value()).collect::<Read<_>>()?;
                Function::Native(NativeClosure { native, upvalues })
            }
            _ => return Err(StateError::Damaged("a function neither Lua's nor a native")),
        })
    }

    fn thread(&mut self, functions: &[Function]) -> Read<Thread> {
        let globals = TableId(self.reader.place(self.counts.tables)?);
        let status = match self.reader.byte()? {
            0 => Status::Suspended,
            1 => Status::Running,
            2 => Status::Normal,
            3 => Status::Dead,
            _ => return Err(StateError::Damaged("a thread of no status")),
        };
        let top = self.reader.count()?;
        let count = self.reader.length()?;
        let stack = (0..count).map(|_| self.value()).collect::<Read<_>>()?;
        let count = self.reader.length()?;
        let mut open = Vec::new();
        for _ in 0..count {
            open.push((self.reader.count()?, UpvalueId(self.reader.place(self.counts.upvalues)?)));
        }
        let waiting = if self.reader.flag()? { Some(self.returns()?) } else { None };
        let count = self.reader.length()?;
        let frames = (0..count).map(|_| self.frame(functions)).collect::<Read<_>>()?;
        Ok(Thread { stack, top, frames, open, status, waiting, globals })
    }

    fn frame(&mut self, functions: &[Function]) -> Read<Frame> {
        let closure = FunctionId(self.reader.place(functions.len())?);
        let Function::Lua(called) = &functions[closure.0] else {
            return Err(StateError::Damaged("a call of a native among a thread's frames"));
        };
        let code = Arc::clone(&called.code);
        let (base, pc, returns) = (self.reader.count()?, self.reader.count()?, self.returns()?);
        let called_by_native = self.reader.flag()?;
        let (tail_calls, boundary) = (self.reader.count()?, self.reader.flag()?);
        Ok(Frame { closure, code, base, pc, returns, called_by_native, tail_calls, boundary })
    }

    fn returns(&mut self) -> Read<Returns> {
        let protected = match self.reader.byte()? {
            0 => None,
            1 => Some((self.reader.count()?, self.reader.flag()?)),
            _ => return Err(StateError::Damaged("results going nowhere")),
        };
        let (slot, count) = (self.reader.count()?, self.reader.optional()?);
        let reader = &mut self.reader;
        let then = match reader.byte()? {
            0 => Then::Nothing,
            1 => Then::Host,
            2 => Then::Compare { slot: reader.count()?, expect: reader.flag()?, negate: reader.flag()? },
            3 => Then::GenericFor { slot: reader.count()? },
            4 => Then::Concat { a: reader.count()?, b: reader.count()?, total: reader.count()?, last: reader.count()? },
            _ => return Err(StateError::Damaged("a call followed by nothing known")),
        };
        Ok(match protected {
            None => Returns::Values { slot, count, then },
            Some((layers, handler)) => Returns::Protected { slot, count, then, layers, handler },
        })
    }

    fn optional_place(&mut self, count: usize) -> Read<Option<usize>> {
        Ok(if self.reader.flag()? { Some(self.reader.place(count)?) } else { None })
    }
}

fn constant(reader: &mut Reader) -> Read<Constant> {
    Ok(match reader.byte()? {
        NIL => Constant::Nil,
        FALSE => Constant::Boolean(false),
        TRUE => Constant::Boolean(true),
        NUMBER => Constant::Number(reader.number()?),
        STRING => Constant::String(reader.text()?),
        _ => return Err(StateError::Damaged("a constant of no kind")),
    })
}

fn constant_value(heap: &mut Heap, constant: &Constant) -> Value {
    match constant {
        Constant::Nil => Value::Nil,
        Constant::Boolean(boolean) => Value::Boolean(*boolean),
        Constant::Number(number) => Value::Number(*number),
        Constant::String(text) => heap.string(text),
    }
}
