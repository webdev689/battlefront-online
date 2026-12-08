# Paths

Path search and routes: `crates/paths`. So far the geometry the space search stands on, from `pathcore.js`, ported
ahead of the search itself (`pathcore.js` with `wasm/pathsearch.ts`, which the reference holds to the same routes).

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

## Found in the reference

Kept as the reference has them, as the search's costs and routes are to be checked against the reference's; whether
mending them changes routes is measured once the search is ported.

- A ship already on the goal's facing line meets the arrival circle at the goal, and the angle left to turn comes
  out 0 or a whole turn by the last bits of rounding, so that its arc would loop once round.
- A distance too short for the change of speed is timed as from rest, whatever the speed the ship starts at.

Claude's calls, for the owner to change:

- A node is a record, where the reference keeps columns of numbers; its parent is its index, the start's unused.
- A route point the reference gives no nearness has one not a number, which reads as none.

## Checked

400,000 random cases through the reference's own `pathcore.js`, with its sine, cosine, arc tangent and arc cosine
taken from `libm`: outlines of every size and facing, still and moving, near and far, and on a lattice where they meet
exactly at a step's start, its end or between; tangents from every side, inside the circle, at its centre, at the goal
and on its facing line, with radii of 0 and below; speeds steady, changing, and changing over exactly the distance the
change takes; budgets of whole and fractional tries, with growth of 0 and below; routes of up to 40 nodes of every
step, arriving on a facing and not; numbers not a number, infinite, 0, -0 and 10^300. 5,264,932 checks, no difference.
Of 49 changes to the port, 41 were caught; the eight missed cannot change a result (guards whose case the inputs
already decide, a sign the caller's absolute value hides, and an arc point past the goal that is dropped either way).
