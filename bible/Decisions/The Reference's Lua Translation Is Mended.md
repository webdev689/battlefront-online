# The Reference's Lua Translation Is Mended

> Asked whether the reference's fork should have its `lua50.js` mended, since it leaves a register unset when the
> register is read twice and so breaks each numeric `for` 5.0 compiles: "Yes fix it here."

## What it settles

- The fault in the reference's translation of compiled Lua is mended in the fork, `webdev689/Empire-At-War-MMO`,
  so battles can be checked against the reference where compiled scripts run.

## Claude's calls

- The mend is made in the fork as a change of its own (its pull request 1), and `reference/` is pinned to it
  ([[Lua]]).
- The other faults of the translation found on the way are mended with it: upvalues never closed, a `for`'s last
  turn, and `(f())` in a list's last place. What still differs from 5.0 is Fengari's own, as 5.3 does it, and is
  left: mending it would mean changing Fengari.
- The fork runs no checks of its own on a pull request (its Actions are off, as in any fork until turned on), so its
  tests that need no game are run here before it is merged.
