use crate::chunk::{Constant, Proto};
use crate::opcodes::{CONSTANT_BASE, Format, LIST_BATCH, MAX_STACK, Opcode};

/// No register: the whole code is checked and no jump followed.
const NO_REGISTER: usize = 255;

/// Checks a function's code as 5.0 checks code it loads (`luaG_checkcode`): every register below 250, every
/// constant, upvalue and function there, every jump within the code, and each test followed by its jump. Gives the
/// registers the function runs with: its own count, or as many as its code uses.
///
/// Claude's calls:
/// - A function using more registers than it counts runs with those it uses, where 5.0 refuses it. 5.0.0's compiler
///   counts one too few for a `local function` inside a function, and the reference, which checks no code, runs it.
/// - Refused, where 5.0 lets it through and would then read outside the function: no code, an operation past the
///   35, parameters past the 250 registers, and the start of a `for ... in` jumping out of the code.
pub fn check_code(proto: &Proto) -> Option<usize> {
    symbolic_execution(proto, proto.code.len(), NO_REGISTER).map(|(_, registers)| registers)
}

/// The registers a function uses, each below 250.
struct Registers(usize);

impl Registers {
    fn take(&mut self, register: usize) -> Option<()> {
        check(register < MAX_STACK)?;
        self.0 = self.0.max(register + 1);
        Some(())
    }

    fn take_or_constant(&mut self, at: usize, proto: &Proto) -> Option<()> {
        match at.checked_sub(CONSTANT_BASE) {
            Some(constant) => check(constant < proto.constants.len()),
            None => self.take(at),
        }
    }
}

/// 5.0's walk over a function's code (`luaG_symbexec`), up to `last_pc`, checking each instruction, and the registers
/// the code uses. Given a register, it follows forward jumps and finds the last instruction that set the register,
/// which messages name a value by.
pub(crate) fn symbolic_execution(proto: &Proto, last_pc: usize, register: usize) -> Option<(usize, usize)> {
    let code = &proto.code;
    let size = code.len();
    let lines_fit = proto.lines.len() == size || proto.lines.is_empty();
    if proto.max_stack > MAX_STACK || !lines_fit || code.last()?.opcode() != Some(Opcode::Return) {
        return None;
    }
    let mut registers = Registers(proto.max_stack);
    let parameters = proto.parameter_count + usize::from(proto.is_vararg);
    if parameters > 0 {
        registers.take(parameters - 1)?;
    }
    let mut last = size - 1;
    let mut pc = 0;
    while pc < last_pc {
        let instruction = code[pc];
        let opcode = instruction.opcode()?;
        let mode = opcode.mode();
        let a = instruction.a();
        let (b, argument_c) = match mode.format {
            Format::Abc => (instruction.b().cast_signed(), instruction.c()),
            Format::Abx => (instruction.bx().cast_signed(), 0),
            Format::AsBx => (instruction.sbx(), 0),
        };
        let unsigned_b = b.unsigned_abs();
        registers.take(a)?;
        match mode.format {
            Format::Abc if mode.b_register => registers.take(unsigned_b)?,
            Format::Abc if mode.b_register_or_constant => registers.take_or_constant(unsigned_b, proto)?,
            Format::Abx if mode.bx_constant => check(unsigned_b < proto.constants.len())?,
            _ => {}
        }
        if mode.format == Format::Abc && mode.c_register_or_constant {
            registers.take_or_constant(argument_c, proto)?;
        }
        if mode.sets_a && a == register {
            last = pc;
        }
        if mode.test {
            check(pc + 2 < size && code[pc + 1].opcode() == Some(Opcode::Jump))?;
        }
        match opcode {
            Opcode::LoadBoolean => check(argument_c == 0 || pc + 2 < size)?,
            Opcode::LoadNil if a <= register && register <= unsigned_b => last = pc,
            Opcode::GetUpvalue | Opcode::SetUpvalue => check(unsigned_b < proto.upvalue_count)?,
            Opcode::GetGlobal | Opcode::SetGlobal => {
                check(matches!(proto.constants[unsigned_b], Constant::String(_)))?;
            }
            Opcode::Method => {
                registers.take(a + 1)?;
                if register == a + 1 {
                    last = pc;
                }
            }
            Opcode::Concatenate => {
                check(unsigned_b < argument_c)?;
                registers.take(argument_c)?;
            }
            Opcode::GenericForPrepare => {
                registers.take(a + 1)?;
                check((pc + 1).checked_add_signed(b).is_some_and(|destination| destination < size))?;
            }
            Opcode::GenericForLoop | Opcode::ForLoop | Opcode::Jump => {
                if opcode == Opcode::GenericForLoop {
                    registers.take(a + argument_c + 5)?;
                    if register >= a {
                        last = pc;
                    }
                }
                if opcode != Opcode::Jump {
                    registers.take(a + 2)?;
                }
                let destination = (pc + 1).checked_add_signed(b).filter(|&destination| destination < size)?;
                if register != NO_REGISTER && pc < destination && destination <= last_pc {
                    pc = destination - 1;
                }
            }
            Opcode::Call | Opcode::TailCall => {
                if unsigned_b > 0 {
                    registers.take(a + unsigned_b - 1)?;
                }
                match argument_c {
                    0 => check(takes_open_results(proto, pc))?,
                    1 => {}
                    results => registers.take(a + results - 2)?,
                }
                if register >= a {
                    last = pc;
                }
            }
            Opcode::Return if unsigned_b > 1 => registers.take(a + unsigned_b - 2)?,
            Opcode::SetList => registers.take(a + (unsigned_b & (LIST_BATCH - 1)) + 1)?,
            Opcode::Closure => {
                let upvalues = proto.functions.get(unsigned_b)?.upvalue_count;
                check(pc + upvalues < size)?;
                for pseudo in &code[pc + 1..=pc + upvalues] {
                    check(matches!(pseudo.opcode(), Some(Opcode::GetUpvalue | Opcode::Move)))?;
                }
            }
            _ => {}
        }
        pc += 1;
    }
    Some((last, registers.0))
}

/// Whether the instruction after a call giving all its results takes them all (`checkopenop`).
fn takes_open_results(proto: &Proto, pc: usize) -> bool {
    let Some(&next) = proto.code.get(pc + 1) else { return false };
    match next.opcode() {
        Some(Opcode::Call | Opcode::TailCall | Opcode::Return) => next.b() == 0,
        Some(Opcode::SetListOpen) => true,
        _ => false,
    }
}

fn check(condition: bool) -> Option<()> {
    condition.then_some(())
}
