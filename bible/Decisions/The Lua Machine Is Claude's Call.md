# The Lua Machine Is Claude's Call

> Asked which Lua runs the game's scripts, an existing machine in Rust or our own: "I really want whatever would be
> best for everything. Including future proofing with us being able to add easy additional enhancements and combat.
> Im really wanting to go above and beyond with this."

## What it settles

- Which Lua machine the room runs is Claude's call, chosen for the whole game and for what is added to it later:
  enhancements and combat beyond the original's.

## Claude's calls

- Our own Lua 5.0 machine in pure Rust, `crates/lua`, as [[Lua Machine]] lays out: the game's 5.0 exactly, its
  compiled chunks run as they are, the same to the bit natively and as WebAssembly, whole states saved, threads as
  data, and one typed bridge through which new features and combat reach the scripts.
- No existing machine has 5.0's numbers, the reference's walking order and saves together; each would be rebuilt
  underneath and then carried alone.
