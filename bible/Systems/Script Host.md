# Script Host

The battle's script host (`scripts.js`'s `ScriptHost`), into `crates/scripts`, with what runs through it and waits on
it in turn: the AI's plans (`aiplans.js`), the goal system (`landgoals.js`'s `GoalSystem`, `spacegoals.js`) and the
space skirmish AI (`ai.js`). They come together ([[AI]], Claude's calls): the goal system leads the space AI by
starting the plans' Lua through the host, and the host builds the plans. The machine, values and engine objects it
stands on are built ([[Scripts]]); so are the space world, its orders and abilities ([[Space]]) and what the space AI
perceives ([[AI]]).

## Where each part goes

Claude's call, for the owner to change:

- The host goes into `crates/scripts`, over the battle's world through a trait of its own, which the space world
  fills first and the land world (`landscripts.js`) once it is ported. `scripts` comes to stand on `space` and `ai`.
- The plans run Lua through the host at every turn (they start their scripts as the host's instances, hand their
  units to Lua as the host's objects and call their events), so `Plans` goes into `scripts` with the host. Reading a
  plan file's task forces (`readForce`, `readPlan`, `forceLines`) and the hardpoint and field helpers
  (`hardpointKind`, `collisionBits`) touch no Lua and go into `ai`.
- The goal system and the skirmish AI go into `ai`, which stays below `scripts`: they reach the plans through a trait
  (the reference's `P`: `can`, `start`, `stop`, `staffable`, `draw`, `sleep`, the selection's `retain`, and the rest
  `landgoals.js` and `ai.js` call), which `scripts`' `Plans` fills.
- The room reads every script before the battle, as the reference's `preloadAll` does, so a script never waits for
  its file (`@@need`, `fetching`, `prime`'s rounds); a step's time budget (`budgetMs`) and the slow-script log, read
  from the clock, are not ported.
- `tacticalsave.js` is `saves`' (the Port Map's), and `landscripts.js` and the land perceptions wait for the land
  world.

## The order

Claude's call, for the owner to change: each slice a pull request, compared with the reference's own `ScriptHost`
over its space world (`sim.js`) on Fengari, on scripts each case writes, as the space world is compared.

1. **The host's frame:** the scripts' index, instances, starting, servicing and dropping them, threads, proximity
   events, objects' own scripts (`attach`), the step (`update`), and the globals that need no world (`Thread`,
   `GameRandom`, `DiscreteDistribution`, `StringCompare`, `GetThreadID`, `_ScriptExit`, `_CustomScriptMessage`,
   `GlobalValue`, the `NATIVES` stubs, `absent`, `tell`).
2. **Types and positions** (`typeWrap`, `pos`) and the globals that find types.
3. **Players** (`playerWrap`, `campaignPlayer`, relations, `inBattle`).
4. **Units, read:** `unitWrap`'s questions (owner, type, health, place, categories, abilities, garrisons).
5. **Units, ordered:** `unitWrap`'s commands (moves, attacks, guards, abilities, diversions, locks, building,
   despawning, changing owner).
6. **The globals that find and make:** finding objects, spawning, reinforcing, reveals, targets.
7. **Events:** game scoring, the story's signals, evaluators (`evaluate`) and the space mind's script perceptions.
8. **The plans,** in slices: finding and reading plan files; staffing (`staff`, `choose`); starting, buying and
   running them (`start`, `begin`, `block`, `waitFor`, `reinforceWait`); signals, threats and claims.
9. **The goal system:** `GoalSystem` and `SpaceGoals`.
10. **The space skirmish AI** as it runs in play (`think`, `update`, `mine`, `plan`), led by the goals; then its own
    economy, production and military, which run only under the reference's debugging switches (`oldai`,
    `noplans`).

Each slice writes its section here and updates the [[Port Map]].
