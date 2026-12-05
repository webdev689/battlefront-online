//! Values the host keeps between runs, held in the machine's registry so the collector sees them (`luaL_ref`).

use crate::machine::Machine;
use crate::value::Value;

/// A value the host keeps, by its number in the registry, which a saved state keeps too. Nil is kept as 0, taking
/// no place, as 5.0 keeps it as `LUA_REFNIL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Kept(pub usize);

/// The registry's key 0 holds the number last released, each released number the one released before it, and 0
/// ends them (5.0's `FREELIST_REF`): the numbers kept stay 1 to the highest, without a hole.
const RELEASED: Value = Value::Number(0.0);

impl Machine {
    /// Keeps a value from the collector until it is released, under the number last released, else the next
    /// after the highest (`luaL_ref`).
    pub fn keep(&mut self, value: Value) -> Kept {
        if value.is_nil() {
            return Kept(0);
        }
        let registry = self.heap.table(self.registry);
        let number = match registry.get(RELEASED) {
            Value::Number(last) if last >= 1.0 => {
                let before = registry.get(Value::Number(last));
                let _ = self.heap.set(self.registry, RELEASED, before);
                last as usize
            }
            _ => registry.border() + 1,
        };
        let _ = self.heap.set(self.registry, Value::Number(number as f64), value);
        Kept(number)
    }

    /// A value kept, nil for 0.
    #[must_use]
    pub fn kept(&self, kept: Kept) -> Value {
        if kept.0 == 0 { Value::Nil } else { self.heap.table(self.registry).get(Value::Number(kept.0 as f64)) }
    }

    /// Lets the collector free a value kept, its number given to the next kept (`luaL_unref`). Each number is
    /// released once.
    pub fn release(&mut self, kept: Kept) {
        let number = Value::Number(kept.0 as f64);
        if kept.0 == 0 || self.heap.table(self.registry).get(number).is_nil() {
            return;
        }
        let last = self.heap.table(self.registry).get(RELEASED);
        let _ = self.heap.set(self.registry, number, last);
        let _ = self.heap.set(self.registry, RELEASED, number);
    }
}
