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
  from `xml.js` and most of `gamedata.js`; checked against the reference's own parser and number reading on random
  input, with no difference.
- `reference/`: our fork of Empire at War: Browser Edition, pinned at `664616f`.
- The [[Port Map]]: all 684 code files of the reference, each with its authority and where its port goes, held whole
  by the repo checks; and its [[Gaps]], the 48 features to fill.

## Next

Formats first, as every rules crate and the bake stand on them:

1. `text`: the MasterTextFile strings, the language order and the unit name files.
2. `models`: ALO and ALA, with what the rules read (positions, collision, clip lengths).
3. The Lua machine: research which (an existing one in pure Rust, or our own) before the scripts and the AI.

Not yet checked against a real install: `gamefs` and `xml` are tested on files built in memory. The first check
against the operator's copy comes with the bake.

## Open questions

None for the owner.
