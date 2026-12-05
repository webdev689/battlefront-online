//! What a state between runs may hold in its threads and open upvalues, checked so that a restored state, however
//! it was made, runs as one the machine made would: no call reads outside its thread's stack.

use super::StateError;
use crate::function::Upvalue;
use crate::heap::Heap;
use crate::opcodes::Opcode;
use crate::thread::{Frame, Returns, Status, Then, Thread};
use crate::value::ThreadId;

/// The most results a call asks for: `CALL`'s C less one.
const MAX_RESULTS: usize = 510;

fn damaged(what: &'static str) -> StateError {
    StateError::Damaged(what)
}

/// Between runs the thread last to run is running, with no calls under way, and every other is suspended or dead.
/// A suspended thread has not begun, or yielded from a native its chunk's functions called; nothing it waits on is
/// a protected call, a metamethod or a step of `for ... in`, which no thread yields from beneath.
pub(super) fn check(heap: &Heap, threads: &[Thread], current: ThreadId) -> Result<(), StateError> {
    for (place, thread) in threads.iter().enumerate() {
        if thread.top > thread.stack.len() {
            return Err(damaged("a thread's top past its stack"));
        }
        let idle = thread.frames.is_empty() && thread.open.is_empty() && thread.waiting.is_none();
        match (place == current.0, thread.status) {
            (true, Status::Running) | (false, Status::Dead) if idle => {}
            (false, Status::Suspended) if thread.waiting.is_some() => check_calls(thread)?,
            (false, Status::Suspended) if idle && !thread.stack.is_empty() => {}
            _ => return Err(damaged("a thread not as a state between runs leaves it")),
        }
        check_open(heap, thread, ThreadId(place))?;
    }
    for upvalue in heap.upvalues().items() {
        if let Upvalue::Open { thread, slot } = *upvalue {
            let open = &threads[thread.0].open;
            if !open.iter().any(|&(open_slot, _)| open_slot == slot) {
                return Err(damaged("an open upvalue its thread does not list"));
            }
        }
    }
    Ok(())
}

/// A suspended thread's calls: each made by a `CALL` of the one below, the first its own function, called at the
/// foot of its stack, and its registers within the stack; and the native that yielded called by the last.
fn check_calls(thread: &Thread) -> Result<(), StateError> {
    let mut caller: Option<&Frame> = None;
    for frame in &thread.frames {
        let code = &frame.code.proto.code;
        if frame.pc == 0 || frame.pc >= code.len() || frame.boundary || frame.top() > thread.stack.len() {
            return Err(damaged("a call not where a suspended thread can be"));
        }
        let Returns::Values { slot, count, then } = frame.returns else {
            return Err(damaged("a protected call in a suspended thread"));
        };
        if frame.base != slot + 1 {
            return Err(damaged("a call's registers not after its function"));
        }
        match caller {
            None if then == Then::Host && slot == 0 && count.is_none() => {}
            Some(caller) if then == Then::Nothing && made_by(caller, slot, count, false) => {}
            _ => return Err(damaged("a call not made by the one below it")),
        }
        caller = Some(frame);
    }
    match (thread.waiting, caller) {
        (Some(Returns::Values { slot: 0, count: None, then: Then::Host }), None) => Ok(()),
        (Some(Returns::Values { slot, count, then: Then::Nothing }), Some(caller))
            if made_by(caller, slot, count, true) =>
        {
            Ok(())
        }
        _ => Err(damaged("a thread waiting on what it did not call")),
    }
}

/// Whether the instruction a frame last ran called the function at `slot` for `count` results, as `CALL` does, or,
/// where the call was to a native, as `TAILCALL` does.
fn made_by(caller: &Frame, slot: usize, count: Option<usize>, native: bool) -> bool {
    let instruction = caller.code.proto.code[caller.pc - 1];
    let wanted = match instruction.opcode() {
        Some(Opcode::Call) => instruction.c().checked_sub(1),
        Some(Opcode::TailCall) if native => None,
        _ => return false,
    };
    slot == caller.base + instruction.a() && count == wanted && count.is_none_or(|count| count <= MAX_RESULTS)
}

/// A thread's open upvalues: each open on its own register, in the stack, lowest first, and each once.
fn check_open(heap: &Heap, thread: &Thread, place: ThreadId) -> Result<(), StateError> {
    let upvalues = heap.upvalues().items();
    let mut last = None;
    for &(slot, upvalue) in &thread.open {
        let open = upvalues.get(upvalue.0) == Some(&Upvalue::Open { thread: place, slot });
        if !open || slot >= thread.stack.len() || last.is_some_and(|last| last >= slot) {
            return Err(damaged("an open upvalue not where its thread lists it"));
        }
        last = Some(slot);
    }
    Ok(())
}
