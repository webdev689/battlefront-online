# Hand-off

Where the port stands.

## Built

- The workspace: the rules' lints (`clippy.toml`), `cargo xtask check` (repo checks, format, lints, tests, the
  WebAssembly build) and CI running it on every pull request and on `main`, with the reference checked out.
- `crates/meg`: an archive's index and its files, ported from `readMegIndex` in the reference's `tools/megfs.mjs`,
  with damaged archives refused rather than read past. Tested offline.
- `reference/`: our fork of Empire at War: Browser Edition, pinned at `664616f`.
- The [[Port Map]]: all 684 code files of the reference, each with its authority and where its port goes, held whole
  by the repo checks; and its [[Gaps]], the 48 features to fill.

## Next

Formats first, as every rules crate and the bake stand on them:

1. `gamefs`: archive order, patches, loose files, mods and languages over `meg`, from `src-tauri/src/vfs.rs` and
   `tools/megfs.mjs`.
2. `xml`: the object database with variant inheritance (`gamedata.js`).
3. `text`: the MasterTextFile strings.
4. `models`: ALO and ALA, with what the rules read (positions, collision, clip lengths).
5. The Lua machine: research which (an existing one in pure Rust, or our own) before the scripts and the AI.

## Open questions

- **The desktop app.** The reference's is Tauri (Windows, macOS, Linux, Android); No Shores' is Electron. Which does
  the port carry?
