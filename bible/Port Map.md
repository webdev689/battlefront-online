# Port Map

Every code file of the reference at `d708a3a`, named once, with where its port goes ([[Porting]]). The notes in
`Port Map/` hold the rows, one note for each area. `cargo xtask check` fails when a file of the pinned reference is
missing, named twice, or not a file of the reference, so the map stays whole as the reference moves.

## Columns

- **Reference file:** its path in `reference/`. Each vendored library is one row, named by its folder.
- **What it does:** how it works in the reference.
- **Authority:** `rules` decides an outcome, so it goes to a rules crate the room runs; `data` reads the game's
  files, so it goes to a format crate; `client` only shows, sounds or takes input; `split` does both, and "Goes to"
  names which parts go where; `host` the server's shell; `desktop` the apps; `tool` a development tool or test;
  `replaced` made unnecessary by server authority (lockstep, desync checks, peer relays and mirroring), and "Goes to"
  says what replaces it; `vendor` a library the port does without.
- **Goes to:** a place in [[Architecture]]'s code layout.
- **Status:** `to port`, `porting`, `ported` or `not ported`.

## Areas

| Note | Files | Rules | Data | Client | Split | Other |
|---|---|---|---|---|---|---|
| [[Formats]] | 11 | 0 | 11 | 0 | 0 | 0 |
| [[Scripts]] | 27 | 15 | 2 | 2 | 7 | 1 |
| [[Tactical]] | 20 | 14 | 0 | 0 | 6 | 0 |
| [[Space Battles]] | 31 | 21 | 0 | 0 | 9 | 1 |
| [[Land Battles]] | 23 | 7 | 1 | 0 | 15 | 0 |
| [[Galactic Conquest]] | 47 | 36 | 0 | 1 | 10 | 0 |
| [[AI]] | 16 | 16 | 0 | 0 | 0 | 0 |
| [[Saves]] | 6 | 4 | 0 | 0 | 1 | 1 |
| [[Modes]] | 16 | 1 | 0 | 10 | 5 | 0 |
| [[Network]] | 16 | 0 | 0 | 4 | 1 | 11 |
| [[Interface]] | 76 | 1 | 0 | 70 | 2 | 3 |
| [[Rendering]] | 72 | 0 | 1 | 70 | 0 | 1 |
| [[Audio and Video]] | 14 | 0 | 0 | 12 | 1 | 1 |
| [[Platform]] | 49 | 0 | 0 | 29 | 0 | 20 |
| [[Debug]] | 16 | 1 | 0 | 10 | 0 | 5 |
| [[Tools and Tests]] | 245 | 0 | 0 | 0 | 0 | 245 |
| **All** | **685** | 116 | 15 | 208 | 57 | 289 |

"Other" counts tools and tests, the apps, the host, what server authority replaces, and the vendored libraries.
[[Gaps]] lists the 48 features the reference marks partial or missing, with what each lacks.

## Claude's calls made while mapping

For the owner to change:

- Every rules crate draws from one seeded random stream for each room, kept with game time, the rule mode and the
  names dealt to units in a crate of its own, `game`.
- The room times story speech from the lengths of its sound files, read by the bake; no client holds the story up.
- A wreck that becomes a wall (a Battlefront vehicle, a broken hull) settles in the room, not on each screen.
- A replay is the room's orders run again from its seed.
- Which tutorials a player has played stays in the browser until accounts are designed with the online game.
- A room with other players never loads a save a player uploads; a single-player save loads into the page's own room.
