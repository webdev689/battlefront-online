# Paths

Path search and routes: `crates/paths`. So far the geometry the space search stands on and the scene it looks
through, from `pathcore.js`, ported ahead of the search itself (`pathcore.js` with `wasm/pathsearch.ts`, which the
reference holds to the same routes).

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
between the rings round a taken goal. A ship (`Ship`) comes as the snapshot sends it, its asteroid damage and shields
already cleared by an order to fly through them.

- `Track::place_at` is `at`: where a moving ship is at a time, along the stretch it is on, or at its first or last
  point outside them, facing along the stretch where that is longer than 1, else the way it heads.
- A ship sees a still one (`sees`) that is a structure or is in every layer the ship is in, never itself; a moving
  one in every layer the ship is in, never its own.
- `hazards_for` is `hazardsFor`: asteroid fields where asteroids damage the ship, ion fields where it has shields.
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

## Found in the reference

Kept as the reference has them, as the search's costs and routes are to be checked against the reference's; whether
mending them changes routes is measured once the search is ported.

- A ship already on the goal's facing line meets the arrival circle at the goal, and the angle left to turn comes
  out 0 or a whole turn by the last bits of rounding, so that its arc would loop once round.
- A distance too short for the change of speed is timed as from rest, whatever the speed the ship starts at.
- A route thread's ship is sent without its shields' strength, which `hazardsFor` reads, so there no ion field is a
  hazard; on the battle thread, which searches in Node and with `?pathsync`, a shielded ship steers round them. The
  port follows the battle thread, which the world's slices are checked against.
- A nebula counts as a kind of field, so a ship in a field that is both asteroids and nebula steers round no ion
  field that is a nebula too.

Claude's calls, for the owner to change:

- A node is a record, where the reference keeps columns of numbers; its parent is its index, the start's unused.
- A route point the reference gives no nearness has one not a number, which reads as none.
- Still ships are filed by column and row, where the reference folds the two into one number, mixing a cell with
  one 65,536 rows off in the next column; the same answers, as each ship found is tested exactly.
- A still ship over more than 4,096 cells is kept apart and tested wherever its cells would be, and a step over more
  than 1,024 cells tests each ship's own cells: the same answers, without filing or looking through millions of
  cells.
- A still ship, or a step, whose cells are not finite is filed nowhere and meets no still ship; the reference does so
  for one not a number, but loops forever on one at infinity.
- The moving ships' cells are kept whole beyond 32 bits, where the reference wraps them, and can loop forever on a
  place beyond about 1.7 × 10^12. No index is made of more than 16,777,216 cells, which the reference makes however
  large, or of a horizon that gives no sample, on which it fails; the search then sees no moving ship.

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
comparison and 4 more by the crate's tests, which alone catch 50; the five missed cannot change an answer (a round field's facing, which
moves its reach by no more than rounding, and four shortcuts that only spare work: the cells a still ship or a step
is filed over, a box tested before the exact test, and a mark against testing a moving ship twice). `js::round`
against V8's `Math.round` on 4,000,000 numbers, halves, edges and random bits: no difference.
