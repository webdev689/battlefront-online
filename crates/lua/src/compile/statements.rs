//! 5.0.2's statements (`lparser.c`): blocks, assignments, loops, `if`, locals, functions, `return` and `break`.

use super::code::ALL_RESULTS;
use super::lexer::{Token, Word};
use super::{Compiled, Expression, Kind, Parser};
use crate::opcodes::{Instruction, Opcode};

/// The instructions a `while` condition may have, to be moved after its body (`MAXEXPWHILE`).
const MAX_WHILE_CONDITION: usize = 100;

/// Whether a token ends a block (`block_follow`).
fn ends_block(token: &Token) -> bool {
    matches!(token, Token::Word(Word::Else | Word::ElseIf | Word::End | Word::Until) | Token::EndOfStream)
}

impl Parser<'_> {
    /// Statements to the end of a block, a `return` or `break` the last (`chunk`).
    pub(super) fn chunk(&mut self) -> Compiled<()> {
        self.enter_level()?;
        let mut last = false;
        while !last && !ends_block(&self.current.token) {
            last = self.statement()?;
            self.test_next(&Token::Byte(b';'))?;
            let function = self.function();
            function.free_register = function.active;
        }
        self.leave_level();
        Ok(())
    }

    /// A block of its own (`block`).
    fn block(&mut self) -> Compiled<()> {
        self.enter_block(false);
        self.chunk()?;
        self.leave_block()
    }

    /// A statement, and whether it must be the block's last (`statement`).
    fn statement(&mut self) -> Compiled<bool> {
        let line = self.lexer.line;
        match self.current.token {
            Token::Word(Word::If) => self.if_statement(line)?,
            Token::Word(Word::While) => self.while_statement(line)?,
            Token::Word(Word::Do) => {
                self.advance()?;
                self.block()?;
                self.check_match(&Token::Word(Word::End), &Token::Word(Word::Do), line)?;
            }
            Token::Word(Word::For) => self.for_statement(line)?,
            Token::Word(Word::Repeat) => self.repeat_statement(line)?,
            Token::Word(Word::Function) => self.function_statement(line)?,
            Token::Word(Word::Local) => {
                self.advance()?;
                if self.test_next(&Token::Word(Word::Function))? {
                    self.local_function()?;
                } else {
                    self.local_statement()?;
                }
            }
            Token::Word(Word::Return) => {
                self.return_statement()?;
                return Ok(true);
            }
            Token::Word(Word::Break) => {
                self.break_statement()?;
                return Ok(true);
            }
            _ => self.expression_statement()?,
        }
        Ok(false)
    }

    /// Where an earlier target of an assignment indexes by a local this one sets, a copy of the local for it to use
    /// (`check_conflict`).
    fn check_conflict(&mut self, targets: &mut [Expression], local: &Expression) -> Compiled<()> {
        let copy = self.function_ref().free_register;
        let mut conflict = false;
        for target in targets.iter_mut().rev().filter(|target| target.kind == Kind::Indexed) {
            if target.info == local.info {
                conflict = true;
                target.info = copy;
            }
            if target.aux == local.info {
                conflict = true;
                target.aux = copy;
            }
        }
        if conflict {
            self.code_abc(Opcode::Move, copy, local.info, 0)?;
            self.reserve_registers(1)?;
        }
        Ok(())
    }

    /// `targets = values` (`assignment`), the first target read; the last is stored first, as 5.0's recursion does.
    fn assignment(&mut self, first: Expression) -> Compiled<()> {
        let mut targets = vec![first];
        loop {
            let kind = targets.last().map_or(Kind::Void, |target| target.kind);
            if !(Kind::Local..=Kind::Indexed).contains(&kind) {
                return Err(self.syntax_error(b"syntax error"));
            }
            if !self.test_next(&Token::Byte(b','))? {
                break;
            }
            let target = self.primary_expression()?;
            if target.kind == Kind::Local {
                self.check_conflict(&mut targets, &target)?;
            }
            targets.push(target);
        }
        self.check(&Token::Byte(b'='))?;
        let (count, mut last) = self.expression_list()?;
        let mut stored = targets.len();
        if count == targets.len() {
            self.set_call_returns(&mut last, 1);
            let target = targets[stored - 1];
            self.store_variable(&target, &mut last)?;
            stored -= 1;
        } else {
            self.adjust_assign(targets.len(), count, &mut last)?;
            if count > targets.len() {
                self.function().free_register -= count - targets.len();
            }
        }
        for target in targets[..stored].iter().rev() {
            let mut value = Expression::new(Kind::NonRelocatable, self.function_ref().free_register - 1);
            self.store_variable(target, &mut value)?;
        }
        Ok(())
    }

    /// A condition, the code after it run where it is true (`cond`); its false jumps returned.
    fn condition(&mut self) -> Compiled<Option<usize>> {
        let mut value = self.expression()?;
        if value.kind == Kind::Nil {
            value.kind = Kind::False;
        }
        self.go_if_true(&mut value)?;
        self.patch_to_here(value.when_true)?;
        Ok(value.when_false)
    }

    /// `while condition do block end` (`whilestat`): the condition's code moved after the body, so each turn takes
    /// one jump, its lines all the line after the condition.
    fn while_statement(&mut self, line: usize) -> Compiled<()> {
        self.advance()?;
        let start = self.jump()?;
        let condition_start = self.label();
        let mut value = self.expression()?;
        if value.kind == Kind::Constant {
            value.kind = Kind::True;
        }
        let condition_line = self.lexer.line;
        self.go_if_false(&mut value)?;
        let pending = self.function().pending.take();
        value.when_false = self.concatenate(value.when_false, pending)?;
        let size = self.function_ref().pc() - condition_start;
        if size > MAX_WHILE_CONDITION {
            return Err(self.syntax_error(b"`while' condition too complex"));
        }
        let function = self.function();
        let condition: Vec<Instruction> = function.proto.code.drain(condition_start..).collect();
        function.proto.lines.truncate(condition_start);
        self.enter_block(true);
        self.check(&Token::Word(Word::Do))?;
        let body_start = self.label();
        self.block()?;
        self.patch_to_here(start)?;
        let moved = self.function_ref().pc() - condition_start;
        value.when_true = value.when_true.map(|pc| pc + moved);
        value.when_false = value.when_false.map(|pc| pc + moved);
        for instruction in condition {
            self.code(instruction, condition_line)?;
        }
        self.check_match(&Token::Word(Word::End), &Token::Word(Word::While), line)?;
        self.leave_block()?;
        self.patch_list(value.when_true, body_start)?;
        self.patch_to_here(value.when_false)
    }

    /// `repeat block until condition` (`repeatstat`).
    fn repeat_statement(&mut self, line: usize) -> Compiled<()> {
        let start = self.label();
        self.enter_block(true);
        self.advance()?;
        self.block()?;
        self.check_match(&Token::Word(Word::Until), &Token::Word(Word::Repeat), line)?;
        let when_false = self.condition()?;
        self.patch_list(when_false, start)?;
        self.leave_block()
    }

    /// An expression in the next register (`exp1`).
    fn expression_in_register(&mut self) -> Compiled<()> {
        let mut value = self.expression()?;
        self.put_in_next_register(&mut value)
    }

    /// A `for` loop's body and its loop instruction, with the line of the loop's start (`forbody`).
    fn for_body(&mut self, base: usize, line: usize, variables: usize, numeric: bool) -> Compiled<()> {
        self.adjust_variables(variables);
        self.check(&Token::Word(Word::Do))?;
        self.enter_block(true);
        let start = self.label();
        self.block()?;
        self.patch_to_here(Some(start - 1))?;
        let end = if numeric {
            self.code_asbx(Opcode::ForLoop, base, -1)?
        } else {
            self.code_abc(Opcode::GenericForLoop, base, 0, variables - 3)?
        };
        self.fix_line(line);
        let back = if numeric { Some(end) } else { self.jump()? };
        self.patch_list(back, start)?;
        self.leave_block()
    }

    /// `for name = start, limit [, step] do block end` (`fornum`).
    fn numeric_for(&mut self, name: std::rc::Rc<[u8]>, line: usize) -> Compiled<()> {
        let base = self.function_ref().free_register;
        self.new_variable(name, 0)?;
        self.new_variable((*b"(for limit)").into(), 1)?;
        self.new_variable((*b"(for step)").into(), 2)?;
        self.check(&Token::Byte(b'='))?;
        self.expression_in_register()?;
        self.check(&Token::Byte(b','))?;
        self.expression_in_register()?;
        if self.test_next(&Token::Byte(b','))? {
            self.expression_in_register()?;
        } else {
            let register = self.function_ref().free_register;
            let one = self.number_constant(1.0)?;
            self.code_abx(Opcode::LoadConstant, register, one)?;
            self.reserve_registers(1)?;
        }
        let free = self.function_ref().free_register;
        self.code_abc(Opcode::Subtract, free - 3, free - 3, free - 1)?;
        self.jump()?;
        self.for_body(base, line, 3, true)
    }

    /// `for names in values do block end` (`forlist`).
    fn generic_for(&mut self, name: std::rc::Rc<[u8]>) -> Compiled<()> {
        let base = self.function_ref().free_register;
        self.new_variable((*b"(for generator)").into(), 0)?;
        self.new_variable((*b"(for state)").into(), 1)?;
        self.new_variable(name, 2)?;
        let mut variables = 3;
        while self.test_next(&Token::Byte(b','))? {
            let name = self.check_name()?;
            self.new_variable(name, variables)?;
            variables += 1;
        }
        self.check(&Token::Word(Word::In))?;
        let line = self.lexer.line;
        let (count, mut last) = self.expression_list()?;
        self.adjust_assign(variables, count, &mut last)?;
        self.check_stack(3)?;
        self.code_asbx(Opcode::GenericForPrepare, base, -1)?;
        self.for_body(base, line, variables, false)
    }

    /// `for` (`forstat`), in a block of its own for its variables.
    fn for_statement(&mut self, line: usize) -> Compiled<()> {
        self.enter_block(false);
        self.advance()?;
        let name = self.check_name()?;
        match self.current.token {
            Token::Byte(b'=') => self.numeric_for(name, line)?,
            Token::Byte(b',') | Token::Word(Word::In) => self.generic_for(name)?,
            _ => return Err(self.syntax_error(b"`=' or `in' expected")),
        }
        self.check_match(&Token::Word(Word::End), &Token::Word(Word::For), line)?;
        self.leave_block()
    }

    /// `if` or `elseif`, its condition and `then` block (`test_then_block`); the condition's false jumps returned.
    fn test_then_block(&mut self) -> Compiled<Option<usize>> {
        self.advance()?;
        let when_false = self.condition()?;
        self.check(&Token::Word(Word::Then))?;
        self.block()?;
        Ok(when_false)
    }

    /// `if ... elseif ... else ... end` (`ifstat`).
    fn if_statement(&mut self, line: usize) -> Compiled<()> {
        let mut escapes = None;
        let mut when_false = self.test_then_block()?;
        while self.is_word(Word::ElseIf) {
            let jump = self.jump()?;
            escapes = self.concatenate(escapes, jump)?;
            self.patch_to_here(when_false)?;
            when_false = self.test_then_block()?;
        }
        if self.is_word(Word::Else) {
            let jump = self.jump()?;
            escapes = self.concatenate(escapes, jump)?;
            self.patch_to_here(when_false)?;
            self.advance()?;
            self.block()?;
        } else {
            escapes = self.concatenate(escapes, when_false)?;
        }
        self.patch_to_here(escapes)?;
        self.check_match(&Token::Word(Word::End), &Token::Word(Word::If), line)
    }

    /// `local function name body` (`localfunc`, 5.0.2's): the local active before its body, so the body sees it.
    fn local_function(&mut self) -> Compiled<()> {
        let name = self.check_name()?;
        self.new_variable(name, 0)?;
        let variable = Expression::new(Kind::Local, self.function_ref().free_register);
        self.reserve_registers(1)?;
        self.adjust_variables(1);
        let mut closure = self.body(false, self.lexer.line)?;
        self.store_variable(&variable, &mut closure)?;
        let function = self.function();
        let (pc, local) = (function.pc(), function.variables[function.active - 1]);
        function.proto.locals[local].start = pc;
        Ok(())
    }

    /// `local names [= values]` (`localstat`).
    fn local_statement(&mut self) -> Compiled<()> {
        let mut count = 0;
        loop {
            let name = self.check_name()?;
            self.new_variable(name, count)?;
            count += 1;
            if !self.test_next(&Token::Byte(b','))? {
                break;
            }
        }
        let (values, mut last) = if self.test_next(&Token::Byte(b'='))? {
            self.expression_list()?
        } else {
            (0, Expression::new(Kind::Void, 0))
        };
        self.adjust_assign(count, values, &mut last)?;
        self.adjust_variables(count);
        Ok(())
    }

    /// `function a.b.c:d body` (`funcstat`), defined on its first line.
    fn function_statement(&mut self, line: usize) -> Compiled<()> {
        self.advance()?;
        let mut variable = self.single_variable()?;
        while self.is_byte(b'.') {
            self.field(&mut variable)?;
        }
        let needs_self = self.is_byte(b':');
        if needs_self {
            self.field(&mut variable)?;
        }
        let mut closure = self.body(needs_self, line)?;
        self.store_variable(&variable, &mut closure)?;
        self.fix_line(line);
        Ok(())
    }

    /// A call, or an assignment (`exprstat`).
    fn expression_statement(&mut self) -> Compiled<()> {
        let mut value = self.primary_expression()?;
        if value.kind == Kind::Call {
            self.set_call_returns(&mut value, 0);
            Ok(())
        } else {
            self.assignment(value)
        }
    }

    /// `return [values]` (`retstat`): a lone call returned is a tail call.
    fn return_statement(&mut self) -> Compiled<()> {
        self.advance()?;
        let (first, count) = if ends_block(&self.current.token) || self.is_byte(b';') {
            (0, 0)
        } else {
            let (count, mut last) = self.expression_list()?;
            if last.kind == Kind::Call {
                self.set_call_returns(&mut last, ALL_RESULTS);
                if count == 1 {
                    self.function().proto.code[last.info].set_opcode(Opcode::TailCall);
                }
                (self.function_ref().active, ALL_RESULTS)
            } else if count == 1 {
                (self.put_in_any_register(&mut last)?, 1)
            } else {
                self.put_in_next_register(&mut last)?;
                (self.function_ref().active, count.cast_signed())
            }
        };
        self.code_abc(Opcode::Return, first, (count + 1).cast_unsigned(), 0)?;
        Ok(())
    }

    /// `break` (`breakstat`): out of the innermost loop, closing upvalues in the blocks it leaves.
    fn break_statement(&mut self) -> Compiled<()> {
        self.advance()?;
        let blocks = &self.function_ref().blocks;
        let Some(innermost) = blocks.iter().rposition(|block| block.is_loop) else {
            return Err(self.syntax_error(b"no loop to break"));
        };
        let has_upvalue = blocks[innermost + 1..].iter().any(|block| block.has_upvalue);
        let active = blocks[innermost].active;
        if has_upvalue {
            self.code_abc(Opcode::Close, active, 0, 0)?;
        }
        let jump = self.jump()?;
        let breaks = self.function().blocks[innermost].breaks;
        self.function().blocks[innermost].breaks = self.concatenate(breaks, jump)?;
        Ok(())
    }
}
