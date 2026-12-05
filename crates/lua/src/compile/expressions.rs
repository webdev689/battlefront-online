//! 5.0's expressions (`lparser.c`): names, fields, calls, table constructors, functions and operators.

use super::code::ALL_RESULTS;
use super::lexer::{Token, Word};
use super::operators::{Binary, UNARY_PRIORITY, Unary};
use super::{Compiled, Expression, Kind, Parser};
use crate::opcodes::{Instruction, LIST_BATCH, Opcode};

/// A table constructor's progress (`ConsControl`): the last list item read, and the items counted and waiting.
struct Constructor {
    item: Expression,
    table: Expression,
    records: usize,
    list: usize,
    waiting: usize,
}

/// A count written as a byte of 5.0's floating form, three bits of mantissa (`luaO_int2fb`).
fn float_byte(mut count: usize) -> usize {
    let mut exponent = 0;
    while count >= 8 {
        count = (count + 1) >> 1;
        exponent += 1;
    }
    exponent << 3 | count
}

/// The whole part of a count's logarithm in base 2, -1 for 0 (`luaO_log2`), plus 1.
const fn log2_plus_one(count: usize) -> usize {
    if count == 0 { 0 } else { count.ilog2() as usize + 1 }
}

impl Parser<'_> {
    /// A name as a string constant.
    fn name_constant(&mut self) -> Compiled<Expression> {
        let name = self.check_name()?;
        Ok(Expression::new(Kind::Constant, self.string_constant(&name)?))
    }

    /// `.name` or `:name` after a value (`luaY_field`).
    pub(super) fn field(&mut self, value: &mut Expression) -> Compiled<()> {
        self.put_in_any_register(value)?;
        self.advance()?;
        let mut key = self.name_constant()?;
        self.indexed(value, &mut key)
    }

    /// `[expression]` (`luaY_index`).
    fn index(&mut self) -> Compiled<Expression> {
        self.advance()?;
        let mut key = self.expression()?;
        self.make_value(&mut key)?;
        self.check(&Token::Byte(b']'))?;
        Ok(key)
    }

    /// `name = value` or `[key] = value` in a constructor (`recfield`).
    fn record_field(&mut self, constructor: &mut Constructor) -> Compiled<()> {
        let register = self.function_ref().free_register;
        let mut key = if matches!(self.current.token, Token::Name(_)) {
            constructor.records += 1;
            self.name_constant()?
        } else {
            self.index()?
        };
        self.check(&Token::Byte(b'='))?;
        self.register_or_constant(&mut key)?;
        let mut value = self.expression()?;
        let key_place = self.register_or_constant(&mut key)?;
        let value_place = self.register_or_constant(&mut value)?;
        self.code_abc(Opcode::SetTable, constructor.table.info, key_place, value_place)?;
        self.function().free_register = register;
        Ok(())
    }

    /// The last list item put in its register, the waiting ones set when there are 32 (`closelistfield`).
    fn close_list_field(&mut self, constructor: &mut Constructor) -> Compiled<()> {
        if constructor.item.kind == Kind::Void {
            return Ok(());
        }
        self.put_in_next_register(&mut constructor.item)?;
        constructor.item.kind = Kind::Void;
        if constructor.waiting == LIST_BATCH {
            self.code_abx(Opcode::SetList, constructor.table.info, constructor.list - 1)?;
            constructor.waiting = 0;
            self.function().free_register = constructor.table.info + 1;
        }
        Ok(())
    }

    /// The waiting list items set, a last call giving all its results (`lastlistfield`).
    fn last_list_field(&mut self, constructor: &mut Constructor) -> Compiled<()> {
        if constructor.waiting == 0 {
            return Ok(());
        }
        if constructor.item.kind == Kind::Call {
            self.set_call_returns(&mut constructor.item, ALL_RESULTS);
            self.code_abx(Opcode::SetListOpen, constructor.table.info, constructor.list - 1)?;
        } else {
            if constructor.item.kind != Kind::Void {
                self.put_in_next_register(&mut constructor.item)?;
            }
            self.code_abx(Opcode::SetList, constructor.table.info, constructor.list - 1)?;
        }
        self.function().free_register = constructor.table.info + 1;
        Ok(())
    }

    /// A list item (`listfield`).
    fn list_field(&mut self, constructor: &mut Constructor) -> Compiled<()> {
        constructor.item = self.expression()?;
        self.check_limit(constructor.list, super::code::MAX_CONSTANTS, "items in a constructor")?;
        constructor.list += 1;
        constructor.waiting += 1;
        Ok(())
    }

    /// `{ ... }` (`constructor`): the new table's sizes set once its items are counted.
    fn constructor(&mut self) -> Compiled<Expression> {
        let line = self.lexer.line;
        let pc = self.code_abc(Opcode::NewTable, 0, 0, 0)?;
        let mut table = Expression::new(Kind::Relocatable, pc);
        self.put_in_next_register(&mut table)?;
        let item = Expression::new(Kind::Void, 0);
        let mut constructor = Constructor { item, table, records: 0, list: 0, waiting: 0 };
        self.check(&Token::Byte(b'{'))?;
        loop {
            self.test_next(&Token::Byte(b';'))?;
            if self.is_byte(b'}') {
                break;
            }
            self.close_list_field(&mut constructor)?;
            match self.current.token {
                Token::Name(_) => {
                    if *self.look_ahead()? == Token::Byte(b'=') {
                        self.record_field(&mut constructor)?;
                    } else {
                        self.list_field(&mut constructor)?;
                    }
                }
                Token::Byte(b'[') => self.record_field(&mut constructor)?,
                _ => self.list_field(&mut constructor)?,
            }
            if !self.test_next(&Token::Byte(b','))? && !self.test_next(&Token::Byte(b';'))? {
                break;
            }
        }
        self.check_match(&Token::Byte(b'}'), &Token::Byte(b'{'), line)?;
        self.last_list_field(&mut constructor)?;
        let instruction = &mut self.function().proto.code[pc];
        instruction.set_b(float_byte(constructor.list));
        instruction.set_c(log2_plus_one(constructor.records));
        Ok(table)
    }

    /// A function's parameters (`parlist`).
    fn parameters(&mut self) -> Compiled<()> {
        let (mut count, mut dots) = (0, false);
        if !self.is_byte(b')') {
            loop {
                match self.current.token {
                    Token::Dots => {
                        dots = true;
                        self.advance()?;
                    }
                    Token::Name(_) => {
                        let name = self.check_name()?;
                        self.new_variable(name, count)?;
                        count += 1;
                    }
                    _ => return Err(self.syntax_error(b"<name> or `...' expected")),
                }
                if dots || !self.test_next(&Token::Byte(b','))? {
                    break;
                }
            }
        }
        self.code_parameters(count, dots)
    }

    /// A function's body, from its parameters to its `end`, as a closure (`body`).
    pub(super) fn body(&mut self, needs_self: bool, line: usize) -> Compiled<Expression> {
        self.open_function();
        self.function().proto.line_defined = line;
        self.check(&Token::Byte(b'('))?;
        if needs_self {
            self.create_local(b"self")?;
        }
        self.parameters()?;
        self.check(&Token::Byte(b')'))?;
        self.chunk()?;
        self.check_match(&Token::Word(Word::End), &Token::Word(Word::Function), line)?;
        let (proto, upvalues) = self.close_function()?;
        self.push_closure(proto, &upvalues)
    }

    /// Expressions separated by commas, all but the last in the next registers (`explist1`); with their count.
    pub(super) fn expression_list(&mut self) -> Compiled<(usize, Expression)> {
        let mut count = 1;
        let mut last = self.expression()?;
        while self.test_next(&Token::Byte(b','))? {
            self.put_in_next_register(&mut last)?;
            last = self.expression()?;
            count += 1;
        }
        Ok((count, last))
    }

    /// A call's arguments and the call (`funcargs`), its line the line its arguments start on.
    fn call_arguments(&mut self, function: &mut Expression) -> Compiled<()> {
        let line = self.lexer.line;
        let mut arguments = match self.current.token {
            Token::Byte(b'(') => {
                if line != self.last_line {
                    return Err(self.syntax_error(b"ambiguous syntax (function call x new statement)"));
                }
                self.advance()?;
                let arguments = if self.is_byte(b')') {
                    Expression::new(Kind::Void, 0)
                } else {
                    let (_, mut last) = self.expression_list()?;
                    self.set_call_returns(&mut last, ALL_RESULTS);
                    last
                };
                self.check_match(&Token::Byte(b')'), &Token::Byte(b'('), line)?;
                arguments
            }
            Token::Byte(b'{') => self.constructor()?,
            Token::String(ref string) => {
                let string = string.clone();
                let arguments = Expression::new(Kind::Constant, self.string_constant(&string)?);
                self.advance()?;
                arguments
            }
            _ => return Err(self.syntax_error(b"function arguments expected")),
        };
        let base = function.info;
        let count = if arguments.kind == Kind::Call {
            ALL_RESULTS
        } else {
            if arguments.kind != Kind::Void {
                self.put_in_next_register(&mut arguments)?;
            }
            (self.function_ref().free_register - (base + 1)).cast_signed()
        };
        let call = self.code(Instruction::abc(Opcode::Call, base, (count + 1).cast_unsigned(), 2), self.last_line)?;
        *function = Expression::new(Kind::Call, call);
        self.fix_line(line);
        self.function().free_register = base + 1;
        Ok(())
    }

    /// A name or an expression in brackets (`prefixexp`).
    fn prefix_expression(&mut self) -> Compiled<Expression> {
        match self.current.token {
            Token::Byte(b'(') => {
                let line = self.lexer.line;
                self.advance()?;
                let mut value = self.expression()?;
                self.check_match(&Token::Byte(b')'), &Token::Byte(b'('), line)?;
                self.discharge_variables(&mut value)?;
                Ok(value)
            }
            Token::Name(_) => self.single_variable(),
            _ => Err(self.syntax_error(b"unexpected symbol")),
        }
    }

    /// A prefix expression and its fields, indexes, method calls and calls (`primaryexp`).
    pub(super) fn primary_expression(&mut self) -> Compiled<Expression> {
        let mut value = self.prefix_expression()?;
        loop {
            match self.current.token {
                Token::Byte(b'.') => self.field(&mut value)?,
                Token::Byte(b'[') => {
                    self.put_in_any_register(&mut value)?;
                    let mut key = self.index()?;
                    self.indexed(&mut value, &mut key)?;
                }
                Token::Byte(b':') => {
                    self.advance()?;
                    let mut key = self.name_constant()?;
                    self.method(&mut value, &mut key)?;
                    self.call_arguments(&mut value)?;
                }
                Token::Byte(b'(' | b'{') | Token::String(_) => {
                    self.put_in_next_register(&mut value)?;
                    self.call_arguments(&mut value)?;
                }
                _ => return Ok(value),
            }
        }
    }

    /// A number, string, `nil`, `true`, `false`, constructor, function or primary expression (`simpleexp`).
    fn simple_expression(&mut self) -> Compiled<Expression> {
        let value = match self.current.token {
            Token::Number(number) => Expression::new(Kind::Constant, self.number_constant(number)?),
            Token::String(ref string) => {
                let string = string.clone();
                Expression::new(Kind::Constant, self.string_constant(&string)?)
            }
            Token::Word(Word::Nil) => Expression::new(Kind::Nil, 0),
            Token::Word(Word::True) => Expression::new(Kind::True, 0),
            Token::Word(Word::False) => Expression::new(Kind::False, 0),
            Token::Byte(b'{') => return self.constructor(),
            Token::Word(Word::Function) => {
                self.advance()?;
                return self.body(false, self.lexer.line);
            }
            _ => return self.primary_expression(),
        };
        self.advance()?;
        Ok(value)
    }

    /// An expression of operators binding tighter than `limit`, and the first operator left (`subexpr`).
    fn sub_expression(&mut self, limit: usize) -> Compiled<(Expression, Option<Binary>)> {
        self.enter_level()?;
        let mut value = if let Some(operator) = Unary::of(&self.current.token) {
            self.advance()?;
            let (mut operand, _) = self.sub_expression(UNARY_PRIORITY)?;
            self.prefix(operator, &mut operand)?;
            operand
        } else {
            self.simple_expression()?
        };
        let mut operator = Binary::of(&self.current.token);
        while let Some(binary) = operator.filter(|binary| binary.priority().0 > limit) {
            self.advance()?;
            self.infix(binary, &mut value)?;
            let (mut right, next) = self.sub_expression(binary.priority().1)?;
            self.postfix(binary, &mut value, &mut right)?;
            operator = next;
        }
        self.leave_level();
        Ok((value, operator))
    }

    pub(super) fn expression(&mut self) -> Compiled<Expression> {
        Ok(self.sub_expression(0)?.0)
    }
}
