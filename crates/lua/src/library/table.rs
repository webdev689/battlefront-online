//! 5.0's table library (`ltablib.c`): lists by the length `table.getn` takes, raw, and sorted by 5.0's own
//! quicksort, so equal values and odd orders come out as they did. Places are C's `int`, wrapping where 5.0 built by
//! MSVC wraps. Each element a native loops over counts a step of the run, so a length set far past a list's end
//! runs into the limit rather than holding the machine.

use super::auxiliary::MAX_NATIVE_STACK;
use crate::call::is_true;
use crate::error::LuaError;
use crate::function::{NativeFunction, Outcome};
use crate::machine::Machine;
use crate::value::{FunctionId, TableId, Value};

impl Machine {
    /// Gives Lua the table `table`, its functions in 5.0's order (`luaopen_table`).
    pub fn open_table(&mut self) {
        let library = self.heap.new_table();
        let natives: [(&'static str, NativeFunction); 8] = [
            ("concat", concat),
            ("foreach", for_each),
            ("foreachi", for_each_index),
            ("getn", length),
            ("setn", set_length),
            ("sort", sort),
            ("insert", insert),
            ("remove", remove),
        ];
        for (name, function) in natives {
            let native = self.register_native(name, function);
            let value = self.native_function(native, Vec::new());
            let key = self.string(name);
            let _ = self.heap.table_mut(library).set(key, value);
        }
        self.set_global("table", Value::Table(library));
    }

    /// A list's value at a place, raw (`lua_rawgeti`).
    fn element(&self, table: TableId, index: i32) -> Value {
        self.heap.table(table).get(Value::Number(f64::from(index)))
    }

    fn set_element(&mut self, table: TableId, index: i32, value: Value) -> Result<(), LuaError> {
        self.set_raw(table, Value::Number(f64::from(index)), value)
    }

    /// Whether `left` goes before `right` in a sort (`sort_comp`): the order function's answer, or `<`.
    fn sorts_before(&mut self, order: Option<Value>, left: Value, right: Value) -> Result<bool, LuaError> {
        self.count_step()?;
        match order {
            Some(order) => Ok(is_true(self.call(order, &[left, right])?.first().copied().unwrap_or(Value::Nil))),
            None => self.less_than(left, right),
        }
    }

    /// Sorts the places `low` to `up` (`auxsort`): the median of three, then partitions about it, the smaller
    /// part sorted inside and the larger in turn.
    fn sort_range(&mut self, table: TableId, order: Option<Value>, mut low: i32, mut up: i32) -> Result<(), LuaError> {
        while low < up {
            let (first, last) = (self.element(table, low), self.element(table, up));
            if self.sorts_before(order, last, first)? {
                self.swap(table, low, up, first, last)?;
            }
            if up.wrapping_sub(low) == 1 {
                break;
            }
            let middle = low.wrapping_add(up) / 2;
            let (at_middle, first) = (self.element(table, middle), self.element(table, low));
            if self.sorts_before(order, at_middle, first)? {
                self.swap(table, middle, low, at_middle, first)?;
            } else {
                let last = self.element(table, up);
                if self.sorts_before(order, last, at_middle)? {
                    self.swap(table, middle, up, at_middle, last)?;
                }
            }
            if up.wrapping_sub(low) == 2 {
                break;
            }
            let before_up = up.wrapping_sub(1);
            let (pivot, before_last) = (self.element(table, middle), self.element(table, before_up));
            self.swap(table, middle, before_up, pivot, before_last)?;
            let (mut rising, mut falling) = (low, before_up);
            loop {
                let at_rising = loop {
                    rising = rising.wrapping_add(1);
                    let value = self.element(table, rising);
                    if !self.sorts_before(order, value, pivot)? {
                        break value;
                    }
                    if rising > up {
                        return Err(self.library_error("invalid order function for sorting"));
                    }
                };
                let at_falling = loop {
                    falling = falling.wrapping_sub(1);
                    let value = self.element(table, falling);
                    if !self.sorts_before(order, pivot, value)? {
                        break value;
                    }
                    if falling < low {
                        return Err(self.library_error("invalid order function for sorting"));
                    }
                };
                if falling < rising {
                    break;
                }
                self.swap(table, rising, falling, at_rising, at_falling)?;
            }
            let (before_last, at_rising) = (self.element(table, before_up), self.element(table, rising));
            self.swap(table, before_up, rising, before_last, at_rising)?;
            let (below, above) = (rising.wrapping_sub(1), rising.wrapping_add(1));
            if rising.wrapping_sub(low) < up.wrapping_sub(rising) {
                self.sort_range(table, order, low, below)?;
                low = above;
            } else {
                self.sort_range(table, order, above, up)?;
                up = below;
            }
        }
        Ok(())
    }

    /// Puts the value read at `second` in `first`'s place and the one read at `first` in `second`'s (`set2`).
    fn swap(
        &mut self,
        table: TableId,
        first: i32,
        second: i32,
        at_first: Value,
        at_second: Value,
    ) -> Result<(), LuaError> {
        self.set_element(table, first, at_second)?;
        self.set_element(table, second, at_first)
    }
}

/// The table argument and its length as `table.getn` takes it (`aux_getn`).
fn list(machine: &mut Machine, function: FunctionId, arguments: &[Value]) -> Result<(TableId, i32), LuaError> {
    let table = machine.check_table(function, arguments, 1)?;
    Ok((table, machine.list_length(table)))
}

/// `table.getn(t)` (`luaB_getn`).
fn length(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let (_, length) = list(machine, function, &arguments)?;
    Ok(Outcome::Return(vec![Value::Number(f64::from(length))]))
}

/// `table.setn(t, n)` (`luaB_setn`): in the field `n` if the table has a number there, else apart.
fn set_length(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let table = machine.check_table(function, &arguments, 1)?;
    let length = machine.check_integer(function, &arguments, 2)?;
    machine.set_list_length(table, length)?;
    Ok(Outcome::Return(Vec::new()))
}

/// `table.insert(t, [pos,] v)` (`luaB_tinsert`): at the end, or at a place, those after it moved up; a place past
/// the end makes it the end.
fn insert(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let (table, length) = list(machine, function, &arguments)?;
    let mut end = length.wrapping_add(1);
    let (place, value) = if arguments.len() == 2 {
        (end, arguments[1])
    } else {
        let place = machine.check_integer(function, &arguments, 2)?;
        end = end.max(place);
        (place, arguments.get(2).copied().unwrap_or(Value::Nil))
    };
    machine.set_list_length(table, end)?;
    loop {
        end = end.wrapping_sub(1);
        if end < place {
            break;
        }
        machine.count_step()?;
        let moved = machine.element(table, end);
        machine.set_element(table, end.wrapping_add(1), moved)?;
    }
    machine.set_element(table, place, value)?;
    Ok(Outcome::Return(Vec::new()))
}

/// `table.remove(t, [pos])` (`luaB_tremove`): the value at a place, the last by default, those after it moved down;
/// nothing from an empty list.
fn remove(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let (table, length) = list(machine, function, &arguments)?;
    let place = machine.optional_integer(function, &arguments, 2, length)?;
    if length <= 0 {
        return Ok(Outcome::Return(Vec::new()));
    }
    machine.set_list_length(table, length - 1)?;
    let removed = machine.element(table, place);
    for place in place..length {
        machine.count_step()?;
        let moved = machine.element(table, place + 1);
        machine.set_element(table, place, moved)?;
    }
    machine.set_element(table, length, Value::Nil)?;
    Ok(Outcome::Return(vec![removed]))
}

/// `table.concat(t, [sep, [i, [j]]])` (`str_concat`): the strings and numbers from `i` to `j`, the list's length
/// where `j` is 0, with the separator between.
fn concat(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let separator = machine.optional_string(function, &arguments, 2, b"")?;
    let mut index = machine.optional_integer(function, &arguments, 3, 1)?;
    let mut last = machine.optional_integer(function, &arguments, 4, 0)?;
    let table = machine.check_table(function, &arguments, 1)?;
    if last == 0 {
        last = machine.list_length(table);
    }
    let mut joined = Vec::new();
    while index <= last {
        machine.count_step()?;
        let value = machine.element(table, index);
        let Some(Value::String(text)) = machine.coerce_to_string(value) else {
            return Err(machine.argument_error(function, 1, "table contains non-strings"));
        };
        joined.extend_from_slice(machine.heap.bytes(text));
        if index != last {
            joined.extend_from_slice(&separator);
        }
        machine.room_for(joined.len())?;
        index = index.wrapping_add(1);
    }
    Ok(Outcome::Return(vec![machine.string(joined)]))
}

/// `table.foreach(t, f)` (`luaB_foreach`): `f(k, v)` for each key in `next`'s order, until one gives other than nil.
fn for_each(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let table = machine.check_table(function, &arguments, 1)?;
    let called = machine.check_function(function, &arguments, 2)?;
    let mut key = Value::Nil;
    loop {
        let (next_key, value) = match machine.heap.table(table).next(key) {
            Ok(Some(entry)) => entry,
            Ok(None) => return Ok(Outcome::Return(Vec::new())),
            Err(error) => return Err(machine.table_error(error)),
        };
        machine.count_step()?;
        let given = machine.call(called, &[next_key, value])?.first().copied().unwrap_or(Value::Nil);
        if !given.is_nil() {
            return Ok(Outcome::Return(vec![given]));
        }
        key = next_key;
    }
}

/// `table.foreachi(t, f)` (`luaB_foreachi`): `f(i, t[i])` from 1 to the list's length, until one gives other than
/// nil.
fn for_each_index(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let (table, length) = list(machine, function, &arguments)?;
    let called = machine.check_function(function, &arguments, 2)?;
    for index in 1..=length {
        machine.count_step()?;
        let value = machine.element(table, index);
        let given =
            machine.call(called, &[Value::Number(f64::from(index)), value])?.first().copied().unwrap_or(Value::Nil);
        if !given.is_nil() {
            return Ok(Outcome::Return(vec![given]));
        }
    }
    Ok(Outcome::Return(Vec::new()))
}

/// `table.sort(t, [order])` (`luaB_sort`): sorted in place by `order`, or by `<`.
fn sort(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let (table, length) = list(machine, function, &arguments)?;
    if arguments.len() + 40 > MAX_NATIVE_STACK {
        return Err(machine.library_error("stack overflow ()"));
    }
    let order = match arguments.get(1) {
        None | Some(Value::Nil) => None,
        Some(_) => Some(machine.check_function(function, &arguments, 2)?),
    };
    machine.sort_range(table, order, 1, length)?;
    Ok(Outcome::Return(Vec::new()))
}
