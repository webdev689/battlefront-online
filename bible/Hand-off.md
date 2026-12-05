# Hand-off

Where the port stands.

## Built

- The workspace: the rules' lints (`clippy.toml`), `cargo xtask check` (repo checks, format, lints, tests, the
  WebAssembly build) and CI running it on every pull request and on `main`, with the reference checked out.
- `crates/meg`: an archive's index and its files, ported from `readMegIndex` in the reference's `tools/megfs.mjs`,
  with damaged archives refused rather than read past. Tested offline.
- `crates/gamefs`: the game's files from its install and mods, in the browser's layer order, with languages, the
  typefaces inside the program, and how complete a copy is ([[Game Files]]). Ported from `tools/megfs.mjs`, and the
  file-system parts of `mods.js`, `language.js` and `vfs.rs`. Tested offline, against folders built in memory.
- `crates/xml`: the reference's lenient XML reader and its object database: types and variants, hardpoints, sound
  events, factions, music, constants, the armour table, categories and skirmish spawns ([[Object Database]]). Ported
  from `xml.js` and most of `gamedata.js`.
- `crates/js`: text and numbers read as the reference's JavaScript reads them, and its `Math.min`, `Math.max` and
  `sort` ([[Reading as the Reference Does]]), checked against the reference's own functions on random input, with
  no difference.
- `crates/text`: the MasterTextFile strings in the nearest language the game has, and the unit name files ([[Text]]).
- `crates/models`: ALO models and ALA animations, clip names and kinds, collision meshes, boxes and the ray test
  ([[Models]]), from `alo.js`, `ala.js`, `animkinds.js` and `collmesh.js`, checked against the reference's own
  functions on random and damaged files, with no difference. Models posed by their clips without drawing them: the
  bones of `buildModel` headless, `bone` with `rigKey`, `AnimState` and `sim.js`'s `restPose`, over three.js's maths
  in `three`; the same to the bit as the reference with its sine taken from `libm`, and within the last bits of
  V8's own sine. The box and radius of a headless build (`model_bounds`), the same to the bit. Tested offline.
- `crates/maps`: TED map files ([[Maps]]): headers, players, markers, the layout's extent, and whole maps (corners,
  environments, terrain, passability, zones, objects), from `ted.js`, checked against the reference's own functions
  on random and damaged files, with no difference but the lights' directions in their last bits. Tested offline.
- `crates/lua`, our own Lua 5.0 machine, in its first steps ([[Lua]]): values, the heap, strings kept once, tables in
  the reference's order and walked as its `pairs` walks them; checked against the reference's own Lua on random
  programs, with no difference but where it follows 5.0. Compiled 5.0 chunks read and their code checked as 5.0
  checks it, against 5.0.0 itself and the reference's `lua50.js` on chunks compiled from random programs and
  damaged ones, each difference listed. Chunks run as 5.0 runs them: all 35 instructions, metamethods, closures,
  varargs, threads that yield and resume as data, protected calls, errors in 5.0's words and positions, a run limit
  counted in 5.0's instructions, and the base library's first ten functions; the same as 5.0.0 on 12,200 random
  programs but for two walks by hash, and no failure on 68,500 damaged chunks run. Tested offline.
- `reference/`: our fork of Empire at War: Browser Edition, pinned at `664616f`.
- The [[Port Map]]: all 684 code files of the reference, each with its authority and where its port goes, held whole
  by the repo checks; and its [[Gaps]], the 48 features to fill.

## Next

The formats the rules read are ported. Next:

1. `crates/lua`, our own Lua 5.0 machine ([[Lua Machine]], [[The Lua Machine Is Claude's Call]]), in steps, each
   checked against the reference's Fengari path and, where they differ, Lua 5.0 itself: next, the libraries the
   scripts use (the rest of the base library, string, table, math with `libm`, whose `pow` is a bit off glibc's, and
   coroutine), from what the reference's `lua.js` gives its scripts; then the 5.0 parser for mods' source; whole
   states saved and read back; collecting what scripts no longer reach; the bridge to the engine. A table's keys are
   set in the reference's order: Fengari sets a source constructor's list last to first, 50 at a time.
2. Particle systems in `models` (`parseParticles`), the last format part, which only the client's effects read.

Not yet checked against a real install: `gamefs`, `xml`, `text`, `models` and `maps` are tested on files built in
memory. The first check against the operator's copy comes with the bake.

## Open questions

- Should the reference's fork have its `lua50.js` mended? It leaves a register unset when the register is read
  twice, which breaks each numeric `for` 5.0 compiles with no step or a constant one ([[Lua]], Running chunks), so
  battles checked against the reference will part wherever a compiled script runs one. The machine follows 5.0.
- May Lua 5.0.3 be run to check the machine against? The game was likely compiled by a later 5.0 than the 5.0.0
  built here. Building it needs `www.lua.org` allowed in this environment's network; running the prebuilt
  WebAssembly 5.0.3 from npm (`lua-wasm-bindings`) needs a permission rule, as the session's safety check stopped it.
