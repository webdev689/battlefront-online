# Space

Space battles' rules: `crates/space`. So far what the world's projectile step stands on, its fighters' steering
decisions and flight, and units' abilities as their types give them ([[Architecture]], The battle's objects).

## The hit grid

`HitGrid` is `hitgrid.js`: each step the world files the units shots can hit by the square cells their reach touches
(256 map units in the world), and a shot looks only at those filed in the cells its step crosses (`find`). A unit is
named by its place in the world's list of them, and a cell gives its units in that order.

- `build` files each unit in the cells from the one holding its centre less its reach to the one holding its centre
  plus its reach, on both axes; a reach below 0 files it nowhere. With lists (each a team's: what that team's shots
  can hit), a unit goes into every list but its own team's; the world also files a single list of every unit, for
  shots of a team with no unit filed.
- Over the play area the cells are one block of runs, one for each cell and list, each its units in order. A cell off
  the area finds the units whose reach passes the area's edge and covers it. Whether a cell is on the block decides
  how its units are found, never which.
- `cell` is the cell a coordinate falls in.

## Shots in flight

`ShotStore` is `shots.js`'s store: each shot in flight has a row (`ShotRow`) of what changes every step (where it is,
its velocity, how long and how far it has flown, whether it is dead or hidden) and what the step reads of it (its id,
speed, reach, life, team, whether it homes, and its kind: a plain bolt flies straight from its row alone; any other
is general).

- `take` gives a new shot a row as `World.launch` makes it: a free row, the last freed first, else a new one after
  the last. A life of 0 or below, or not a number, is none (0).
- `release` ends its shot. Its row keeps the shot's last place and loses its team, and `next_step` frees it once 4
  steps have passed (`STEPS_BEFORE_REUSE`), so whatever still holds the shot for a moment reads its last place, not
  another's.
- `homing` counts the shots in flight that home.

The shot's other fields, as `World.launch` makes them (its type, target, owner, path and the rest), come with the
world.

## Fighter decisions

`decide_squadron` is `fighterdecide.js`'s `decideSquad`: each step a squadron that is not dogfighting decides, for its
leader and then each wingman in order, where each flies, how fast, whether it may loop and what it fires at
(`Decision`). The world gives it the squadron (`Squadron`) and its fighters (`Fighter`) as they are, and how far a
squadron on a route may stray (`SideErrors`: the game's FormationMinimumSideError and FormationMaximumSideError, 0.1
and 30 where it has none).

- Attacking a live target, a squadron closing on it flies at its aim, out of formation. Otherwise its leader runs in
  at the aim or goes on as it heads, and its wingmen keep their slots at the aim's height, and their slots' rise where
  the formation is stacked.
- Moving, the leader flies at the squadron's cruising speed times its order's pace, to its goal or along its route.
  Off the route by more than the least stray, it steers back, and slows where it could not brake onto it in time.
- Idle, the leader circles the point the squadron keeps about (its own place where it has none) at its least speed,
  on the tightest circle it can turn, and from far off heads back to it. Its wingmen fly ahead of it, three quarters
  out in their slots. An idle squadron with no target may not loop.
- In formation, a wingman flies ahead of its slot at the speed its leader set, faster to catch up and slower to drop
  back once its formation is out by more than it may be, and may turn harder than its type in proportion.
- A player flying the squadron sets its turn and throttle and whether it fires. Otherwise a fighter firing on no
  target fires on its squadron's, if that is alive; under orders to idle, only a fighter that fires while idle.
- A fighter with a least speed never wants less. Hit, it wants that, or half its top speed where it guards a target
  and that is less.

## Fighter flight

`move_fighter` is `fighterflight.js`'s `moveFighter`: each step a fighter that asked to move on a course (`Course`, as
`FighterMoves.request` takes it) looks ahead, then flies (`Flight`). `fly_toward` is its `flyRow` alone, as
`FighterMoves.flyOne` flies a fighter with no look.

- The look runs along the way it heads, as far as it turns in two seconds, twice that for a leader. It takes the
  obstacles the world filed in its map cell (`ProbeGrid`, cells 1,024 units square) in the order filed, but itself
  and any whose box on the map it is more than a step off. Each is looked at by its model's COLLISIONBOX, or else
  its collision mesh. The first ahead is avoided; one whose box it is already inside ends the look.
- Avoiding, it steers straight away from the obstacle's centre, at the speed it wants once hit, then goes on as it
  heads for half a second.
- Where its goal is more than 170 degrees round, a fighter with lift that may loop loops over: up where the goal's
  climb is above its pitch, else down, rolling level, until the goal is within a quarter turn. Past the vertical it
  comes out turned round and rolled over.
- Otherwise, with a spin time (Space Battlefront) its turn builds over it, held to what still stops on the bearing,
  and it banks as it turns. Without, it banks toward the turn, and turns once rolled that way or all but level, the
  short way round once the roll it must undo is reckoned.
- Its speed goes toward the one it wants by its thrust, or its own acceleration where it has none, times its turn
  factor. With lift it climbs toward the goal's height, easing as it nears, by at most its lift; without, its height
  eases to the goal's. Its goal and its place are kept within the map.

## Abilities

`abilities` is `abilities.js`'s `parseAbilities`: a type's abilities (`Ability`), from the Unit_Ability elements of
its Unit_Abilities_Data, or its parent's where it has none, one of each kind, the first written. `automatic_abilities`
is its `autoSpecials`: the laser defences a type runs of itself.

- An ability's kind is its Type in capitals. It is kept where it multiplies a modifier, is aimed at a point or a unit,
  acts on its owner, or sets off a projectile; any other is passed over. Each Mod_Multiplier names a modifier and its
  number, split at a comma; one named twice keeps its first place and its later number, and one not finite is none.
- Its spec is the element of the type's Abilities, its own or a parent's on up, whose Name is its
  GUI_Activated_Ability_Name, trimmed and in any case. Some kinds take their duration and reach from it, and it can
  make the ability one to buy on the black market.
- A kind aimed at nothing with no handler of its own sets off its Spawned_Object_Type on its owner, where that is a
  projectile; of the kinds that act on their owner, HARMONIC_BOMB alone does.
- It lasts its Expiration_Seconds, but where its kind says other: BLAST its spec's Charge_Up_Seconds and 3 more,
  LASER_DEFENSE and LEECH_SHIELDS their spec's own (30 and 25 where none), TRACTOR_BEAM 20, FULL_SALVO 7 and
  SELF_DESTRUCT 3.5 where it gives none, CORRUPT_SYSTEMS, LUCKY_SHOT and DEPLOY_SQUAD none, and SUPER_LASER its
  spec's Fire_Frame in seconds and its own (2 where none).
- Its reach is its spec's Activation_Max_Range, else its Effective_Radius, else 700 for ION_CANNON_SHOT and
  BUZZ_DROIDS, else for LUCKY_SHOT nine tenths of how far its Projectile_Types_Override flies (1,800 where none).
- One that multiplies a modifier for no time, aimed at nothing and setting nothing off, is switched on and off, as
  are HUNT, SPOILER_LOCK, INTERDICT, LURE, MISSILE_SHIELD and SWAP_WEAPONS.
- A Mod_Flag of ALLOW_TARGET_DIMINISHING_FIREPOWER, with or without _FLAG, not set yes, true or 1, turns diminishing
  firepower off for what it hits.
- An automatic laser defence is a Laser_Defense_Ability in a global, combat, space or skirmish automatic style, not
  switched off at the start, and not named by a Unit_Ability's GUI_Activated_Ability_Name; as the reference has it,
  a Unit_Ability naming none passes over every one with no Name. It lasts its Defense_Duration_In_Secs (30 where
  none), and is always on.

Claude's calls, for the owner to change:

- A unit whose centre or reach is not a number is filed nowhere. The reference counts it nowhere, then files it in
  the cell (0, 0) over the place of the next unit filed there, which is then not found.
- A unit reaching past the area is found off it by its reach, where the reference files it in each cell off the area
  its reach touches, by a key that two far cells can share (`x * 65536 + y`), so that a unit is found in a cell it
  does not touch; for a reach without end, or far past the area, filing never ends.
- The block holds at most 4,194,304 runs, and a unit at most 16,384 places in it; past those, units are kept by their
  reach alone, and found the same, more slowly. The reference makes a block over any area, and fails where it cannot.
- A list the grid was not built with finds nothing, where the reference reads another cell's run.
- Cells are whole numbers held in 64-bit floating point, as the reference reckons them, where it stores a unit's in
  32-bit integers that wrap.
- A shot's row is a record of plain fields, where the reference keeps columns of numbers for speed and gives the shot
  properties that read them.
- A shot ends once: ending it again, or ending a row not in use, does nothing. In the reference each end frees the row
  again, and two shots are then given it.
- A row's team is whatever the room names teams by.
- A squadron and its fighters, and a fighter in flight and its obstacles, are records, where the reference packs
  them into columns of numbers to share with its job threads; a room has none.
- An ability's icon, sounds and owner particle, and its name and description (`abilitytext.js`), are the client's,
  read from the element and spec the ability keeps: a room runs rules alone ([[Architecture]], Cost per tick).
- The probe grid keys a cell by both its coordinates, where the reference keys it `x * 65536 + y`, so that cells
  65,536 apart share a key; the two agree for cells within 33 million units of 0. A cell not finite holds nothing:
  the reference finds none, and filing one never ends.

## Checked

20,300 random grids through the reference's own `hitgrid.js`: play areas of every size, a cell wide, none and
reversed; up to 60 units, inside, on cells' edges, at -0 and far off the area, reaching 0, -0, below 0 and up to
20,000; a single list and up to seven teams' lists, with units of no team, of teams not filed and of each; every cell
of the area and three around it, each unit's own and 20 far off, in every list. And 20,300 random runs of up to 400
shots launched, ended and stepped through the reference's `shots.js`, with lives below 0, 0, not a number and missing,
teams and none, homing and not: the row given, the homing count, the row as launched and an ended row's team. 26,113,850
checks, no difference. 4,000 random grids of extreme input (centres, reaches and areas not numbers, infinite and of
10^300), against what the grid finds by its definition: 4,415,219 lookups, no difference and no failure. Each of 17
changes to the port was caught; four that cannot change a result (the block a column wider, no block, every unit kept
by its reach, none) changed none.

100,000 random squadrons through the reference's own `fighterdecide.js`, with its sine and cosine taken from `libm`:
every mode, with and without a route, a player or a target, closing and not; fighters on and about their points and
routes, numbers not a number, infinite, 0 and -0, strays of 0 and below. 2,845,780 checks, no difference. Each of 22
changes to the port was caught; one that cannot change a result (a pitch of -0 kept, not made 0) changed none.

100,000 random runs through the reference's own `fighterflight.js`, with its sine, cosine and arc tangent taken from
`libm`: up to five fighters flying one to four steps, of every kind of turn, looping and flipping, steering clear, at
the map's edges, and up to six obstacles posed and scaled, with look boxes (some on a look's very edge), meshes and
neither, filed in the cells of the fighters near them. 3,300,363 checks, no difference. Of 44 changes to the port,
43 were caught; the one missed changes a result only where a look grazes a box's edge within 10^-9.

60,000 random databases through the reference's own `abilities.js`, read by its `loadGameData`: unit files of up to
four units, some variants of others and in loops, with Unit_Abilities_Data and Abilities blocks, empty ones and
others' elements among them; abilities of every kind and none, in any case and with letters past plain capitals (ß,
ÿ, µ, é); modifiers and flags written every way, numbers not numbers and infinite, values given twice; specs named in
any case and spacing, by a type or a parent, with no Name and with a small `name`; projectiles and types of other
tags set off and shot; automatic laser defences in every style. 6,191,411 checks, no difference. Each of 52 changes to
the port was caught, by the quick run too, but one that cannot change a result: looking for a spec in each parent's
nearest blocks, which visits the same blocks in the same order. The comparison is kept in `tools/compare`
(`space-abilities`).
