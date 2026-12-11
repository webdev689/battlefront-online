# AI

The computer players: `crates/ai`, which the room runs for each side the AI plays ([[Architecture]], Rules), and the
strategic weights in `crates/galaxy` that the AI, auto-resolve and the story share. So far the strategic weights, then
the AI's picture of forces and weighted type lists, then its network of routes, then its fleets' routes, then its budget, then the equations every AI reads, the AI's files and what the space AI perceives; this note
holds the order the reference's rows come over in, and a section for each slice ported.

## What the AI rows call

The galactic AI (`galacticai.js`'s `GalacticAI`) is stepped by the galaxy's turn. It reads its player's AI files,
builds a picture of the galaxy's forces (`galacticforces.js`'s `GalacticForces`), weighs goals and plans them
(`galacticplanning.js`), splits its credits (`galacticbudget.js`), routes fleets over its own network
(`galacticnetwork.js`, `airoute.js`) and moves what no plan holds (`galacticfreestore.js`). The space and land AI
(`ai.js`, `aiplans.js`, `spacebrain.js`, `spacegoals.js`, `landai.js`, `landbrain.js`, `landgoals.js`) run in battles.

What each galactic row imports (leaves first):

- `galacticforces.js`: the database, `galaxy.js`'s `forceKind`, `galacticowner.js`'s `shipOwner`. Its weights are read
  by auto-resolve (`galacticautoresolve.js`), the story (`galacticstory.js`), the scripts' host (`scripts.js`'s
  `tacticalPower`), planning and the free store.
- `evaluatetypelist.js`: `galacticforces.js`'s `strategicCategories` and `factionRelated`.
- `galacticnetwork.js`, `galacticbudget.js`: the database alone.
- `airoute.js`: `galacticrelation.js`, `galacticbribe.js`'s `controllerOf`; `fleets.js` calls it through `AiRoutes`.
- `galacticfreestore.js`: `galacticforces.js` and the galaxy's rows.
- `galacticplanning.js`: all of the above and much of the galaxy.
- `galacticai.js`: planning, the budget, the forces, and `landbrain.js` and `landgoals.js`.
- `landbrain.js`: the database, the game's files and the random stream alone; the story (`galacticstory.js`), the
  space AI (`spacebrain.js`) and the galactic AI read its equations.
- The free store, planning and the galactic AI run the AI's Lua through the galaxy's story host
  (`galacticstory.js`'s `GalacticStoryHost`: its machine, its players and objects for Lua, its saved state), which is
  `scripts`' and not ported; the host reads `landbrain.js` and `galacticai.js`'s `level` in turn.

## The order

Claude's call, for the owner to change: each slice a pull request, ported before what calls it, each compared with the
reference's own functions on random cases, as the galaxy is.

1. **The strategic weights:** `galacticforces.js`'s `strategicCategories`, `strategicPower`, `tacticalPower`,
   `startingSpawns`, `factionRelated` and `orbitBlockaded`, into `crates/galaxy`, as auto-resolve waits on them.
2. **The AI's picture of forces:** `galacticforces.js`'s `GalacticForces`, with `evaluatetypelist.js`, starting
   `crates/ai`.
3. **The network:** `galacticnetwork.js`.
4. **Routes:** `airoute.js`, behind the galaxy's `AiRoutes`.
5. **The budget:** `galacticbudget.js`.
6. **The equations:** `landbrain.js`'s parser and `Reason`, which every AI and the story read; then its files (the
   brain read from the AI's folders, players, difficulty adjustments, hint sets).
7. **The free store:** `galacticfreestore.js`.
8. **Planning:** `galacticplanning.js`, in slices.
9. **The galactic AI:** `galacticai.js`.
10. **Battles' AI:** `spacebrain.js`, `spacegoals.js`, `aiplans.js`, `ai.js`; then `landbrain.js`'s land
    perceptions (`Mind`), `landgoals.js`, `landai.js`.

## The strategic weights

`crates/galaxy`'s `strategic` (`galacticforces.js`'s free functions). A type's members are its Squadron_Units where it
names any, else its Company_Units, those the database has, each as often as named.

- **Categories** (`strategic_categories`): its members' together, else its own CategoryMask's, in capitals.
- **Power** (`strategic_power`): its members' summed at a single's precision, else its AI_Combat_Power at a single's
  precision and at least 0.
- **Kept for the database's life** (`StrategicCache`, the galaxy's `strategic`): each type's categories and power once
  worked out. A type is kept only once its members are; a type met again among its own members' members reads as none
  (no categories, power 0), so which type of a loop is asked for first changes what the others hold, as in the
  reference.
- **Tactical power** (`tactical_power`): a team's (its first Company_Units, else Squadron_Units, member Create_Team)
  is its power times its Max_Squad_Size, made whole, over its members named, held to 0 to 1, each at a single's
  precision; else its power.
- **Spawns** (`starting_spawns`): from the level (at most 5) down, the first Starting_Spawned_Units_Tech_ that names a
  type the database has, as pairs of type and count (0 where not a number); with `exact`, the level alone. A level
  not whole reads a tag named by it (`_Tech_2.5`), as the reference does.
- **Factions' own lists** (`faction_related`): an owner that is a faction holds friendly the owner it was first asked
  for, as written in capitals and untrimmed, and those its Allies name; as enemies those its Enemies name. Kept for the
  database's life, so a faction first asked for as ` Rebel` does not hold `Rebel` its friend.
- **Blockades** (`orbit_blockaded`): the first fleet at a planet, not in a jump and with a unit alive, decides: the
  orbit is held where it or the planet has no owner, or the planet's owner's lists do not hold it a friend.

## The picture of forces

`crates/ai`'s `GalacticForces` (`galacticforces.js`'s class), made afresh from the galaxy; the galactic AI makes it again
when its last is over half a second old. Each planet's lists stand at its place among the planets.

- **Space and ground** (`space`, `ground`): power standing at each planet, each entry its type, owner, power (strategic
  power times its count) and categories. A station brings what it spawns at its owner's technology level (the station's
  own owner where given, else the planet's); each live company in the garrison itself; each live structure counts in
  space where it is a special weapon in space or an orbital structure, by its Space_Or_Garrison_Category, else its
  Garrison_Category, else Capital (split at runs of spaces, commas and bars, an empty word left where a run starts or
  ends, as JavaScript splits), and a ground structure brings its spawns to the ground. Each live unit of a fleet in
  orbit, not in a jump, counts in space as its company where it carries one, of its own owner or else the fleet's, with
  its spawns. A faction's technology is its player's, found in capitals, the last named; 0 where none or not a number.
- **Units and objects** (`units`, `objects`): each live unit of the garrisons, then of the fleets (in jumps and nowhere
  too), with its planet and fleet; the objects add each planet, its station and its live structures.
- **Sums**, each kept by the words the reference keeps it by:
  - `maintenance`: what an owner's ships in fleets cost a frame: Build_Cost_Credits over Build_Time_Seconds, made
    whole, times Production_Speed_Factor (1 where none), over 30, times the type's Maintenance_Cost and the faction's,
    where the time and the cost are some.
  - `total`: the power whose owner the asking owner's lists hold a friend (or an enemy), of any category named (in
    capitals) where some are, at a planet or everywhere.
  - `aggregate`: each planet's total summed, or the most of them and 0.
  - `self_total`: what an owner holds itself, by owner in capitals: its units, planets, stations and structures (dead
    ones too), each counting where of the kind (in space ships, squadrons, orbital structures and special weapons, by
    their strategic categories, the rest by their garrison categories; on the ground companies), and what each spawns
    at exactly the owner's technology level (here its first player's, found in capitals), in space or on the ground
    alike.

## Weighted type lists

`types_present` (`evaluatetypelist.js`'s `typesPresent`, the scripts' `EvaluateTypeList`): for each entry of a weighted
type list, its types then its categories, whether something of that type, or of a type of that category, stands at a
planet for a faction's opponents: units of the fleets in orbit, not in a jump, whose owner the faction's lists make an
enemy, with the companies they carry; the garrison and structures by their own owner, else the planet's; the station
by the planet's owner. Dead units are passed over. With no planet, none stands.

## The network

`GalacticNetwork` (`galacticnetwork.js`): each side's network of routes, by its faction as named, kept for 3 seconds
of game time and then made again (`matrix`).

- **Jumps' lengths:** between each two planets, in tenths of a unit made whole and kept to 16 bits: along a trade
  route (the last named for the pair) its length over its HS_Speed_Factor (1 where none; 0 gives an endless length,
  which reads as 0), else where within MaximumFleetMovementDistance (100 where none); none otherwise. The planet left's
  type's Layer_Z_Adjust raises the other planet.
- **Planets used:** not in the background, destroyed or restricted, and known: planets reveal themselves, it is
  revealed, or humans play.
- **Weights:** the enemies' power in space at each planet (by the side's own lists), and a station's AI_Combat_Power
  where its owner (its own, else the planet's) is an enemy, over 100, made whole as JavaScript's bitwise operators
  do, shifted into the upper 16 bits, so that strength outweighs any jump.
- **Rows** (`row`): the cheapest paths from a planet over the planets used (Dijkstra's search, ties to the lower
  planet), each jump costing its length and the weight of the planet entered, as 32 bits; a cost past them is held at
  `u32::MAX - 1`. A start not used reaches nothing.
- **Paths** (`path`): the planets from one to another, both with them; a planet to itself is the two; none where the
  side has no AI, either end is missing or no path is found.

## Routes

`AiRoute` (`airoute.js`), which the galaxy's fleets take through their `AiRoutes` hook, and `reach_list`.

- **Statuses** (`status_of`): FRIENDLY_ONLY 0, FRIENDLY_IGNORE_THREAT 1, ENEMY_DESTINATION 2, ENEMY_UNDEFENDED 3,
  SINGLE_HOP_DISCONNECTED 4, ANY 5, then NO_, LOW_, MEDIUM_, HIGH_ and ANY_THREAT 6 to 10, by name in capitals;
  ENEMY_DESTINATION where none is named or the name is none of them.
- **An ally's planet:** its holder (its political holder where one is set, even empty, else its owner) is named,
  allied with the mover (`galacticrelation.js`), and holds it with some strength: 0 for a neutral holder, else its
  political value, 1 where none.
- **Known:** planets reveal themselves, it is revealed, humans play, or the fog has discovered it.
- **Hostile** (`hostile_place`): where a station stands (space level above 0), unless an ally's; else where an enemy
  fleet orbits, not in a jump, not hidden, with a unit alive.
- **Entering** (`penalty`): none at a planet in the background, destroyed, restricted or unknown, or from one unknown;
  0 at a target from ENEMY_DESTINATION up; a planet is acceptable where an ally's, corrupted for a faction that
  benefits from corruption, or in ANY: then 0 in ANY or where not hostile; one not acceptable is passed from
  ENEMY_UNDEFENDED up where not hostile, for 0; else a corrupted planet the faction benefits from costs 100, and none
  other may be entered.
- **First hops held back** (`hop_blocked`): where the hop is controlled (`galacticbribe.js`'s `controllerOf`) by
  another faction, by name trimmed in capitals, in a status below ENEMY_DESTINATION, unless the hop is not the
  destination and the fleet's faction benefits from corruption.
- **Reachable** (`reach_list`): the mover's allies' planets found by spreading over the links from a target, through
  the planets it may use: those not in the background, destroyed, restricted or unknown, acceptable (as above) and
  passable (in FRIENDLY_IGNORE_THREAT or ANY, corrupted for a faction that benefits, or not hostile), or not acceptable
  but crossed from ENEMY_UNDEFENDED up where not hostile. Below ENEMY_DESTINATION a target not an ally's gives none.
  An ally's target that is passable starts the spread; else each usable neighbour in turn starts a region, and
  SINGLE_HOP_DISCONNECTED gives all regions, the rest the largest, the first of equals.

## The budget

`GalacticBudget` (`galacticbudget.js`): a player's credits split among spending categories (named in capitals), and
the rows plans reserve. Sums are kept at a single's precision where the reference rounds them so.

- **Weights** (`weights`): each category named takes its value (at least 0, 0 where not finite) over their sum, or an
  even share where the sum is 0; where the values could not all be worked out every weight is 0 and the budget is
  blocked, admitting only what is free. A category not named falls to 0. A new category or a changed weight marks the
  weights changed. The first complete setting starts each category's total at its share of the player's credits.
- **Cash and income** (`service`): each category's cash is its total less what its rows saved, and its income its
  total income; each row is then funded (`fund`): what it still needs comes from the cash where there is cash, the
  rest drawn from the income over the row's time (or the last cycle's); where that leaves the income below 0 with no
  cash, the row gives back what the income cannot bear.
- **Asking** (`available`, `admits`): a category's cash and its income over a time (within a limit, -1 for none), at
  least 0; it admits a cost its cash and income over the row's time or the last cycle's, the longer, reach.
- **Rows** (`reserve`, `allocate`, `spendable`, `wait`, `pay`, `release`): a row is reserved where its category
  admits the cost, then funded. Plans move what it asks to what it is allotted; it may spend what it saved and holds,
  at most what it is allotted. A payment it cannot make, to the whole credit, raises the least it must hold; one it
  can comes from what it saved first and from the category's total. Released, what it saved and holds returns to the
  category's cash. The waiting share is what it lacks over what it is still owed, by its time.
- **Cycles** (`fiscal`): each category's income is its weight at the cycle's start times the income a second; each
  row saves its share of its category's income (at least a ten-thousandth a second where it saves any), less what it
  still lacks, and the rest of its share, with what the row holds, returns to the category's total; the row's time
  shortens by the cycle. The totals and the spare credits pool, are split by the weights again where they changed,
  and the credits the player holds beyond the pool are shared by weight. Credits gained or lost between cycles are
  shared by weight (`credit_change`).

## The equations

`crates/ai`'s `equations` (`landbrain.js`'s `tokens`, `parse`, `Reason`, `catParam`, `typeParam`).

- **Tokens:** after white space (JavaScript's), a number (digits, a point and digits, or a point and digits), a string
  in quotes, a name (a letter or `_`, then letters, digits, `_` and points, then a part in brackets where it closes),
  or an operator (`>= <= == !=`, then one of `- + * / ( ) < > { } , = #`); reading stops at the first character none
  of these begins.
- **Parsing** (`parse`): comparisons over sums over products over random ranges (`a # b`, one) over signs over
  primaries, each operator binding to the left. A primary is a number, a bracket, a sign, a call (a name, then
  arguments in brackets, named in lower case) or a perception (a name, with parameters in braces, each a token, `=`
  and a token, kept where both are there, the value written as JavaScript writes it); any other token, or none, is 0.
- **Working out** (`Reason`): `*` skips its right side where the left is 0; `/` works out its divisor first and gives 0
  for a divisor of 0; comparisons give 1 or 0; `a # b` draws between them from the room's stream; `clamp`, `max` and
  `min` as JavaScript's `Math` gives them, any other call 0 (its arguments worked out all the same). A perception
  named `Function_Name.Evaluate` (any case) is that equation; any other goes to the side's senses (`Senses`), which
  each AI gives. An equation (`function`) is kept by name and target for the reasoning's life, 0 while it is worked
  out, so a loop reads 0, and 0 where not finite; ZERO and ONE are themselves, REALLYBIG 1000 unless defined, a
  missing one 0. A goal's desire is the most of its functions.
- **Parameters:** a perception's categories (`category_parameter`) are its Parameter_Category values, the part in
  brackets where there is one, split at bars, trimmed, in capitals; its types (`type_parameter`) its Parameter_Type
  values in capitals; names are matched in any case of their plain letters, as JavaScript's patterns match them.

## The AI's files

`brain` and `players` (`landbrain.js`'s `readBrain`, `readGoalFunctions`, `hashOrder`, `aiSets`, `aiPlayer`,
`aiPlayerType`, `extension`, `adjustmentKey`, `difficultyAdjustment`, `aiFreeStore`, `loadHintSets`, and `loadBrain`'s
choice of goal sets). The reference reads these files by regular expressions, not as XML; `brain_text` matches each as
JavaScript's would: its white space, plain letters folded where a pattern is case blind, matches not overlapping.
Comments are taken out first; one left open stays.

- **Files** (`AiFiles`): the game's file keys (paths in capitals with backslashes) and a reader by path. A folder's
  files are the keys directly in a folder ending `XML\AI\<folder>` and ending `.XML`, sorted as JavaScript sorts
  text, as the reference's file listing gives them.
- **A brain** (`read_brain`): the equation files named, then those of the PerceptualEquations folder not named,
  sorted; in each, `<Equations>` taken out, every `<Name>` up to its first `</Name>` is an equation unless already
  read or holding only `<` and white space. The goal sets' GoalFunctions files give each goal (in capitals) its
  functions, every `<Goal>` and `<Function>` pair of one word each. Each file of the Goals folder gives every
  element opening with its AIGoalApplicationFlags (split at bars, trimmed, in capitals; their bits); the first
  definition of a name is kept: its GameMode, Category, Reachability, Is_Like and Global_Exclusions (split at runs
  of spaces, commas and bars), failure adjustments and tracking durations (0 where not numbers), Time_Limit (-1
  where none) and Build_Time_Delay_Tolerance (2 where none). Each file of the Templates folder gives every element
  opening with its Priority, the first of a name kept: its trigger, untrigger, what Turn_On and Turn_Off name
  (goals' categories and goal types; plans' names, goal types and categories), its Budget's pairs and its
  Tactical_Budget_Allowance's numbers. AIGoalCategoryType's whole numbers order the goal categories as the engine's
  hash table holds them (`hash_order`).
- **Players** (`AiData`): each file of the Players folder by its Name in capitals, a later file in an earlier's
  place: its goal sets, free store scripts, templates, goal set extension (2 where none, at most 5 as its whole
  number is read as unsigned) and difficulty adjustments' names. A faction's player is its Basic_AI's, else the
  None player's; its goal sets that player's.
- **Difficulty** (`difficulty_adjustment`, `adjustment_key`): DifficultyAdjustments.xml's adjustments by name,
  each multiplier 1 and each sleep 0 where not a number. A side takes its player's adjustment for the level (easy,
  normal for medium, hard), else the level's `_Default`; a player a story hands a side to that has none gives none.
- **Hint sets:** each file of the HintSets folder read as XML, every set by tag in capitals, its hints' numbers.

## What the space AI perceives

`SpaceMind` (`spacebrain.js`), over `SpaceView`: the space world as its AI sees it (units, players, teams, fields, a
retreat, the map's bounds), which the space skirmish AI builds from the world. A target (`SpaceTarget`) is a unit, a
place with a reach, or a region, each with the key its equations' values are kept by.

- **Counted:** units alive, of a player (id 0 or more), not a pad, not in hyperspace and not their team's first
  station; friends of the side's team, foes of the others; the first stations alive and not jumping join them among
  all (for nearest units). The total is both sides' power.
- **Power** (`weigh`): AI_Combat_Power, at least 0; with an attenuation, less the share of health lost (held to 0 to
  1, whole where unknown) times it. A category wanted matches a type's categories (with the enumeration's masks); a
  SPACEHERO counts as a HERO. Sums are kept for the mind's life.
- **Threat cells:** DesiredSpaceFOWCellSize (100 where none) times AI_FogCellsPerThreatCell (4, at least 1), at least
  50, over the map. A unit's power stands in its cell, or spreads evenly over the square of its reach (its maximum
  range, else its weapon's, at least half a cell's diagonal), each cell at a single's precision. About a target, the
  cells over its rectangle, or over a square of its unit's reach (at least half a cell); a unit standing counts less
  itself; force is scaled by AI_SpaceAreaThreatScaleFactor (1 where none or 0).
- **Perceptions** (`perceive`): `Game.` force visibility (the share of foes and other players' friends the side sees,
  all without fog), campaign, age and total; the nearest asteroid field or nebula a script asks for; `Variable_Self.`
  and `Variable_Enemy.` forces (normalised by the total or by the side's own), reinforcements' power (a squadron's
  members, 20 where unknown), base and technology levels, room under the population cap, credits, faction,
  difficulty, units held, structures built or building, open pads, defending, retreating; `Variable_Target.` type,
  capture, built pads, forces and concentrations about it, its own force, nearest friend and enemy (edge to edge;
  1e18 for none), health (not a number where unknown), shield, heroes, a hardpoint kind's share alive, engines, when
  last seen, and nearness to either start; 0 for anything else.

## Claude's calls, for the owner to change

- The order of the slices (above).
- `galacticforces.js` is split: the weights, which auto-resolve and the story read, live in `crates/galaxy`; the AI's
  picture of forces in `crates/ai`, which stands on `galaxy`. So the crates form no cycle, and `galaxy` reaches the
  AI's route filter only through its `AiRoutes` hook.
- The reference's memo of factions' relations, kept by owner's name for the page's life, is not kept: within one
  database it gives what working each out again gives. The faction's first owner, which does change answers, is
  kept, in the galaxy's `strategic`.
- What types spawn is worked out each time, where the reference keeps it: the same answer.
- A weighted type list's entries are handed to `types_present` in order (`Listed`); how a script builds the list is the
  scripts' host's. Its `__order`, which nothing in the reference sets, is not ported.
- The network's jump lengths are worked out each time the network is made, where the reference keeps them while
  the galaxy's planets, their types and positions and its routes stay the same objects: the same answer, as they
  do not change in a conquest. A row is worked out again where the reference keeps the last network's rows when
  nothing it rests on changed: the same answer.
- A budget's rows are held by their place and kept after they are released; the plans name them by it. The budget's
  saved form (`snapshot`, `restore`) is not ported: the room saves its state whole. Its report for the debugging panel
  (`report`) is not ported.
- The reference keeps the players, adjustments, hint sets and brains read for the page; `AiData` is read once by
  the room, and a brain is read where asked: the same answer, as the files do not change.
- The space mind reads a view of the world (`SpaceView`) rather than the world itself, so it is compared alone; the
  view is built from `crates/space`'s world with `ai.js`. Script perceptions (`Script_`, answered by the scripts'
  host) give 0 until the host comes, as the reference's do without one. The reference keeps perceptions that do not
  depend on the target by name and parameters; they are worked out again: the same answer.
- What a side perceives is handed to the equations as `Senses`, the reference's subclasses' `see`; a target is kept
  by the key its senses give it.
- The space skirmish AI (`ai.js`) and the goal system (`landgoals.js`, `spacegoals.js`) wait for the scripts' host.
  In play the goal system leads the space AI: each think it starts `aiplans.js`'s Lua plans through the host
  (`scripts.js`), and without one its `tick` gives way and the skirmish AI stands idle. The skirmish AI's own economy,
  production and military run only under the reference's debugging switches (`oldai`, `noplans`), and are not ported
  before what leads them. The host itself waits on the AI's plans, so the two come together.
- The free store, planning and the galactic AI wait for the galaxy's story host; when it comes, `ai` stays below
  `scripts`: the AI reaches the host's Lua through a hook the host fills, as the galaxy reaches the AI's routes, and the
  host reads `ai`'s equations directly. The host is `scripts`'; its shape is not invented here.
- The network finds a side's AI by its faction in capitals; the caller hands that AI's faction to `path`.
- The picture's lists stand at each planet's place among the planets, where the reference uses the planet's `index`:
  the galaxy keeps the two the same.

## Checked

Tested offline: `ai-forces` at seeds 1 to 3, 20,000 random cases each, through the reference's own
`galacticforces.js` (its memo of relations cleared for each case's database), on databases read by its
`loadGameData`: types with members in chains, loops, twice, missing and in any case, both kinds of members, categories
and combat powers written every way, teams and squad sizes, spawns at every level and `_Tech_2.5`, with counts written
every way; factions naming allies and enemies in any case; owners in any case, with spaces, empty and none; fleets in
orbit, in jumps, dead and empty; each case's steps in a random order on one cache. 450,166 checks, no difference.

Twenty-four faults put in on purpose: twenty-three caught by the comparison, nineteen by seed 1's quick run:
categories not kept; a loop read as 1; members summed past a single's precision; a power below 0; companies before
squadrons; own categories with members; a squad size not made whole; a share not held to 1; Create_Team ignored; spawns
stopping at the first level; a count not a number kept; levels up to 6; a level written whole; the first owner
trimmed, not allied, or replaced by a later; others trimmed; allies read as enemies; fleets in jumps or dead deciding;
the last fleet deciding; power not kept; names compared in their case. One cannot change a result: an empty owner
looked up as a faction, which the database finds none by.

`ai-picture` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticforces.js`
(`GalacticForces`, its memo of relations cleared for each case's database) and `evaluatetypelist.js`, on databases read
by its `loadGameData`: types of every kind of force, special weapons, garrison categories written every way, empty and
none, costs, build times and maintenance written every way, spawns and members; factions' lists and maintenance; the
constants' Production_Speed_Factor; galaxies of planets with owners, stations of their own owners, garrisons and
structures alive and dead; fleets in orbit, in jumps and nowhere, with ships of their own owners and transports
carrying companies; players' technology in any case, not a number and -0. Each picture compared whole, then up to 12
steps of maintenance, totals, aggregates, own totals and weighted type lists, in a random order. 225,140 checks, no
difference.

Twenty-nine faults put in on purpose, each caught by the comparison, twenty-five by seed 1's quick run: a station's
spawns skipped or of the planet's owner; dead companies counted; orbital structures not in space; the garrison category
first; empty words kept within a run; ground structures spawning nothing; fleets in jumps in space; a transport not its
company; ships of the fleet's owner; technology not a number kept; dead structures among objects; garrisons in
maintenance; build times not made whole; categories in their case; the most summed; sums kept by fewer words; dead
structures left out of an owner's own; spawns not exact; companies in space; ships by garrison categories; a player
found in its case; spawns' categories skipped; fleets in jumps found by a list; carried companies not found; structures
by the planet's owner; the station not found; friends found; the dead found.

`ai-network` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticnetwork.js` and
`galacticforces.js`, on databases read by its `loadGameData` and trade routes by `galaxy.js`'s `loadCampaignData`:
up to six planets placed on a grid (for ties) and at random, raised by their types up to far past 16 bits, in the
background, destroyed, restricted and revealed; trade routes of every speed (0 and a hundredth among them), named twice
and from a planet to itself; jump reaches of every size; enemies' ships and stations of every power, not a number and
past a single; humans and reveal settings; sides with and without an AI named in any case; then up to 12 steps of time
passing by 0 to 5 seconds, fleets moving and dying and planets restricted, between which sides ask for whole networks
and rows or paths. 194,089 checks, no difference.

Twenty-two faults put in on purpose: nineteen caught by the comparison, seventeen by seed 1's quick run, after the
cases were widened for three first missed (lengths past 16 bits, ties, the top cost): trade routes' speed ignored; the
first route of a pair kept; the other planet raised; the reach inclusive; lengths not kept to 16 bits, or rounded; ties
to the higher planet; weights shifted 15; friendly stations counted, or of the planet's owner; networks kept for 3
seconds inclusive, or never; the background used; humans ignored; no reveal setting read as off; friends' power
weighed; the top cost not held; steps' costs not wrapped to 32 bits; a planet to itself once. Three cannot change a
result: a path's length checked one sooner, which a path without loops never reaches; finished planets relaxed again,
which steps that cost nothing below cannot lower; and a start not used searched, which the search never expands.

`ai-route` at seeds 1 to 3, 20,000 random cases each, through the reference's own `airoute.js` (with its
`galacticrelation.js`, relations started afresh for each case, and `galacticbribe.js`), on databases read by its
`loadGameData`: factions neutral, benefiting from corruption and naming enemies and allies in any case; galaxies of up
to seven planets held and held politically (empty and none too), with political values, stations of their own owners,
corruption, in the background, destroyed, restricted, revealed and discovered by the fog, linked at random; fleets of
owners in any case, with spaces, empty and none, in orbit, in jumps and nowhere, dead and set hidden or not; humans and
reveal settings; then up to 16 steps of statuses read by name, hostility, entering in every status, first hops and
destinations, and reach in every status. 509,204 checks, no difference.

Twenty-six faults put in on purpose, each caught by the comparison, twenty-two by seed 1's quick run: an unknown
status read as 0; names in their case; stations ignored; hidden, dead or jumping fleets hostile; the political holder
ignored, or passed over where empty; neutral holders strong; no political value read as none; the fog's discoveries or
humans ignored; the planet left from not looked at; targets free in every status; passing from ENEMY_DESTINATION;
corruption free, or for every faction; controllers untrimmed; the destination not told from the hop; held back below
ENEMY_UNDEFENDED; passing only in ANY; crossing from ENEMY_DESTINATION; SINGLE_HOP_DISCONNECTED given the largest
region; the later of equal regions; the target needed an ally's in ENEMY_DESTINATION; the spread's start not marked.

`ai-budget` at seeds 1 to 3, 20,000 random cases each, through the reference's own `galacticbudget.js`: runs of up to
30 steps of weights set (complete or not, names in any case and twice, values not finite, below 0 and 0) for credits
of every size; rows reserved for costs, times and limits of every kind, allotted what they ask and other amounts, paid
what they hold, half and other amounts, waited on and released; fiscal cycles of every length (0 too) and income;
credits gained and lost; spare credits; with every answer and the whole budget compared after each step. 1,487,094
checks, no difference.

Thirty-three faults put in on purpose, each caught by the comparison, twenty-nine by seed 1's quick run: values not
finite or below 0 kept; no even share; weights kept when incomplete; names in their case; new categories not marking
the weights changed; categories not named keeping their weight; totals not started, or not at a single's precision; a
limit of 0 read as none; blocked budgets admitting; admitting without the last cycle's length; any limit below 0 read
as none; requests not at a single's precision; savings not set aside; a surplus kept; all of a need unfunded; no cycle's
length for a row's rate; an income below 0 borne; released rows allotted; spending past what is allotted; waits and
payments not to the whole credit; waits over the whole time; the least to hold not raised; paying from what is held
before what is saved; income by the weight now; no least saving; the spare not pooled; totals not split again; rows'
time not spent; credit changes not by weight; a release keeping its savings.

`ai-equations` at seeds 1 to 3, 30,000 random cases each, through the reference's own `landbrain.js` (its `tokens` and
`parse` made public): up to seven equations each written well and badly (numbers, strings, names with bracketed parts,
every operator, signs, random ranges, calls known and not with any number of arguments, perceptions with parameters
whose names and values are names, strings, numbers and operators, other equations by name in loops, white space of
every kind and stray characters), each parsed tree compared whole with its categories and types; then up to 10 steps
of equations and goals' desires worked out over four targets, perceptions answered alike on both sides and random
ranges drawn from the seeded stream, and the kept values after. 675,634 checks, no difference.

Twenty-seven faults put in on purpose, each caught by the comparison and by seed 1's quick run: only spaces skipped; no
fraction after a point; no number from a point; strings run to the end; names without points; no bracketed part;
operator pairs read singly; no `!=`; random ranges chained; call names in their case; parameters without values kept;
comparisons not chained; products not skipped; divisions worked out left first; ranges drawn from the top; clamp's
bounds swapped; the most of none read as 0; unknown calls 1; equations named in their case; REALLYBIG always 1000;
loops read as 1; endless values kept; a goal's desire its first function; brackets ignored; categories untrimmed;
types in their case; values kept without their target.

`ai-brain` at seeds 1 to 3, 10,000 random cases each, through the reference's own `landbrain.js` (its caches cleared
for each case), its files read through a stand-in for the reference's overlay that lists and reads as it does:
perceptual equation files named, found in the folder and in a subfolder; goal-function sets; goals and templates with
every field written every way; goal categories, a tenth of them over 500 (so the hash table grows past 512 buckets);
AI players, a later one in an earlier's name; difficulty adjustments with names in any case and spacing; hint sets in
the folder and a subfolder; comments closed and left open, tags in any case, missing closes and stray text; the port
handed the files' keys in reverse, so its own sorting orders each folder. 720,000 checks, no difference.

Thirty-one faults put in on purpose: thirty caught by the comparison and by seed 1's quick run, after the cases were
widened for five first missed (subfolders listed, the listing unsorted, the hash not folded, buckets always growing
eightfold, an open comment taken to the end): wrappers kept; later equations, goal definitions or templates winning;
empty equations parsed; no time limit or delay tolerance read as 0; budget values in their case; categories from plans;
any category value read as a number; a bucket's order run to the list's end; no None player; free stores of the named
player only; hints, tags or names in their case; only spaces as white space; values or adjustments untrimmed; no
extension read as 0, or one past 5 kept; `_Default` kept; a handed-over player falling back; adjustments needing no
space before Name; a sleep of 1 where none; the first player of a name winning. One cannot change a result: the
folder's extra equation files sorted again, which the listing already sorts.

`ai-space-mind` at seeds 1 to 3, 10,000 random cases each, through the reference's own `spacebrain.js` (`SpaceMind`,
`target`) and `landbrain.js`, on databases read by its `loadGameData` (types of every category, power, base level and
squadron) and random space worlds written as the reference's world holds them: units of players and of none, dead,
pads, jumping, first stations and stations, with every field set and not; teams; players with reinforcements, levels,
population and credits, factions and difficulties; fields, defenders and retreats; maps of every size; then up to 25
steps of every perception with categories, types, attenuators, factions, difficulties, field kinds and hardpoint kinds
as parameters, over units, places, regions and none, and equations naming perceptions with random ranges drawn from
the seeded stream. 388,729 checks, no difference.

Thirty-two faults put in on purpose, each caught by the comparison, nineteen by seed 1's quick run: first stations
counted, or jumping ones among all; levels of first stations; an area scale of 0 kept; space heroes not heroes; health
not held to 1; attenuation ignored; normalising at or above; edges not taken from distances; a target nearest itself;
standing cells rounded up; a least reach of a cell; force not spread, or not scaled; a target counting itself; no half
cell of reach about a unit; LOCATION kept; nebulas as asteroids; fog ignored; squadron members 0 where unknown; room
below 0; any retreat answer read as able; difficulties in any case; the enemy's technology from allies; filled pads
open; buildings not counted; health 1 where unknown; heroes only space heroes; hardpoint kinds untrimmed; start
distances over half the diagonal; engines without mobility.
