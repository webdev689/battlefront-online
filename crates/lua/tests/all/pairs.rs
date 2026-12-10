use crate::machine::shown;
use crate::{number, table_of};
use lua::{Heap, Machine, Pairs, Table, Value, compile};

fn walk(table: &Table) -> Vec<Value> {
    let mut pairs = Pairs::new(table);
    let mut keys = Vec::new();
    while let Some((key, _)) = pairs.step(table).unwrap() {
        keys.push(key);
    }
    keys
}

#[test]
fn pairs_gives_the_whole_numbers_to_the_border_first_then_the_other_keys_in_order() {
    let mut heap = Heap::new();
    let x = heap.string(b"x");
    let table = table_of(&[x, number(3.0), number(1.0), number(2.0), number(1.5), number(10.0)]);
    assert_eq!(table.border(), 3);
    assert_eq!(walk(&table), [number(1.0), number(2.0), number(3.0), x, number(1.5), number(10.0)]);
}

#[test]
fn a_hole_below_the_border_is_passed_over() {
    let table = table_of(&[7.0, 6.0, 5.0, 3.0, 2.0, 1.0].map(number));
    assert_eq!(walk(&table), [1.0, 2.0, 3.0, 5.0, 6.0, 7.0].map(number));
}

#[test]
fn the_border_is_the_one_when_the_walk_began() {
    let mut table = table_of(&[number(1.0), number(2.0)]);
    let mut pairs = Pairs::new(&table);
    assert_eq!(pairs.step(&table).unwrap(), Some((number(1.0), number(1.0))));
    table.set(number(3.0), number(3.0)).unwrap();
    table.set(number(2.0), Value::Nil).unwrap();
    assert_eq!(pairs.step(&table).unwrap(), Some((number(3.0), number(3.0))));
    assert_eq!(pairs.step(&table).unwrap(), None);
}

#[test]
fn clearing_the_key_a_walk_stands_on_lets_it_go_on() {
    let mut heap = Heap::new();
    let (x, y) = (heap.string(b"x"), heap.string(b"y"));
    let mut table = table_of(&[number(1.0), x, number(2.0), y]);
    let mut pairs = Pairs::new(&table);
    let mut seen = Vec::new();
    while let Some((key, _)) = pairs.step(&table).unwrap() {
        table.set(key, Value::Nil).unwrap();
        seen.push(key);
    }
    assert_eq!(seen, [number(1.0), number(2.0), x, y]);
    assert_eq!(table.next(Value::Nil), Ok(None));
}

#[test]
fn a_walk_asked_again_after_its_end_begins_its_other_keys_anew() {
    let mut heap = Heap::new();
    let x = heap.string(b"x");
    let table = table_of(&[number(1.0), x]);
    let mut pairs = Pairs::new(&table);
    let steps: Vec<_> = (0..4).map(|_| pairs.step(&table).unwrap().map(|(key, _)| key)).collect();
    assert_eq!(steps, [Some(number(1.0)), Some(x), None, Some(x)]);
}

/// What a program gives, compiled and run in a machine with the base and table libraries.
fn ran(source: &str) -> Vec<String> {
    let mut machine = Machine::new();
    machine.open_base();
    machine.open_table();
    let function = machine.load(compile(source.as_bytes(), b"=story").unwrap(), b"=story", None);
    let values = machine.call(function, &[]).unwrap();
    shown(&machine, &values)
}

/// What a program gives that collects `each` of every key `k` and value `v` that `pairs` walks in `table`, joined by
/// `separator`. Its list's end is `table.getn`'s, where the reference's is `#`, which 5.0 lacks.
fn walked(table: &str, each: &str, separator: &str) -> Vec<String> {
    ran(&format!(
        "local out = {{}} for k, v in pairs({table}) do out[table.getn(out) + 1] = {each} end \
         return table.concat(out, '{separator}')"
    ))
}

/// The reference's cases (`tools/test-lua-compat.mjs`) for its `pairs` (`pairsLua50` in `lua.js`), walked in
/// running programs.
#[test]
fn pairs_in_a_program_walks_the_list_then_the_other_keys() {
    assert_eq!(walked("{10, 20, 30}", "k .. '=' .. v", ","), [r#""1=10,2=20,3=30""#]);
    assert_eq!(walked("{10, 20, 30, x = 1}", "tostring(k)", ","), [r#""1,2,3,x""#]);
    assert_eq!(walked("{{ID = 'a'}, {ID = 'b'}, default = function() end}", "tostring(k)", ","), [r#""1,2,default""#]);
    assert_eq!(walked("{1, 2, [10] = 3}", "k", ","), [r#""1,2,10""#]);
}

/// The reference's case (`tools/test-lua-compat.mjs`) for `pairsLua50` in `lua.js`: a list set from its end.
#[test]
fn pairs_in_a_program_walks_a_list_from_its_start_however_it_was_set() {
    let source = "local t = {} t[3] = 'c' t[1] = 'a' t[2] = 'b' \
                  local out = {} for k, v in pairs(t) do out[table.getn(out) + 1] = v end return table.concat(out)";
    assert_eq!(ran(source), [r#""abc""#]);
}

/// The reference's cases (`tools/test-lua-compat.mjs`) for `pairsLua50` in `lua.js`: their count times 100 plus
/// their sum.
#[test]
fn pairs_in_a_program_walks_each_key_once() {
    let source = "local n, s = 0, 0 for k, v in pairs({a = 1, b = 2, c = 3}) do n = n + 1 s = s + v end \
                  return n * 100 + s";
    assert_eq!(ran(source), ["306"]);
    assert_eq!(ran("local n = 0 for k, v in pairs({}) do n = n + 1 end return n"), ["0"]);
}
