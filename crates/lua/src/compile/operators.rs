//! 5.0's operators (`lcode.c`, `lparser.c`): their priorities, and the code each writes.

use super::lexer::{Token, Word};
use super::{Compiled, Expression, Kind, Parser};
use crate::chunk::Constant;
use crate::opcodes::Opcode;

/// Binary operators, in 5.0's order (`BinOpr`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Binary {
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    Concatenate,
    NotEqual,
    Equal,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    And,
    Or,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unary {
    Minus,
    Not,
}

/// The priority of a unary operator's operand (`UNARY_PRIORITY`).
pub(super) const UNARY_PRIORITY: usize = 8;

impl Binary {
    /// The operator a token is, if it is one (`getbinopr`).
    pub(super) fn of(token: &Token) -> Option<Self> {
        Some(match token {
            Token::Byte(b'+') => Self::Add,
            Token::Byte(b'-') => Self::Subtract,
            Token::Byte(b'*') => Self::Multiply,
            Token::Byte(b'/') => Self::Divide,
            Token::Byte(b'^') => Self::Power,
            Token::Concatenate => Self::Concatenate,
            Token::NotEqual => Self::NotEqual,
            Token::Equal => Self::Equal,
            Token::Byte(b'<') => Self::Less,
            Token::LessEqual => Self::LessEqual,
            Token::Byte(b'>') => Self::Greater,
            Token::GreaterEqual => Self::GreaterEqual,
            Token::Word(Word::And) => Self::And,
            Token::Word(Word::Or) => Self::Or,
            _ => return None,
        })
    }

    /// How tightly the operator binds on its left and on its right (`priority`): `^` and `..` bind to the right.
    pub(super) const fn priority(self) -> (usize, usize) {
        match self {
            Self::Add | Self::Subtract => (6, 6),
            Self::Multiply | Self::Divide => (7, 7),
            Self::Power => (10, 9),
            Self::Concatenate => (5, 4),
            Self::And => (2, 2),
            Self::Or => (1, 1),
            _ => (3, 3),
        }
    }
}

impl Unary {
    /// The operator a token is, if it is one (`getunopr`).
    pub(super) fn of(token: &Token) -> Option<Self> {
        match token {
            Token::Word(Word::Not) => Some(Self::Not),
            Token::Byte(b'-') => Some(Self::Minus),
            _ => None,
        }
    }
}

impl Parser<'_> {
    /// `not`: a constant's answer known, a comparison turned round, or a `NOT`, the jump lists swapped and giving no
    /// value (`codenot`, 5.0.3's).
    fn code_not(&mut self, expression: &mut Expression) -> Compiled<()> {
        self.discharge_variables(expression)?;
        match expression.kind {
            Kind::Nil | Kind::False => expression.kind = Kind::True,
            Kind::Constant | Kind::True => expression.kind = Kind::False,
            Kind::Jump => self.invert_jump(expression),
            Kind::Relocatable | Kind::NonRelocatable => {
                self.discharge_to_any_register(expression)?;
                self.free_expression(expression);
                expression.info = self.code_abc(Opcode::Not, 0, expression.info, 0)?;
                expression.kind = Kind::Relocatable;
            }
            _ => unreachable!("an operand is a value"),
        }
        std::mem::swap(&mut expression.when_true, &mut expression.when_false);
        self.remove_values(expression.when_false);
        self.remove_values(expression.when_true);
        Ok(())
    }

    /// `table[key]` (`luaK_indexed`).
    pub(super) fn indexed(&mut self, table: &mut Expression, key: &mut Expression) -> Compiled<()> {
        table.aux = self.register_or_constant(key)?;
        table.kind = Kind::Indexed;
        Ok(())
    }

    /// A unary operator applied; minus on a number constant makes the negated constant (`luaK_prefix`).
    pub(super) fn prefix(&mut self, operator: Unary, expression: &mut Expression) -> Compiled<()> {
        if operator == Unary::Not {
            return self.code_not(expression);
        }
        self.make_value(expression)?;
        if expression.kind == Kind::Constant
            && let Constant::Number(number) = self.function_ref().proto.constants[expression.info]
        {
            expression.info = self.number_constant(-number)?;
        } else {
            self.put_in_any_register(expression)?;
            self.free_expression(expression);
            expression.info = self.code_abc(Opcode::Negate, 0, expression.info, 0)?;
            expression.kind = Kind::Relocatable;
        }
        Ok(())
    }

    /// A binary operator's left operand made ready before its right is read (`luaK_infix`).
    pub(super) fn infix(&mut self, operator: Binary, left: &mut Expression) -> Compiled<()> {
        match operator {
            Binary::And => {
                self.go_if_true(left)?;
                self.patch_to_here(left.when_true.take())?;
            }
            Binary::Or => {
                self.go_if_false(left)?;
                self.patch_to_here(left.when_false.take())?;
            }
            Binary::Concatenate => self.put_in_next_register(left)?,
            _ => {
                self.register_or_constant(left)?;
            }
        }
        Ok(())
    }

    /// An arithmetic operator's instruction, or a comparison and its jump, `>` and `>=` written as `<` and `<=`
    /// with their operands swapped (`codebinop`).
    fn code_binary(
        &mut self,
        result: &mut Expression,
        operator: Binary,
        mut left: usize,
        mut right: usize,
    ) -> Compiled<()> {
        let arithmetic = match operator {
            Binary::Add => Some(Opcode::Add),
            Binary::Subtract => Some(Opcode::Subtract),
            Binary::Multiply => Some(Opcode::Multiply),
            Binary::Divide => Some(Opcode::Divide),
            Binary::Power => Some(Opcode::Power),
            _ => None,
        };
        if let Some(opcode) = arithmetic {
            result.info = self.code_abc(opcode, 0, left, right)?;
            result.kind = Kind::Relocatable;
            return Ok(());
        }
        let opcode = match operator {
            Binary::NotEqual | Binary::Equal => Opcode::Equal,
            Binary::Less | Binary::Greater => Opcode::LessThan,
            _ => Opcode::LessEqual,
        };
        if operator >= Binary::Greater {
            std::mem::swap(&mut left, &mut right);
        }
        let condition = usize::from(operator != Binary::NotEqual);
        result.info = self.conditional_jump(opcode, condition, left, right)?.expect("a jump was written");
        result.kind = Kind::Jump;
        Ok(())
    }

    /// A binary operator applied to both operands (`luaK_posfix`); `..` joins a chain of them into one instruction.
    pub(super) fn postfix(&mut self, operator: Binary, left: &mut Expression, right: &mut Expression) -> Compiled<()> {
        match operator {
            Binary::And => {
                self.discharge_variables(right)?;
                left.when_false = self.concatenate(left.when_false, right.when_false)?;
                (left.kind, left.info, left.aux, left.when_true) = (right.kind, right.info, right.aux, right.when_true);
            }
            Binary::Or => {
                self.discharge_variables(right)?;
                left.when_true = self.concatenate(left.when_true, right.when_true)?;
                (left.kind, left.info, left.aux, left.when_false) =
                    (right.kind, right.info, right.aux, right.when_false);
            }
            Binary::Concatenate => {
                self.make_value(right)?;
                let joined = right.kind == Kind::Relocatable
                    && self.function_ref().proto.code[right.info].opcode() == Some(Opcode::Concatenate);
                if joined {
                    self.free_expression(left);
                    self.function().proto.code[right.info].set_b(left.info);
                    (left.kind, left.info) = (right.kind, right.info);
                } else {
                    self.put_in_next_register(right)?;
                    self.free_expression(right);
                    self.free_expression(left);
                    left.info = self.code_abc(Opcode::Concatenate, 0, left.info, right.info)?;
                    left.kind = Kind::Relocatable;
                }
            }
            _ => {
                let left_place = self.register_or_constant(left)?;
                let right_place = self.register_or_constant(right)?;
                self.free_expression(right);
                self.free_expression(left);
                self.code_binary(left, operator, left_place, right_place)?;
            }
        }
        Ok(())
    }
}
