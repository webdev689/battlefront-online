//! Compiled chunks, written as 5.0's `ldump.c` writes them and in the variants the reference reads.

mod checks;
mod reading;

use crate::{Instruction, Opcode, Proto};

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
