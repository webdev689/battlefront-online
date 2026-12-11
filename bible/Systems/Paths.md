# Paths

Path search and routes: `crates/paths`. The space search of `pathcore.js`: the geometry it stands on, the scene it
looks through, the search itself and its detours; what `pathfind.js` reads of the game's data, and its path finder,
which files the battle each step and steers each ship along its route. And the land search of `landpath.js`, over the
land map's grid of cells, and `landzones.js`'s routes between its AI zones.

## The space search's geometry

- `touch` is `touch`: whether two ships' outlines meet at any moment of a step, both moving straight at a steady
  speed (`Sweep`). An outline reaches toward a direction between its length ahead and its width beside (`Extent`),
  by the square of the cosine of the angle from its facing (`reachToward`). The two reaches are summed at the step's
  two ends, changing evenly between, and the gap between the centres is tested against them at the start, at the
  end, and where it is least between.
- `arrival_tangent` is `arrivalTangent`: a ship arriving on a facing (`Arrival`: the goal, the facing, the radius it
  turns at there, and how fast it slows) arcs onto it round a circle beside the goal, to its left or right. It gives
  where the ship's straight run meets that circle and the angle round the circle from there to the goal. Inside the
  circle the ship meets it where it stands; at the goal itself, the angle is the turn still owed to the facing.
- `speed_time` is `speedTime`: the time to cover a distance while changing speed: the change at its rate, then the
  rest at the faster of the two speeds; where the distance is too short for the change, the time to cover it
  changing from rest. At a steady speed, the distance over that speed, taken as 10^-6 at least.
- `search_budget` is `searchBudget`: the states a search may spend over all its tries, each try one more than its own
  budget, which grows by SpacePathFailureMaxExpansionsCoefficient from the third try on: with the game's 3,500
  states, 6 tries and 1.7, 69,497. The room's search is budgeted by these, never by time ([[Architecture]], Cost per
  tick).

## Routes

`route_of` is `routeOf`: the route from the search's start to the node it found (`Node`, each marked by how the search
reached it, `Step`), each point timed from now (`RoutePoint`).

- A turn in place is marked `turn`.
- Arriving on a facing, the point where the run meets the circle is to be come within half the turn radius, 15 at
  least. Before it, where the ship comes in faster than it arrives and has the room to slow, a point where it begins
  to, to be come within 15. After it, points round the arc every twelfth of a turn, marked `arc`, each heading along
  the circle; one falling on the goal is left to the goal's own.

## The scene

`Scene` is the battle as a route thread is sent it (`pathfind.js`'s snapshot) and files it (`pathworker.js`'s
`world`): the time, the map's corners, the fields, the still ships (`Still`: place, facing, extent, layers, whether a
structure) and the moving ones' courses (`Track`: timed points, the box they keep within widened by the ship's reach,
the way it heads). `PathCore` holds it with the search's constants (`Constants`, `pathfind.js`'s `K`) and the step
between the rings round a taken goal. A ship (`Ship`) comes as the battle thread reads it: whether asteroids harm it
and whether it has shields (a squadron's first fighter's), and the kinds of field its order lets it fly through
(`through`: 4 asteroids, 8 ion storms, 16 nebulae).

- `Track::place_at` is `at`: where a moving ship is at a time, along the stretch it is on, or at its first or last
  point outside them, facing along the stretch where that is longer than 1, else the way it heads.
- A ship sees a still one (`sees`) that is a structure or is in every layer the ship is in, never itself; a moving
  one in every layer the ship is in, never its own.
- `hazards_for` is `hazardsFor`, through the world's `hazardous`: asteroid fields where asteroids damage the ship, ion
  fields where it has shields, but those any of whose kinds its order flies through (`fieldPassed`).
- `fields_avoided_on` is `fieldsAvoidedOn`: its hazards, but none of any kind (asteroid, ion, nebula) of one it or the
  goal is already in, reach and all, as it could not keep out of them.
- `slot` is `slot`: none where the goal is free; else the first free place on 40 rings round it, a ring step apart,
  each of `max(8, round(r / 40))` places (`Math.round`, `js::round`), from the side the ship comes from and to either
  side in turn, within the map. Free means no still ship it sees within reach, and out of the fields it avoids.

## Sweeps

`sweep` is `sweep`: what a ship's step, from a place at one time to another at a later one, runs into, as bits: a
moving ship (`MOVING`), a still one (`STILL`), a field (`FIELD`). Against still ships the ship is wider beside by
the static obstacle bonus (`stillQ`).

- Plainly (`Scope::Plain`): the still ships filed in the 512-unit cells round the step, then the fields it was told
  to avoid or, told none, its hazards, then, unless only still ships are asked for, each moving ship whose box meets
  the step's, at its places at the step's two times.
- As a search gathers (`gather`, the start of `findOnce`, with `index`): the still ships it sees, but those its start
  or goal is inside (the start's reach widened by `loose`), then the fields it avoids; and the moving ships in all its
  layers, placed every half second over the horizon (`K.horizon` at most; at least 30 seconds, or four times the
  straight run at its top speed), as 32-bit numbers, and filed by 4-second bucket and 800-unit cell with a cell's
  margin round the map. A step looks at the still ships and fields in order, stopping at the first still ship, then
  at the moving ships filed in its buckets and cells, each between its samples either side of the step's times. A
  search's own gathering serves only its own ship; another is swept plainly.

## The search

`engine_find` is `engineFind`: a ship's search for a way to a goal, and for a facing to arrive on if given one. It
gives what it found (`Found`: straight, a route, or nothing) and the states it spent (`Searched`).

- `find_once` is `findOnce`. The goal moves to the free place nearest it (`slot`); the ship flies at its top speed,
  40 where it has none, 1 at least; a facing counts only 40 or more from the goal. With no facing and the straight
  way clear of what the ship steers round, it flies straight, unsearched. Else up to `K.tries` tries, each a search,
  until one finds a route:
  - each try may push its states and one over: `K.maxExp` for the first two, then each try the last's times
    `K.expGrow`, rounded down, with fewer rotations and longer steps by their increments;
  - from the fourth, a state that has travelled less than a cutoff has its estimate weighted, by `1 / K.coef`
    compounding each try; the cutoff grows by `K.cutK` of the distance each try, and is at least as far as any try
    got;
  - from the fifth, fields are crossed at a cost rather than refused, and from the sixth the speed halves each try;
  - a facing is sought by the first two alone;
  - each try spends at most what is left of the budget (`set_budget`, `expBudget`), and none starts once it is
    spent.
- Finding nothing, it searches again with the still ships about the start left out, 600 beyond their reach
  (`LOOSE_START`), if one it sees stands from the edge of its reach to 600 beyond (`loose_start_frees_more`,
  `looseStartFreesMore`). The states of both are counted.
- A try is `search` with `faceJump`: best first through time, each state a place, heading, speed and time, costed
  by the time its steps take and estimated by the time left (`est`), on the reference's binary heap, ties and all.
  - From the start, turns in place to the first heading each side, 10° apart, clear for the run to stop, and speeding
    up to full. At full speed: ahead a step, the longer of a frame's run and `K.xy` (half the way, 50 at least, where
    the goal is nearer than two), or to the goal where it is nearer; arcs a rotation (a `K.rots`th of a turn) left and
    right; a turn onto the goal where it lies within a rotation, then straight to it; slowing to `K.slowK` of full and
    waiting there. Arriving on a facing, toward the
    tangent points of the circles beside the goal, onto them and round.
  - A step costs more off the map (`K.offMap`) and through what the ship steers round (`K.minObs / K.coef`). It is
    refused through what it must not cross further from the start than `K.occR` times the ship's reach and a turn's
    radius, off the map beyond the room to stop when the ship and goal are on it, and where a state in the same cell
    (two-thirds of a step) and bearing was reached as cheaply.
  - It arrives in the goal's cell by a step to the goal, or, arriving on a facing, facing within `K.matchFace` of it.

## The detour

`find` is `find`: the search, and where it finds nothing, a detour (`detour`), the way round over a coarse grid of the
map, flown leg by leg. It gives the detour's route, and whether it stops short of the goal (`Found::Detour`), with the
states of the search and the detour together.

- The goal moves to the free place nearest it, as for the search.
- It keeps clear of (`detourObstacles`) the still ships the ship sees, by their reach and the ship's against still
  ships, but those the ship or goal is within; and the fields that harm it, by their radius and the ship's reach, but
  every field of a kind, asteroid or ion, the ship or goal touches one of.
- The grid (`detourGrid`) is of square cells, 128 across the map's longer side and 100 at least. A cell whose centre is
  within an obstacle's reach is hard; within that and a padding, padded. The padding is a cell, or 0.7 of the ship's
  radius between 60 and 250, whichever is more.
- The coarse way (`coarseWay`) is best first over the cells by their eight neighbours, estimated by the octile
  distance, on a binary heap of at most eight entries a cell. It never enters a hard cell but the start's and the
  goal's, nor cuts a hard corner, and a padded cell is four times as dear. Where it cannot reach the goal's cell it
  ends in the cell found nearest it: the detour is partial, and its facing dropped. None where it ends where it
  starts.
- It is pulled straight (`pulledWay`): from each point on to the farthest it can see clear of the padding, or of the
  reach alone where either end is inside the padding.
- It is flown (`flyDetour`) leg by leg from where the last ended, within the states of a whole search (`searchBudget`)
  and the budget. The first leg, a last leg onto a facing and any leg not clear of the reach are searched (`findOnce`)
  within what is left; the rest are flown straight at the ship's top speed, 40 where it has none. A searched leg the
  search cannot fly is flown straight where it is clear; where it is not, the detour stops there, partial, as it does
  at a leg to be searched once the states are spent. None where no leg was flown.

## What the search reads of the game's data

From `pathfind.js`, and `pathcore.js`'s `ext`. `paths` reads the object database through `xml`.

- `Constants::read` is `Pathfinder`'s constructor: each of the search's constants (`K`) from GameConstants, its
  default where the game gives no finite number (`num`), and at least one try. The wait's distance is
  WaitOperatorBaseFrameTime × WaitOperatorSpeedCoefficient, the speed it slows to the latter alone; the horizon is
  SpaceObjectTrackingInterval / 30 × SpaceObjectTrackingTreeCount, in seconds; the facing that counts as met is
  MatchFacingDeltaSpace, in radians. `ring_step`: DestinationSearchRadiusIncrementSpace, 50 by default, 10 at least.
- `layer_mask` is `layerMask`: the layers a type's Space_Layer names (corvette 1, frigate 2, capital 4, super capital
  8), in any case, between bars, commas and white space; all four (`ALL_LAYERS`) where it names none.
  `ASTEROID_LAYERS` are those asteroids can harm: frigates, capital ships and super capital ships.
- `path_scale`: an object's own scale, else its type's Scale_Factor, else 1, where 0 and not a number count as none,
  as JavaScript's `||` reads them.
- `obstacle_offset` is `offsetOf`: where a structure's obstacle stands off its centre, along and across its facing:
  the first two numbers of its Space_Obstacle_Offset, scaled. Each part between runs of commas and white space is read
  as `Number` reads it, and those not finite are left out. None where there are fewer than two, or both are 0.
- `path_extent` is `ext`: how far a ship or structure reaches, scaled. A structure reaches as far every way: its
  Custom_Soft_Footprint_Radius, else its Space_Obstacle_Radius, else the farthest side of its model's box, else its
  radius or 40; 4 at least. A ship reaches its Custom_Hard_XExtent along and Custom_Hard_YExtent across, each where
  above 0, else half its collision box (`extBox`), else half its model's box, else 0. What sizes it besides its type
  comes as a `Body`.

## The path finder

`Pathfinder` is `pathfind.js`'s `Pathfinder` as the battle thread runs it in lockstep where there is no route thread
(`deterministic`): its searches inside the step, each held to `search_budget`'s states and ended by them alone. The
battle comes as a `Battle`: its time, corners and fields, and its solid objects (`Solid`), read as they are when asked
(`Solids`), in the world's order.

- `sync` is `sync`: the structures, and the ships under a speed of 2, filed as still ships, a structure at its
  obstacle offset turned with its heading; the dead and those in hyperspace left out. A change of the structures, by
  a hash of their ids, counts one more `version`.
- `track_of` is `trackOf` through `tracking`: each moving ship's course from where it is, at its speed or at half its
  top speed (of 40 where it has none) where that is more: through the rest of its route's points, each 0.01 after the
  one before at least; without points, straight to its route's goal, else its order's, else ahead over the horizon.
  The courses are kept a third of a second, so a search may see ships where they were that long before; a time
  before they were worked out has them worked out again.
- `next` is `next`, with `stopAhead`, `ahead`, `holdOld` and `stillGood`. Told to stop (`park`), a ship stops at the
  goal's `slot`, looked for again each second or so (later by a twentieth for its id's remainder by 7), on a new
  goal, or where the clock stands more than 2 seconds before that; where the goal is free, it flies at the goal.
- The route is looked at again where there is none, the structures have changed, it is due (`check`), or once `again`
  is up where the goal has moved more than 150 (or the chasing distance) or the facing changed. It is kept where none
  of those changed and its way from where the ship is still runs clear of still ships (`stillGood`); else it is
  found again (`find`), with the courses worked out first where they are stale.
- A step makes six searches at most, and none once their states reach the budget: a ship with a route looks again a
  twentieth of a second on; one without flies at its goal.
- Where a search finds no way, a ship keeps its route if it has points and the ship is under the order it was found
  for or one that moves a group (`holdOld`), looking again in 2 seconds; else its route has no points, and it stops.
- A route is followed past each point the ship has come within 60 of (or 0.7 of its radius, to 250), or within the
  point's own nearness, or passed by; a turn or arc point once the ship heads within 0.09 of it. A turn steers ahead
  at speed 0, an arc at its point's speed. At the end of a detour that stops short, the ship stops and looks again in
  2 seconds.

## Found in the reference

Kept as the reference has them, as the search's costs and routes are to be checked against the reference's.

- A ship already on the goal's facing line meets the arrival circle at the goal, and the angle left to turn comes
  out 0 or a whole turn by the last bits of rounding, so that its arc would loop once round.
- A distance too short for the change of speed is timed as from rest, whatever the speed the ship starts at.
- A route thread's ship is sent without its shields' strength, which `hazardsFor` reads, so there no ion field is a
  hazard; on the battle thread, which searches in Node and with `?pathsync`, a shielded ship steers round them. The
  port follows the battle thread, which the world's slices are checked against.
- A nebula counts as a kind of field, so a ship in a field that is both asteroids and nebula steers round no ion
  field that is a nebula too.
- Mending the first two, measured once the search was ported: the loop at the goal changes none of 10,200 searches,
  and timing a short distance from the speed the ship starts at changes 127 of 3,000 with the game's constants.
- The WebAssembly search (`wasm/pathsearch.ts`), which the game loads in the browser, parts from the JS in two ways.
  It sizes its store for the last try (`maxExp × expGrow^(tries − 1)`), so where the growth is below 1 or the tries
  not whole, an earlier, larger try is cut short. And a still ship whose place or reach is not a number makes the
  length of its memory's layout not a number, and its arrays then all start at 0, over each other. With the game's
  constants and numbers that are numbers, the two agree.
- A try given more than 2^30 − 80 states sizes the JS search's store by a 32-bit shift that wraps: it fails up to
  2^31, and above keeps a store of 1, 2, 4 or more states, by how far past. Given infinite states it keeps one, with
  a table of two places, which a try can fill and then look through forever.
- `findOnce` crosses fields from the first try where the ship or goal is in one it avoids, which can only be where its
  reach is not a number or below 0, as it avoids no field either is in.
- A detour's legs are each searched as from the scene's time, so a later leg meets moving ships where they are
  now, not where they will be when the ship gets there. A straight leg is timed at top speed throughout, the turn and
  the speeding up to it not counted.
- A map whose width or height is not a number (a side not a number, or both at the same infinity), or a ship whose
  place is not one, makes the detour's way back to the start never end, as its count of cells is not a number either.
  Where the width or height is infinite, the search has already failed.

- A Space_Obstacle_Offset that starts with a comma has an empty first part, which `Number` reads as 0: `,5,3`
  stands off 0 along and 5 across. An offset whose first two numbers are 0 is none, whatever follows.
- `ext` keeps the first extent it works out on the object (`pathExt`) and gives it ever after, though the object's
  scale or model may change after.
- The two threads read an order to fly through fields apart. The battle thread leaves out a field any of whose kinds
  the order names, so an order through nebulae or ion storms flies through one that holds asteroids too. The route
  thread clears the ship's asteroid damage on an order through asteroids alone, and so steers round it. The port
  follows the battle thread.
- `sync` leaves out the dead and those in hyperspace, but the world it reads holds neither, rebuilt just before.

Claude's calls, for the owner to change:

- A node is a record, where the reference keeps columns of numbers; its parent is its index, the start's unused.
- A route point the reference gives no nearness has one not a number, which reads as none.
- Still ships are filed by column and row, where the reference folds the two into one number, mixing a cell with
  one 65,536 rows off in the next column; the same answers, as each ship found is tested exactly.
- A still ship over more than 4,096 cells is kept apart and tested wherever its cells would be, and a step over more
  than 1,024 cells tests each ship's own cells: the same answers, without filing or looking through millions of
  cells. A cell past what `i64` numbers is held to its end, and cells are counted as floats, so a place that far out
  meets at least the ships it would.
- A still ship, or a step, whose cells are not finite is filed nowhere and meets no still ship; the reference does so
  for one not a number, but loops forever on one at infinity.
- The moving ships' cells are kept whole beyond 32 bits, where the reference wraps them, and can loop forever on a
  place beyond about 1.7 × 10^12. No index is made of more than 16,777,216 cells, which the reference makes however
  large, or of a horizon that gives no sample or a map whose width or height is infinite, on which it fails; the search
  then sees no moving ship.
- A search is ended by its states alone, never by time: as the reference's lockstep mode ends it (`deterministic`),
  not its 6 milliseconds a search in single play.
- The port follows the reference's JS search, not its WebAssembly, which parts from it only as found above.
- A try given more than 2^30 − 80 states, or states not a number, keeps no state but its start: as the reference
  does for not a number, and for infinity and from 2^31 to 2^32 where it does not loop.
- The states reached are kept in a map by their keys, where the reference keeps a table it looks through: the same
  answers. A key past 32 bits, which the reference keeps wrapped and compares whole, is never found again; the first
  entry for its wrapped value is kept.
- A detour's route is given with whether it is partial (`Found::Detour`), where the reference marks both on its last
  point.
- There is no detour where the map's width or height is not finite or the ship's place is not a number, where the
  reference's never ends or its search has already failed.
- The coarse way's heap grows as cells are pushed, held to the reference's eight entries a cell.
- The path finder keeps each ship's route and where it stops by the ship's id, where the reference keeps them on the
  ship (`route`, `slotAt`), and lets them go when told (`forget`). It does not keep where a route was steered to stop
  (`end`), which nothing reads, and gives each waypoint anew, where the reference reuses one.
- Only the battle thread's lockstep mode is ported: the route threads, their batching, the WebAssembly search and
  searches budgeted by time are not needed in a room.
- `paths` reads the game's data through `xml`'s object database, as `tactical` does. What sizes a ship besides its
  type comes as a `Body`, which the space world builds; its scale and radius are none where 0 or
  not a number, as the reference's `||` reads them.

## Land paths

`LandPaths` is `landpath.js`'s `LandPaths`, the land world's paths ([[Land]]). The world gives its ground as a
`LandGround`: its cells a side, a count that changes with it (`groundVer`), each cell's kinds of ground and whether it
is open, and the play area's corners.

- **The grid** (`sync`): filed again only when the ground's count changes, so a change the world does not count is not
  seen, as in the reference. Each cell is its kinds of ground, an obstacle outside the play area (on its edge too) or
  where the world has it shut, and clear dropped where it has other kinds. The play area, from its corners rounded to
  cells, is cut row by row into rectangles of cells alike, each grown from the first cell of none across and down,
  then on along the side that held while it is less than twice as long as wide (`grow`); two cells in a row are two
  rectangles. Each rectangle's neighbours are listed right, left, below and above, a run of one listed once.
- **Zones** (`zones`, `zoneAt`): for a mask of kinds of ground, the rectangles it may stand in joined through
  neighbours, kept for each mask until the grid is filed again.
- **The search** (`search`): from the start's rectangle to the goal's, each step crossing to a neighbour at the cell
  nearest the last on their shared edge, costed by the distance and, where more room than 20 is asked, made dearer
  where the way leaves less (`stepCost`), and by the danger kept from, the dearer of the step's two cells. Costs are
  held as 32-bit floats, a heap gives the least cost with the distance left first, and each pair of rectangles is
  closed once left. It gives up past twice as many states as the grid has cells, or 20,000 pairs, never by time.
- **The way** (`way`, `request`): the cells crossed at, with the start and goal where they are off their cells'
  centres. With room asked, the way found without it is walked, and each stretch narrower than asked is searched again
  with it.
- **Smooth** (`finish`, `pull`, `cut`): points skipped where a straight, roomy line past them is open, found by
  halving; then corners cut where a line across them is, each part of a stretch tried in turn where the whole is not.
- **Lines** (`line`, `seg`, `cells`): within one open rectangle a line is open; else it is halved until a half is under
  40 long, then walked cell by cell, with a danger no cell dearer than half again the dearer end; where one is shut, it
  says how far the line got. `wide` asks it of the corners of a cell's square, `roomy` and `across` of the room beside
  it, every 20 along, by lines out to either side (`side`).
- **What the world asks:** `route` (from the nearest cells a unit may stand on where it may not stand at its ends, none
  where they are in different zones, without its first point; the goal alone where nothing is left), `reaches`
  (stopped at the goal's rectangle), `zone_goal` (the goal itself in the unit's zone, else the nearest cell to the unit
  that is, in rings round the goal out to 29), `nearest_cell` (in rings out to 39, row by row from the row above), and
  `line`, `request`, `rect_of`, `zones` and `zone_at`, which the world reads itself.

Claude's calls, for the owner to change:

- The reference keeps what an ask is made with (the mask, the room, the danger) on the object, and the world sets the
  mask before it reads lines and zones; each ask here is given them. Each of the reference's asks sets what it reads,
  so what one leaves behind changes no later answer.
- A play area whose corners cross throws in the reference, making the grid; here it files no rectangles, and no route
  is found.

## Zone routes

`LandZonePaths` is `landzones.js`'s, over a land map's AI zones ([[Maps]], Zones), which the AI plans by.

- **Neighbours:** a zone's links of some kind to zones in the list, ordered by the CRC-32 of their places as 32-bit
  floats, join two zones only where the link runs from a zone to a later one; a link from a later zone to an earlier
  joins nothing unless the earlier links back. Each link's kinds are kept by the first zone's place times the count of
  zones plus the second's number, as the reference keys them, so a link to a number past the zones lands on a later
  zone's key.
- **`route`:** a search from one zone to another; a step costs the distance between the zones as a 32-bit float, and
  but into the goal, made dearer by kinds of link (`link_factors`), by zone values (`hints`, from a level, by a weight;
  a name every JavaScript object answers to reads as not a number where the zone has no value of its own), and by the
  threat in the zone, below the threshold as a share of it; a link without a kind of the mask, or a zone whose threat
  passes the threshold, is not taken. Costs are 32-bit floats; the distance left is added before rounding. A route to
  its own zone is that zone alone, of no cost.
- **`reach`:** the zones reached ring by ring from one without crossing a zone whose threat passes the threshold;
  from a zone itself past it, the largest such group beside it.

The threat is the AI's (`zoneThreat`, its mind's `at`), given to each as a function of a zone's place, and the map's
`zonePaths` is held by whatever asks; both come with the AI.

## Checked

400,000 random cases through the reference's own `pathcore.js`, with its sine, cosine, arc tangent and arc cosine
taken from `libm`: outlines of every size and facing, still and moving, near and far, and on a lattice where they meet
exactly at a step's start, its end or between; tangents from every side, inside the circle, at its centre, at the goal
and on its facing line, with radii of 0 and below; speeds steady, changing, and changing over exactly the distance the
change takes; budgets of whole and fractional tries, with growth of 0 and below; routes of up to 40 nodes of every
step, arriving on a facing and not; numbers not a number, infinite, 0, -0 and 10^300. 5,264,932 checks, no difference.
Of 49 changes to the port, 41 were caught; the eight missed cannot change a result (guards whose case the inputs
already decide, a sign the caller's absolute value hides, and an arc point past the goal that is dropped either way).

The scene: 6,300 random scenes over 21 seeds through the reference's own `PathCore`, filed as `pathworker.js` files
them, with `libm`'s sine, cosine and arc tangent: maps small and large; up to 6 fields of every kind, 40 still ships
and 25 moving ones of every layer, extent and facing; courses of none to 6 points, their times equal or out of order;
ships asking from their own place; horizons and static bonuses of every sign; numbers not a number, 0 and -0. Their
hazards, the fields avoided, slots, and 289,800 sweeps, plainly and as `findOnce` gathers (its start copied into the
harness, as it is not yet ported): 422,100 checks, no difference. Of 64 changes to the port, 55 were caught by the
comparison and 4 more by the crate's tests, which alone catch 50; the five missed cannot change an answer (a round
field's facing, which moves its reach by no more than rounding, and four shortcuts that only spare work: the cells a
still ship or a step is filed over, a box tested before the exact test, and a mark against testing a moving ship
twice). `js::round` against V8's `Math.round` on 4,000,000 numbers, halves, edges and random bits: no difference.

The search: 10,000 random searches over 40 seeds through the reference's own `engineFind`, its JS and its WebAssembly,
on scenes filed as `pathworker.js` files them, with `libm`'s sine, cosine, arc tangent and arc cosine: constants about
the game's and far from them; budgets infinite, the game's and random; things on the way, moving ships crossing it,
fields; facings and none; numbers not a number, 0 and -0. 124,992,659 states, every route point, state count and kind
the same as the JS. The WebAssembly parts from it on 275, every one traced to the two causes above: with the store
sized for the largest try, only those with a number not a number part. And 6,000 more random searches; with the game's
constants, 3,000; budgets not a number, infinite, negative, 0 and 3 × 10^9 and states not a number, 1,000; far goals
in tiny steps, 200; and searches worked round a structure past the 32-bit keys, 200: no difference. Of 87 changes to
the port, 81 were caught, 77 by the comparison and 4 more by the crate's tests, which alone catch 61. The six missed:
three cannot change a result (the turns at the start never pass half a turn, a state at full speed has the try's own,
and which entry a wrapped key keeps matters only 16,384 cells away); two only where a ship's reach is not a number
(fields crossed from the first try); and one where a state at full speed is within 1 of the goal yet has not arrived.

The detour: 10,000 random finds over 40 seeds through the reference's own `find`, on scenes as for the search: 2,247
detours, 635 of them partial; 175,436,204 states; every route point, state count, kind and detour flag the same as the
JS. And 4,000 at the detour's edges: maps tiny, inside out, 5 × 10^5 and 2 × 10^6 across (the larger with no moving
ships, as the port indexes none there) and not a number; still ships of reach 0, not a number and up to 5,000; fields of
radius infinite, not a number and up to 10,000; ships of radius not a number, 0 and below; a ship or goal not a number,
and goals far off the map; facings not a number, infinite and 0; few states and small budgets. 382 detours, 61 partial,
and 135 where the reference never ends, on which the port finds nothing: no difference. Of 73 changes to the port, 61
were caught, 60 by the comparison and 1 more by the crate's tests, which alone catch 33. Two of the twelve missed cannot
change a result (the padding's floor of 60, as a cell is at least 100, and the map's width of at least 1, as its cells
across are at least 1). The rest need what no case gave: a distance exactly a reach (three); a leg shorter than 3 ×
10^-5 but not 0; a ship in a hard cell yet beyond every reach, by a corner a diagonal step passes; more open cells than
the grid has; a top speed below 1; a leg through the padding the search would not fly straight; a searched leg flown
between two others; and a leg's search out of states before its last try.

Kept since in `tools/compare` and run by `cargo xtask compare` ([[Porting]], step 6): the geometry, the scene, and the
search with `find` in one comparison, half its cases each and three in ten of the `find` cases at the detour's edges.
With seed 1 in full: 400,000 geometry cases, 5,304,338 checks; 1,000 scenes, 69,914 checks; 1,000 searches with 93
detours, 26 partial, and 10 where the reference never ends, 47,919 checks; no difference. `cargo xtask check` runs
40,000, 200 and 100 of them. Of 48 of the changes above put into the port again, about every fourth of each list, 44
were caught. One, a turn at the goal not wrapped, makes the port loop forever on a heading of 10^300, which the check
meets as never ending and CI fails after 30 minutes. The three missed were missed before: a guard whose case the
inputs already decide; the facing past a course's end where its last two points are less than 1 apart, which the
crate's tests catch; and a leg shorter than 3 × 10^-5 but not 0.

What the search reads of the game's data, kept as `paths-reading`: 40,000 random cases with each of seeds 1, 2 and 3
through the reference's own `Pathfinder` constructor, `layerMask`, `offsetOf` and `ext`, on its own `ObjType`s with
a GameConstants of random values, and the port on files holding the same texts. Constants given or not, as numbers,
0, -0, infinities and texts that are not numbers or only start with one; tags given twice or written in other cases,
and values given by the type the unit is a variant of; layer names in every case between every separator and others;
offsets with leading and trailing separators and runs of them; ships and structures with and without model and
collision boxes, of scales and radii 0, -0, not a number and infinite. 3,227,374 checks, no difference. Of 27 changes
to the port, all were caught, by the check's 4,000 cases too; the crate's tests alone catch 20.

The path finder, kept as `paths-pathfinder`: random battles through the reference's own `Pathfinder`, run as
`deterministic` runs it, with `libm`'s sine and cosine, each battle's events replayed on the port: each step's filing
and `version`, every waypoint, route (goal, facing, points, the last in full, the next, version, times and order) and
place to stop, and every course looked up, compared to the bit. Up to 24 ships, 6 structures and 8 standing ships on
maps 3,000 to 12,000 across, among fields of every kind, more added as they go; constants about the game's, and
budgets down to a few states; obstacle offsets on structures and ships; ships pressed against others, at a top speed
of exactly 2, and still ones with no heading; orders to places beside and past structures, close by on a facing, to
stop there, after another ship at a chasing distance, shared by groups and through fields of each kind, changed as
they go, to another facing or none; slow ships walled in once they have a route, given new orders and let out again;
structures lost, ships dying and jumping, and the clock set back. With seeds 1 to 4, 200 battles each: 872,561 ships
asking their way, 36,190 searches, 130 routes kept where a search found no way, 17,259,865 checks, no difference.
`cargo xtask check` runs 10 battles. Of 47 changes to the port, 44 were caught, 43 by the comparison (40 by the
check's battles) and 1 more by the crate's tests: the dead and those in hyperspace filed, which the comparison cannot
see, as the world never gives them to the path finder. The crate's tests alone catch 17. The three missed cannot
change a result but at its edges: the structures' hash without its added 1, which parts only where two sets of
structures hash alike; a stop's check not a number, which needs a clock not a number; and the speed `stillGood` times
its legs at, as it asks only of still ships, which times do not move.

Land paths: 30,000 random grids (seeds 1 to 3, 10,000 each) through the reference's own `LandPaths`: two to 48 cells a
side, cells of every kind of ground and blocks of them, some shut, with a play area or none; up to 14 asks each, as the
world makes them, with the masks units walk by: routes with and without room and danger, whether a route reaches, goals
brought into a unit's zone, nearest cells, lines, ways requested, rectangles and zones; between them the ground
changed, now and then without its count. 6,860,727 checks, no difference. The comparison found that the reference's
way keeps a -0 from its start's cell, as it holds the cells it crosses in plain arrays; the port lost it, and keeps it
now. Of 66 changes to the port, 60 were caught, three only in 10,000 cases (the halving's length, the room's added
tenth and pairs closed). Four cannot change a result: the two kinds of neighbours' border check and a neighbour listed
twice, as the cells beside a rectangle always have rectangles and a pair seen again is no cheaper; a rectangle sought
in the grid's border column, which holds none; and `reaches` without the zones' check, as a mask's search reaches the
goal's rectangle exactly where they share a zone. Two need an exact tie: a stretch to cut exactly 15 long, and room
exactly a tenth short of that asked.

Zone routes: 60,000 random sets of zones (seeds 1 to 3, 20,000 each) through the reference's own `LandZonePaths`: one
to 30 zones at places alike, on a grid and not, with values by name and links to zones there and not, of every kind
and none; up to eight asks each: routes from and to zones there and not, with thresholds (below 0 too), weights, link
masks (-2 among them), dearer kinds of link, hints (names every object answers to among them) and threats, odd ones
too; and the zones reached from one. 1,107,941 checks, no difference. The comparison found two faults in the port: a
link's kinds kept by its pair of zones, where the reference's key lets a link past the zones land on another pair; and
the distance left rounded before it was added. Of 25 changes to the port, 23 were caught, five only once the cases
held masks below -1, thresholds below 0 or 20,000 sets. Of the two missed, a zone over the threshold beside the start
left unmarked cannot change a result, as no zone over it is filled; and a zone closed but reached cheaper not opened
again changes a route only where it is reached cheaper twice before it is taken again.
