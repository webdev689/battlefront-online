# Hand-off

Where the port stands.

## Built

- The workspace: the rules' lints (`clippy.toml`), `cargo xtask check` (repo checks of files' and comments' lengths
  and the Port Map, format, lints, tests, the WebAssembly build, and a quick run of the comparisons with the
  reference) and CI running it on every pull request and on `main`, with the reference checked out. The comparisons
  themselves, in `tools/compare`, run in full from a seed by `cargo xtask compare` ([[Porting]], step 6): so far
  those of `paths`, of `js::number`, of space abilities' reading, of bounties and of the space world's first eleven
  slices.
- `crates/meg`: an archive's index and its files, ported from `readMegIndex` in the reference's `tools/megfs.mjs`,
  with damaged archives refused rather than read past. Tested offline.
- `crates/gamefs`: the game's files from its install and mods, in the browser's layer order, with languages, the
  typefaces inside the program, and how complete a copy is ([[Game Files]]). Ported from `tools/megfs.mjs`, and the
  file-system parts of `mods.js`, `language.js` and `vfs.rs`. Tested offline, against folders built in memory.
- `crates/xml`: the reference's lenient XML reader and its object database: types and variants, hardpoints, sound
  events, factions, music, constants, the armour table, categories, skirmish spawns and targeting priority sets
  ([[Object Database]]). Ported from `xml.js`, most of `gamedata.js` and `loadPrioritySets`.
- `crates/js`: text and numbers read as the reference's JavaScript reads them, `Number` and `parseInt` among them,
  and its `Math.min`, `Math.max`, `Math.hypot` and `sort`, V8's TimSort step for step
  ([[Reading as the Reference Does]]), checked against the reference's own functions and V8's on random input, with
  no difference.
- `crates/text`: the MasterTextFile strings in the nearest language the game has, and the unit name files ([[Text]]).
- `crates/models`: ALO models and ALA animations, clip names and kinds, collision meshes, boxes and the ray test
  ([[Models]]), from `alo.js`, `ala.js`, `animkinds.js` and `collmesh.js`, checked against the reference's own
  functions on random and damaged files, with no difference. Models posed by their clips without drawing them: the
  bones of `buildModel` headless, `bone` with `rigKey`, `AnimState` and `sim.js`'s `restPose`, over three.js's maths
  in `three`; the same to the bit as the reference with its sine taken from `libm`, and within the last bits of
  V8's own sine. The box and radius of a headless build (`model_bounds`), the same to the bit. Particle systems
  (`parse_particles`) and their reach, from `particles.js`: the same to the bit as the reference on 162,000 random
  and damaged files with its cosine taken from `libm`. Tested offline.
- `crates/maps`: TED map files ([[Maps]]): headers, players, markers, the layout's extent, and whole maps (corners,
  environments, terrain, passability, zones, objects), from `ted.js`, checked against the reference's own functions
  on random and damaged files, with no difference but the lights' directions in their last bits. Tested offline.
- `crates/lua`, our own Lua 5.0 machine, in its first steps ([[Lua]]): values, the heap, strings kept once, tables in
  the reference's order and walked as its `pairs` walks them; checked against the reference's own Lua on random
  programs, with no difference but where it follows 5.0. Compiled 5.0 chunks read and their code checked as 5.0
  checks it, against 5.0.0 itself and the reference's `lua50.js` on chunks compiled from random programs and
  damaged ones, each difference listed. Chunks run as 5.0 runs them: all 35 instructions, metamethods, closures,
  varargs, threads that yield and resume as data, protected calls, errors in 5.0's words and positions, and a run
  limit counted in 5.0's instructions; the same as 5.0.0 on 12,200 random programs but for two walks by hash, the
  same as 5.0.1, 5.0.2 and 5.0.3 on 9,000 each, and no failure on 68,500 damaged chunks run. The base and coroutine
  libraries, 5.0.2's but for loading code: the same as 5.0.2 on 580 programs written for their edges, but where its
  64-bit `strtoul` reads past 32 bits, and on 8,288 random programs of threads, protected calls and handlers. The
  table library, 5.0.2's: the same on 56 programs for its edges, but NaN's sign, and on 18,000 random ones of sorts,
  inserts, removes and lengths. The math library, 5.0.2's with `libm`'s functions and `math.random` drawing from
  the host: the same on 24 programs for its edges but `libm`'s last bits, and on 10,000 random ones. The string
  library, 5.0.2's, `format` writing as glibc's `printf` and `dump` writing 5.0 chunks: the same on 44 programs for
  its edges but three listed, and on 24,000 random ones of patterns and formats but one message 5.0 writes wrong.
  Source compiled as 5.0.3 compiles it, instruction for instruction and message for message, with `loadstring`:
  the same to the byte on 11,900 random and mangled sources, and on 99 programs for `loadstring`'s edges but two
  listed. Whole states saved and restored, threads suspended mid-call among them: the same run on 2,300 random
  programs saved before every call, and damaged states refused or run without a failure of the machine. Garbage
  collected as 5.0 collects it, weak tables and all, at the same moments on every machine: what weak tables hold
  the same as 5.0.2 on 5,300 random programs, and the host keeping values by number. Tables held in a third of the
  memory they took, and their whole-number keys found by number. A limit on the bytes in use, past which a script
  meets 5.0's "not enough memory" rather than the room failing: the same as 5.0.2 with a failing allocator on 20
  probes, and no failure on 10,535 random programs under small limits. Numbers written as text two to fourteen
  times as fast, the same text on 30,000,000 numbers. The differences from the reference and Claude's calls in
  [[Lua]], Compiling, Saved states, Collecting garbage, Limiting memory and Libraries. Tested offline.
- `crates/game`, the first rules crate ([[Game]]): each room's seeded random stream, from `simrandom.js`, and the
  names dealt to units, from `unitnames.js`: the same as the reference on 42,000 random scenarios of lists, deals,
  saved deals and names taken, and on 1,000 streams to the bit. The rule mode, from `tacticalrules.js`. Tested
  offline.
- `crates/tactical`, the rules both battles share ([[Tactical]]): diminishing firepower, fire modes and the survivors
  a dying object leaves, from `diminishing.js`, `firemodes.js` and `survivors.js`: the same as the reference on
  20,000 random databases read by its `loadGameData`, 2,760,000 checks. Combat modifiers and the sources that give
  them, from `combatmods.js`: the same on 20,000 random scenarios, 13,606,660 checks. How projectiles fly, from
  `projflight.js` (categories, leading targets straight, turning and circling, straying, homing, rocket and
  boomerang paths, swept hits): the same to the bit, with `libm`'s sine, cosine and arc tangent, on 20,000 random
  scenarios, 9,706,601 checks. The timed changes a projectile's hit puts on units, from `projectilemods.js`: the same on
  20,000 random scenarios, 1,280,258 checks. The bonus paid to the teams behind, from `losingbonus.js`: the same on
  100,000 random battles, 300,215 checks. Build costs by the rule mode, from `tacticalrules.js`: the same on 20,000
  random databases, 6,880,000 checks. Targeting priority sets, read in `xml`, and targets ranked by them, from
  `priorities.js`: the same on 20,000 random databases, 514,136 checks. Weapon swaps, from `weaponswap.js` (its
  fire sounds the client's): the same on 20,000 random databases, 2,960,512 checks. Map beacons' placing and
  lifetimes, from `beacons.js`: the same on 20,000 random battles, 840,000 checks. Story power switches in battle,
  from `battlepowers.js`: the same on 100,000 random runs, 3,000,000 checks. Victory requests and their countdown,
  from `tacticalvictory.js`: the same on 100,000 random battles, 6,000,000 checks. What a kill is worth and the
  bounties it pays, from `bounty.js`: the same on 60,000 random databases, 3,964,300 checks. Tested offline.
- `crates/space`, space battles' rules ([[Space]]), begun with what the world's projectile step stands on: the units a
  shot can hit filed by map cell, from `hitgrid.js`, and the rows of shots in flight, from `shots.js`'s store: the same
  as the reference on 20,300 random grids and 20,300 random runs of shots, 26,113,850 checks, and no failure on 4,000
  grids of extreme input. Squadrons' steering decisions, from `fighterdecide.js`: the same to the bit, with `libm`'s
  sine and cosine, on 100,000 random squadrons, 2,845,780 checks. Fighters' flight round obstacles, from
  `fighterflight.js`: the same to the bit, with `libm`'s sine, cosine and arc tangent, on 100,000 random runs, 3,300,363
  checks. Units' abilities as their types give them, from `abilities.js`'s `parseAbilities` and `autoSpecials`: the same
  on 60,000 random databases read by its `loadGameData`, 6,191,411 checks. And the world's first slice, its sides and
  the units made from their types (`World`, `Team`, `Player`, `Hardpoint`, the `Unit` constructor and `setup`, `spawn`,
  `recountPop` and `techLevel` in `sim.js`, and `setUp`'s sides and placed units in `spacebattleworker.js`): the same as
  the reference's own world on 20,000 random databases and setups, 14,227,207 checks, its random stream drawn the same.
  And the second, damage and kills (`damage`, `applyDamage`, `destroyHardpoint`, `kill`, `collectBounty`,
  `respawnLater`, `respawnDue` and `checkVictory`): the same on 25,000 random databases and setups with hits, deaths,
  time passing, map objects coming back and bounties bought after them, 18,791,364 checks. And the third, the bonuses
  units give each other (`bonusSource`, `takeBonuses`, `giveBonus`, `refreshBonuses` and `tickBonuses`): the same on
  25,000 random databases and setups whose types and upgrades offer combat bonuses and sight, with sources offered,
  story powers switched and the step's turn for bonuses taken among the other steps, 22,241,801 checks. And the fourth,
  a unit's own turn short of moving and firing (`updateSome`, `updateUnit`, `decayAttackers`, `pullPools`, `updateHeal`,
  `updateCapture`, `applyUpgrade` and the end of projectiles' mods): the same on 25,000 random databases and setups with
  heals, incomes and their modifiers, capture points, fly-bys and upgrades, turns taken among the other steps,
  21,932,576 checks. And the fifth, abilities in play (`useAbility`, `tickAbilities`, `addStatus`, `refreshMods`, and
  what hits and fallen hardpoints switch off): the same on 25,000 random databases and setups whose units use abilities
  of every kind ported, on and off, at enemies, units and points, among turns and the other steps, their statuses
  compared after each step, 24,273,308 checks. And the sixth, sight and the scan (the unit grid and its lookups,
  `updateVisibility` short of what the page is shown, `firedOn`, `scan`, `holdScan` and `scanjobs.js`'s `ScanAhead`):
  the same on 25,000 random databases and setups with targeting priority sets and fog, whose units scan in their turns
  and out of them, are ordered to attack, held from fire and calmed, are shown by firing and looked for about points,
  26,277,612 checks. And the seventh, orders and ships' movement (`setOrder`, `arrived`, `guardSpot`, `updateHunt`,
  `updateShip` and what it calls, `orders.js`'s `leadPoint`, and the path finder filing the units in ships' way as the
  step begins and asked each ship's way): the same on 25,000 random databases and setups whose ships are given orders of
  every kind, queued and kept, in formations, at targets, friends and points, guard, hunt and idle among the other
  steps, 30,194,710 checks. And the eighth, weapons and the shots they launch (`updateWeapons`, `updateTurret`,
  `hardpointTarget`, `aimHardpoint`, `canBear` and the firing arc, `fireHardpoint`, `launch`, the places a ship keeps
  that shots lead by, and the ion cannon and lucky shots of `abilities.js`): the same on 25,000 random databases and
  setups whose hardpoints and own weapons fire every category of projectile, by their rules, at targets ordered and
  their own, 33,996,380 checks with 5,310 shots compared. And the ninth, the shots' flight and what they strike and set
  off (`updateProjectiles`, `makeHitGrid`, `shotStrike`, `shotStruck`, `shotFliesOn`, `shotEnded`, `areaDamage`,
  `delayed`, `detonate`, `instantHeal`, `ionHit`, `ionStun` and `launchPoint`, and the barrage, cluster bombs, blasts,
  laser defence and self-destruction of `abilities.js`): the same on 25,000 random databases and setups whose shots
  strike, fall, home, are turned away and shot down, blast, stun and heal, every shot in flight compared after each
  turn, 34,022,196 checks. And the tenth, squadrons and what units keep (`Squad`, `spawn`'s squadrons and companies,
  `companySpaceUnits`, `carryBonuses`, `resolveTarget`, `posOf`, `updateGarrison`, `deploySquad`, `placeStartingSpawns`,
  `bayFlyoutSpot` and `freeSpot`, and a squadron's part in kills, the population, the scan, hunts, abilities and lures):
  the same on 25,000 random databases and setups whose types make squadrons, lone fighters, teams and companies, whose
  units keep them, launch them from their bays and deploy them by hand, and whose squadrons are ordered, attacked,
  guarded and use their abilities among the other steps, 42,447,653 checks; 168 of 179 changes to the port caught, the
  11 missed unable to change a result. A test whose values the reference gave found the scan judging a friend by a
  squadron's first fighter, where the reference judges the squadron; set right. And the eleventh, squadrons' turns
  (`updateSquad` short of escorts, direct control, pilots and hyperspace, `replenish`, `squadPick`, `canFire`, `hurtBy`,
  `closing`, `squadRoute`, `idleCell`, and the dogfight grid's `dogChoose`, `dogJoin`, `dogRemove`, `dogEnemy`,
  `dogAnswer`, `autoAttack` and `attackOver`): the same on 25,000 random databases and setups whose squadrons idle,
  move, guard, hunt, chase, close, run in and fire, are held from opening fire, and are set upon and answer in dogfights
  among the other steps, 42,676,007 checks; 246 of 272 changes to the port caught, the 26 missed unable to change a
  result. Tested offline.
- `crates/paths`, path search and routes ([[Paths]]), begun with the geometry the space search stands on, from
  `pathcore.js`: whether two ships' outlines meet along their steps, where a run meets the circle onto a final facing,
  the time to change speed, the states a search may spend, and the route read back from the search's nodes: the same
  to the bit, with `libm`'s sine, cosine, arc tangent and arc cosine, on 400,000 random cases, 5,264,932 checks. And
  the scene it looks through, filed as `pathworker.js` files it: where moving ships are, the fields a ship steers
  round, the free place nearest a goal, and what a step runs into, plainly and as `findOnce` gathers: the same on
  6,300 random scenes, 422,100 checks. `js::round` is `Math.round`. And the search itself, `engineFind`: its tries,
  budgets and second search with the start loose, and each try's best-first search through time: every route, state
  count and kind the same as the reference's JS on 10,000 random searches of 125,000,000 states, and on 10,400 more:
  random, at the game's constants, at budgets the game never gives, and past 32-bit keys. The reference's WebAssembly
  search, which the game loads in the browser, parts from its JS only on its own two faults ([[Paths]], Found in the
  reference). And `find`, the search and where it finds nothing a detour, a coarse way round over a grid of the map
  flown leg by leg: the same on 10,000 random finds with 2,247 detours, and on 4,000 at the detour's edges, where on
  the 135 the reference never ends the port finds nothing. And what `pathfind.js` reads of the game's data: the
  search's constants, a type's layers, a structure's obstacle offset and how far a ship reaches (`ext`): the same on
  120,000 random cases, 3,227,374 checks. And `pathfind.js`'s path finder as its lockstep mode runs it: the still
  ships it files each step and the moving ships' courses, and where each ship steers along its route, kept, found
  again within the step's searches, or held where a search finds no way: the same on 800 random battles, 872,561
  ships asking their way, 17,259,865 checks. All of `pathcore.js` and `pathfind.js` is ported but the WebAssembly
  search and the route threads, which a room does not need. Tested offline.
- `reference/`: our fork of Empire at War: Browser Edition, pinned at `d708a3a`, where its `lua50.js` is mended to
  run compiled scripts as 5.0 does ([[The Reference's Lua Translation Is Mended]]): the same as 5.0 on 10,999 of the
  12,200 programs with messages set aside, against 5,519 before, the rest Fengari's own ([[Lua]], Checked). The
  fork's tests that need no game pass on the merged change, run here, as the fork runs no checks of its own.
- The [[Port Map]]: all 685 code files of the reference, each with its authority and where its port goes, held whole
  by the repo checks; and its [[Gaps]], the 48 features to fill.

## Next

The formats the rules read are ported, and the first rules crate begun. The comparisons with the reference are kept
in the repository ([[Keeping the Port From Becoming a Mess Is Claude's Call]]); each crate's is made again there when
the crate next changes, and each new port brings its own.

1. `crates/lua`, our own Lua 5.0 machine ([[Lua Machine]], [[The Lua Machine Is Claude's Call]]), in steps, each
   checked against the reference's Fengari path and, where they differ, Lua 5.0 itself: next, the bridge to the
   engine, which comes with `crates/scripts`, once there are engine objects to give Lua: what `print` writes,
   `math.random` from the room's stream (both already the host's), each script's globals their `require`
   (`requireFunction`), and engine objects to Lua and to saved states, holding Lua's values with `keep` as the
   reference holds its references, and each room's limit on bytes in use (`set_memory_limit`), its size not yet
   chosen. Unchecked: how deep source may nest in WebAssembly's stack, where the room runs; 200 levels fit a test
   thread's 2 MiB unoptimised. A table's keys are set in the reference's order: Fengari sets a source constructor's
   list last to first, 50 at a time.
2. The rules crates, a row of the [[Port Map]] at a time, each once what it calls is ported ([[Porting]]): next the
   objects the rules both battles share act on, which the rest of `tactical`'s rows wait for (`retreat.js`,
   `tacticalautoresolve.js`, `tacticalbattle.js`, `tacticalobjects.js`). Every `tactical` row that stands alone is
   ported, and `bounty.js`. The objects' plan is [[Architecture]], The battle's objects: space first, the rows its world
   calls before it (`hitgrid.js`, `shots.js`, `fighterdecide.js`, `fighterflight.js`, `pathcore.js`, `pathfind.js`,
   `bounty.js` and the reading of `abilities.js`, all ported), then the world in slices, each checked against the
   reference's headless battle thread run in Node (`space-world` in `tools/compare`). The first eleven, teams, players
   and spawning, then damage and kills, then bonuses, then a unit's own turn, then abilities in play, then sight and the
   scan, then orders and ships' movement, then weapons and the shots they launch, then the shots' flight and what they
   strike and set off, then squadrons and what units keep, then squadrons' turns, are done ([[Space]], The world); next
   is squadrons' flight (`updateFighter`, `dogfight`, `tail`, `moveFighters`, `centerSquad`, `splitSquad`, and
   `fighterdecisions.js` and `fightermoves.js` driving the ported decisions and flight), then fighters' firing, then
   building and reinforcing, then the rest of the step that runs them (`updateBegin`, `updateEnd`). A hardpoint a player
   sets or aims at comes with the room's commands, and where hardpoints sit and fire from, and the shapes shots strike,
   with models. On the comparison's sixth seed as the ninth slice drew it (case 1,198 counted from 0), a ship of no size
   (Scale_Factor 0) moving has the reference's `stillGood` sweep a step to a route point some 1.8 × 10^11 away, cell by
   cell, some 10^17 cells; the port finishes the case, its sweep testing each ship's own cells over so long a step
   ([[Paths]], Claude's calls). Tested offline. The shape a unit takes from its model and what [[Space]] lists as coming
   with later slices (building, orders, a retreat's and a jump's cover, fields, ion storms) come with the slices that
   first need them. The world calls the path finder as `sim.js` does: `sync` once a step, just after it rebuilds its
   list of solid objects, `next` as each ship moves (`updateShip`), and `trackOf` for a formation's attack; it keeps the
   ships in its own order, which the path finder reads through `Solids`. Letting a ship's route go (`forget`) as the
   step's end drops the dead comes with the step that runs them. Mending what [[Paths]] found in the reference was
   measured: the loop at the goal changes no search seen, the short distance timed from rest 4% of them; both stay as
   the reference has them while the world is checked against it. `spacegunner.js`, `superweapon.js`, `orders.js` and
   `tacticalobjects.js` act on the world's own objects (its firing arcs, time, players, units, launches and the map's
   placed objects), so they come with the slices that make those; of `orders.js`, `leadPoint` is ported, the orders the
   player and the AI give to come with the room's commands and the AI.

Not yet checked against a real install: `gamefs`, `xml`, `text`, `models` and `maps` are tested on files built in
memory. The first check against the operator's copy comes with the bake.

Where the reference still parts from 5.0, it is Fengari's own, as 5.3 does it ([[Lua]], Running chunks): its whole
numbers are 32-bit integers that wrap, so `65536 * 65536` is 0, and it writes `6 / 2` as `3.0`. A battle checked
against the reference parts there; mending it means changing Fengari, left until a check trips on it.

How the port is made is Claude's to decide, aiming to be perfect and better than its source
([[Perfect, and Better Than the Source]]). Lua 5.0.1 to 5.0.3, built from lua.org's releases, are at hand to check
against ([[Lua 5.0.3 May Be Run]]), with a driver in C that runs compiled programs in a fresh state as the machine's
tests run them, and compile sources to compare the machine's compiler with; they live outside git, and a new
session builds them again.

## Open questions

None.
