use crate::table::{Table, TableError};
use crate::value::Value;

/// A walk over a table as the reference's `pairs` makes it (`lua.js`, `pairsLua50`), as Lua 5.0 walks its array part
/// first: the whole numbers 1 to the table's [border](Table::border) when the walk began, those set, in order; then
/// the other keys in the table's order, passing over those whole numbers.
///
/// The walk is plain data, the state the reference keeps in its iterator's upvalues, so it can be saved mid-way.
/// When the border is 0 the reference gives the plain `next`, which walks the same keys.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pairs {
    count: usize,
    index: usize,
    past_array: bool,
    key: Value,
}

impl Pairs {
    #[must_use]
    pub fn new(table: &Table) -> Self {
        Self { count: table.border(), index: 0, past_array: false, key: Value::Nil }
    }

    /// The next key and value, none at the end. A walk asked again after its end begins its other keys anew, as the
    /// reference's does.
    pub fn step(&mut self, table: &Table) -> Result<Option<(Value, Value)>, TableError> {
        if !self.past_array {
            while self.index < self.count {
                self.index += 1;
                let index = Value::Number(self.index as f64);
                let value = table.get(index);
                if !value.is_nil() {
                    return Ok(Some((index, value)));
                }
            }
            self.past_array = true;
        }
        let mut key = self.key;
        loop {
            let Some((found, value)) = table.next(key)? else {
                self.key = Value::Nil;
                return Ok(None);
            };
            if !self.in_array(found) {
                self.key = found;
                return Ok(Some((found, value)));
            }
            key = found;
        }
    }

    fn in_array(&self, key: Value) -> bool {
        matches!(key, Value::Number(number) if number >= 1.0 && number <= self.count as f64 && number.floor() == number)
    }
}
