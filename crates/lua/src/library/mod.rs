//! 5.0's standard libraries, as far as the game's scripts reach them, and what they share (`lauxlib.c`).

mod auxiliary;
mod base;
mod coroutine;
mod format;
mod math;
mod pattern;
mod string;
mod table;

pub(crate) use math::Draws;
