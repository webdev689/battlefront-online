use super::{number, table_of};
use crate::{Heap, Pairs, Table, Value};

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
