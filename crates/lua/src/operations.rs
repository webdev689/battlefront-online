use crate::error::{LuaError, order_message};
use crate::machine::Machine;
use crate::meta::{Event, Reach};
use crate::number::{number_to_string, string_to_number};
use crate::opcodes::Opcode;
use crate::value::{TableId, Value};

/// An operand of an instruction: its value, and its register when it is one, to name it in an error.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Operand {
    pub value: Value,
    pub register: Option<usize>,
}

/// A comparison's answer, or a metamethod to ask, its answer turned over when `negate`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Compared {
    Answer(bool),
    Ask { metamethod: Value, left: Value, right: Value, negate: bool },
}

impl Machine {
    /// A value as a number, a string read as one (`luaV_tonumber`).
    pub(crate) fn to_number(&self, value: Value) -> Option<f64> {
        match value {
            Value::Number(number) => Some(number),
            Value::String(string) => string_to_number(self.heap.bytes(string)),
            _ => None,
        }
    }

    /// A string or number as a string, a number written as 5.0 writes it (`luaV_tostring`).
    pub(crate) fn coerce_to_string(&mut self, value: Value) -> Option<Value> {
        match value {
            Value::String(_) => Some(value),
            Value::Number(number) => Some(self.heap.string(number_to_string(number).as_bytes())),
            _ => None,
        }
    }

    /// An arithmetic operation, as 5.0 does it (`Arith`): on numbers, or strings read as numbers; `^` by the global
    /// `__pow`, as 5.0 has it; else by the operands' metamethod.
    pub(crate) fn arithmetic(&mut self, opcode: Opcode, left: Operand, right: Operand) -> Result<Reach, LuaError> {
        if let (Some(x), Some(y)) = (self.to_number(left.value), self.to_number(right.value)) {
            let result = match opcode {
                Opcode::Add => x + y,
                Opcode::Subtract => x - y,
                Opcode::Multiply => x * y,
                Opcode::Divide => x / y,
                _ => {
                    let name = self.heap.string(b"__pow");
                    let power = self.heap.table(self.globals()).get(name);
                    if !matches!(power, Value::Function(_)) {
                        return Err(self.runtime_error("`__pow' (`^' operator) is not a function"));
                    }
                    return Ok(Reach::Call(power, [Value::Number(x), Value::Number(y), Value::Nil]));
                }
            };
            return Ok(Reach::Value(Value::Number(result)));
        }
        let event = match opcode {
            Opcode::Add => Event::Add,
            Opcode::Subtract => Event::Subtract,
            Opcode::Multiply => Event::Multiply,
            Opcode::Divide => Event::Divide,
            _ => Event::Power,
        };
        self.binary_metamethod(left, right, event)
    }

    /// `-x` (`OP_UNM`): of a number, or a string read as one; else by its `__unm`, given the value and nil.
    pub(crate) fn negate(&mut self, operand: Operand) -> Result<Reach, LuaError> {
        match self.to_number(operand.value) {
            Some(number) => Ok(Reach::Value(Value::Number(-number))),
            None => self.binary_metamethod(operand, Operand { value: Value::Nil, register: None }, Event::Negate),
        }
    }

    /// The first operand's metamethod for an event, else the second's, to call with both (`call_binTM`); an error in
    /// 5.0's words when neither has a function for it (`luaG_aritherror`).
    fn binary_metamethod(&mut self, left: Operand, right: Operand, event: Event) -> Result<Reach, LuaError> {
        let mut metamethod = self.metamethod(left.value, event);
        if metamethod.is_nil() {
            metamethod = self.metamethod(right.value, event);
        }
        if matches!(metamethod, Value::Function(_)) {
            return Ok(Reach::Call(metamethod, [left.value, right.value, Value::Nil]));
        }
        let wrong = if self.to_number(left.value).is_none() { left } else { right };
        Err(self.type_error(wrong.value, wrong.register, "perform arithmetic on"))
    }

    /// `left == right` (`equalobj`, `luaV_equalval`): values of one type, tables and userdata by their `__eq` when
    /// both have the same one.
    pub(crate) fn equal(&self, left: Value, right: Value) -> Compared {
        match (left, right) {
            (Value::Table(x), Value::Table(y)) if x != y => self.equal_by_metamethod(left, right),
            (Value::Userdata(x), Value::Userdata(y)) if x != y => self.equal_by_metamethod(left, right),
            _ => Compared::Answer(left == right),
        }
    }

    fn equal_by_metamethod(&self, left: Value, right: Value) -> Compared {
        let (first, second) = (self.metatable_of(left), self.metatable_of(right));
        match self.same_metamethod(first, second, Event::Equal) {
            Some(metamethod) => Compared::Ask { metamethod, left, right, negate: false },
            None => Compared::Answer(false),
        }
    }

    /// The metamethod two metatables share for an event (`get_compTM`).
    fn same_metamethod(&self, first: Option<TableId>, second: Option<TableId>, event: Event) -> Option<Value> {
        let found = self.event_in(first, event)?;
        if first == second {
            return Some(found);
        }
        (self.event_in(second, event)? == found).then_some(found)
    }

    /// `left < right` (`luaV_lessthan`), or `left <= right` (`luaV_lessequal`), which asks `__le` and else turns
    /// over `__lt` with the operands swapped: numbers, strings by their bytes, or a metamethod both operands share.
    pub(crate) fn less(&mut self, left: Value, right: Value, or_equal: bool) -> Result<Compared, LuaError> {
        match (left, right) {
            (Value::Number(x), Value::Number(y)) => return Ok(Compared::Answer(if or_equal { x <= y } else { x < y })),
            (Value::String(x), Value::String(y)) => {
                let (x, y) = (self.heap.bytes(x), self.heap.bytes(y));
                return Ok(Compared::Answer(if or_equal { x <= y } else { x < y }));
            }
            _ if std::mem::discriminant(&left) != std::mem::discriminant(&right) => {}
            _ if or_equal => {
                if let Some(metamethod) = self.order_metamethod(left, right, Event::LessEqual) {
                    return Ok(Compared::Ask { metamethod, left, right, negate: false });
                }
                if let Some(metamethod) = self.order_metamethod(right, left, Event::LessThan) {
                    return Ok(Compared::Ask { metamethod, left: right, right: left, negate: true });
                }
            }
            _ => {
                if let Some(metamethod) = self.order_metamethod(left, right, Event::LessThan) {
                    return Ok(Compared::Ask { metamethod, left, right, negate: false });
                }
            }
        }
        Err(self.runtime_error(&order_message(left, right)))
    }

    /// The metamethod both operands have for an ordering event, the same one (`call_orderTM`).
    fn order_metamethod(&self, left: Value, right: Value, event: Event) -> Option<Value> {
        let found = self.metamethod(left, event);
        (!found.is_nil() && found == self.metamethod(right, event)).then_some(found)
    }

    /// Concatenates `total` values in the running frame's registers ending at `last`, from the right, as 5.0 does (`luaV_concat`): runs of
    /// strings and numbers joined at once, other pairs by `__concat`. Gives the values still to join and a metamethod
    /// to call, whose result goes in the place before the last, or none when done.
    pub(crate) fn concatenate(
        &mut self,
        mut total: usize,
        mut last: usize,
    ) -> Result<Option<(usize, usize, Reach)>, LuaError> {
        while total > 1 {
            let (first, second) = (last - 1, last);
            // As 5.0, the second is not made a string when the first cannot be.
            if self.string_in_place(first).is_none() || self.string_in_place(second).is_none() {
                let (left, right) = (self.slot(first), self.slot(second));
                let mut metamethod = self.metamethod(left, Event::Concatenate);
                if metamethod.is_nil() {
                    metamethod = self.metamethod(right, Event::Concatenate);
                }
                if !matches!(metamethod, Value::Function(_)) {
                    let wrong = if matches!(left, Value::String(_)) { second } else { first };
                    return Err(self.type_error(self.slot(wrong), Some(wrong), "concatenate"));
                }
                return Ok(Some((total - 1, last - 1, Reach::Call(metamethod, [left, right, Value::Nil]))));
            }
            let mut count = 2;
            if let Value::String(right) = self.slot(second)
                && !self.heap.bytes(right).is_empty()
            {
                while count < total && self.string_in_place(last - count).is_some() {
                    count += 1;
                }
                let length = (last + 1 - count..=last).map(|register| self.string_length(register)).sum();
                self.room_for(length)?;
                let mut bytes = Vec::with_capacity(length);
                for register in last + 1 - count..=last {
                    if let Value::String(string) = self.slot(register) {
                        bytes.extend_from_slice(self.heap.bytes(string));
                    }
                }
                let string = self.heap.string(&bytes);
                self.set_slot(last + 1 - count, string);
            }
            total -= count - 1;
            last -= count - 1;
        }
        Ok(None)
    }

    /// The length of a string in a register of the running frame, 0 for any other value.
    fn string_length(&self, register: usize) -> usize {
        match self.slot(register) {
            Value::String(string) => self.heap.bytes(string).len(),
            _ => 0,
        }
    }

    /// Turns a number in a register of the running frame into a string, as 5.0's concatenation does; none when the
    /// value is neither.
    fn string_in_place(&mut self, register: usize) -> Option<Value> {
        let string = self.coerce_to_string(self.slot(register))?;
        self.set_slot(register, string);
        Some(string)
    }
}
