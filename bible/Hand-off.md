# Hand-off

Where the port stands.

## Built

- The workspace: the rules' lints (`clippy.toml`), `cargo xtask check` (repo checks, format, lints, tests, the
  WebAssembly build) and CI running it on every pull request and on `main`.
- `crates/meg`: an archive's index and its files, ported from `readMegIndex` in the reference's `tools/megfs.mjs`,
  with damaged archives refused rather than read past. Tested offline.
- `reference/`: our fork of Empire at War: Browser Edition, pinned at `664616f`.

## Next

1. The owner's answers to the open questions below.
2. The Port Map: every file of the reference, its authority (rules or client), where its port goes, its status, and
   the gaps `progression.md` lists.
3. The game's file system over `meg`: archive order, patches, loose files, mods and languages (`openGame`).
4. The XML database, with variant inheritance.

## Open questions

- **The client.** Port the reference's client to strict TypeScript drawing with WebGPU in a worker, as No Shores'
  client is, or keep the reference's JavaScript client (three.js) and replace only its rules with the room's
  snapshots? This settles half of the Port Map.
- **The reference's own modes.** Instant battle, sandbox, dynamic maps and the spectator are not in the original game.
  Port them too, or only the original's modes?
