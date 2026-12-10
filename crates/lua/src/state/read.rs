//! A saved state read back, every part checked before the machine takes any of it.

use std::sync::Arc;

use super::{FALSE, FUNCTION, NIL, NUMBER, Read, Reader, SIGNATURE, STRING, StateError, TABLE, THREAD, TRUE, USERDATA};
use crate::check::check_code;
use crate::chunk::{Constant, Local, MAX_DEPTH, Proto};
use crate::function::{Closure, Code, Function, NativeClosure, NativeId, Upvalue, UpvalueId};
use crate::heap::{Heap, free_function};
use crate::machine::Machine;
use crate::memory::MEMORY_MESSAGE;
use crate::meta::Event;
use crate::opcodes::Instruction;
use crate::slots::Slots;
use crate::table::Table;
use crate::thread::{Frame, Returns, Status, Then, Thread};
use crate::userdata::Userdata;
use crate::value::{FunctionId, StringId, TableId, ThreadId, UserdataId, Value};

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
        let lengths = [(); 7].map(|()| reader.length());
        let [strings, codes, upvalues, tables, functions, threads, userdata] = lengths;
        let mut places = [strings?, upvalues?, tables?, functions?, threads?, userdata?].map(Places::new);
        for kind in &mut places {
            kind.read_free(&mut reader)?;
        }
        let [strings, upvalues, tables, functions, threads, userdata] = places;
        let counts = Counts { strings, upvalues, tables, functions, threads, userdata };
        let natives = self.read_natives(&mut reader)?;
        let mut reading = Reading { reader, counts };
        let strings =
            reading.parts(|reading| &reading.counts.strings, Box::default, |reading| reading.reader.text())?;
        let mut heap = Heap::with_strings(strings).ok_or(StateError::Damaged("a string twice"))?;
        let mut read_codes: Vec<(Arc<Code>, usize)> = Vec::new();
        for place in 0..codes? {
            let code = reading.code(&mut heap, &read_codes, place)?;
            read_codes.push(code);
        }
        let closed = || Upvalue::Closed(Value::Nil);
        let upvalues = reading.parts(|reading| &reading.counts.upvalues, closed, Reading::upvalue)?;
        let tables = reading.parts(|reading| &reading.counts.tables, Table::default, Reading::table)?;
        let userdata = reading.parts(|reading| &reading.counts.userdata, Userdata::default, Reading::userdata)?;
        let read_function = |reading: &mut Reading| reading.function(&read_codes, &natives);
        let functions = reading.parts(|reading| &reading.counts.functions, free_function, read_function)?;
        let free_thread = || Thread { status: Status::Dead, ..Thread::new(TableId(usize::MAX)) };
        let read_thread = |reading: &mut Reading| reading.thread(functions.items());
        let threads = reading.parts(|reading| &reading.counts.threads, free_thread, read_thread)?;
        let current = ThreadId(live(&mut reading.reader, &reading.counts.threads)?);
        let sizes = TableId(live(&mut reading.reader, &reading.counts.tables)?);
        let registry = TableId(live(&mut reading.reader, &reading.counts.tables)?);
        let (in_use, threshold) = (reading.reader.big()?, reading.reader.big()?);
        if reading.reader.at != bytes.len() {
            return Err(StateError::Damaged("bytes after its end"));
        }
        heap.set_parts((tables, functions, upvalues, userdata));
        super::threads::check(&heap, threads.items(), current)?;
        self.event_names = Event::ALL.map(|event| heap.string(event.name().as_bytes()));
        self.memory_message = heap.string(MEMORY_MESSAGE);
        (heap.in_use, heap.threshold, heap.memory_limit) = (in_use, threshold, self.heap.memory_limit);
        heap.allowed = heap.memory_limit;
        (self.heap, self.threads, self.current, self.sizes, self.registry) = (heap, threads, current, sizes, registry);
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

/// The places of each kind of part the state holds, so a place can be checked before the part it names is read.
struct Counts {
    strings: Places,
    upvalues: Places,
    tables: Places,
    functions: Places,
    threads: Places,
    userdata: Places,
}

/// The places of one kind of part, and which the collector freed.
struct Places {
    free: Vec<bool>,
    /// The free places, in rising order.
    rising: Vec<usize>,
}

impl Places {
    fn new(count: usize) -> Self {
        Self { free: vec![false; count], rising: Vec::new() }
    }

    fn read_free(&mut self, reader: &mut Reader) -> Read<()> {
        for _ in 0..reader.length()? {
            let place = reader.place(self.free.len())?;
            if self.rising.last().is_some_and(|&last| last >= place) {
                return Err(StateError::Damaged("free places out of order"));
            }
            self.free[place] = true;
            self.rising.push(place);
        }
        Ok(())
    }
}

/// A place of a part not freed.
fn live(reader: &mut Reader, places: &Places) -> Read<usize> {
    let place = reader.place(places.free.len())?;
    if places.free[place] {
        return Err(StateError::Damaged("a place the collector freed"));
    }
    Ok(place)
}

struct Reading<'bytes> {
    reader: Reader<'bytes>,
    counts: Counts,
}

impl<'bytes> Reading<'bytes> {
    /// Each part of a kind in its place: `empty` in a free one, else one read.
    fn parts<T>(
        &mut self,
        kind: impl Fn(&Self) -> &Places,
        empty: impl Fn() -> T,
        mut read: impl FnMut(&mut Self) -> Read<T>,
    ) -> Read<Slots<T>> {
        let count = kind(self).free.len();
        let mut parts = Vec::with_capacity(count);
        for place in 0..count {
            parts.push(if kind(self).free[place] { empty() } else { read(self)? });
        }
        Slots::from_parts(parts, &kind(self).rising).ok_or(StateError::Damaged("free places out of order"))
    }

    fn value(&mut self) -> Read<Value> {
        let (reader, counts) = (&mut self.reader, &self.counts);
        Ok(match reader.byte()? {
            NIL => Value::Nil,
            FALSE => Value::Boolean(false),
            TRUE => Value::Boolean(true),
            NUMBER => Value::Number(reader.number()?),
            STRING => Value::String(StringId(live(reader, &counts.strings)?)),
            TABLE => Value::Table(TableId(live(reader, &counts.tables)?)),
            FUNCTION => Value::Function(FunctionId(live(reader, &counts.functions)?)),
            THREAD => Value::Thread(ThreadId(live(reader, &counts.threads)?)),
            USERDATA => Value::Userdata(UserdataId(live(reader, &counts.userdata)?)),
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
                let thread = ThreadId(live(&mut self.reader, &self.counts.threads)?);
                Upvalue::Open { thread, slot: self.reader.count()? }
            }
            _ => return Err(StateError::Damaged("an upvalue neither open nor closed")),
        })
    }

    fn table(&mut self) -> Read<Table> {
        let metatable =
            if self.reader.flag()? { Some(TableId(live(&mut self.reader, &self.counts.tables)?)) } else { None };
        let count = self.reader.length()?;
        let mut slots = Vec::new();
        for _ in 0..count {
            let (key, value) = (self.value()?, self.value()?);
            let walkable = value.is_nil() && self.reader.flag()?;
            slots.push((key, value, walkable));
        }
        Table::from_slots(&slots, metatable).ok_or(StateError::Damaged("a table's keys"))
    }

    fn userdata(&mut self) -> Read<Userdata> {
        let host = self.reader.big()?;
        let metatable =
            if self.reader.flag()? { Some(TableId(live(&mut self.reader, &self.counts.tables)?)) } else { None };
        Ok(Userdata { host, metatable })
    }

    fn function(&mut self, codes: &[(Arc<Code>, usize)], natives: &[NativeId]) -> Read<Function> {
        Ok(match self.reader.byte()? {
            0 => {
                let code = Arc::clone(&codes[self.reader.place(codes.len())?].0);
                let environment = TableId(live(&mut self.reader, &self.counts.tables)?);
                let count = self.reader.length()?;
                if count != code.proto.upvalue_count {
                    return Err(StateError::Damaged("a function's upvalues not as its code counts them"));
                }
                let upvalues = (0..count)
                    .map(|_| live(&mut self.reader, &self.counts.upvalues).map(UpvalueId))
                    .collect::<Read<_>>()?;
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
        let globals = TableId(live(&mut self.reader, &self.counts.tables)?);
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
            open.push((self.reader.count()?, UpvalueId(live(&mut self.reader, &self.counts.upvalues)?)));
        }
        let waiting = if self.reader.flag()? { Some(self.returns()?) } else { None };
        let count = self.reader.length()?;
        let frames = (0..count).map(|_| self.frame(functions)).collect::<Read<_>>()?;
        Ok(Thread { stack, top, frames, open, status, waiting, globals })
    }

    fn frame(&mut self, functions: &[Function]) -> Read<Frame> {
        let closure = FunctionId(live(&mut self.reader, &self.counts.functions)?);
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
