//! Compiled chunks written here as 5.0's `ldump.c` writes them, with the variants the reference reads.

mod checks;
mod reading;

use std::sync::Arc;

use crate::{Constant, Instruction, Opcode, Proto};

/// How a chunk is written: 5.0's own layout unless changed.
#[derive(Clone, Copy)]
pub(super) struct Layout {
    letter: u8,
    version: u8,
    big_endian: bool,
    number_size: usize,
}

pub(super) const LUA_5_0: Layout = Layout { letter: b'a', version: 0x50, big_endian: false, number_size: 8 };

fn opcode_number(opcode: Opcode) -> u32 {
    (0..64).find(|&number| Instruction(number).opcode() == Some(opcode)).unwrap()
}

pub(super) fn abc(opcode: Opcode, a: u32, b: u32, argument_c: u32) -> Instruction {
    Instruction(opcode_number(opcode) | a << 24 | b << 15 | argument_c << 6)
}

pub(super) fn abx(opcode: Opcode, a: u32, bx: u32) -> Instruction {
    Instruction(opcode_number(opcode) | a << 24 | bx << 6)
}

pub(super) fn asbx(opcode: Opcode, a: u32, sbx: i32) -> Instruction {
    abx(opcode, a, (sbx + 131_071).cast_unsigned())
}

/// A function of no parameters with two registers and this code.
fn function(code: Vec<Instruction>) -> Proto {
    Proto {
        source: None,
        line_defined: 0,
        upvalue_count: 0,
        parameter_count: 0,
        is_vararg: false,
        max_stack: 2,
        registers: 2,
        lines: Vec::new(),
        locals: Vec::new(),
        upvalue_names: Vec::new(),
        constants: Vec::new(),
        functions: Vec::new(),
        code,
    }
}

fn returns() -> Instruction {
    abc(Opcode::Return, 0, 1, 0)
}

pub(super) fn chunk(proto: &Proto, layout: Layout) -> Vec<u8> {
    let mut out = Writer { out: b"\x1bLu".to_vec(), layout };
    out.out.extend([layout.letter, layout.version, u8::from(!layout.big_endian), 4, 4, 4, 6, 8, 9, 9]);
    out.out.push(u8::try_from(layout.number_size).unwrap());
    out.number(31_415_926.535_897_93);
    out.function(proto, None);
    out.out
}

struct Writer {
    out: Vec<u8>,
    layout: Layout,
}

impl Writer {
    fn word(&mut self, word: u32) {
        self.out.extend(if self.layout.big_endian { word.to_be_bytes() } else { word.to_le_bytes() });
    }

    fn count(&mut self, count: usize) {
        self.word(u32::try_from(count).unwrap());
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

    fn function(&mut self, proto: &Proto, parent: Option<&Arc<[u8]>>) {
        self.string(proto.source.as_deref().filter(|_| proto.source.as_ref() != parent));
        self.count(proto.line_defined);
        if self.layout.letter == b'p' {
            self.word(7);
        }
        let flags = [proto.upvalue_count, proto.parameter_count, usize::from(proto.is_vararg), proto.max_stack];
        self.out.extend(flags.map(|flag| u8::try_from(flag).unwrap()));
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
