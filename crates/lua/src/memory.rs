//! A limit on the bytes a machine's scripts may hold: a script that would take more meets 5.0's "not enough memory"
//! (`LUA_ERRMEM`), where 5.0 built for 32 bits would fail to allocate, rather than the room failing.
//!
//! Claude's call: what passes the limit is made, and the error raised at the next instruction or native return if
//! a collection leaves it past; long strings are refused before they are made. A run that meets the limit, or begins
//! past it, has a sixteenth more to handle the error until a collection frees a sixteenth: in 5.0 the allocation
//! that fails leaves room for smaller ones by chance. What the error let go is collected at the next chance, each
//! collection not yet due a step for every 16 bytes live, so a script meeting the limit over and over runs out.

use crate::error::LuaError;
use crate::heap::{Heap, size};
use crate::machine::{Machine, Stop};
use crate::value::Value;

/// What 5.0 says for want of memory (`MEMERRMSG`), made with the machine and kept, so it can be said with none left.
pub(crate) const MEMORY_MESSAGE: &[u8] = b"not enough memory";

impl Machine {
    /// Sets the most bytes in use a run may reach, counted as the collector counts them ([`Machine::collect_garbage`]):
    /// past it, a script meets "not enough memory", and has a sixteenth more to handle it. A collection is due by the
    /// time the limit is reached where what is live leaves room for garbage.
    pub const fn set_memory_limit(&mut self, bytes: u64) {
        (self.heap.memory_limit, self.heap.allowed) = (bytes, bytes);
        if self.heap.threshold > bytes {
            self.heap.threshold = bytes;
        }
    }

    /// Raises "not enough memory" where the bytes in use passed those allowed since the run last looked and stay
    /// past them once garbage is collected; collects what an error let go. Nothing is collected while a native holds
    /// values of its own. The running thread's values end at `top`, or none is mid-run.
    pub(crate) fn check_memory(&mut self, top: Option<usize>) -> Result<(), LuaError> {
        let past = std::mem::replace(&mut self.heap.past_limit, false);
        if !past && !self.heap.collect_next {
            return Ok(());
        }
        let holding = self.natives_under_way.iter().any(|native| native.holding);
        let in_use = self.heap.in_use;
        if !holding && (in_use > self.heap.allowed || self.heap.collect_next && in_use > self.heap.memory_limit) {
            let due = in_use >= self.heap.threshold;
            self.collect(top);
            if !due {
                self.count_steps(self.heap.in_use / 16)?;
            }
        }
        if !holding {
            self.heap.collect_next = false;
        }
        if past { self.within(self.heap.in_use) } else { Ok(()) }
    }

    /// Raises "not enough memory" before a string of `length` bytes is made where it would pass the bytes allowed, as
    /// 5.0 fails to allocate one: none is made whole first.
    pub(crate) fn room_for(&mut self, length: usize) -> Result<(), LuaError> {
        self.within(self.heap.in_use.saturating_add(size::STRING).saturating_add(length as u64))
    }

    /// A string of `bytes` a native cut from one it was given: one held already, as 5.0 keeps each string once, else
    /// made where it leaves the bytes in use allowed.
    pub(crate) fn string_within(&mut self, bytes: Vec<u8>) -> Result<Value, LuaError> {
        if let Some(string) = self.heap.held_string(&bytes) {
            return Ok(string);
        }
        self.buffered_string(bytes)
    }

    /// A string of `bytes` a native wrote, made where it leaves the bytes in use allowed, as 5.0 needs room for the
    /// buffer it writes one in (`luaL_Buffer`) though the string is held already.
    pub(crate) fn buffered_string(&mut self, bytes: Vec<u8>) -> Result<Value, LuaError> {
        self.room_for(bytes.len())?;
        Ok(self.heap.string(&bytes))
    }

    /// An error raised where the bytes in use passed those allowed before it, as 5.0 raises its want of memory first.
    pub(crate) fn raised(&mut self, error: LuaError) -> LuaError {
        let past = std::mem::replace(&mut self.heap.past_limit, false);
        match self.within(self.heap.in_use) {
            Err(memory) if past && !error.out_of_memory => memory,
            _ => error,
        }
    }

    /// How a run from the host ended, once the bytes in use are looked at: where they passed those allowed, the
    /// outermost run ends as its last allocation would have in 5.0, its results held from the collector meanwhile.
    pub(crate) fn ended(&mut self, result: Result<Stop, LuaError>) -> Result<Stop, LuaError> {
        let stop = result.map_err(|error| self.raised(error))?;
        if self.run_under_way() || !self.heap.past_limit {
            return Ok(stop);
        }
        let held = self.held.len();
        let (Stop::Returned(values) | Stop::Yielded(values)) = &stop;
        self.held.extend_from_slice(values);
        let checked = self.check_memory(None);
        self.held.truncate(held);
        checked.map(|()| stop)
    }

    /// Whether `bytes` in use are allowed, raising "not enough memory" where not and opening the reserve.
    fn within(&mut self, bytes: u64) -> Result<(), LuaError> {
        if bytes <= self.heap.allowed {
            return Ok(());
        }
        self.heap.open_reserve();
        self.heap.collect_next = true;
        Err(LuaError { value: self.memory_message, out_of_memory: true })
    }
}

impl Heap {
    /// Lets a run that met the limit have a sixteenth more to handle it.
    pub(crate) const fn open_reserve(&mut self) {
        self.allowed = self.memory_limit.saturating_add(self.memory_limit / 16);
    }
}

/// The bytes in use that set off the next collection, from those live after one: twice them as in 5.0, but no more
/// than the limit while what is live leaves a sixteenth of it for garbage, so a collection runs before a script
/// meets the limit; past that, a sixteenth more than what is live, so one is not run for each allocation.
pub(crate) const fn next_threshold(live: u64, limit: u64) -> u64 {
    let room = live.saturating_add(limit / 16);
    let ceiling = if room > limit { room } else { limit };
    let doubled = live.saturating_mul(2);
    if doubled < ceiling { doubled } else { ceiling }
}
