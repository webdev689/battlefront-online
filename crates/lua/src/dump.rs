//! Compiled chunks written as 5.0's `ldump.c` writes them (`luaU_dump`), for `string.dump`.

use std::sync::Arc;

use crate::chunk::{Constant, Proto, SIGNATURE};

/// How a chunk is laid out: the letter after its signature, its version, its byte order and its numbers' size.
#[derive(Clone, Copy)]
pub(crate) struct Layout {
    pub(crate) letter: u8,
    pub(crate) version: u8,
    pub(crate) big_endian: bool,
    pub(crate) number_size: usize,
}

/// 5.0's own layout on the game's machine: little-endian, with numbers of 8 bytes.
pub(crate) const LUA_5_0: Layout = Layout { letter: b'a', version: 0x50, big_endian: false, number_size: 8 };

/// A function's chunk as 5.0 writes it on the game's machine, which [`read_chunk`](crate::read_chunk) reads back.
#[must_use]
pub fn write_chunk(proto: &Proto) -> Vec<u8> {
    write_chunk_as(proto, LUA_5_0)
}

/// A function's chunk in this layout; the reader reads the others the reference reads.
pub(crate) fn write_chunk_as(proto: &Proto, layout: Layout) -> Vec<u8> {
    let mut writer = Writer { out: SIGNATURE.to_vec(), layout };
    // The sizes of C's `int`, `size_t` and `Instruction`, and of an instruction's fields.
    writer.out.extend([layout.letter, layout.version, u8::from(!layout.big_endian), 4, 4, 4, 6, 8, 9, 9]);
    writer.out.push(if layout.number_size == 8 { 8 } else { 4 });
    // 5.0's `TEST_NUMBER`, pi times ten million, to the last bit C makes of it.
    writer.number(31_415_926.535_897_933);
    writer.function(proto, None);
    writer.out
}

struct Writer {
    out: Vec<u8>,
    layout: Layout,
}

impl Writer {
    fn word(&mut self, word: u32) {
        self.out.extend(if self.layout.big_endian { word.to_be_bytes() } else { word.to_le_bytes() });
    }

    /// A count as C's `int` or `size_t`, both 32 bits on the game's machine.
    fn count(&mut self, count: usize) {
        self.word(u32::try_from(count).unwrap_or(u32::MAX));
    }

    fn number(&mut self, number: f64) {
        let mut bytes = if self.layout.number_size == 8 {
            number.to_le_bytes().to_vec()
        } else {
            #[allow(clippy::cast_possible_truncation, reason = "a number of 4 bytes is a float")]
            (number as f32).to_le_bytes().to_vec()
        };
        if self.layout.big_endian {
            bytes.reverse();
        }
        self.out.extend(bytes);
    }

    /// A string with C's terminator counted and written, or a count of 0 for none (`DumpString`).
    fn string(&mut self, string: Option<&[u8]>) {
        match string {
            None => self.word(0),
            Some(bytes) => {
                self.count(bytes.len() + 1);
                self.out.extend(bytes);
                self.out.push(0);
            }
        }
    }

    /// A function, its source written only where it differs from the function it is in (`DumpFunction`).
    fn function(&mut self, proto: &Proto, parent: Option<&Arc<[u8]>>) {
        self.string(proto.source.as_deref().filter(|_| proto.source.as_ref() != parent));
        self.count(proto.line_defined);
        if self.layout.letter == b'p' {
            self.word(7);
        }
        let flags = [proto.upvalue_count, proto.parameter_count, usize::from(proto.is_vararg), proto.max_stack];
        self.out.extend(flags.map(|flag| u8::try_from(flag).unwrap_or(u8::MAX)));
        self.count(proto.lines.len());
        for &line in &proto.lines {
            self.word(line.cast_unsigned());
        }
        self.count(proto.locals.len());
        for local in &proto.locals {
            self.string(Some(&local.name));
            self.count(local.start);
            self.count(local.end);
        }
        self.count(proto.upvalue_names.len());
        for name in &proto.upvalue_names {
            self.string(Some(name));
        }
        self.count(proto.constants.len());
        for constant in &proto.constants {
            match constant {
                Constant::Nil => self.out.push(0),
                Constant::Boolean(boolean) => self.out.extend([1, u8::from(*boolean)]),
                Constant::Number(number) => {
                    self.out.push(3);
                    self.number(*number);
                }
                Constant::String(bytes) => {
                    self.out.push(4);
                    self.string(Some(bytes));
                }
            }
        }
        self.count(proto.functions.len());
        for inner in &proto.functions {
            self.function(inner, proto.source.as_ref());
        }
        self.count(proto.code.len());
        for instruction in &proto.code {
            self.word(instruction.0);
        }
    }
}
