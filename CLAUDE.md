# CLAUDE.md

A port to Rust of the engine in Empire at War: Browser Edition (`reference/`, JavaScript), with the server the sole
authority, on Cloudflare. Everything else is in the Obsidian vault `bible/`: start at `bible/Home.md`, and
`bible/Hand-off.md` says where the work stands.

## Musts

- **The owner sets the vision.** Never invent design. Record a decision only once the owner makes it, in the owner's
  words, in `bible/Decisions/`. A choice left to Claude is written down as Claude's call, for the owner to change.
- **The reference is the measure.** Behaviour comes from `reference/` and the original game's data, never from
  memory. A port names the reference file and function it follows (`bible/Porting.md`).
- **Follow `bible/Rules.md`.** A new rule needs the owner's agreement.
- **Done means `cargo xtask check` passes** in CI on the pull request's head. Run it before a push.
- **A pull request for each change,** squash-merged by Claude once CI passes on its head
  (`bible/Decisions/Pull Requests Are Claude's to Open and Merge.md`). Deploy only after the owner says yes.
- **Verify before claiming.** Say "tested offline" or "tested live" and which commit; anything not yet checked is
  called unchecked.
- **No game data in git**, not even in tests: a test builds the bytes it needs.

## Every session

1. `git submodule update --init` when the reference is needed.
2. Read `bible/Hand-off.md` before starting; rewrite it at the end.
