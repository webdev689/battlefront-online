# Space

Space battles' rules: `crates/space`. So far two parts the world's projectile step stands on ([[Architecture]], The
battle's objects).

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
