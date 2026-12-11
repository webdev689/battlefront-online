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

## The host's frame

`ScriptHost` runs on a world through `Battle`: its time, the room's random stream, which the world and Lua's
`math.random` share, and whether it is a land battle. The world is shared (`Rc<RefCell<_>>`), as the host's functions
for scripts reach it while a script runs.

- **The scripts' index:** each file under every tail of its path below `SCRIPTS`, without `.LUA`, `/` between
  folders; the library's files first, and the first file to claim a key keeps it. `require` and the host find a
  script by its key.
- **Instances:** a script the host runs, in globals of its own holding `Script` (its name), `ThreadValue` (values of
  the thread running, or of the script), `Create_Thread` (numbered from 1 for each script, -1 where the function is
  missing; `Is_Thread_Active`, `Kill`) and `GetEvent` (the events waiting, their parameters). Starting one runs its
  file and its `Base_Definitions`; an error in either ends it and is kept as `load: ` or `Base_Definitions: ` and the
  message. It is served each `ServiceRate` seconds (1 where it is none or 0, at least 0.05), its main thread
  resumed, then each of its threads with the value it was created with; a thread that ends, fails or yields false is
  let go, its error kept as the script's `(thread)`. A script ends when its main ends, fails or yields false, or it
  called `_ScriptExit`.
- **A thread killed** is taken from the script's list at once, but a service under way resumes it still, as the
  reference's goes through a copy of the list; it is let go when the service ends. The one running cannot be killed.
- **The step** (`update`): instances waiting are started, two a step at most, each served first after a random
  part of 0.3 seconds; instances running are served at their next time. Once more than 64 are kept those over are
  dropped from the list.
- **Game scoring** (`GAMESCORING`) is the battle's own instance where the game has the script. It is told the mode
  starting with the map's name, and later the battle's events (`tell`); what it is told before it starts, 400 calls
  at most, is told once it does. `prime` starts it before the battle.
- **The globals** that need no world: the engine's functions the reference leaves doing nothing (`NATIVES`) until a
  later global replaces one; `Thread` (`Kill`, `Kill_All`, `Get_Current_ID` of the script running); `GameRandom`
  (a whole number from the first to the second, `Free_Random` alike, `Get_Float` from 0 and 1 by default);
  `DiscreteDistribution` (values drawn by weight, negative weights as 0); `StringCompare` in capitals;
  `GetThreadID` (0); `_ScriptExit`; `GetCurrentTime` and its `Frame`; `GlobalValue` (the campaign's values, by
  name as text); `_CustomScriptMessage` (lines kept by file, 20,000 at most); `Get_Game_Mode`.
- **Values from scripts** are read as the reference's JavaScript reads them: names as `String` writes them (nil as
  `undefined`, a list joined by commas, a table of another kind as `[object Object]`), numbers as `+value` reads
  them, and a bound of `GameRandom` that is text joined to the sum rather than added. Where the reference keeps
  nothing (`undefined`), a script is given no value, not nil.

### Claude's calls, for the owner to change

- A step's time budget, the slow-script log and the debugging report (`missing`, `report`) are not ported; nor what
  waits for a script's file, as the room reads them all first.
- The host takes the world as `Rc<RefCell<_>>`, which the battle and the host's functions share.

### Checked

Compared with the reference's `ScriptHost` (`scripts-host`): game scoring's script written at random with library
scripts it requires, started by `prime` or a step, served over up to 40 steps of six lengths, and told calls; its
statements draw numbers, keep values, read the time, create, test and kill threads, take events, call the engine's
functions that do nothing, yield, exit and raise errors, writing what they find. Seeds 2, 3 and 4 at 2,000 cases
and seed 5 at 5,000: no difference.

Twenty-four faults put in on purpose, twenty-three caught by seed 5's 5,000 cases, nineteen by seed 1's quick run:
`GameRandom`'s range a number short; `Get_Float` to 0 by default; a distribution sampled below its weight, not at
it, or with negative weights kept; no least rate, or a fallback of half a second; a start without its draw; a thread
or the main thread yielding false kept; a killed thread not resumed in the service under way; the running thread
killed; `_ScriptExit` ignored; a thread's errors not named apart; what scoring is told before it starts dropped;
`StringCompare` by case; `Frame` floored; a thread's values the script's; nil keys of `GlobalValue` as empty; an
unnamed `_CustomScriptMessage` file named; `.TED` kept on the map's name; the library's files last; threads numbered
from 0; a failed `Base_Definitions` kept. Starting three a step rather than two cannot change a result while scoring
is the only instance; the objects' scripts bring more.

## Types and positions

The host runs on the space world through `SpaceBattle`: the world (`sim.js`'s `World`) and the object database its
types come from. `Battle` gives the host the database and the battle's rules (`tacticalRules`); a battle without a
database has no types.

- **A type** (`typeWrap`) is one object for each type of the database, the same each time scripts are handed it, so
  scripts may compare them. It is named as the database writes it (`tostring`) and answers: `Get_Name` in capitals;
  `Is_Hero` where its CategoryMask holds `HERO`; `Get_Combat_Rating`, its power in a tactical battle
  (`tacticalPower`, [[AI]]), worked out once for the battle; `Get_Score_Cost_Credits`, `Get_Min_Range` and
  `Get_Tech_Level`, 0 where none; `Get_Max_Range` from Targeting_Max_Attack_Distance, else Max_Attack_Distance,
  else 800; `Get_Build_Cost` from Tactical_Build_Cost_Multiplayer, else Build_Cost_Credits; `Get_Tactical_Build_Cost`
  by the battle's rules (`tacticalCost`, [[Tactical]]); `Is_Affected_By_Missile_Shield` for projectiles of the
  rocket categories and `Is_Affected_By_Laser_Defense` for those and missiles, the category trimmed and in any case;
  `Is_Valid` yes and `Is_Obsolete` no. A method it lacks does nothing, but `Get_Type`, which it has not.
- **A type's questions of a player or a unit** answer as the reference's do while scripts hold neither:
  `Is_Affiliated_With` no, `Is_Build_Locked` from Build_Initially_Locked, `Get_Bribe_Cost` 0, which the space world
  always gives as it has no bribes. They come to ask players with players (slice 3).
- **Finding a type** (`typeOf`): a type the host made, or the name a value is written as (nothing where it is false,
  0, nil or empty), trimmed and in any case. `Find_Object_Type` gives the type, or nothing.
- **A position** (`pos`) is a new object each time, holding `x`, `y` and `z`: `Get_XYZ` gives the three,
  `Get_Distance` the distance on the plane to another position (1e9 to what is not a place; units and forces come
  with their slices), `Get_Game_Object` nothing, `Is_Valid` yes. `Create_Position` keeps a number as given, NaN and
  infinity included, and reads anything else as JavaScript's `+value`, 0 where that is not a number or 0.
- **A weighted list** (`WeightedTypeList.Create`) holds types with weights and the names of no type as kinds, in
  capitals and trimmed, each weight `+weight` or 0. `Parse` takes a list of names, each weighted by the weight at its
  place in a list of weights or by the one weight given; or text split at commas, each part weighted by the weight at
  its place in a list, or else names and weights in turn. `Add_Type` adds one; `Get_Count` counts the types;
  `Get_Weight` gives the first weight of a type, 0 for none; `Get_Type_At` the type at a place from 1, nothing at a
  place that is no whole number in the list. The kinds are read by `EvaluateTypeList` (slice 7).

### Claude's calls, for the owner to change

- `SpaceBattle` lives in `scripts`, so `space` needs no change; the database is shared with it (`Rc`).
- The caches `tacticalPower` keeps for the database's life are kept by the host, for the battle.
- The reference's own fields of its objects (`__type`, `__pos`, `__wrap`, `__name`), which scripts may read, are not
  given; nor is a table holding `__pos` or `__type` read as a position or a type, as the reference reads it.

### Checked

Compared with the reference's `ScriptHost` over its space world (`scripts-types`), on random databases of six types
(members, categories, powers, ranges, prices, technology levels, projectile categories and locks written every way,
some types variants of others) and random rules: game scoring's script finds types by names in any case, padded,
missing, of no text and by the objects found, compares them, asks each question with arguments of every kind, makes
positions of numbers and of what is no number, reads their places and distances, and fills weighted lists from lists
and text. Seeds 2, 3 and 4 at 2,000 cases and seed 5 at 5,000: no difference.

Twenty-four faults put in on purpose, twenty-two caught by seed 5's 5,000 cases, seventeen by seed 1's quick run: a
type's name not in capitals; a hero found by `HER`; its rating its strategic power; a range of 700 by default, or
without Max_Attack_Distance; a build cost without Build_Cost_Credits; a price by the default rules; laser defence
without missiles; a type locked by default; a type made again each time; names that are false read as text; a
coordinate not a number kept; a distance of 1e8 to what is no place, or with the height; `Get_XYZ` without the
height; a weight not a number kept; text's pairs taken one by one; a list's names given the one weight; `Get_Type_At`
from 0, or at a fraction; a type without `absent`; the last weight of a type found. A projectile category not
trimmed cannot change a result, as the database trims every value it reads; nor kinds not trimmed until
`EvaluateTypeList` reads them.
