# AI

The computer players: `crates/ai`, which the room runs for each side the AI plays ([[Architecture]], Rules), and the
strategic weights in `crates/galaxy` that the AI, auto-resolve and the story share. So far the strategic weights; this
note holds the order the reference's rows come over in, and a section for each slice ported.

## What the AI rows call

The galactic AI (`galacticai.js`'s `GalacticAI`) is stepped by the galaxy's turn. It reads its player's AI files,
builds a picture of the galaxy's forces (`galacticforces.js`'s `GalacticForces`), weighs goals and plans them
(`galacticplanning.js`), splits its credits (`galacticbudget.js`), routes fleets over its own network
(`galacticnetwork.js`, `airoute.js`) and moves what no plan holds (`galacticfreestore.js`). The space and land AI
(`ai.js`, `aiplans.js`, `spacebrain.js`, `spacegoals.js`, `landai.js`, `landbrain.js`, `landgoals.js`) run in battles.

What each galactic row imports (leaves first):

- `galacticforces.js`: the database, `galaxy.js`'s `forceKind`, `galacticowner.js`'s `shipOwner`. Its weights are read
  by auto-resolve (`galacticautoresolve.js`), the story (`galacticstory.js`), the scripts' host (`scripts.js`'s
  `tacticalPower`), planning and the free store.
- `evaluatetypelist.js`: `galacticforces.js`'s `strategicCategories` and `factionRelated`.
- `galacticnetwork.js`, `galacticbudget.js`: the database alone.
- `airoute.js`: `galacticrelation.js`, `galacticbribe.js`'s `controllerOf`; `fleets.js` calls it through `AiRoutes`.
- `galacticfreestore.js`: `galacticforces.js` and the galaxy's rows.
- `galacticplanning.js`: all of the above and much of the galaxy.
- `galacticai.js`: planning, the budget, the forces.

## The order

Claude's call, for the owner to change: each slice a pull request, ported before what calls it, each compared with the
reference's own functions on random cases, as the galaxy is.

1. **The strategic weights:** `galacticforces.js`'s `strategicCategories`, `strategicPower`, `tacticalPower`,
   `startingSpawns`, `factionRelated` and `orbitBlockaded`, into `crates/galaxy`, as auto-resolve waits on them.
2. **The AI's picture of forces:** `galacticforces.js`'s `GalacticForces`, with `evaluatetypelist.js`, starting
   `crates/ai`.
3. **The network:** `galacticnetwork.js`.
4. **Routes:** `airoute.js`, behind the galaxy's `AiRoutes`.
5. **The budget:** `galacticbudget.js`.
6. **The free store:** `galacticfreestore.js`.
7. **Planning:** `galacticplanning.js`, in slices.
8. **The galactic AI:** `galacticai.js`.
9. **Battles' AI:** `spacebrain.js`, `spacegoals.js`, `aiplans.js`, `ai.js`; then `landbrain.js`, `landgoals.js`,
   `landai.js`.

## The strategic weights

`crates/galaxy`'s `strategic` (`galacticforces.js`'s free functions). A type's members are its Squadron_Units where it
names any, else its Company_Units, those the database has, each as often as named.

- **Categories** (`strategic_categories`): its members' together, else its own CategoryMask's, in capitals.
- **Power** (`strategic_power`): its members' summed at a single's precision, else its AI_Combat_Power at a single's
  precision and at least 0.
- **Kept for the database's life** (`StrategicCache`, the galaxy's `strategic`): each type's categories and power once
  worked out. A type is kept only once its members are; a type met again among its own members' members reads as none
  (no categories, power 0), so which type of a loop is asked for first changes what the others hold, as in the
  reference.
- **Tactical power** (`tactical_power`): a team's (its first Company_Units, else Squadron_Units, member Create_Team)
  is its power times its Max_Squad_Size, made whole, over its members named, held to 0 to 1, each at a single's
  precision; else its power.
- **Spawns** (`starting_spawns`): from the level (at most 5) down, the first Starting_Spawned_Units_Tech_ that names a
  type the database has, as pairs of type and count (0 where not a number); with `exact`, the level alone. A level
  not whole reads a tag named by it (`_Tech_2.5`), as the reference does.
- **Factions' own lists** (`faction_related`): an owner that is a faction holds friendly the owner it was first asked
  for, as written in capitals and untrimmed, and those its Allies name; as enemies those its Enemies name. Kept for the
  database's life, so a faction first asked for as ` Rebel` does not hold `Rebel` its friend.
- **Blockades** (`orbit_blockaded`): the first fleet at a planet, not in a jump and with a unit alive, decides: the
  orbit is held where it or the planet has no owner, or the planet's owner's lists do not hold it a friend.

## Claude's calls, for the owner to change

- The order of the slices (above).
- `galacticforces.js` is split: the weights, which auto-resolve and the story read, live in `crates/galaxy`; the AI's
  picture of forces in `crates/ai`, which stands on `galaxy`. So the crates form no cycle, and `galaxy` reaches the
  AI's route filter only through its `AiRoutes` hook.
- The reference's memo of factions' relations, kept by owner's name for the page's life, is not kept: within one
  database it gives what working each out again gives. The faction's first owner, which does change answers, is
  kept, in the galaxy's `strategic`.
- What types spawn is worked out each time, where the reference keeps it: the same answer.

## Checked

Tested offline: `ai-forces` at seeds 1 to 3, 20,000 random cases each, through the reference's own
`galacticforces.js` (its memo of relations cleared for each case's database), on databases read by its
`loadGameData`: types with members in chains, loops, twice, missing and in any case, both kinds of members, categories
and combat powers written every way, teams and squad sizes, spawns at every level and `_Tech_2.5`, with counts written
every way; factions naming allies and enemies in any case; owners in any case, with spaces, empty and none; fleets in
orbit, in jumps, dead and empty; each case's steps in a random order on one cache. 450,166 checks, no difference.

Twenty-four faults put in on purpose: twenty-three caught by the comparison, nineteen by seed 1's quick run:
categories not kept; a loop read as 1; members summed past a single's precision; a power below 0; companies before
squadrons; own categories with members; a squad size not made whole; a share not held to 1; Create_Team ignored; spawns
stopping at the first level; a count not a number kept; levels up to 6; a level written whole; the first owner
trimmed, not allied, or replaced by a later; others trimmed; allies read as enemies; fleets in jumps or dead deciding;
the last fleet deciding; power not kept; names compared in their case. One cannot change a result: an empty owner
looked up as a faction, which the database finds none by.
