//! The script API's tests: its tables, and the bridge between the engine and its scripts, against what the
//! reference's `lua.js` gives.

#![cfg(test)]

mod bridge;
mod engine;
mod global_values;
mod host;
mod players;
mod tables;
mod types;
mod units;
