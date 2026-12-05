use super::{LUA_5_0, abc, abx, asbx, chunk, function, returns};
use crate::{ChunkError, Constant, Instruction, Opcode, Proto, read_chunk};

fn verdict(proto: &Proto) -> Result<(), ChunkError> {
    read_chunk(&chunk(proto, LUA_5_0)).map(|_| ())
}

fn code(code: Vec<Instruction>) -> Result<(), ChunkError> {
    verdict(&function(code))
}

#[test]
fn code_within_its_function_is_taken() {
    let mut proto = function(vec![
        abx(Opcode::LoadConstant, 0, 0),
        abx(Opcode::GetGlobal, 1, 0),
        abc(Opcode::Equal, 0, 0, 250),
        asbx(Opcode::Jump, 0, 1),
        abc(Opcode::Call, 1, 1, 0),
        abc(Opcode::Return, 0, 0, 0),
    ]);
    proto.constants = vec![Constant::String((*b"Sleep").into())];
    assert_eq!(verdict(&proto), Ok(()));
}

#[test]
fn a_function_using_more_registers_than_it_counts_runs_with_those_it_uses() {
    // As 5.0.0's compiler writes `local function f(a, b) local function g() end end`: g goes in a third register.
    let mut proto = function(vec![abx(Opcode::Closure, 2, 0), returns()]);
    proto.functions = vec![function(vec![returns()]).into()];
    let read = read_chunk(&chunk(&proto, LUA_5_0)).unwrap();
    assert_eq!((read.max_stack, read.registers), (2, 3));
    assert_eq!(code(vec![abc(Opcode::Move, 249, 0, 0), returns()]), Ok(()));
    assert_eq!(code(vec![abc(Opcode::Move, 0, 250, 0), returns()]), Err(ChunkError::BadCode));
}

#[test]
fn code_reaching_outside_its_function_is_refused_as_5_0_refuses_it() {
    let bad = Err(ChunkError::BadCode);
    // The last instruction a return; constants, upvalues and functions the function has; jumps within the code.
    assert_eq!(code(vec![abc(Opcode::Move, 0, 1, 0)]), bad);
    assert_eq!(code(vec![abx(Opcode::LoadConstant, 0, 0), returns()]), bad);
    assert_eq!(code(vec![abx(Opcode::Closure, 0, 0), returns()]), bad);
    assert_eq!(code(vec![abc(Opcode::Add, 0, 250, 1), returns()]), bad);
    assert_eq!(code(vec![abc(Opcode::GetUpvalue, 0, 0, 0), returns()]), bad);
    assert_eq!(code(vec![asbx(Opcode::Jump, 0, 1), returns()]), bad);
    assert_eq!(code(vec![asbx(Opcode::Jump, 0, -2), returns()]), bad);
    // A test followed by its jump; a call giving all its results followed by what takes them.
    assert_eq!(code(vec![abc(Opcode::Equal, 0, 0, 1), returns(), returns()]), bad);
    assert_eq!(code(vec![abc(Opcode::Call, 0, 1, 0), returns()]), bad);
    assert_eq!(code(vec![abc(Opcode::Call, 0, 1, 0), abc(Opcode::Return, 0, 0, 0)]), Ok(()));
    // A global named by a string, and a closure's upvalues taken by moves or upvalues.
    let mut global = function(vec![abx(Opcode::GetGlobal, 0, 0), returns()]);
    global.constants = vec![Constant::Number(1.0)];
    assert_eq!(verdict(&global), bad);
    let mut closure = function(vec![abx(Opcode::Closure, 0, 0), abc(Opcode::Not, 0, 0, 0), returns()]);
    let mut inner = function(vec![returns()]);
    inner.upvalue_count = 1;
    closure.functions = vec![inner.into()];
    assert_eq!(verdict(&closure), bad);
    closure.code[1] = abc(Opcode::Move, 0, 1, 0);
    assert_eq!(verdict(&closure), Ok(()));
}

#[test]
fn code_5_0_would_let_through_and_then_read_outside_its_function_is_refused_too() {
    let bad = Err(ChunkError::BadCode);
    assert_eq!(code(Vec::new()), bad);
    assert_eq!(code(vec![Instruction(40), returns()]), bad);
    assert_eq!(code(vec![asbx(Opcode::GenericForPrepare, 0, 5), returns()]), bad);
    // The chunk's own function has no upvalues to read.
    let mut upvalues = function(vec![returns()]);
    upvalues.upvalue_count = 1;
    assert_eq!(verdict(&upvalues), bad);
}
