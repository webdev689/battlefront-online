# Pull Requests Are Claude's to Open and Merge

> Asked whether to open a pull request for the Port Map and merge it, and to use one for each change from then on:
> "your decision"

## What it settles

- How changes reach `main` is Claude's call.

## Claude's calls

- Each change is a pull request of its own, squash-merged by Claude once `cargo xtask check` passes in CI on its
  head, so `main` stays green and its history one commit a change ([[Rules]], *Short Branches, Green Main*).
- Deploying is not covered: when there is something to deploy, it waits for the owner's yes.
