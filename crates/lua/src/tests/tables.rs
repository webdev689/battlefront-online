use super::{number, strings, table_of, walked};
use crate::{Heap, Table, TableError, Value};

#[test]
fn keys_are_walked_in_the_order_first_set_and_a_key_removed_and_set_again_goes_last() {
    let mut heap = Heap::new();
    let [bravo, alpha, charlie] = strings(&mut heap, &["bravo", "alpha", "charlie"])[..] else { unreachable!() };
    let mut table = table_of(&[bravo, alpha, number(3.0), charlie]);
    table.set(bravo, number(9.0)).unwrap();
    assert_eq!(walked(&table), [bravo, alpha, number(3.0), charlie]);
    assert_eq!(table.get(bravo), number(9.0));
    table.set(alpha, Value::Nil).unwrap();
    table.set(alpha, number(1.0)).unwrap();
    assert_eq!(walked(&table), [bravo, number(3.0), charlie, alpha]);
}

#[test]
fn a_walk_goes_on_from_a_removed_key_until_a_new_key_is_set() {
    let mut heap = Heap::new();
    let keys = strings(&mut heap, &["a", "b", "c", "d", "e", "never"]);
    let mut table = table_of(&keys[..4]);
    table.set(keys[1], Value::Nil).unwrap();
    assert_eq!(table.next(keys[1]), Ok(Some((keys[2], number(3.0)))));
    table.set(keys[2], Value::Nil).unwrap();
    table.set(keys[3], number(7.0)).unwrap();
    assert_eq!(table.next(keys[1]), Ok(Some((keys[3], number(7.0)))));
    table.set(keys[4], number(5.0)).unwrap();
    assert_eq!(table.next(keys[1]), Err(TableError::InvalidKeyForNext));
    assert_eq!(table.next(keys[5]), Err(TableError::InvalidKeyForNext));
    assert_eq!(table.next(keys[4]), Ok(None));
}

#[test]
fn nil_and_nan_are_no_keys() {
    let mut table = Table::default();
    assert_eq!(table.set(Value::Nil, number(1.0)), Err(TableError::IndexIsNil));
    assert_eq!(table.set(Value::Nil, Value::Nil), Err(TableError::IndexIsNil));
    assert_eq!(table.set(number(f64::NAN), Value::Nil), Err(TableError::IndexIsNaN));
    assert_eq!((table.get(Value::Nil), table.get(number(f64::NAN))), (Value::Nil, Value::Nil));
    assert_eq!(table.next(number(f64::NAN)), Err(TableError::InvalidKeyForNext));
    // In Lua 5.0's words, which the reference's Fengari words its own way.
    assert_eq!(TableError::InvalidKeyForNext.to_string(), "invalid key for `next'");
    assert_eq!(TableError::IndexIsNaN.to_string(), "table index is NaN");
}

#[test]
fn zero_and_negative_zero_are_one_key_kept_as_first_set_as_in_lua_5_0() {
    let mut table = Table::default();
    table.set(number(-0.0), number(1.0)).unwrap();
    table.set(number(0.0), number(2.0)).unwrap();
    let Some((Value::Number(key), value)) = table.next(Value::Nil).unwrap() else { unreachable!() };
    assert!(key == 0.0 && key.is_sign_negative());
    assert_eq!((value, table.get(number(0.0))), (number(2.0), number(2.0)));
    assert_eq!(walked(&table).len(), 1);
}

#[test]
fn the_border_is_found_by_halving_between_0_and_one_more_than_the_count_of_keys() {
    let mut heap = Heap::new();
    let mut table = table_of(&[1.0, 2.0, 3.0, 5.0, 6.0, 7.0].map(number));
    assert_eq!(table.border(), 6);
    let x = heap.string(b"x");
    table.set(x, number(1.0)).unwrap();
    table.set(number(0.0), number(1.0)).unwrap();
    assert_eq!(table.border(), 3);
    assert_eq!(Table::default().border(), 0);
    assert_eq!(table_of(&[number(2.0)]).border(), 0);
}

#[test]
fn the_order_holds_through_many_removals() {
    let mut heap = Heap::new();
    let names: Vec<String> = (0..1000).map(|index| format!("k{index}")).collect();
    let texts: Vec<&str> = names.iter().map(String::as_str).collect();
    let keys = strings(&mut heap, &texts);
    let mut table = table_of(&keys);
    for (index, &key) in keys.iter().enumerate() {
        if index % 10 != 0 {
            table.set(key, Value::Nil).unwrap();
        }
    }
    let added = strings(&mut heap, &["new", "newer"]);
    for &key in &added {
        table.set(key, number(0.0)).unwrap();
    }
    let kept: Vec<Value> = keys.iter().step_by(10).copied().chain(added).collect();
    assert_eq!(walked(&table), kept);
    assert_eq!(table.get(keys[990]), number(991.0));
}

#[test]
fn a_string_is_kept_once_and_tables_are_keys_by_which_they_are() {
    let mut heap = Heap::new();
    let (first, again, other) = (heap.string(b"Unit"), heap.string(b"Unit"), heap.string(b"unit"));
    assert!(first == again && first != other);
    let Value::String(string) = other else { unreachable!() };
    assert_eq!(heap.bytes(string), b"unit");
    let (left, right) = (heap.new_table(), heap.new_table());
    let keys = [Value::Table(left), Value::Table(right)];
    let table = table_of(&keys);
    assert_eq!((table.get(keys[0]), table.get(keys[1])), (number(1.0), number(2.0)));
    assert_eq!((keys[0].type_name(), first.type_name(), Value::Nil.type_name()), ("table", "string", "nil"));
    heap.table_mut(left).set_metatable(Some(right));
    assert_eq!(heap.table(left).metatable(), Some(right));
}

/// A table as a plain list: every key in the order first set, a removed key's slot kept with nil, and the slots of
/// the keys removed since the last new key, which a walk may stand on.
#[derive(Default)]
struct Listed {
    slots: Vec<(Value, Value)>,
    walkable: Vec<usize>,
}

impl Listed {
    fn live(&self, key: Value) -> Option<usize> {
        self.slots.iter().position(|&(other, value)| other == key && !value.is_nil())
    }

    fn get(&self, key: Value) -> Value {
        self.live(key).map_or(Value::Nil, |place| self.slots[place].1)
    }

    fn set(&mut self, key: Value, value: Value) {
        if let Some(place) = self.live(key) {
            self.slots[place].1 = value;
            if value.is_nil() {
                self.walkable.push(place);
            }
        } else if !value.is_nil() {
            self.walkable.clear();
            self.slots.push((key, value));
        }
    }

    /// None where `next` refuses the key.
    fn next(&self, key: Value) -> Option<Option<(Value, Value)>> {
        let start = if key.is_nil() {
            0
        } else {
            let removed = self.walkable.iter().copied().find(|&place| self.slots[place].0 == key);
            self.live(key).or(removed)? + 1
        };
        Some(self.slots[start..].iter().find(|(_, value)| !value.is_nil()).copied())
    }

    fn border(&self) -> usize {
        let count = self.slots.iter().filter(|(_, value)| !value.is_nil()).count();
        let (mut low, mut high) = (0, count + 1);
        while high - low > 1 {
            let middle = usize::midpoint(low, high);
            if self.get(number(middle as f64)).is_nil() { high = middle } else { low = middle }
        }
        low
    }
}

/// Keys set in runs from 1 and at random, removed, walked from and counted, in tables small and large, as a plain
/// list kept in order has them.
#[test]
fn random_keys_set_removed_and_walked_as_a_list_kept_in_order() {
    let mut heap = Heap::new();
    let mut pool: Vec<Value> = (1..=40).map(|whole| number(f64::from(whole))).collect();
    pool.extend([0.0, -0.0, 1.5, 100.0].map(number));
    pool.extend(strings(&mut heap, &["a", "b", "c", "d", "e", "f"]));
    pool.extend([Value::Boolean(true), Value::Boolean(false)]);
    let mut seed: u64 = 7;
    let mut draw = |below: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % below
    };
    let (mut table, mut listed, mut run) = (Table::default(), Listed::default(), 0);
    for step in 0..60_000 {
        if step % 600 == 0 {
            (table, listed, run) = (Table::default(), Listed::default(), 0);
        }
        let key = if draw(2) == 0 {
            run = run % 30 + 1;
            number(f64::from(run))
        } else {
            pool[draw(pool.len())]
        };
        match draw(20) {
            0..=8 => {
                let value = number(step as f64);
                table.set(key, value).unwrap();
                listed.set(key, value);
            }
            9..=13 => {
                table.set(key, Value::Nil).unwrap();
                listed.set(key, Value::Nil);
            }
            14..=16 => {
                let key = if draw(8) == 0 { Value::Nil } else { key };
                assert_eq!(table.next(key).ok(), listed.next(key), "step {step}");
            }
            17..=18 => assert_eq!(table.get(key), listed.get(key), "step {step}"),
            _ => assert_eq!(table.border(), listed.border(), "step {step}"),
        }
    }
}
