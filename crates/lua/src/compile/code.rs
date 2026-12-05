//! 5.0.3's code generator (`lcode.c`): expressions put into registers, jumps listed and set, and instructions
//! written with the line of the token before.

use std::rc::Rc;

use super::function::ConstantKey;
use super::{Compiled, Expression, Kind, Parser};
use crate::chunk::Constant;
use crate::opcodes::{CONSTANT_BASE, Instruction, MAX_STACK, Opcode};

/// No register: a test whose register is set when its jump is (`NO_REG`).
pub(super) const NO_REGISTER: usize = 255;
/// The largest C (`MAXARG_C`).
const MAX_C: usize = 511;
/// The largest jump either way (`MAXARG_sBx`).
const MAX_JUMP: isize = 131_071;
/// The constants, and the functions, a function may have (`MAXARG_Bx`).
pub(super) const MAX_CONSTANTS: usize = 262_143;
/// As many results as a call gives (`LUA_MULTRET`).
pub(super) const ALL_RESULTS: isize = -1;

impl Parser<'_> {
    /// `count` registers from `from` set to nil, joined to a `LOADNIL` just before where no jump lands (`luaK_nil`).
    pub(super) fn load_nil(&mut self, from: usize, count: usize) -> Compiled<()> {
        let function = self.function();
        let pc = function.pc();
        if pc > function.last_target {
            let previous = &mut function.proto.code[pc - 1];
            if previous.opcode() == Some(Opcode::LoadNil) {
                let (previous_from, previous_to) = (previous.a(), previous.b());
                if previous_from <= from && from <= previous_to + 1 {
                    if from + count - 1 > previous_to {
                        previous.set_b(from + count - 1);
                    }
                    return Ok(());
                }
            }
        }
        self.code_abc(Opcode::LoadNil, from, from + count - 1, 0)?;
        Ok(())
    }

    /// A jump, with the jumps waiting for this place joined to it (`luaK_jump`).
    pub(super) fn jump(&mut self) -> Compiled<Option<usize>> {
        let pending = self.function().pending.take();
        let jump = self.code_asbx(Opcode::Jump, 0, -1)?;
        self.concatenate(Some(jump), pending)
    }

    pub(super) fn conditional_jump(
        &mut self,
        opcode: Opcode,
        a: usize,
        b: usize,
        argument_c: usize,
    ) -> Compiled<Option<usize>> {
        self.code_abc(opcode, a, b, argument_c)?;
        self.jump()
    }

    fn fix_jump(&mut self, pc: usize, destination: usize) -> Compiled<()> {
        let offset = destination.cast_signed() - (pc.cast_signed() + 1);
        if offset.abs() > MAX_JUMP {
            return Err(self.syntax_error(b"control structure too long"));
        }
        self.function().proto.code[pc].set_sbx(offset);
        Ok(())
    }

    /// The current place, marked as one a jump lands on (`luaK_getlabel`).
    pub(super) fn label(&mut self) -> usize {
        let function = self.function();
        function.last_target = function.pc();
        function.last_target
    }

    /// The next jump in a list: a jump to itself ends it (`luaK_getjump`).
    fn next_jump(&mut self, pc: usize) -> Option<usize> {
        let offset = self.function().proto.code[pc].sbx();
        (offset != -1).then(|| (pc.cast_signed() + 1 + offset).cast_unsigned())
    }

    /// The test a jump belongs to, or the jump itself (`getjumpcontrol`).
    fn jump_control(&mut self, pc: usize) -> usize {
        let code = &self.function().proto.code;
        let is_test = pc >= 1 && code[pc - 1].opcode().is_some_and(|opcode| opcode.mode().test);
        if is_test { pc - 1 } else { pc }
    }

    /// Whether a jump in the list gives no value, or the opposite one (`need_value`, 5.0.3's): a test whose register
    /// is set already gives none.
    fn needs_value(&mut self, mut list: Option<usize>, condition: usize) -> bool {
        while let Some(pc) = list {
            let control = self.jump_control(pc);
            let instruction = self.function().proto.code[control];
            if instruction.opcode() != Some(Opcode::Test)
                || instruction.a() != NO_REGISTER
                || instruction.c() != condition
            {
                return true;
            }
            list = self.next_jump(pc);
        }
        false
    }

    fn patch_test_register(&mut self, control: usize, register: usize) {
        let instruction = &mut self.function().proto.code[control];
        let register = if register == NO_REGISTER { instruction.b() } else { register };
        instruction.set_a(register);
    }

    /// The tests of a list made to give no value (`removevalues`, 5.0.3's).
    pub(super) fn remove_values(&mut self, mut list: Option<usize>) {
        while let Some(pc) = list {
            let control = self.jump_control(pc);
            if self.function().proto.code[control].opcode() == Some(Opcode::Test) {
                self.patch_test_register(control, NO_REGISTER);
            }
            list = self.next_jump(pc);
        }
    }

    /// Each jump of the list set: a test yet to give a value to `value_target`, giving it to `register`, any other
    /// to `default` (`luaK_patchlistaux`, 5.0.3's). 5.0.2's gave a value from tests that should give none, so
    /// `{not ((a and not b) and nil)}` could hold `a`.
    fn patch_list_to(
        &mut self,
        mut list: Option<usize>,
        value_target: usize,
        register: usize,
        default: usize,
    ) -> Compiled<()> {
        while let Some(pc) = list {
            let next = self.next_jump(pc);
            let control = self.jump_control(pc);
            let instruction = self.function().proto.code[control];
            if instruction.opcode() == Some(Opcode::Test) && instruction.a() == NO_REGISTER {
                self.patch_test_register(control, register);
                self.fix_jump(pc, value_target)?;
            } else {
                self.fix_jump(pc, default)?;
            }
            list = next;
        }
        Ok(())
    }

    /// The jumps waiting for this place set to it (`luaK_dischargejpc`).
    fn discharge_pending(&mut self) -> Compiled<()> {
        let pending = self.function().pending.take();
        let pc = self.function().pc();
        self.patch_list_to(pending, pc, NO_REGISTER, pc)
    }

    /// A list's jumps set to `target` (`luaK_patchlist`).
    pub(super) fn patch_list(&mut self, list: Option<usize>, target: usize) -> Compiled<()> {
        if target == self.function().pc() {
            self.patch_to_here(list)
        } else {
            self.patch_list_to(list, target, NO_REGISTER, target)
        }
    }

    /// A list's jumps set to land on the next instruction (`luaK_patchtohere`).
    pub(super) fn patch_to_here(&mut self, list: Option<usize>) -> Compiled<()> {
        self.label();
        let pending = self.function().pending.take();
        self.function().pending = self.concatenate(pending, list)?;
        Ok(())
    }

    /// Two lists made one, the second after the first (`luaK_concat`).
    pub(super) fn concatenate(&mut self, first: Option<usize>, second: Option<usize>) -> Compiled<Option<usize>> {
        let (Some(first), Some(second)) = (first, second) else { return Ok(first.or(second)) };
        let mut last = first;
        while let Some(next) = self.next_jump(last) {
            last = next;
        }
        self.fix_jump(last, second)?;
        Ok(Some(first))
    }

    /// Room for `count` more registers (`luaK_checkstack`).
    pub(super) fn check_stack(&mut self, count: usize) -> Compiled<()> {
        let wanted = self.function_ref().free_register + count;
        if wanted > self.function_ref().proto.max_stack {
            if wanted >= MAX_STACK {
                return Err(self.syntax_error(b"function or expression too complex"));
            }
            self.function().proto.max_stack = wanted;
        }
        Ok(())
    }

    pub(super) fn reserve_registers(&mut self, count: usize) -> Compiled<()> {
        self.check_stack(count)?;
        self.function().free_register += count;
        Ok(())
    }

    /// A register given back if it is not a local's or a constant (`freereg`).
    fn free_register(&mut self, register: usize) {
        let function = self.function();
        if register >= function.active && register < MAX_STACK {
            function.free_register -= 1;
        }
    }

    pub(super) fn free_expression(&mut self, expression: &Expression) {
        if expression.kind == Kind::NonRelocatable {
            self.free_register(expression.info);
        }
    }

    pub(super) fn string_constant(&mut self, string: &Rc<[u8]>) -> Compiled<usize> {
        self.constant(ConstantKey::String(Rc::clone(string)), Constant::String(string.to_vec().into()))
    }

    pub(super) fn number_constant(&mut self, number: f64) -> Compiled<usize> {
        let key = if number == 0.0 { 0.0_f64.to_bits() } else { number.to_bits() };
        self.constant(ConstantKey::Number(key), Constant::Number(number))
    }

    /// A call's results set to `results` (`luaK_setcallreturns`); a call giving one is a value in its register.
    pub(super) fn set_call_returns(&mut self, expression: &mut Expression, results: isize) {
        if expression.kind == Kind::Call {
            let call = &mut self.function().proto.code[expression.info];
            call.set_c((results + 1).cast_unsigned());
            if results == 1 {
                expression.kind = Kind::NonRelocatable;
                expression.info = call.a();
            }
        }
    }

    /// A variable's value read into an instruction yet to be given its register (`luaK_dischargevars`).
    pub(super) fn discharge_variables(&mut self, expression: &mut Expression) -> Compiled<()> {
        match expression.kind {
            Kind::Local => expression.kind = Kind::NonRelocatable,
            Kind::Upvalue => {
                expression.info = self.code_abc(Opcode::GetUpvalue, 0, expression.info, 0)?;
                expression.kind = Kind::Relocatable;
            }
            Kind::Global => {
                expression.info = self.code_abx(Opcode::GetGlobal, 0, expression.info)?;
                expression.kind = Kind::Relocatable;
            }
            Kind::Indexed => {
                self.free_register(expression.aux);
                self.free_register(expression.info);
                expression.info = self.code_abc(Opcode::GetTable, 0, expression.info, expression.aux)?;
                expression.kind = Kind::Relocatable;
            }
            Kind::Call => self.set_call_returns(expression, 1),
            _ => {}
        }
        Ok(())
    }

    fn code_label(&mut self, a: usize, b: usize, jump: usize) -> Compiled<usize> {
        self.label();
        self.code_abc(Opcode::LoadBoolean, a, b, jump)
    }

    /// An expression's value put in `register`, but a jump's (`discharge2reg`).
    fn discharge_to_register(&mut self, expression: &mut Expression, register: usize) -> Compiled<()> {
        self.discharge_variables(expression)?;
        match expression.kind {
            Kind::Nil => self.load_nil(register, 1)?,
            Kind::False | Kind::True => {
                self.code_abc(Opcode::LoadBoolean, register, usize::from(expression.kind == Kind::True), 0)?;
            }
            Kind::Constant => {
                self.code_abx(Opcode::LoadConstant, register, expression.info)?;
            }
            Kind::Relocatable => self.function().proto.code[expression.info].set_a(register),
            Kind::NonRelocatable => {
                if register != expression.info {
                    self.code_abc(Opcode::Move, register, expression.info, 0)?;
                }
            }
            _ => return Ok(()),
        }
        expression.info = register;
        expression.kind = Kind::NonRelocatable;
        Ok(())
    }

    pub(super) fn discharge_to_any_register(&mut self, expression: &mut Expression) -> Compiled<()> {
        if expression.kind != Kind::NonRelocatable {
            self.reserve_registers(1)?;
            let register = self.function_ref().free_register - 1;
            self.discharge_to_register(expression, register)?;
        }
        Ok(())
    }

    /// An expression's value in `register`, its jumps giving `true` or `false` there where they give no value of
    /// their own (`luaK_exp2reg`).
    fn put_in_register(&mut self, expression: &mut Expression, register: usize) -> Compiled<()> {
        self.discharge_to_register(expression, register)?;
        if expression.kind == Kind::Jump {
            expression.when_true = self.concatenate(expression.when_true, Some(expression.info))?;
        }
        if expression.when_true != expression.when_false {
            let (mut load_false, mut load_true) = (None, None);
            if self.needs_value(expression.when_true, 1) || self.needs_value(expression.when_false, 0) {
                let over = if expression.kind == Kind::Jump { None } else { self.jump()? };
                load_false = Some(self.code_label(register, 0, 1)?);
                load_true = Some(self.code_label(register, 1, 0)?);
                self.patch_to_here(over)?;
            }
            let end = self.label();
            let (load_false, load_true) = (load_false.unwrap_or(usize::MAX), load_true.unwrap_or(usize::MAX));
            self.patch_list_to(expression.when_false, end, register, load_false)?;
            self.patch_list_to(expression.when_true, end, register, load_true)?;
        }
        expression.when_true = None;
        expression.when_false = None;
        expression.info = register;
        expression.kind = Kind::NonRelocatable;
        Ok(())
    }

    /// An expression's value in the next free register (`luaK_exp2nextreg`).
    pub(super) fn put_in_next_register(&mut self, expression: &mut Expression) -> Compiled<()> {
        self.discharge_variables(expression)?;
        self.free_expression(expression);
        self.reserve_registers(1)?;
        let register = self.function_ref().free_register - 1;
        self.put_in_register(expression, register)
    }

    /// An expression's value in some register, its own if it has one that is not a local's (`luaK_exp2anyreg`).
    pub(super) fn put_in_any_register(&mut self, expression: &mut Expression) -> Compiled<usize> {
        self.discharge_variables(expression)?;
        if expression.kind == Kind::NonRelocatable {
            if expression.when_true == expression.when_false {
                return Ok(expression.info);
            }
            if expression.info >= self.function_ref().active {
                self.put_in_register(expression, expression.info)?;
                return Ok(expression.info);
            }
        }
        self.put_in_next_register(expression)?;
        Ok(expression.info)
    }

    /// An expression made a value, in a register if it has jumps (`luaK_exp2val`).
    pub(super) fn make_value(&mut self, expression: &mut Expression) -> Compiled<()> {
        if expression.when_true == expression.when_false {
            self.discharge_variables(expression)
        } else {
            self.put_in_any_register(expression).map(|_| ())
        }
    }

    /// An expression as a B or C: a constant if it is one that fits, else a register (`luaK_exp2RK`).
    pub(super) fn register_or_constant(&mut self, expression: &mut Expression) -> Compiled<usize> {
        self.make_value(expression)?;
        match expression.kind {
            Kind::Nil if self.function_ref().proto.constants.len() + MAX_STACK <= MAX_C => {
                expression.info = self.constant(ConstantKey::Nil, Constant::Nil)?;
                expression.kind = Kind::Constant;
                return Ok(expression.info + CONSTANT_BASE);
            }
            Kind::Constant if expression.info + MAX_STACK <= MAX_C => return Ok(expression.info + CONSTANT_BASE),
            _ => {}
        }
        self.put_in_any_register(expression)
    }

    /// A value stored in a variable (`luaK_storevar`).
    pub(super) fn store_variable(&mut self, variable: &Expression, value: &mut Expression) -> Compiled<()> {
        match variable.kind {
            Kind::Local => {
                self.free_expression(value);
                return self.put_in_register(value, variable.info);
            }
            Kind::Upvalue => {
                let register = self.put_in_any_register(value)?;
                self.code_abc(Opcode::SetUpvalue, register, variable.info, 0)?;
            }
            Kind::Global => {
                let register = self.put_in_any_register(value)?;
                self.code_abx(Opcode::SetGlobal, register, variable.info)?;
            }
            Kind::Indexed => {
                let value = self.register_or_constant(value)?;
                self.code_abc(Opcode::SetTable, variable.info, variable.aux, value)?;
            }
            _ => unreachable!("only a variable is stored to"),
        }
        self.free_expression(value);
        Ok(())
    }

    /// `object:key`: the method and its object in two new registers (`luaK_self`).
    pub(super) fn method(&mut self, object: &mut Expression, key: &mut Expression) -> Compiled<()> {
        self.put_in_any_register(object)?;
        self.free_expression(object);
        let function = self.function_ref().free_register;
        self.reserve_registers(2)?;
        let key_place = self.register_or_constant(key)?;
        self.code_abc(Opcode::Method, function, object.info, key_place)?;
        self.free_expression(key);
        object.info = function;
        object.kind = Kind::NonRelocatable;
        Ok(())
    }

    /// A comparison's sense turned round (`invertjump`).
    pub(super) fn invert_jump(&mut self, expression: &Expression) {
        let control = self.jump_control(expression.info);
        let instruction = &mut self.function().proto.code[control];
        instruction.set_a(usize::from(instruction.a() == 0));
    }

    /// A test of an expression and a jump where it is `condition`; a `not` just written is undone and its operand
    /// tested the other way, giving no value (`jumponcond`, 5.0.3's).
    fn jump_on_condition(&mut self, expression: &mut Expression, condition: usize) -> Compiled<Option<usize>> {
        if expression.kind == Kind::Relocatable {
            let instruction = self.function().proto.code[expression.info];
            if instruction.opcode() == Some(Opcode::Not) {
                let function = self.function();
                function.proto.code.pop();
                function.proto.lines.pop();
                return self.conditional_jump(Opcode::Test, instruction.b(), instruction.b(), 1 - condition);
            }
        }
        self.discharge_to_any_register(expression)?;
        self.free_expression(expression);
        self.conditional_jump(Opcode::Test, NO_REGISTER, expression.info, condition)
    }

    /// Code that goes on where the expression is true, its false jumps listed (`luaK_goiftrue`).
    pub(super) fn go_if_true(&mut self, expression: &mut Expression) -> Compiled<()> {
        self.discharge_variables(expression)?;
        let jump = match expression.kind {
            Kind::Constant | Kind::True => None,
            Kind::False => self.jump()?,
            Kind::Jump => {
                self.invert_jump(expression);
                Some(expression.info)
            }
            _ => self.jump_on_condition(expression, 0)?,
        };
        expression.when_false = self.concatenate(expression.when_false, jump)?;
        Ok(())
    }

    /// Code that goes on where the expression is false, its true jumps listed (`luaK_goiffalse`).
    pub(super) fn go_if_false(&mut self, expression: &mut Expression) -> Compiled<()> {
        self.discharge_variables(expression)?;
        let jump = match expression.kind {
            Kind::Nil | Kind::False => None,
            Kind::True => self.jump()?,
            Kind::Jump => Some(expression.info),
            _ => self.jump_on_condition(expression, 1)?,
        };
        expression.when_true = self.concatenate(expression.when_true, jump)?;
        Ok(())
    }

    /// An instruction written, after the jumps waiting for its place are set to it (`luaK_code`).
    pub(super) fn code(&mut self, instruction: Instruction, line: usize) -> Compiled<usize> {
        self.discharge_pending()?;
        let function = self.function();
        function.proto.code.push(instruction);
        function.proto.lines.push(i32::try_from(line).unwrap_or(i32::MAX));
        Ok(function.pc() - 1)
    }

    pub(super) fn code_abc(&mut self, opcode: Opcode, a: usize, b: usize, argument_c: usize) -> Compiled<usize> {
        self.code(Instruction::abc(opcode, a, b, argument_c), self.last_line)
    }

    pub(super) fn code_abx(&mut self, opcode: Opcode, a: usize, bx: usize) -> Compiled<usize> {
        self.code(Instruction::abx(opcode, a, bx), self.last_line)
    }

    pub(super) fn code_asbx(&mut self, opcode: Opcode, a: usize, sbx: isize) -> Compiled<usize> {
        self.code_abx(opcode, a, (sbx + MAX_JUMP).cast_unsigned())
    }

    /// The last instruction's line set (`luaK_fixline`).
    pub(super) fn fix_line(&mut self, line: usize) {
        let lines = &mut self.function().proto.lines;
        if let Some(last) = lines.last_mut() {
            *last = i32::try_from(line).unwrap_or(i32::MAX);
        }
    }
}
