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

## Players

`Battle` gives the host the battle's players by number (`players`, the neutral side apart), each as scripts read
them (faction, team, name, credits, difficulty, technology level, the adjustment to credits given), and lets it set
their credits, lock types to them and move them between teams. `HostSetup` says whether the battle is a campaign's
and played over the network, and who plays at this screen.

- **A player** (`playerWrap`) is one object for each, the same each time, named by their faction. It answers
  `Get_Faction_Name` in capitals; `Get_Name`, their name or else their faction's; `Get_ID`; `Is_Human`; `Is_Neutral`
  for the neutral side, a number below 0 or a faction that says it is neutral; `Is_Enemy`, neither neutral and on
  other teams; `Is_Ally`, on one team; `Get_Credits`; `Get_Tech_Level`; `Get_Difficulty` (`Easy`, `Hard`, else
  `Normal`); `Get_Enemy`, the first of the battle's players on another team where neither is neutral. `Give_Money`
  gives `+amount`, or 0, a gift multiplied by the setup's adjustment. `Retreat` gives no, and `Select_Object`,
  `Release_Credits_For_Tactical` and the switches the land battle and the galaxy read do nothing, as in a space battle.
  `Get_Space_Station` comes with units.
- **Finding a player** (`Find_Player`), by name in capitals: `LOCAL`, over the network the first human player or else
  the one at this screen, else the one at this screen; `NEUTRAL`; `HOSTILE`, where the battle has an enemy of all;
  else the battle's player of the faction, else, in a campaign's battle, a faction the database has, else the neutral
  side for `HOSTILE`.
- **A campaign's faction with no player** (`campaignPlayer`) is the host's own, numbered from 1000 in the order found,
  the same each time: no credits, level 0, a team of its own, difficulty `Normal`.
- **Allies and enemies** (`relate`): each relation is kept. Between two of the battle's players (numbers 0 and up),
  a player made an ally by one they made an ally is moved to that one's team; an enemy on the player's team is moved
  to a new team of their faction, numbered by its place.
- **Types locked** (`Lock_Tech`, `Unlock_Tech`) are the world's own for its players (what building reads) and the
  host's for a campaign's faction; types unlocked are the host's. A type is locked to a player where it is locked to
  them, or locked at first and not unlocked for them; it is affiliated with a player whose faction its Affiliation
  names, in any case.
- **A type to slice** (`Give_Random_Sliceable_Tech`): of the types locked at first, open to the slicer, of the
  player's faction, not unlocked for them and of their level or below, each weighed by one over its slicing cost at a
  single's precision, one is drawn from the room's stream as the reference draws it. Where there are two or more it is
  unlocked; where one, the player's level is raised by one, to 5 at most; where none at level 0, the level is raised
  to 1 and the draw made again. Raising the level of the battle's own player raises the reference's error, as its
  players' level is worked out, not set; a campaign faction's is set, and the types of a lower level unlocked. A type
  given is a new object, not the one `Find_Object_Type` gives.

### Claude's calls, for the owner to change

- Whether a room's battle is played over the network (`net`), and who plays at its screen (`human`), are the room's
  to give the host; `LOCAL` follows the reference's rule for each.
- What the host keeps of players (relations, types unlocked, a campaign faction's locked types and level) is kept by
  the host, not the world, as nothing in a space battle but scripts reads it.

### Checked

Compared with the reference's `ScriptHost` over its space world (`scripts-players`), on random teams and players
(humans, credits, names, difficulties, adjustments, campaign levels), factions neutral or not and types to slice
written every way, in campaigns and skirmishes, over the network and not: game scoring's script finds players by role
and faction in any case, padded and missing, asks every question, gives money of every kind, makes allies and enemies,
locks and unlocks types and asks types of players, and draws types to slice; each player's team, credits and locked
types, and the teams, are compared at the end. Seeds 2, 3 and 4 at 2,000 cases and seed 5 at 5,000: no difference.
The reference's host loads each player's space brain without waiting, and the comparison lets it finish before the
next case's database is read, as a brain found then leaves the reference remembering a faction missing.

Faults, each put in and taken out alone (`scripts-players`, seed 1 at 100 cases and seed 5 at 5,000): of 26, 23 are
found at 5,000 and 19 at 100. Found: a faction's name not in capitals, a faction's neutrality ignored, enemies among
neutrals, money not adjusted, money taken adjusted, money not a number kept, `Hard` read as `Normal`, `LOCAL` not the
first human over the network, `HOSTILE` not the neutral side, a campaign's faction found outside a campaign, campaign
factions and players made again each time, allies joined one way, enemies never moved, relations not kept, a type
unlocked still locked, a team left for the neutral one, slicing past the player's level, the wrong error for a battle
player's level, one type to slice unlocked and not raised, unlocked types sliced again, any faction affiliated and a
type unlocked still read as locked. Not found: a player as their own enemy, which no result can show (a player is on
their own team); and slicing weights at a double's precision and a draw divided by 32,768, which change a pick only
on a draw's boundary.

## Units, read

`Battle` gives the host a unit or squadron by its number (`thing`), as its questions read it: its type, owner (a
build pad's holder, else its player), place, whether it is dead and selectable, its order, what holds it, and its
members, a squadron's live fighters or else the unit itself, each with its health, shields, damage by the second,
target, engines, fields, jump and speeds; and the live station of a player's team (`station`). The space world fills
both (`SpaceBattle`).

- **A unit or squadron** (`unitWrap`) is one object for each, the same each time, named by its type. `ScriptHost`'s
  `object` gives it to the room, as the reference's `wrap` does for the battle's events. It answers: `Is_Valid`
  while it lives, a squadron while it has fighters; `Get_Owner`; `Get_Type` and `Get_Game_Scoring_Type`;
  `Get_Position`, at height 0 where it has none; `Get_Hull` and `Get_Health`, its first member's share of health;
  `Get_Shield`, that member's share of shields, 0 without any; `Get_Rate_Of_Damage_Taken`, the health and shields
  that member lost by the second since the last call, measured again no sooner than 0.05 seconds after;
  `Is_Category`, of its first member's type and the categories sharing their bits, named in capitals and split at
  bars; `Has_Property` of that type; `Get_Parent_Object`, a fighter's squadron, else the unit that launched it;
  `Get_AI_Power_Vs_Unit`, AI_Combat_Power by the share of health; `Can_Garrison_Fire`; `Contains_Hero`, among its
  members; `Get_Contained_Heroes`, a squadron's live heroes, none for a unit; `Get_Attack_Target`, what its attack
  order is on, else what its first member is set on, while that lives, a fighter given as its squadron;
  `Has_Attack_Target`; `Has_Active_Orders`, under any order but idling; `Are_Engines_Online`; `Get_Distance` on the
  plane, 1e9 to what is no place; `Get_Time_Till_Dead`, what its live members have left, shields included, over the
  damage they take by the second, 1e6 where none, 0 where none lives; `Is_Selectable`; `Is_In_Nebula`,
  `Is_In_Asteroid_Field` and `Is_In_Ion_Storm`, any member; `Get_Contained_Object_Count`, a squadron's fighters, 0 for
  a unit; `Get_Parent_Mode_Object_ID`, its number; `Can_Move`, a live member not jumping in with a speed; and the
  missile shield's and laser defence's questions of its type. The garrison's questions answer no and none, as the
  space battle has no garrisons. A method it lacks does nothing, as for every object.
- **A position's distance** (`Get_Distance`) is now to units too, and a player's station (`Get_Space_Station`) is
  given.

### Claude's calls, for the owner to change

- Slice 4 comes as two pull requests: these questions, then those of abilities, energy, weapons and projectiles,
  hints, build pads, bones, the planet and the superweapon.
- The host reads the battle afresh at each question, as the reference reads its objects' fields. Once the battle no
  longer holds a unit, the host answers from what it last read of it, dead; the reference's object keeps the fields
  it had when it was dropped, which differ where they changed after the last question. The battle's events (slice
  7) tell the host of each death.

### Checked

Compared with the reference's `ScriptHost` over its space world (`scripts-units`), on random databases of ships, a
station, fighters and a squadron (behaviours, speeds, health, shields, categories with bits, combat power, garrison
guns, heroes, properties, projectile categories and engine hardpoints written every way) and units of each made for
both players and the neutral side: each is handed to game scoring's script, and over up to five rounds of the
battle's time units are damaged, killed, ordered, set on targets, put in fields, lose their engines, are made
unselectable, given carriers and lose all their fighters, served at rates from 0.05 seconds, while the script asks
every question with arguments of every kind, each unit's damage every round, and players' stations. Seeds 2, 3 and 4
at 2,000 cases and seed 5 at 5,000: no difference.

Faults, each put in and taken out alone (`scripts-units`, seed 1 at 100 cases and seed 5 at 5,000): of 34, 30 are
found at 5,000 and 21 at 100. Found: hull as health, not its share; shields' share without shields; damage measured
after 0.5 seconds, below 0, or without shields; categories trimmed at both ends, without their bits, or in their
case; a carrier before a squadron; power without health; garrison guns at 0; named heroes only; a unit holding
itself as a hero; a fighter attacked not given as its squadron; a dead target given; the first member's target before
the order's; guarding as no order; engines of an empty squadron online; a distance of 1e8 to no place, or with the
height; a property of the squadron's type; time till dead without shields, or 1e9 where no damage is taken; every unit
selectable; a nebula read of the first member only; a unit holding one; moving by speed alone; a dead station given;
an object made again each time; a squadron's type as its first member's. Not found: the last measure of damage kept
over a call too soon, as no two services come within 0.05 seconds and no damage falls between calls in one; a
squadron's carrier as its parent, as the comparison launches none; an empty squadron valid, as a squadron dies with
its last fighter in space; a build pad's holder ignored, as the comparison makes no pads.
