# The Port Has a Repository of Its Own

> "Should we build a new repo for this"

> Told a new repository was the better home, with the fork kept as the reference: "https://github.com/webdev689/battlefront-online.git"

## What it settles

- The port lives in `webdev689/battlefront-online`.
- The fork, `webdev689/Empire-At-War-MMO`, stays the reference and keeps following its upstream.

## Claude's calls

- The fork is pinned as a git submodule under `reference/`, read and compared against, never built from.
