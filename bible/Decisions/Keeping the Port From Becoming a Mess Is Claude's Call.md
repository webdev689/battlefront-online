# Keeping the Port From Becoming a Mess Is Claude's Call

> Asked, after an audit, whether a test's listing may run past the eight lines a comment holds, and whether the
> comparisons with the reference should be kept in the repository: "Its all up to you. I just dont want to keep going
> and end up with a mess"

## What it settles

- How the port is kept in order as it grows is Claude's call, so that going on does not leave a mess behind.

## Claude's calls

- The [[Rules]] hold without exceptions, as they say. Three Lua tests whose listings ran past eight lines were split,
  each listing within eight.
- A rule checked only by review, which slipped, is checked by machine where it can be: a comment's eight lines are
  now a repo check of `cargo xtask check`. Each crate's tests sit outside it, in `tests/all/`, so the compiler
  holds them to the crate's public items, as *Tests Check Behaviour* asks.
- The comparisons with the reference are kept in the repository and run by `xtask`, so a check a note records can be
  run again by any later session ([[Porting]], step 6).
