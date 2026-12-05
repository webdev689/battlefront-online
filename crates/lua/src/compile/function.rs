//! A function being compiled (`FuncState`): its locals, upvalues and blocks, opened and closed as 5.0's parser does.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use super::{CompileError, Compiled, Expression, Kind, Parser};
use crate::chunk::{Constant, Local, Proto};
use crate::opcodes::Opcode;

/// The locals a function may have active at once (`MAXVARS`).
const MAX_VARIABLES: usize = 200;
/// The upvalues a function may have (`MAXUPVALUES`).
const MAX_UPVALUES: usize = 32;
/// The parameters a function may have (`MAXPARAMS`).
const MAX_PARAMETERS: usize = 100;

/// A constant as the function's table of constants finds it again (`fs->h`): numbers by value, -0 as 0.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum ConstantKey {
    Number(u64),
    String(Rc<[u8]>),
    Nil,
}

/// A block (`BlockCnt`): the jumps out of it if it is a loop, the locals active outside it, and whether a local in
/// it is an upvalue, so leaving it closes them.
pub(super) struct Block {
    pub(super) breaks: Option<usize>,
    pub(super) active: usize,
    pub(super) has_upvalue: bool,
    pub(super) is_loop: bool,
}

pub(super) struct FunctionState {
    pub(super) proto: Proto,
    pub(super) constants: HashMap<ConstantKey, usize>,
    pub(super) blocks: Vec<Block>,
    /// The place of the last instruction a jump may land on (`lasttarget`).
    pub(super) last_target: usize,
    /// Jumps to the next instruction, yet to be set (`jpc`).
    pub(super) pending: Option<usize>,
    pub(super) free_register: usize,
    /// Each declared local's place among the function's locals (`actvar`), the active ones first.
    pub(super) variables: Vec<usize>,
    pub(super) active: usize,
    /// Where each upvalue comes from in the enclosing function: its local or its upvalue.
    pub(super) upvalues: Vec<(Kind, usize)>,
}

impl FunctionState {
    pub(super) fn pc(&self) -> usize {
        self.proto.code.len()
    }

    fn local_mut(&mut self, variable: usize) -> &mut Local {
        &mut self.proto.locals[self.variables[variable]]
    }
}

impl Parser<'_> {
    pub(super) fn function(&mut self) -> &mut FunctionState {
        self.functions.last_mut().expect("a function is being compiled")
    }

    pub(super) fn function_ref(&self) -> &FunctionState {
        self.functions.last().expect("a function is being compiled")
    }

    /// A new function inside the current one (`open_func`): registers 0 and 1 are always there.
    pub(super) fn open_function(&mut self) {
        let proto = Proto {
            source: Some(Arc::clone(&self.source)),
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
            code: Vec::new(),
        };
        self.functions.push(FunctionState {
            proto,
            constants: HashMap::new(),
            blocks: Vec::new(),
            last_target: 0,
            pending: None,
            free_register: 0,
            variables: Vec::new(),
            active: 0,
            upvalues: Vec::new(),
        });
    }

    /// The current function finished with its last return (`close_func`), and checked as a chunk read is; with
    /// where its upvalues come from.
    pub(super) fn close_function(&mut self) -> Compiled<(Proto, Vec<(Kind, usize)>)> {
        self.remove_variables(0);
        self.code_abc(Opcode::Return, 0, 1, 0)?;
        let FunctionState { mut proto, upvalues, .. } = self.functions.pop().expect("a function is being compiled");
        proto.upvalue_count = upvalues.len();
        proto.registers = crate::check::check_code(&proto)
            .ok_or_else(|| CompileError(b"compiled code fails 5.0's check".to_vec()))?;
        Ok((proto, upvalues))
    }

    /// A local declared, `count` after the last active one, not active until `adjust_variables` (`new_localvar`).
    pub(super) fn new_variable(&mut self, name: Rc<[u8]>, count: usize) -> Compiled<()> {
        let active = self.function_ref().active;
        self.check_limit(active + count + 1, MAX_VARIABLES, "local variables")?;
        let function = self.function();
        function.proto.locals.push(Local { name: name.to_vec().into(), start: 0, end: 0 });
        let place = function.proto.locals.len() - 1;
        function.variables.truncate(active + count);
        function.variables.push(place);
        Ok(())
    }

    /// The next `count` declared locals made active from here (`adjustlocalvars`).
    pub(super) fn adjust_variables(&mut self, count: usize) {
        let function = self.function();
        let pc = function.pc();
        function.active += count;
        for variable in function.active - count..function.active {
            function.local_mut(variable).start = pc;
        }
    }

    /// Locals past `level` ended here (`removevars`).
    pub(super) fn remove_variables(&mut self, level: usize) {
        let function = self.function();
        let pc = function.pc();
        while function.active > level {
            function.active -= 1;
            function.local_mut(function.active).end = pc;
        }
    }

    /// A local of the compiler's own, active at once (`create_local`).
    pub(super) fn create_local(&mut self, name: &[u8]) -> Compiled<()> {
        self.new_variable(name.into(), 0)?;
        self.adjust_variables(1);
        Ok(())
    }

    /// The upvalue of the function at `level` that is this local or upvalue of the one around it (`indexupvalue`).
    fn upvalue_index(&mut self, level: usize, name: &Rc<[u8]>, from: (Kind, usize)) -> Compiled<usize> {
        let function = &self.functions[level];
        if let Some(place) = function.upvalues.iter().position(|&upvalue| upvalue == from) {
            return Ok(place);
        }
        self.check_limit(function.upvalues.len() + 1, MAX_UPVALUES, "upvalues")?;
        let function = &mut self.functions[level];
        function.proto.upvalue_names.push(name.to_vec().into());
        function.upvalues.push(from);
        Ok(function.upvalues.len() - 1)
    }

    /// The active local of the function at `level` with this name, the latest first (`searchvar`).
    fn search_variable(&self, level: usize, name: &[u8]) -> Option<usize> {
        let function = &self.functions[level];
        (0..function.active).rev().find(|&variable| *function.proto.locals[function.variables[variable]].name == *name)
    }

    /// The block of the function at `level` holding this local marked as having an upvalue (`markupval`).
    fn mark_upvalue(&mut self, level: usize, variable: usize) {
        let blocks = &mut self.functions[level].blocks;
        if let Some(block) = blocks.iter_mut().rev().find(|block| block.active <= variable) {
            block.has_upvalue = true;
        }
    }

    /// What a name is in the function at `level`: a local, an upvalue or a global (`singlevaraux`).
    fn variable_at(&mut self, level: Option<usize>, name: &Rc<[u8]>, base: bool) -> Compiled<Expression> {
        let Some(level) = level else { return Ok(Expression::new(Kind::Global, super::code::NO_REGISTER)) };
        if let Some(variable) = self.search_variable(level, name) {
            if !base {
                self.mark_upvalue(level, variable);
            }
            return Ok(Expression::new(Kind::Local, variable));
        }
        let mut found = self.variable_at(level.checked_sub(1), name, false)?;
        if found.kind == Kind::Global {
            if base {
                found.info = self.string_constant(name)?;
            }
        } else {
            found.info = self.upvalue_index(level, name, (found.kind, found.info))?;
            found.kind = Kind::Upvalue;
        }
        Ok(found)
    }

    /// A name read as a variable (`singlevar`).
    pub(super) fn single_variable(&mut self) -> Compiled<Expression> {
        let name = self.check_name()?;
        self.variable_at(Some(self.functions.len() - 1), &name, true)
    }

    /// `count` values made `variables` values, the last expression giving as many as are wanting (`adjust_assign`).
    pub(super) fn adjust_assign(&mut self, variables: usize, count: usize, last: &mut Expression) -> Compiled<()> {
        let extra = variables.cast_signed() - count.cast_signed();
        if last.kind == Kind::Call {
            let extra = (extra + 1).max(0);
            if extra > 0 {
                self.reserve_registers(extra.cast_unsigned() - 1)?;
            }
            self.set_call_returns(last, extra);
        } else {
            if last.kind != Kind::Void {
                self.put_in_next_register(last)?;
            }
            if extra > 0 {
                let register = self.function_ref().free_register;
                self.reserve_registers(extra.cast_unsigned())?;
                self.load_nil(register, extra.cast_unsigned())?;
            }
        }
        Ok(())
    }

    /// A function's parameters made its first locals, `arg` after them if it takes more (`code_params`).
    pub(super) fn code_parameters(&mut self, count: usize, dots: bool) -> Compiled<()> {
        self.adjust_variables(count);
        let active = self.function_ref().active;
        self.check_limit(active, MAX_PARAMETERS, "parameters")?;
        let function = self.function();
        function.proto.parameter_count = active;
        function.proto.is_vararg = dots;
        if dots {
            self.create_local(b"arg")?;
        }
        let active = self.function_ref().active;
        self.reserve_registers(active)
    }

    pub(super) fn enter_block(&mut self, is_loop: bool) {
        let function = self.function();
        let active = function.active;
        function.blocks.push(Block { breaks: None, active, has_upvalue: false, is_loop });
    }

    /// The block left: its locals ended and closed if any is an upvalue, its breaks landing here (`leaveblock`).
    pub(super) fn leave_block(&mut self) -> Compiled<()> {
        let block = self.function().blocks.pop().expect("a block is open");
        self.remove_variables(block.active);
        if block.has_upvalue {
            self.code_abc(Opcode::Close, block.active, 0, 0)?;
        }
        let function = self.function();
        function.free_register = function.active;
        self.patch_to_here(block.breaks)
    }

    /// The closure of the function just closed, its upvalues read by the instructions after it (`pushclosure`).
    pub(super) fn push_closure(&mut self, closed: Proto, upvalues: &[(Kind, usize)]) -> Compiled<Expression> {
        let function = self.function();
        if function.proto.functions.len() >= super::code::MAX_CONSTANTS {
            return Err(CompileError(b"constant table overflow".to_vec()));
        }
        function.proto.functions.push(Arc::new(closed));
        let place = function.proto.functions.len() - 1;
        let closure = Expression::new(Kind::Relocatable, self.code_abx(Opcode::Closure, 0, place)?);
        for &(kind, info) in upvalues {
            let opcode = if kind == Kind::Local { Opcode::Move } else { Opcode::GetUpvalue };
            self.code_abc(opcode, 0, info, 0)?;
        }
        Ok(closure)
    }

    pub(super) fn constant(&mut self, key: ConstantKey, value: Constant) -> Compiled<usize> {
        let function = self.function();
        if let Some(&place) = function.constants.get(&key) {
            return Ok(place);
        }
        if function.proto.constants.len() >= super::code::MAX_CONSTANTS {
            return Err(CompileError(b"constant table overflow".to_vec()));
        }
        function.proto.constants.push(value);
        let place = function.proto.constants.len() - 1;
        function.constants.insert(key, place);
        Ok(place)
    }
}
