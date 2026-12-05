//! 5.0's string library (`lstrlib.c`), but for `string.format` (`format.rs`) and its patterns (`pattern.rs`).
//! Places are C's `long`, 32 bits as on the game's Windows; letters are C's in its own locale.

use std::sync::Arc;

use super::auxiliary::c_int;
use super::pattern::{Failure, Matcher, Piece};
use crate::dump::write_chunk;
use crate::error::LuaError;
use crate::function::{Function, NativeFunction, Outcome};
use crate::machine::Machine;
use crate::value::{FunctionId, Value};

/// The bytes that make a pattern more than plain text (`SPECIALS`).
const SPECIALS: &[u8] = b"^$*+?.([%-";

impl Machine {
    /// Gives Lua the table `string`, its functions in 5.0's order (`luaopen_string`).
    pub fn open_string(&mut self) {
        let library = self.heap.new_table();
        let found = self.register_native("string gfind step", gfind_step);
        let natives: [(&'static str, NativeFunction); 12] = [
            ("len", length),
            ("sub", substring),
            ("lower", lower),
            ("upper", upper),
            ("char", characters),
            ("rep", repeat),
            ("byte", byte),
            ("format", super::format::format),
            ("dump", dump),
            ("find", find),
            ("gfind", gfind),
            ("gsub", substitute),
        ];
        for (name, function) in natives {
            let native = self.register_native(name, function);
            let upvalues = if name == "gfind" { vec![self.native_function(found, Vec::new())] } else { Vec::new() };
            let value = self.native_function(native, upvalues);
            let key = self.string(name);
            let _ = self.heap.table_mut(library).set(key, value);
        }
        self.set_global("string", Value::Table(library));
    }

    /// The machine's answer to a matcher's: 5.0's error where it refused the pattern, after its steps are counted.
    fn matched<T>(&mut self, steps: u64, answer: Result<T, Failure>) -> Result<T, LuaError> {
        self.count_steps(steps)?;
        match answer {
            Ok(answer) => Ok(answer),
            Err(Failure::Refused(message)) => Err(self.library_error(message)),
            Err(Failure::OutOfSteps) => {
                self.count_steps(u64::MAX)?;
                Err(self.library_error("out of steps"))
            }
        }
    }

    /// The values of captures, as Lua is given them.
    fn pieces(&mut self, pieces: Vec<Piece>) -> Result<Vec<Value>, LuaError> {
        let value = |machine: &mut Self, piece| match piece {
            Piece::Bytes(bytes) => machine.string_within(bytes),
            Piece::Place(place) => Ok(Value::Number(place as f64)),
        };
        pieces.into_iter().map(|piece| value(self, piece)).collect()
    }
}

/// A place in a string, from its end where negative (`posrelat`).
fn relative(place: i32, length: usize) -> i64 {
    if place >= 0 { i64::from(place) } else { length as i64 + i64::from(place) + 1 }
}

/// `string.len(s)` (`str_len`).
fn length(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let text = machine.check_string(function, &arguments, 1)?;
    Ok(Outcome::Return(vec![Value::Number(machine.heap.bytes(text).len() as f64)]))
}

/// `string.sub(s, i, [j])` (`str_sub`): the bytes from `i` to `j`, each from the end where negative.
fn substring(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let text = machine.check_string(function, &arguments, 1)?;
    let length = machine.heap.bytes(text).len();
    let start = relative(machine.check_integer(function, &arguments, 2)?, length).max(1);
    let end = relative(machine.optional_integer(function, &arguments, 3, -1)?, length).min(length as i64);
    let bytes =
        if start <= end { machine.heap.bytes(text)[start as usize - 1..end as usize].to_vec() } else { Vec::new() };
    Ok(Outcome::Return(vec![machine.string_within(bytes)?]))
}

/// `string.lower(s)` (`str_lower`).
fn lower(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let text = machine.check_string(function, &arguments, 1)?;
    let lowered = machine.heap.bytes(text).to_ascii_lowercase();
    Ok(Outcome::Return(vec![machine.buffered_string(lowered)?]))
}

/// `string.upper(s)` (`str_upper`).
fn upper(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let text = machine.check_string(function, &arguments, 1)?;
    let raised = machine.heap.bytes(text).to_ascii_uppercase();
    Ok(Outcome::Return(vec![machine.buffered_string(raised)?]))
}

/// `string.char(...)` (`str_char`): a byte for each number.
fn characters(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let mut bytes = Vec::with_capacity(arguments.len());
    for number in 1..=arguments.len() {
        let code = machine.check_integer(function, &arguments, number)?;
        let Ok(byte) = u8::try_from(code) else {
            return Err(machine.argument_error(function, number, "invalid value"));
        };
        bytes.push(byte);
    }
    Ok(Outcome::Return(vec![machine.buffered_string(bytes)?]))
}

/// `string.rep(s, n)` (`str_rep`), each copy a step of the run, and none made where the whole would pass the limit
/// on memory.
fn repeat(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let text = machine.check_string(function, &arguments, 1)?;
    let count = machine.check_integer(function, &arguments, 2)?;
    let length = machine.heap.bytes(text).len();
    machine.room_for(length.saturating_mul(usize::try_from(count).unwrap_or(0)))?;
    let mut repeated = Vec::new();
    for _ in 0..count {
        machine.count_step()?;
        repeated.extend_from_slice(machine.heap.bytes(text));
    }
    Ok(Outcome::Return(vec![machine.string(repeated)]))
}

/// `string.byte(s, [i])` (`str_byte`): the byte at `i`, nothing past either end.
fn byte(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let text = machine.check_string(function, &arguments, 1)?;
    let length = machine.heap.bytes(text).len();
    let place = relative(machine.optional_integer(function, &arguments, 2, 1)?, length);
    let bytes = machine.heap.bytes(text);
    let found = usize::try_from(place - 1).ok().and_then(|place| bytes.get(place));
    Ok(Outcome::Return(found.map(|&byte| vec![Value::Number(f64::from(byte))]).unwrap_or_default()))
}

/// `string.dump(f)` (`str_dump`): a Lua function's chunk as 5.0 writes it on the game's machine, each byte a step of
/// the run. As in 5.0, the function dumped is the last argument, though the first is the one checked, and one with
/// upvalues is refused.
fn dump(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    machine.check_function(function, &arguments, 1)?;
    let proto = match arguments.last() {
        Some(&Value::Function(dumped)) => match machine.heap.function(dumped) {
            Function::Lua(closure) if closure.upvalues.is_empty() => Some(Arc::clone(&closure.code.proto)),
            _ => None,
        },
        _ => None,
    };
    let Some(proto) = proto else { return Err(machine.library_error("unable to dump given function")) };
    let chunk = write_chunk(&proto);
    machine.count_steps(chunk.len() as u64)?;
    Ok(Outcome::Return(vec![machine.buffered_string(chunk)?]))
}

/// Where `needle` first is in `haystack` from `from` (`lmemfind`), each place tried a step.
fn plain_search(haystack: &[u8], needle: &[u8], from: usize, steps: &mut u64) -> Option<usize> {
    if needle.is_empty() {
        return Some(from);
    }
    let last = haystack.len().checked_sub(needle.len())?;
    (from..=last).find(|&start| {
        *steps += 1;
        haystack[start..].starts_with(needle)
    })
}

/// `string.find(s, pattern, [init, [plain]])` (`str_find`): where the pattern first matches from `init`, and its
/// captures, or nil. A pattern with none of the special bytes before its first zero byte is searched for as it is.
fn find(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let text = machine.check_string(function, &arguments, 1)?;
    let pattern = machine.check_string(function, &arguments, 2)?;
    let length = machine.heap.bytes(text).len();
    let init = (relative(machine.optional_integer(function, &arguments, 3, 1)?, length) - 1).clamp(0, length as i64);
    let init = init as usize;
    let plain = arguments.get(3).is_some_and(|&value| crate::call::is_true(value));
    let (subject, wanted) = (machine.heap.bytes(text), machine.heap.bytes(pattern));
    if plain || !wanted.iter().take_while(|&&byte| byte != 0).any(|byte| SPECIALS.contains(byte)) {
        let mut steps = 0;
        let found = plain_search(subject, wanted, init, &mut steps);
        let end = wanted.len();
        machine.count_steps(steps)?;
        let found = found.map(|start| vec![Value::Number((start + 1) as f64), Value::Number((start + end) as f64)]);
        return Ok(Outcome::Return(found.unwrap_or_else(|| vec![Value::Nil])));
    }
    let anchored = wanted.first() == Some(&b'^');
    let mut matcher = Matcher::new(subject, wanted, machine.steps_left());
    let mut start = init;
    let answer = loop {
        match matcher.match_from(start, usize::from(anchored)) {
            Ok(Some(end)) => break matcher.captured(None).map(|pieces| Some((start, end, pieces))),
            Ok(None) if start < subject.len() && !anchored => start += 1,
            Ok(None) => break Ok(None),
            Err(failure) => break Err(failure),
        }
    };
    let steps = matcher.steps;
    let Some((start, end, pieces)) = machine.matched(steps, answer)? else {
        return Ok(Outcome::Return(vec![Value::Nil]));
    };
    let places = [Value::Number((start + 1) as f64), Value::Number(end as f64)];
    Ok(Outcome::Return(places.into_iter().chain(machine.pieces(pieces)?).collect()))
}

/// `string.gfind(s, pattern)` (`gfind`): a function giving each match in turn, its captures or the whole match.
fn gfind(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let text = machine.check_string(function, &arguments, 1)?;
    let pattern = machine.check_string(function, &arguments, 2)?;
    let Function::Native(native) = machine.heap.function(function) else {
        return Err(machine.library_error("string.gfind is a native"));
    };
    let Some(step) = native.upvalues.first().and_then(|&step| machine.native_of(step)) else {
        return Err(machine.library_error("string.gfind is a native"));
    };
    let upvalues = vec![Value::String(text), Value::String(pattern), Value::Number(0.0)];
    Ok(Outcome::Return(vec![machine.native_function(step, upvalues)]))
}

/// A function `string.gfind` made (`gfind_aux`): the next match from where the last ended, a step on past an empty
/// one.
fn gfind_step(machine: &mut Machine, function: FunctionId, _: Vec<Value>) -> Result<Outcome, LuaError> {
    let Function::Native(native) = machine.heap.function(function) else {
        return Err(machine.library_error("a gfind step is a native"));
    };
    let [Value::String(text), Value::String(pattern), Value::Number(from)] = native.upvalues[..] else {
        return Err(machine.library_error("a gfind step is a native"));
    };
    let (subject, wanted) = (machine.heap.bytes(text), machine.heap.bytes(pattern));
    let mut matcher = Matcher::new(subject, wanted, machine.steps_left());
    let answer = (from as usize..=subject.len()).find_map(|start| match matcher.match_from(start, 0) {
        Ok(Some(end)) => Some(matcher.captured(Some((start, end))).map(|pieces| Some((start, end, pieces)))),
        Ok(None) => None,
        Err(failure) => Some(Err(failure)),
    });
    let steps = matcher.steps;
    let Some((start, end, pieces)) = machine.matched(steps, answer.unwrap_or(Ok(None)))? else {
        return Ok(Outcome::Return(Vec::new()));
    };
    let next = if end == start { end + 1 } else { end };
    if let Function::Native(native) = machine.heap.function_mut(function) {
        native.upvalues[2] = Value::Number(next as f64);
    }
    Ok(Outcome::Return(machine.pieces(pieces)?))
}

/// `string.gsub(s, pattern, replacement, [n])` (`str_gsub`): the string with each match, up to `n`, replaced by
/// the replacement, `%1` to `%9` in it its captures, or by what a function gives for them; and the count.
fn substitute(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let text = machine.check_string(function, &arguments, 1)?;
    let pattern = machine.check_string(function, &arguments, 2)?;
    let length = machine.heap.bytes(text).len();
    let most = machine.optional_integer(function, &arguments, 4, c_int(length as f64 + 1.0))?;
    let replacement = match arguments.get(2).copied() {
        Some(value @ Value::Function(_)) => value,
        Some(value) => match machine.coerce_to_string(value) {
            Some(string) => string,
            None => return Err(machine.argument_error(function, 3, "string or function expected")),
        },
        None => return Err(machine.argument_error(function, 3, "string or function expected")),
    };
    let anchored = machine.heap.bytes(pattern).first() == Some(&b'^');
    let (mut result, mut count, mut place) = (Vec::new(), 0, 0);
    while count < most {
        machine.count_step()?;
        let (subject, wanted) = (machine.heap.bytes(text), machine.heap.bytes(pattern));
        let mut matcher = Matcher::new(subject, wanted, machine.steps_left());
        let answer = matcher.match_from(place, usize::from(anchored));
        let replaced = match answer {
            Ok(Some(end)) => Some((end, replaced_by(&matcher, place, end, replacement, machine))),
            Ok(None) => None,
            Err(failure) => Some((place, Err(failure))),
        };
        let steps = matcher.steps;
        let end = match replaced {
            Some((end, replacing)) => {
                let replacing = machine.matched(steps, replacing)?;
                count += 1;
                result.extend(machine.replace(replacement, replacing)?);
                machine.room_for(result.len())?;
                Some(end)
            }
            None => {
                machine.count_steps(steps)?;
                None
            }
        };
        match end {
            Some(end) if end > place => place = end,
            _ if place < length => {
                result.push(machine.heap.bytes(text)[place]);
                place += 1;
            }
            _ => break,
        }
        if anchored {
            break;
        }
    }
    result.extend_from_slice(&machine.heap.bytes(text)[place..]);
    Ok(Outcome::Return(vec![machine.string(result), Value::Number(f64::from(count))]))
}

/// What a match is to be replaced by, before any function is called: the replacement's bytes with its captures
/// written in, or the captures to give the function.
enum Replacing {
    Bytes(Vec<u8>),
    Call(Vec<Piece>),
}

/// The first half of 5.0's `add_s`: a replacement string read, `%` before a digit naming a capture, before anything
/// else standing for that byte, and at the very end for a zero byte, as C reads the string's terminator.
fn replaced_by(
    matcher: &Matcher<'_>,
    start: usize,
    end: usize,
    replacement: Value,
    machine: &Machine,
) -> Result<Replacing, Failure> {
    let Value::String(string) = replacement else { return matcher.captured(Some((start, end))).map(Replacing::Call) };
    let bytes = machine.heap.bytes(string);
    let mut written = Vec::with_capacity(bytes.len());
    let mut place = 0;
    while place < bytes.len() {
        if bytes[place] != b'%' {
            written.push(bytes[place]);
        } else {
            place += 1;
            let next = bytes.get(place).copied().unwrap_or(0);
            if next.is_ascii_digit() {
                match matcher.capture(matcher.capture_index(next)?)? {
                    Piece::Bytes(captured) => written.extend(captured),
                    Piece::Place(at) => written.extend(crate::number_to_string(at as f64).bytes()),
                }
            } else {
                written.push(next);
            }
        }
        place += 1;
    }
    Ok(Replacing::Bytes(written))
}

impl Machine {
    /// The second half of 5.0's `add_s`: the bytes a match is replaced by, a function's string or number answer, or
    /// nothing where it gives another value.
    fn replace(&mut self, replacement: Value, replacing: Replacing) -> Result<Vec<u8>, LuaError> {
        match replacing {
            Replacing::Bytes(bytes) => Ok(bytes),
            Replacing::Call(pieces) => {
                let captures = self.pieces(pieces)?;
                let answer = self.call(replacement, &captures)?.first().copied().unwrap_or(Value::Nil);
                Ok(match self.coerce_to_string(answer) {
                    Some(Value::String(text)) => self.heap.bytes(text).to_vec(),
                    _ => Vec::new(),
                })
            }
        }
    }
}
