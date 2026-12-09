# Porting

How a piece of the reference becomes the port's ([[A True Port, the Reference Its Measure]]).

1. **Take it from the map.** The [[Port Map]] lists every file of the reference, what it does, where its port goes
   and how far it has come. Take a row whose dependencies are ported.
2. **Read it whole**, and what it calls. Note each behaviour by its file and function.
3. **Split by authority.** What decides an outcome goes to a rules crate, run by the room; what only shows or sounds
   goes to the client. A file that does both is split along that line.
4. **Port into small files.** The reference's largest (`shooter.js` 10,544 lines, `land.js` 9,667, `sim.js` 8,213)
   become several modules each, split by what they do, none over 600 lines ([[Rules]]).
5. **Test the behaviour** through the crate's public functions. Where the reference has a test (`tools/test-*.mjs`),
   its cases come over with the code.
6. **Measure against the reference.** Each piece, as it is ported, runs beside the reference's own functions on random
   and edge input, with V8's sine, cosine, arc tangent, arc cosine and exponential swapped for `libm`'s, and the two
   must agree to the bit. The comparisons are kept in `tools/compare`: the reference's side run in Node, writing its
   cases and answers, and the port's side reading them. `cargo xtask compare` runs them in full, from a seed; `cargo
   xtask check` runs a few cases of each. Changes made to the port on purpose measure a comparison: each must be caught,
   or shown unable to change a result. The system's note records the runs under Checked. The comparisons of the crates
   before `paths` were scratch, not kept; each is made again here when its crate next changes. Whole seeded battles are
   compared once the room runs them.
7. **Fill the gaps.** Where the reference's `progression.md` marks a feature partial or missing, or the reference
   departs from the original, the original's behaviour is worked out from its data and its play, and the map's row
   says what was filled and how.
8. **Update the map and the notes** in the same change.

## Where the reference needs more than a straight port

Found while mapping it; each is what the port does instead.

- **Rules and drawing share a class** in `main.js`, `sim.js`, `land.js`, `landgame.js`, `galactic.js`, `shooter.js`
  and `spaceshooter.js`. The rules are ported; drawing and sound become the client's answer to the room's events. The
  space worker already turns drawing and sound calls into events (`spacebattlehooks.js`, `spacerecord.js`), the shape
  the room's events follow.
- **The rules read the models:** hardpoint, muzzle and bone positions, collision meshes (`collmesh.js`, `meshHit`)
  and clip lengths, which time building, dying, deploying, abilities and hero clashes. `models` gives the rules all
  of it, without drawing anything.
- **Rules sit in drawing files:** the ground's height in `terrain.js` and its craters in `terraindig.js`; a dodge
  roll's reach in `soldierrig.js`. They move to the rules crates.
- **State held module-wide** (`simrandom.js`, seeded from `Math.random`; the rule mode in `tacticalrules.js`;
  `retreat.js`, `randomstory.js`, `priorities.js`) becomes each room's own, and the sandbox's edits to the object
  database (`sandboxstats.js`) a layer of the room's over it. `Math.random` in rules (`skywar.js`,
  `tacticalautoresolve.js`) draws from the room's stream.
- **Budgets by elapsed time** (path searches, `pathfind.js`) become budgets by work done, which every machine agrees
  on. Work spread over job threads through shared memory (`jobworker.js`, `scanjobs.js`, the fighter columns) becomes
  plain loops.
- **What a player may see is decided in drawing code** (`radar.js`, `orbitpanes.js`, `planetoverview.js`,
  `planetinfodata.js`). The room decides it (`galacticfog.js` and the tactical fog) and cuts each player's snapshot
  by it; data the fog hides from players, such as every faction's history (`galacticlogdata.js`), is the room's.
- **One action, two paths:** galactic panels change state directly alone and send orders only in network games
  (`planetoverview.js`). Only the order path is ported.
- **One local player is assumed** by story events, reward flashes and hero panels, and `galacticstory.js` runs a copy
  of each story for every other human side. The room serves each player their own.
- **A client's word is taken:** Battlefront craft are flown on each screen and their pose sent (`spacenet.js`). The
  room flies them, and the client predicts with the same rules through `client-wasm`.
- **Order that must be kept exactly:** `enginehash.js` copies the original engine's hash-table order, on which story
  events depend.
- **The game's file system exists three times** (`mods.js`, `tools/megfs.mjs`, `src-tauri/src/vfs.rs`); `gamefs` is
  the one, with `vfs.rs` the closest start.
- **Whole Lua states are saved** (`luapersist.js`), so the `lua` machine's state must be serialisable.
- **Dead files:** `landaudit.js` and `spaceaudit.js` are imported by nothing, and are not ported.
