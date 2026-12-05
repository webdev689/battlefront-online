# Lua Machine

Which Lua runs the game's scripts in the room: an existing machine in Rust, or our own. Looked into in December 2026;
the choice is in [[The Lua Machine Is Claude's Call]].

## What the scripts need

From the reference (`lua.js`, `lua50.js`, `luapersist.js`, and the script hosts `scripts.js` and `galacticstory.js`):

- **The game's Lua 5.0.** Its scripts ship compiled for 5.0; mods ship source. The reference turns 5.0's compiled
  chunks back into source (`lua50.js`) and runs everything on Fengari, a Lua 5.3 in JavaScript, under a layer of 5.0's
  library (`table.getn`, 5.0's `table.remove`, `unpack` by `n`, `string.gfind`, `math.mod`, `%d` of a fraction). It
  rewrites source for 5.0's `for k, v in t do` and the `arg` table of a function with `...`.
- **Tables walked in a fixed order.** `pairs` gives 1 to `#t`, then the other keys (`pairsLua50`). Fengari keeps a
  table's keys in the order first set, and finds `#t` by a binary search over their count.
- **Seeded randomness:** `math.random` draws from the room's stream; `math.randomseed` does nothing.
- **Run limits counted in steps:** 50 million instructions for one call from the engine, then an error.
- **Coroutines throughout:** each script instance is a thread, resumed at its service rate, from every 1/30 s to 1 s.
  Scripts yield from Lua; the reference also yields from inside two engine calls, while a module's file or a model's
  art loads, which a room holding its data may not need.
- **A sandbox:** no files, no host, no hook that lifts the limit. Scripts come from mods, saves and other players.
- **Engine objects in Lua:** units, players, types and the like, with methods, called and compared from scripts.
- **Whole states saved:** a battle's and a campaign's Lua, its tables, closures, upvalues and threads mid-yield,
  written into saves and read back (`luapersist.js`, for `tacticalsave.js` and `galacticstorysave.js`).

The port adds: the same result to the bit natively and as WebAssembly (`wasm32-unknown-unknown`, on Cloudflare), so
`libm`'s maths and a number format of its own; and budgets in work done, never time.

Where Fengari's 5.3 departs from the game's 5.0 (a whole number from a division prints as `5.0` in 5.3 and `5` in
5.0), the original's behaviour is the port's ([[Porting]], step 7). Each such departure is found by testing and listed
with the machine.

## What exists

Surveyed from crates.io and the crates' own sources; built for `wasm32-unknown-unknown` and run under Node where
marked. Nothing was tried on the game's own scripts: there is no copy of the game here.

| Machine | Lua | Bit for bit, native and WebAssembly | Saves whole states | Runs 5.0's compiled chunks | Age |
|---|---|---|---|---|---|
| moonseed 0.2.0 | 5.4 | yes (tested) | yes, coroutines too (one test) | no | 7 weeks, one author |
| luagee 1.0.0 | 5.1 | yes (tested) | no | no | 1 month, one author |
| lunita 0.1.3 (piccolo's fork) | 5.4, a 5.1 mode | no: `sin` differs (tested) | no | no | 2 months, one author |
| rilua 0.1.28 | 5.1.1 | no: `sin` differs (tested) | no | 5.1's, so 5.0's through lunify (tested on samples) | 10 months |
| piccolo 0.3.3 | 5.4, in part | no; a random order per table | no | no | last release 2024 |
| luna-core, omnilua, remedy-lua, slew, luars | 5.1 to 5.5 | standard maths, or not checked | no | not 5.0's | weeks to months |
| mlua (C Lua) | 5.1 to 5.5, Luau | no: C's maths | no (C add-ons only) | not 5.0's | mature; WebAssembly needs WASI |

- Rust's own `sin`, `cos`, `exp`, `ln`, `powf` and `atan2` differed between native and WebAssembly on 2.5 to 9% of
  200,000 arguments each; `libm`'s on none. A machine on Rust's own maths does not agree to the bit.
- lunify, the one crate that reads 5.0's compiled chunks, turns them into 5.1's. It drops the `n` of the `arg` table,
  which 5.0's `unpack` reads.
- No machine has 5.0's numbers (every number a double), the reference's walking order and length, and saves together.
  Most are weeks old with one author.

## The choice

**Our own Lua 5.0 machine in pure Rust, `crates/lua`.** No existing machine does what the scripts need without being
rebuilt underneath: the number model, the order and length of tables, 5.0's chunks and saves would each be added to a
young codebase written to other aims, which the port would then carry alone. 5.0 is small, which makes owning it
cheap: 35 instructions, about 7,700 lines of C in its core and 2,500 in the libraries the scripts use.

Built for what the game needs and what comes after:

- **5.0 exactly:** its compiled chunks run as they are, with no turning back into source; mods' source is read by a
  5.0 parser into the same instructions.
- **Bit for bit by construction:** every number a double, `libm`'s maths, a number format of its own, tables in the
  reference's order, randomness from the room's stream.
- **Saves by construction:** every value lives in the machine's own store, named by number rather than by pointer, so
  a whole state, threads mid-yield included, is plain data written into a save and read back.
- **Threads as data:** a thread's calls are records, not Rust's stack, so a script can yield anywhere, a run is
  counted in instructions and stopped cleanly, and nothing recurses past its limit.
- **A sandbox by construction:** a script reaches only what the room gives it.
- **One door to the engine:** engine objects and functions are given to Lua through one typed bridge. New features
  and combat reach the scripts by adding Rust functions to it, without touching the machine.

Room left for later, not built now: a debugger and a profiler of scripts, and a newer Lua for new scripts, as a second
front end to the same machine.

## How it is checked

- Against the reference's own path, in Node: its Fengari, `lua50.js`, its 5.0 layer and `pairsLua50`, on generated
  programs and chunks, as the format crates were checked.
- Against the original Lua 5.0 where the reference departs from it. Its source is in Lua's own repository (tag
  `v5.0`); building it here, outside git, waits on the owner's leave, as running fetched C code was refused.
- Tests build their chunks with an assembler of their own: no game file in git.
