# Rules

Each rule holds everywhere from the first commit: no baselines, no lists of exceptions. All but two are No Shores'
rules, which the owner agreed there and which carry its lessons from DFO Online; *The Reference Is the Measure* and
*No Game Data in Git* are this port's own ([[A True Port, the Reference Its Measure]]). A new rule needs the owner's
agreement.

| Rule | In short | Checked by |
|---|---|---|
| The Server Decides | A client sends orders and shows what the room sends; it never decides an outcome | review |
| Agree to the Bit | The rules are written once, in Rust, and give the same result to the bit natively and as WebAssembly: no platform maths (`libm` instead), no clocks, no unseeded randomness, no iteration over unordered maps in a result | clippy's disallowed methods, the WebAssembly build, review |
| The Reference Is the Measure | Behaviour comes from `reference/` and the original's data; a port names the file and function it follows | review |
| No Game Data in Git | No file of the game, and nothing made from one, is committed; tests build the bytes they need | review |
| Small Files | A source file holds 600 lines at most, a test file 800 | the size check |
| Names Say What They Are | Names are spelled out | clippy |
| Comments Say Why | Eight lines at most, and no history: history goes in the pull request | the comment check, review |
| Notes Say How It Works Now | Each system has a note, updated in the same change | review |
| Tests Check Behaviour | Tests go through public functions on inputs a reader can follow, and never pin a line or a layout | the compiler, as each crate's tests sit outside it; review |
| Short Branches, Green Main | A pull request for each small change, merged within days; `main` always passes the check | CI |
| Generated Files Stay Out of Git | Bakes, builds and renders live outside git | `.gitignore`, review |
| Versions Are Not Counters | The protocol's version is its schema's hash | review |
| Plain Text | Text is short and plain, never bloat | review |
