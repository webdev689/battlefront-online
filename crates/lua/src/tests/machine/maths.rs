//! The math library, called from the host, each expectation as 5.0.2 gives it unless a test says otherwise.

use std::cell::RefCell;
use std::rc::Rc;

use super::shown;
use crate::{Machine, Value};

/// A machine with the math library, `math.random` given these draws in turn, and how many it has taken.
fn maths(draws: &[f64]) -> (Machine, Rc<RefCell<usize>>) {
    let mut machine = Machine::new();
    machine.open_base();
    let (draws, taken) = (draws.to_vec(), Rc::new(RefCell::new(0)));
    let counted = Rc::clone(&taken);
    machine.open_math(move || {
        let mut taken = counted.borrow_mut();
        *taken += 1;
        draws[(*taken - 1) % draws.len()]
    });
    (machine, taken)
}

/// What `math.<name>` gives for its arguments, called from the host: its results as `shown` writes them, or "error"
/// and the message.
fn called(machine: &mut Machine, name: &str, arguments: &[Value]) -> Vec<String> {
    let Value::Table(library) = machine.global("math") else { panic!("`math` is a table") };
    let key = machine.string(name);
    let function = machine.heap.table(library).get(key);
    match machine.call(function, arguments) {
        Ok(values) => shown(machine, &values),
        Err(error) => vec!["error".into(), error.message(&machine.heap)],
    }
}

fn exact(machine: &mut Machine, name: &str, arguments: &[f64]) -> Vec<u64> {
    let arguments: Vec<_> = arguments.iter().map(|&number| Value::Number(number)).collect();
    let Value::Table(library) = machine.global("math") else { panic!("`math` is a table") };
    let key = machine.string(name);
    let function = machine.heap.table(library).get(key);
    let values = machine.call(function, &arguments).unwrap();
    values.iter().map(|value| if let Value::Number(number) = value { number.to_bits() } else { 0 }).collect()
}

#[test]
fn each_function_gives_what_5_0_gives() {
    let (mut machine, _) = maths(&[0.0]);
    let n = Value::Number;
    let cases: [(&str, Vec<Value>, Vec<&str>); 10] = [
        ("abs", vec![n(-3.0)], vec!["3"]),
        ("floor", vec![n(-2.5)], vec!["-3"]),
        ("ceil", vec![n(-0.5)], vec!["-0"]),
        ("mod", vec![n(-5.0), n(3.0)], vec!["-2"]),
        ("frexp", vec![n(8.0)], vec!["0.5", "4"]),
        ("ldexp", vec![n(1.0), n(2.9)], vec!["4"]),
        ("min", vec![n(3.0), n(1.0), n(2.0)], vec!["1"]),
        ("max", vec![n(f64::NAN), n(1.0)], vec!["nan"]),
        ("deg", vec![n(std::f64::consts::PI)], vec!["180"]),
        ("pow", vec![n(2.0), n(10.0)], vec!["1024"]),
    ];
    for (name, arguments, expected) in cases {
        assert_eq!(called(&mut machine, name, &arguments), expected, "{name}");
    }
    let Value::Table(library) = machine.global("math") else { panic!("`math` is a table") };
    let pi = machine.string("pi");
    assert_eq!(machine.heap.table(library).get(pi), n(std::f64::consts::PI));
    // The second argument is checked first, as C's compilers evaluate a call's arguments right to left.
    let (text, table) = (machine.string("x"), Value::Table(machine.heap.new_table()));
    let error = called(&mut machine, "pow", &[text, table]);
    assert_eq!(error, ["error", "bad argument #2 to `?' (number expected, got table)"]);
    assert_eq!(called(&mut machine, "min", &[]), ["error", "bad argument #1 to `?' (number expected, got no value)"]);
}

/// Claude's call: the functions are `libm`'s, the same on every machine, where 5.0 took the platform's: `exp(1)` is a
/// last bit above glibc's and V8's, and `tan(1e22)` a last bit off glibc's but V8's own.
#[test]
fn the_functions_are_libm_s_to_the_bit() {
    let (mut machine, _) = maths(&[0.0]);
    assert_eq!(exact(&mut machine, "exp", &[1.0]), [2.718_281_828_459_045_5_f64.to_bits()]);
    assert_eq!(exact(&mut machine, "tan", &[1e22]), [(-1.628_778_225_606_899_f64).to_bits()]);
    // C's `pow`, where JavaScript's gives NaN.
    assert_eq!(exact(&mut machine, "pow", &[1.0, f64::NAN]), [1.0_f64.to_bits()]);
    assert_eq!(exact(&mut machine, "pow", &[-1.0, f64::INFINITY]), [1.0_f64.to_bits()]);
}

#[test]
fn pow_is_also_the_global_pow_that_exponents_call_a_function_of_its_own() {
    let (mut machine, _) = maths(&[0.0]);
    let global = machine.global("__pow");
    let Value::Table(library) = machine.global("math") else { panic!("`math` is a table") };
    let key = machine.string("pow");
    let library_power = machine.heap.table(library).get(key);
    assert!(matches!(global, Value::Function(_)));
    assert_ne!(global, library_power);
    let squared = machine.call(global, &[Value::Number(3.0), Value::Number(2.0)]).unwrap();
    assert_eq!(shown(&machine, &squared), ["9"]);
}

/// Claude's call: `math.random` draws from the host, as the reference's draws from the room's seeded stream, and
/// scales as 5.0 does; a draw is taken before the arguments are checked, as 5.0 calls `rand` first.
#[test]
fn random_draws_from_the_host_and_scales_each_draw_as_5_0_does() {
    let (mut machine, taken) = maths(&[0.25, 0.5, 0.999, 0.75]);
    let n = Value::Number;
    assert_eq!(called(&mut machine, "random", &[]), ["0.25"]);
    assert_eq!(called(&mut machine, "random", &[n(10.0)]), ["6"]);
    assert_eq!(called(&mut machine, "random", &[n(3.0), n(5.0)]), ["5"]);
    // A span of 2^32 wraps to 0 in C's `int`, giving the low end.
    assert_eq!(called(&mut machine, "random", &[n(-2_147_483_648.0), n(2_147_483_647.0)]), ["-2147483648"]);
    assert_eq!(called(&mut machine, "random", &[n(2.9)]), ["1"]);
    let empty = called(&mut machine, "random", &[n(5.0), n(1.0)]);
    assert_eq!(empty, ["error", "bad argument #2 to `?' (interval is empty)"]);
    let many = called(&mut machine, "random", &[n(1.0), n(2.0), n(3.0)]);
    assert_eq!(many, ["error", "wrong number of arguments"]);
    assert_eq!(*taken.borrow(), 7);
}

/// Claude's call: `math.randomseed` checks its argument, as 5.0 does, and changes nothing, as the reference's does:
/// the stream is the host's, seeded once.
#[test]
fn randomseed_checks_its_argument_and_changes_nothing() {
    let (mut machine, taken) = maths(&[0.5]);
    assert!(called(&mut machine, "randomseed", &[Value::Number(42.0)]).is_empty());
    let error = called(&mut machine, "randomseed", &[]);
    assert_eq!(error, ["error", "bad argument #1 to `?' (number expected, got no value)"]);
    assert_eq!(*taken.borrow(), 0);
}
