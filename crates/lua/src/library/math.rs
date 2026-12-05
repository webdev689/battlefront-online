//! 5.0's math library (`lmathlib.c`), its functions `libm`'s so that every machine gives the same bits, and
//! `math.random` drawing from the host's seeded stream, as the reference's draws from the room's.

use core::f64::consts::PI;
use core::fmt;

use super::auxiliary::c_int;
use crate::error::LuaError;
use crate::function::{NativeFunction, Outcome};
use crate::machine::Machine;
use crate::value::{FunctionId, Value};

/// 5.0's `RADIANS_PER_DEGREE`.
const RADIANS_PER_DEGREE: f64 = PI / 180.0;

/// Where `math.random` takes its numbers, each at least 0 and below 1: the host's seeded stream.
pub(crate) struct Draws(Box<dyn FnMut() -> f64>);

impl fmt::Debug for Draws {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Draws")
    }
}

impl Machine {
    /// Gives Lua the table `math`, its functions in 5.0's order, and `__pow` for `^` (`luaopen_math`). `math.random`
    /// takes each number from `draws`.
    pub fn open_math(&mut self, draws: impl FnMut() -> f64 + 'static) {
        self.draws = Some(Draws(Box::new(draws)));
        let library = self.heap.new_table();
        let natives: [(&'static str, NativeFunction); 24] = [
            ("abs", absolute),
            ("sin", sine),
            ("cos", cosine),
            ("tan", tangent),
            ("asin", arc_sine),
            ("acos", arc_cosine),
            ("atan", arc_tangent),
            ("atan2", arc_tangent_of),
            ("ceil", ceiling),
            ("floor", floor),
            ("mod", remainder),
            ("frexp", split_exponent),
            ("ldexp", scale_by_exponent),
            ("sqrt", square_root),
            ("min", minimum),
            ("max", maximum),
            ("log", logarithm),
            ("log10", logarithm_10),
            ("exp", exponential),
            ("deg", degrees),
            ("pow", power),
            ("rad", radians),
            ("random", random),
            ("randomseed", random_seed),
        ];
        for (name, function) in natives {
            let native = self.register_native(name, function);
            let value = self.native_function(native, Vec::new());
            let key = self.string(name);
            let _ = self.heap.table_mut(library).set(key, value);
        }
        let pi = self.string("pi");
        let _ = self.heap.table_mut(library).set(pi, Value::Number(PI));
        self.set_global("math", Value::Table(library));
        // A function of its own, as 5.0 pushes `math_pow` again, so `__pow == math.pow` is false.
        let native = self.register_native("__pow", power);
        let power = self.native_function(native, Vec::new());
        self.set_global("__pow", power);
    }
}

fn number(value: f64) -> Result<Outcome, LuaError> {
    Ok(Outcome::Return(vec![Value::Number(value)]))
}

/// A function of one number.
fn unary(
    machine: &mut Machine,
    function: FunctionId,
    arguments: &[Value],
    operation: fn(f64) -> f64,
) -> Result<Outcome, LuaError> {
    number(operation(machine.check_number(function, arguments, 1)?))
}

/// A function of two numbers, the second checked first, as C's compilers evaluate a call's arguments.
fn binary(
    machine: &mut Machine,
    function: FunctionId,
    arguments: &[Value],
    operation: fn(f64, f64) -> f64,
) -> Result<Outcome, LuaError> {
    let second = machine.check_number(function, arguments, 2)?;
    number(operation(machine.check_number(function, arguments, 1)?, second))
}

/// `math.abs(x)` (`math_abs`).
fn absolute(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    unary(machine, function, &arguments, libm::fabs)
}

/// `math.sin(x)` (`math_sin`).
fn sine(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    unary(machine, function, &arguments, libm::sin)
}

/// `math.cos(x)` (`math_cos`).
fn cosine(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    unary(machine, function, &arguments, libm::cos)
}

/// `math.tan(x)` (`math_tan`).
fn tangent(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    unary(machine, function, &arguments, libm::tan)
}

/// `math.asin(x)` (`math_asin`).
fn arc_sine(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    unary(machine, function, &arguments, libm::asin)
}

/// `math.acos(x)` (`math_acos`).
fn arc_cosine(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    unary(machine, function, &arguments, libm::acos)
}

/// `math.atan(x)` (`math_atan`).
fn arc_tangent(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    unary(machine, function, &arguments, libm::atan)
}

/// `math.atan2(y, x)` (`math_atan2`).
fn arc_tangent_of(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    binary(machine, function, &arguments, libm::atan2)
}

/// `math.ceil(x)` (`math_ceil`).
fn ceiling(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    unary(machine, function, &arguments, libm::ceil)
}

/// `math.floor(x)` (`math_floor`).
fn floor(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    unary(machine, function, &arguments, libm::floor)
}

/// `math.mod(x, y)` (`math_mod`): C's `fmod`, its sign the dividend's.
fn remainder(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    binary(machine, function, &arguments, libm::fmod)
}

/// `math.frexp(x)` (`math_frexp`): a fraction from a half to 1, and the power of 2 that makes `x` of it.
fn split_exponent(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let (fraction, exponent) = libm::frexp(machine.check_number(function, &arguments, 1)?);
    Ok(Outcome::Return(vec![Value::Number(fraction), Value::Number(f64::from(exponent))]))
}

/// `math.ldexp(m, e)` (`math_ldexp`): `m` times 2 to the `e`, `e` cut as C casts it.
fn scale_by_exponent(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let exponent = machine.check_integer(function, &arguments, 2)?;
    number(libm::ldexp(machine.check_number(function, &arguments, 1)?, exponent))
}

/// `math.sqrt(x)` (`math_sqrt`).
fn square_root(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    unary(machine, function, &arguments, libm::sqrt)
}

/// The least or greatest of the numbers (`math_min`, `math_max`): the first kept unless one after is `before` it,
/// so a first NaN stays.
fn extreme(
    machine: &mut Machine,
    function: FunctionId,
    arguments: &[Value],
    before: fn(f64, f64) -> bool,
) -> Result<Outcome, LuaError> {
    let mut kept = machine.check_number(function, arguments, 1)?;
    for number in 2..=arguments.len() {
        let next = machine.check_number(function, arguments, number)?;
        if before(next, kept) {
            kept = next;
        }
    }
    number(kept)
}

/// `math.min(x, ...)` (`math_min`).
fn minimum(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    extreme(machine, function, &arguments, |next, kept| next < kept)
}

/// `math.max(x, ...)` (`math_max`).
fn maximum(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    extreme(machine, function, &arguments, |next, kept| next > kept)
}

/// `math.log(x)` (`math_log`), the natural logarithm.
fn logarithm(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    unary(machine, function, &arguments, libm::log)
}

/// `math.log10(x)` (`math_log10`).
fn logarithm_10(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    unary(machine, function, &arguments, libm::log10)
}

/// `math.exp(x)` (`math_exp`).
fn exponential(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    unary(machine, function, &arguments, libm::exp)
}

/// `math.deg(x)` (`math_deg`).
fn degrees(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    unary(machine, function, &arguments, |radians| radians / RADIANS_PER_DEGREE)
}

/// `math.pow(x, y)` (`math_pow`), and the global `__pow` that `^` calls.
fn power(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    binary(machine, function, &arguments, libm::pow)
}

/// `math.rad(x)` (`math_rad`).
fn radians(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    unary(machine, function, &arguments, |degrees| degrees * RADIANS_PER_DEGREE)
}

/// `math.random([m, [n]])` (`math_random`): a number from 0 to below 1, or a whole one from 1, or `m`, to `n`, each
/// taken from the host's next draw, drawn before the arguments are checked, as 5.0 draws.
fn random(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let Some(Draws(draw)) = machine.draws.as_mut() else {
        return Err(machine.library_error("no draws for `random'"));
    };
    let drawn = draw();
    let (low, up, checked) = match arguments.len() {
        0 => return number(drawn),
        1 => (1, machine.check_integer(function, &arguments, 1)?, 1),
        2 => (machine.check_integer(function, &arguments, 1)?, machine.check_integer(function, &arguments, 2)?, 2),
        _ => return Err(machine.library_error("wrong number of arguments")),
    };
    if low > up {
        return Err(machine.argument_error(function, checked, "interval is empty"));
    }
    let span = up.wrapping_sub(low).wrapping_add(1);
    number(f64::from(c_int(libm::floor(drawn * f64::from(span))).wrapping_add(low)))
}

/// `math.randomseed(x)` (`math_randomseed`): its argument checked, and nothing more, as the stream is the host's.
fn random_seed(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    machine.check_integer(function, &arguments, 1)?;
    Ok(Outcome::Return(Vec::new()))
}
