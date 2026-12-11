# Hand-off

Where the port stands. What each crate does and how it was checked is in its note; this says what is built, what
comes next and what is open.

## Built

Every crate is tested offline, on files built in memory, and checked against the reference's own functions on random
and damaged input; each note's Checked section gives the runs.

- The workspace: `cargo xtask check` runs what CI runs on every pull request and on `main`: the repo checks (files'
  and comments' lengths, the Port Map), format, lints (`clippy.toml` bars platform maths, clocks and the platform's
  float `min` and `max`), tests, the WebAssembly build, and a quick run of every comparison with the reference in
  `tools/compare`; `cargo xtask compare <seed>` runs them in full ([[Porting]], step 6). Each crate's tests sit
  outside it, in `tests/all/`, so they reach only its public items.
- `meg` and `gamefs`: archives, and the game's files from its install and mods in the browser's layer order
  ([[Game Files]]).
- `xml`: the reference's lenient XML reader, compared with its `parseXML`, and the object database
  ([[Object Database]]).
- `js`: numbers and text read as the reference's JavaScript reads them, its `Math` functions and V8's sort
  ([[Reading as the Reference Does]]).
- `text`, `models` and `maps`: strings and unit names, models, animations and particles, and TED maps ([[Text]],
  [[Models]], [[Maps]]).
- `lua`: our own Lua 5.0 machine: chunks read and compiled, run, saved and collected as 5.0 does them, its libraries,
  and a limit on memory ([[Lua]]).
- `game`: each room's seeded random stream, the names dealt to units and the rule mode ([[Game]]).
- `tactical`: every row both battles share that stands alone, bounties, and a side's retreat ([[Tactical]]).
- `paths`: all of `pathcore.js` and `pathfind.js` but the WebAssembly search and the route threads, which a room does
  not need ([[Paths]]).
- `space`: what its world calls (the hit grid, the shots' store, fighters' decisions and flight, abilities as types give
  them), and the world in twenty-four slices, each compared with the reference's headless battle thread
  (`space-world`): sides and units; damage and kills; bonuses; a unit's own turn; abilities in play; sight and the scan;
  orders and ships' movement; weapons and the shots they launch; shots' flight and blasts; squadrons and what units
  keep; squadrons' turns; squadrons' flight; fighters' firing; hyperspace and reinforcing; building; the step (repairs,
  abilities that wait or are used by themselves, the losing sides' bonus, an overrun and the dead dropped); group orders
  (formations, moves, guards and stops, wings, their joining each step, and escorts); attacks and forces (spots off the
  target in rings, the hardpoint aimed at, forces looked at again each step); special weapons (placed in a skirmish,
  fired in pulses, charged again); tactical superweapons (placed, closing on the planet's target, ordered, firing and
  destroying it and the planet); fields (asteroids striking ships, a nebula's hold on abilities, an ion storm's on
  shields, and the points and spots clear of them); swarms (made by buzz droids, chasing, stinging and wearing away);
  players' commands (what each answers, and what a player fires at will); a campaign's battle (set out at its markers,
  its fleets within their caps, lined up, their flagships and riders, the planet's special weapons and the upgrades
  carried, and the result handed back) ([[Space]]).
- `reference/`: our fork, pinned at `d708a3a`, its `lua50.js` mended to run compiled scripts as 5.0 does
  ([[The Reference's Lua Translation Is Mended]]).
- The [[Port Map]]: all 685 code files of the reference, each with where its port goes, and the 48 [[Gaps]].

## The audit

After the eleventh slice the code base was audited for determinism, robustness, the rules and the notes, and what it
found was fixed, each in its own pull request:

- A far cell's count overflowed in `paths` (#69); a deeply nested XML file overflowed the stack (#70); the nearest
  unit's search stopped a cell early (#71); the platform's float `min` and `max` are barred (#72); `cargo xtask
  check` run in one worktree could check another that shares its build folder (#80).
- The space comparison now brings squadrons' wingmen back (#68); reading XML is compared with the reference (#74).
- Tests reach only public items, held there by the compiler (#75), and the reference's own tests' cases come over
  where all their code is ported (#76, #77, #78).
- The notes say what is ported (#67, #73).

What it found that only the room can settle, as the reference has it too:

- The game's data drives loops the reference also runs without bound: a huge `SpacePathingTries`, counts of bombs,
  survivors or starting spawns, or places near infinity make a step run very long. So do survivors that blast in
  their first turn and kill a unit whose survivors do the same, all in one step, and a ship so fast that its route
  runs far off the map, whose sweep then looks through billions of cells; the comparison leaves such cases out
  ([[Space]], Checked). The room is to bound what a mod may ask, or a step's time.
- A room's Lua may use any memory until the room sets its limit (`set_memory_limit`); its size is not chosen.
- A map's terrain takes a cell for each point of its width by its height: 64 K a side asks 1.5 GB, and whether that
  fails depends on the machine.
- Reading XML takes time cubic in a long run of `<`, as the reference's pattern does.
- The space world's public functions take places in its lists as given; the room checks a command before it reaches
  them.

## Next

1. Space ([[Space]], The world): what is left of the world comes with other slices. Players' commands (`commands.js`)
   are ported; reading them off the wire comes with the room and `protocol`. A campaign's battle is set out and its
   result handed back (`campaignbattle.js`); the rest of it (`spacecampaign.js`: treasury, power overrides, the retreat
   asked, victory, whether a planet's fall to a tactical superweapon wins, auto-resolve, the cinematic's jumps,
   `buildGate`), a saved battle's superweapons and the attacker's entry markers come next; firing a superweapon from a
   script with the scripts' host; and gunner seats (`spacegunner.js`) with Space Battlefront. The AI's call-ins
   (`reinforceStep`), its pool of what is built and of those waiting (`aiPool`) come with the AI; `lockedTech` and
   `handOverStation` with scripts. `splitSquad` comes with whatever first calls it; fighters steering round obstacles in
   the world, with models. Where hardpoints sit and fire from, and the shapes shots strike, with models.
   `tacticalobjects.js` comes with the slice that makes what it acts on.
2. Then the rest of `tactical`'s rows, which wait on the battle's objects (`tacticalautoresolve.js`,
   `tacticalbattle.js`, `tacticalobjects.js`; [[Architecture]], The battle's objects). `retreat.js`'s coordinator is
   ported; what each battle answers it comes with the campaign's battle.
3. The scripts' host (`scripts.js`), once the AI is ported (`orders.js` is), and the room's memory limit for Lua
   (Scripts, below).
4. Galactic conquest, into `crates/galaxy`: a parallel session ports it, leaves first, beside the space world; it
   writes where it stands in a section of its own here.
5. The reference's tests whose code is ported only in part ([[Porting]], step 5): their cases come over as the rest
   of their code does. Those whose code is all ported are brought over, but `test-space-asteroid-route.mjs`, which
   reads the game's own maps and waits for the check against a real install.

Not yet checked against a real install: `gamefs`, `xml`, `text`, `models` and `maps` are tested on files built in
memory; the first check against the operator's copy comes with the bake. Nor how deep Lua source may nest in
WebAssembly's stack, where the room runs: 200 levels fit a test thread's 2 MiB unoptimised.

Where the reference parts from 5.0 it is Fengari's own ([[Lua]], Running chunks): its whole numbers are 32-bit and
wrap, and it writes `6 / 2` as `3.0`. A battle checked against the reference parts there; mending it means changing
Fengari, left until a check trips on it.

Lua 5.0.1 to 5.0.3, built from lua.org's releases, are at hand to check against ([[Lua 5.0.3 May Be Run]]), with a
driver in C; they live outside git, and a new session builds them again.

## Scripts

A parallel session ports the script bridge into `crates/scripts` ([[Scripts]]), a pull request a slice.

- Built: the engine's hash order (`enginehash.js`), story flags (`storyflags.js`) and story parameters
  (`storyenums.js`), compared with the reference (`scripts-tables`); the scripts' machine (`LuaVM`): each script's
  globals and `require`, runs, calls, threads, held functions and values to and from Lua (`scripts-bridge`). `lua`
  gained a host value its natives reach (`set_host`) and userdata the host makes, kept in saved states.
  Engine objects on those userdata, with the engine's functions (`scripts-engine`): `lua.js` is ported.
  The campaign's global values (`globalvalues.js`, `scripts-global-values`).
- The host (`scripts.js`), with the AI's plans, the goal system and the space skirmish AI, is being ported by a
  parallel session in the order [[Script Host]] gives.
- Built: the host's frame ([[Script Host]], slice 1): the scripts' index, instances, threads, game scoring and the
  globals that need no world, compared with the reference (`scripts-host`).
- Built: types and positions (slice 2): `typeWrap`, `pos`, `Find_Object_Type`, `Create_Position` and
  `WeightedTypeList`, with `Battle` filled by the space world (`SpaceBattle`), compared with the reference over its
  `sim.js` World (`scripts-types`).
- Built: players (slice 3): `playerWrap`, `Find_Player`, campaign factions, allies and enemies, locked types and
  slicing, compared with the reference (`scripts-players`).
- Built: units, read (slice 4, first part): `unitWrap`'s questions of owner, type, place, health, categories, orders,
  parents and heroes, through `Battle::thing` filled by the space world, and players' stations (`scripts-units`).
  Next: the rest of slice 4 (abilities, energy, weapons and projectiles, hints, pads, bones, the planet, the
  superweapon), then units, ordered (slice 5).
- Not ported, as the room does not need them: `luaTrace` (a debugging log), and the reference's waits for models
  while a script spawns (`whenArt`), which only the browser has.

## Galaxy

A parallel session ports galactic conquest's rules into `crates/galaxy` ([[Galaxy]]), a pull request a slice, in the
order the note gives (Claude's call): the galaxy's record and its leaves; stealth and relations; the economy;
politics; the starting galaxy; production; fleets; fog; invasion; the galactic abilities; victory; then
`galactic.js`'s turn. Battles fought, the AI's rows (`galacticai.js`, `airoute.js`, `galacticforces.js`) and the
story (`ScriptHost`) are left for their own slices.

- Built: the galaxy's record and its leaves (`planetstats.js`, `galacticspeed.js`'s steps, `galacticowner.js`,
  `abilityoverride.js`), compared with the reference (`galaxy-leaves`).
- Built: stealth (`galacticfog.js`'s `effects`, `cloaked` and `strategicStealth`, `galacticspy.js`'s `spyMask`) and
  relations (`galacticrelation.js`), compared with the reference (`galaxy-stealth`).
- Built: the economy (`planetabilities.js`, `galacticeconomy.js`), and `xml`'s `CampaignData`, `galaxy.js`'s
  `loadCampaignData`, compared with the reference (`galaxy-economy`).
- Built: politics (`galacticpolitics.js`), compared with the reference (`galaxy-politics`).
- Built: the starting galaxy (`galaxy.js`'s `startingGalaxy`, `placeStartingForce`, `replaceFirstFleet`, `stampIds`,
  `nameGalacticUnits`, `isHumanFaction`) and technology levels (`galacticproduction.js`'s `setTechLevel`,
  `unlockBelowTech`), compared with the reference (`galaxy-start`).
- Built: production (the rest of `galacticproduction.js`, with `invasion.js`'s `planetAllowsCompany`), compared with
  the reference (`galaxy-production`).
- Built: fleets (`galacticbribe.js`, `humanroute.js`, `fleetretreat.js`, `fleets.js`), compared with the reference
  (`galaxy-fleets`); the AI's route filter (`airoute.js`) is left to the AI behind `AiRoutes`.
- Built: fog (the rest of `galacticfog.js`: each viewer's intelligence, each human's in a game of humans, and what a
  viewer may know of units, owners, incomes and fleets in hyperspace), compared with the reference (`galaxy-fog`).
- Built: invasion (`invasion.js`, `galacticbounty.js`, `raid.js`, `fleetmanagement.js`'s rules, and
  `galacticcorruption.js`'s `ownerChanged`, which invasion calls), compared with the reference (`galaxy-invasion`).
- Built: the battles found (`galacticbattles.js`'s bookkeeping: arrivals, the step's pairs, battles engaged,
  retreats, saves), compared with the reference (`galaxy-battles`). Fighting them waits: auto-resolve
  (`galacticautoresolve.js`) needs `galacticforces.js`'s `strategicPower`, which the Port Map gives to `ai`.
- Built: heroes respawning (`galacticherorespawn.js`) and panels (`panelside.js`), compared with the reference
  (`galaxy-respawn`).
- Built: selling (`galacticsell.js`, with `abilityslots.js`'s `isHero`), compared with the reference (`galaxy-sell`).
- Built: the slicer (`galacticslicer.js`, with production's `raiseTech` and `engineRoll`), compared with the
  reference (`galaxy-slicer`).
- Built: sabotage (`galacticsabotage.js`), compared with the reference (`galaxy-sabotage`).
- Built: the rest of corruption (`galacticcorruption.js`), compared with the reference (`galaxy-corruption`).
- Built: hacking (`galactichack.js`), spying (`galacticspy.js`), destroying planets (`planetdestruction.js`'s
  `destroyPlanet`) and victory's `allied`, compared with the reference (`galaxy-hack`).
- Built: victory (`galacticvictory.js`), compared with the reference (`galaxy-victory`).
- Built: campaign settings (`campaignsettings.js`'s rules), compared with the reference (`galaxy-settings`).
- Built: the black market (`blackmarket.js`), compared with the reference (`galaxy-market`).
- Built: the rest of planet destruction and the ground-activated abilities (`planetdestruction.js`), compared with
  the reference (`galaxy-destruction`).
- Built: ability slots (`abilityslots.js`'s `SLOTS` and `slotFor`), compared with the reference (`galaxy-slots`).
  Slice 11 is done.
- Built: detection (`galacticdetect.js`), compared with the reference (`galaxy-detect`).
- Built: the story's wipes (`galacticobliterate.js`) and pause counting (`galacticpause.js`), compared with the
  reference (`galaxy-obliterate`, `galaxy-pause`).
- Built: a battle waiting for its players (`galacticpending.js`'s rules and vote), compared with the reference
  (`galaxy-pending`).
- Built: each faction's history for the log (`galacticlogdata.js`'s `sampleHistory`, `updateHistory`), compared with
  the reference (`galaxy-history`).
- Built: who a viewer sees in orbit (`orbitpanes.js`'s `fleetStealthed`, `orbitController`, `fleetsVisibleAt`),
  compared with the reference (`galaxy-orbit`).
- Built: base layouts (`baselayoutdata.js`'s rules; swapping markers and their points are the client's), compared
  with the reference (`galaxy-layout`).
- Built: auto-resolve (`galacticautoresolve.js`, on `strategicPower`), compared with the reference
  (`galaxy-autoresolve`).
- Built: the battles fought out (`galacticbattles.js`'s `roster`, `resolve`, `space`, `invade`, `overrun`,
  `resolveFor`, `testSpace`), compared with the reference (`galaxy-fight`).
- Built: the turn's tidying of fleets (`galactic.js`'s `mergeFleets`, `sweepEmptyFleets`), compared with the
  reference (`galaxy-merge`).
- Built: the game the turn runs on (`Game`: the galaxy, its battles, the battle waiting and under way, the pause,
  victory, who is human and acting as whom, and `moveFleet`), laid out as Claude's call; tested offline, compared
  with the turn.
- Built: the battle waiting as the game runs it (`galacticpending.js`'s `begin`, `click`, `resolve`, `fight`, `tick`
  and the vote, `galactic.js`'s `startBattle`), both paths behind the setup's `lone_human`, with the turn's hooks
  (`TurnHooks`, `Told`), compared with the reference (`galaxy-waiting`).
- Built: landing as the game does it (`galactic.js`'s `land`, `computerRaid`, `raidLanding`, and `applyResult` for a
  planet nobody defends), and the battles changing merging the fleets (`galacticBattleChanged`), which the battle
  waiting had left out, compared with the reference (`galaxy-landing`, `galaxy-waiting`).
- Built: the galaxy's step (`galactic.js`'s `simulate`, `checkConflict`, `fireArrival` and the arrival it hands
  `stepFleets`), each row in the reference's order, the AI's step and the story's slots as hooks; an auto-resolved
  outcome now keeps the game busy and paused until presented as the step ends (`presented`), as the reference's does,
  compared with the reference (`galaxy-simulate`).
- Built: the room's step (`galactic.js`'s `netStep`: the story's step as a hook, `simulate` unless paused, busy, held
  or over, the battle waiting's `tick`, ids, then `presented`), not stepping a paused game of humans, as its pump does
  not, compared with the reference (`galaxy-simulate`).
- Built: the orders (`galacticnet.js`'s `runCommand`, `galactic.js`'s `execute`, and `fleetmanagement.js`'s
  `dropOverviewUnits`, which changes the galaxy and runs by the drop order, its Port Map row mended): move, transfer,
  embark, land, drop, build, cancel, slot, marker, the base layout's, sell, battle, left and pop caps, typed
  (`Order`, `Answer`) with the wire left to `protocol` (Claude's call), compared with the reference
  (`galaxy-orders`).
- Built: the rest of the orders (`runCommand`'s `panel`, through `Game::offer_panel` and `Game::panels`, and the
  story's `select`, `zoom`, `ui`, `dialog`, `choice` as hooks), the dialogs a game of humans waits on
  (`holdForDialog`, `dialogDone`) and the takeover as a player leaves (`takeOver`), compared with the reference
  (`galaxy-orders`). Corruption's draws of units to spend are made only where a story runs, as the reference's are.
- Built: a battle waiting holds its companies by mark (`Held`), found wherever fleets merge or sweep them, as the
  reference holds the records; compared with the reference (`galaxy-orders`, `galaxy-battles`, `galaxy-landing`,
  `galaxy-simulate`, `galaxy-waiting`).
- Built: a space battle's record (`galactic.js`'s `battleSetup`, its `campaign`'s sides, units, station, orbital
  structures, upgrades, planet's owner and superweapons), compared with the reference (`galaxy-setup`). The story's,
  snapshot's, view's and players' parts wait, and `landBattleSetup`.
- Built: a fought space battle's result applied (`galactic.js`'s `applyResult` for space, `applyTacticalCredits`,
  `battleTally`, `battlepowers.js`'s `takeBattlePowers`), compared with the reference (`galaxy-result`). The story's
  parts and a land battle's wait.
- Built: a land battle's record (`galactic.js`'s `landBattleSetup`: the companies sent, held or named, and leading,
  the defender's garrison, structures, structures left and technology, the owners in orbit, the bombing run, and the
  sides on the map by `myTeam`); `Game::battle_setup` now gives `BattleSetup::Space` or `BattleSetup::Land`, compared
  with the reference (`galaxy-land-setup`).
- Next: a land battle's `applyResult`, the room joining galaxy's battle records to space's and land's;
  `save` and `result` wait on the room's saves and the battle rooms. Found while porting the orders and `simulate`:
  - `step_politics_with` finds the fleets in orbit again after a capture's merge; the reference counts a merged
    fleet twice for the planets after (Claude's call, in the note).
  - The AI's production hooks (`productionHooks`) are not asked yet; the AI's session adds them to `TurnHooks`.
  - Fault runs: build `compare` in the dev profile; release rebuilds take about ten minutes each here. One comparison
    runs alone on a cases file with `cargo run -p compare -- cases <name> <file>`; touch a file restored after a
    fault, or Cargo keeps the fault built in.

## Land

A parallel session ports land battles into `crates/land` ([[Land]]), a pull request a slice, leaves first: the tables,
the ground, surfaces, land paths and zone routes, then the world in the order the note gives (Claude's call).

- Built: the tables (`landtables.js`'s `loadLandTables`, `xml`'s `LandTables`), compared with the reference
  (`xml-land-tables`).
- Built: the ground (`terrain.js`'s `heightAt` into `maps`, `terraindig.js`'s `craterFor`, `digGrid` and `addCrater`
  into a new `crates/land`), compared with the reference (`land-ground`).
- Built: surfaces (`landsurface.js`'s `surfaceAt` and `surfaceEffect`), compared with the reference
  (`land-surfaces`).
- Built: land paths (`landpath.js`'s `LandPaths`, into `paths`), compared with the reference (`paths-land`).
- Built: zone routes (`landzones.js`'s `LandZonePaths`, into `paths`), compared with the reference (`paths-zones`).
  The AI's threat (`zoneThreat`) comes with the AI.
- The leaves are done. Built of the world: what a type gives a unit (`land.js`'s helpers on types), compared with the
  reference with `land.js` loaded whole (`land-types`).
- Built: the world as it starts (sides, teams, unit caps, the ground's grid), squads and their totals, units so far,
  compared with the reference's constructor (`land-world`).
- Built: the ground's rooms (`rooms`, `maskOf`, `needOf`, `isOpen`, `nearestOpen`), the part of slice 7 that `spawn`
  calls, ported first, compared with the reference's constructor (`land-rooms`).
- Built: spawning (`spawn`, `nearestFree`, `unloadGrid`), each model's box taken from the room (Claude's call),
  compared with the reference's own `spawn`, every model served empty (`land-spawn`). Slice 6 is done but what later
  slices give a member (Land, Spawning).
- Built: the ground as it changes (`occupy`, `vacate`, `reKind`, `shieldCover`, `groundChanged`, rooms and openness
  kept until it changes, `openness`, `clear`), compared with the reference's constructor (`land-grid`).
- Built: routes (`route`, `reaches`, `moveGoal`, `sameZone`, `moveStart`, `reroute`, `repath`, `repathSome`), the
  first part of slice 8, compared with the reference's constructor (`land-routes`).
- Built: sight (`teamSight`, `sightOf`, `sightLine`, `firedOn`, `updateSight`, `markViewCells`, `viewFogged`), slice 9,
  a view kept for each player (Claude's call), compared with the reference's constructor (`land-sight`).
- Built: capture points (`addPoint`, `updatePoints`, `pointLead`), population (`popCap`, `popUsed`,
  `cantReinforce`) and the economy (`incomeMod`, `incomeShares`, `losingTeamBonus`, `updateEconomy`'s streams and
  heals), slice 10, with points' eyes in sight, compared with the reference's constructor (`land-economy`,
  `land-sight`). Structures' streams and heals as read when built, the queues and sites `updateEconomy` counts down,
  `popPlanned` and points' pads and capturable structures come with build sites (slice 17).
- Built: the weather (`setWeather`, the step's turn for it, `wxOf`, `sightMod`), combat modifiers (`addCombatMod`,
  `dropCombatMod`, `rescaleCombat`), energy (`energyOf`, `serviceEnergy`), bonuses (`bonusSource`, `carryBonuses`,
  `dropCarried`, `refreshBonuses`, `syncCombatBonuses`, and spawning's calls of them) and the surface under each unit
  (`tickSurfaces`), slice 11, compared with the reference's constructor (`land-combat`, `land-spawn`). Burns are given
  back for the step to deal (Claude's call). `wxSpread`, `fireDelay` and `canShoot` come with firing; `grant`'s
  weatherproofing with upgrades; `unpowered` with the base.
- Built: choosing a foe (`enemy`, `targetEnemy`, `foesNear`, `edgeMost`, `barred`, `pickFoe`, `nearestFoe`,
  `priorityFor`, `healthShare`, `canFireNow`, `beats`) and the damage units track (`trackDamage`, `damageTrack`,
  `attackedBy`, `timeToKill`, `sticky`, `rethink`), slice 12, compared with the reference's constructor
  (`land-targeting`). `attack`, `retaliate` and `advance` order the squad, so they come with orders (slice 16,
  Claude's call); whether the line to a foe is clear (`shotBlocked`) with firing.
- Next: slice 13, damage and death ([[Land]], The order). The rest of slice 8 needs squads' boxes and orders
  (formations, slice 16), so it comes with them. Stamping a footprint comes with structures (slice 17) and wrecks
  (slice 13), its shapes with models; whether the room paves the terrain (`resurface`, client paint) with structures.
  The step (slice 22) settles the bonus count (`bonusSeen`) against units leaving the list. Firing (slice 14) brings
  `wxSpread`, `fireDelay`, `canShoot` and `shotBlocked`; upgrades (17) `grant`'s weatherproofing; the base (19)
  `unpowered`.

## AI

A parallel session ports the computer players into `crates/ai` ([[AI]]), a pull request a slice, galactic AI first, in
the order the note gives (Claude's call).

- Built: the strategic weights (`galacticforces.js`'s `strategicCategories`, `strategicPower`, `tacticalPower`,
  `startingSpawns`, `factionRelated`, `orbitBlockaded`), into `crates/galaxy` (`strategic`), so auto-resolve may use
  them, compared with the reference (`ai-forces`).
- Built: `crates/ai`, with the AI's picture of forces (`GalacticForces`) and weighted type lists
  (`evaluatetypelist.js`), compared with the reference (`ai-picture`).
- Built: the AI's network of routes (`galacticnetwork.js`), compared with the reference (`ai-network`).
- Built: the AI's routes (`airoute.js`): `AiRoute` fills the galaxy's `AiRoutes` hook, and `reach_list`, compared with
  the reference (`ai-route`).
- Built: the budget (`galacticbudget.js`), compared with the reference (`ai-budget`).
- Built: the equations every AI reads (`landbrain.js`'s parser and `Reason`), compared with the reference
  (`ai-equations`).
- Built: `landbrain.js`'s files (the brain, players, difficulty adjustments, hint sets), compared with the reference
  (`ai-brain`).
- Built: what the space AI perceives (`spacebrain.js`), over a view of the space world, compared with the reference
  (`ai-space-mind`).
- The space skirmish AI (`ai.js`), the goal system (`landgoals.js`, `spacegoals.js`) and the AI's plans
  (`aiplans.js`) come with the scripts' host ([[Script Host]]), in the Scripts session. The land perceptions (`landbrain.js`'s `Mind`) wait for the land world.
- Waits: the free store, planning and the galactic AI (`galacticfreestore.js`, `galacticplanning.js`,
  `galacticai.js`) run the AI's Lua through the galaxy's story host (`galacticstory.js`), `scripts`' and not ported
  ([[AI]], Claude's calls).

## Open questions

- Galaxy: whether a lone human's battle waits on the reference's single-player prompt (the galaxy paused, no time
  limit) or its network vote (a vote of one, timed by AutoResolveVoteDefaultTimeOut).

- How much memory a room's Lua may use.
- Whether a room bounds what a mod's data may ask, or the time a step may take.
