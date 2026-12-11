# Land

Land battles' rules: `crates/land`, with the leaves it stands on in `xml`, `maps` and `paths` ([[Architecture]], The
battle's objects). Nothing is ported yet; this note holds the order the reference's rows come over in, and will hold a
section for each slice ported.

## What the land rows call

`land.js`'s `LandWorld` holds a land battle: its sides by number, units (`LandUnit`) and squads (`LandSquad`), the
ground's grid, build sites, economy, sight, orders, formations, movement, targeting, firing, shots and damage. Its
9,667 lines mix in model loading, posing and drawing, which are the client's ([[Land Battles]]).

What `land.js` imports, by where it goes:

- Ported already: `db` (`xml`'s database); `firemodes.js`, `projectilemods.js`, `survivors.js`, `combatmods.js`,
  `tacticalrules.js`, `diminishing.js`, `priorities.js`, `weaponswap.js`, `projflight.js`, `bounty.js` and
  `losingbonus.js` (`tactical`); `simrandom.js` and `unitnames.js` (`game`); `animkinds.js` and `collmesh.js`
  (`models`). `battlepowers.js`'s `powerOn` is being ported into `tactical`.
- Leaves of its own, each ported before the world: `landtables.js` (the tables, and `TERRAIN`'s flags);
  `terrain.js`'s `heightAt` and `CELL`; `landsurface.js`'s `surfaceAt` and `surfaceEffect`; `landpath.js`'s
  `LandPaths`, which reads only the ground's grid, the map's play area and its kinds of cell.
- Rows that act on the world's own units and call back into it, so they come with the slices that make what they act
  on, as the space world's did: `landcollide.js` (calls `route`, `order`, `attack`, `standMove`), `landbase.js`,
  `landabilities.js`, `landclash.js`, `landgarrison.js`.
- The client's: `three`, `model.js`, `alo.js`, `ala.js`, `vfs.js`, `teamcolor.js`, `landinstances.js`'s
  `POSE_MARGIN` and `posecache.js`, which only decide what is posed and drawn; `tacticalcinematics.js`'s
  `SPACE_LAYER`, a height, comes as a constant.

Two rows the Port Map gives to land are called by others: `terraindig.js`'s craters only by `shooter.js`
(Battlefront), and `landzones.js` only by the AI (`landgoals.js`, `aiplans.js`). The craters feed `heightAt`, and
`heightAt` reads two more layers that only Battlefront makes (`shooter.js`'s `padTop` and `rockTop`); in a land battle
all three are absent.

## The order

Claude's call, for the owner to change: each slice a pull request, ported before what calls it, each compared with
the reference's own functions on random input ([[Porting]], step 6).

Leaves:

1. **Tables:** `landtables.js` into `xml`, every table it reads, with `TERRAIN`.
2. **The ground:** `terrain.js`'s `heightAt` and `CELL` into `maps`, with the crater, pad and rock layers it reads;
   `terraindig.js`'s `craterFor`, `digGrid` and `addCrater` into a new `crates/land`.
3. **Surfaces:** `landsurface.js`'s `surfaceAt`, `surfaceEffect` and `SURFACES` into `land`.
4. **Land paths:** `landpath.js` into `paths`, its grid of rectangles and zones first, then the search and the
   smoothing of its paths, two pull requests if it needs them.
5. **Zone routes:** `landzones.js` into `paths`.

Then the world, into `crates/land`, compared with the reference's world built headless:

6. Units and squads: `LandUnit`, `LandSquad`, what a type gives them (`landUnit`, `landHealth`, `costOf`, `landPop`,
   `buildsFor`), sides and ids, spawning short of models.
7. The ground's grid: open cells, stamping and blocking (`isOpen` to `mendGround`), shields' cover, surfaces each step.
8. Routes and moves: `route`, `reaches`, moves begun, failed and retried, repaths.
9. Sight: `updateSight`, the view cells, sight lines.
10. Economy, population and points.
11. Weather, energy, combat mods and bonuses.
12. Targeting: `attack`, `retaliate`, `advance`, `pickFoe` and priorities.
13. Damage and death: `hurt`, `die`, survivors, bounties.
14. Firing and shots: `fire`, `fly`, `flyShot`, deflecting, blasts, `fireGuns`, `fight`.
15. Movement: teams and their layout, walking, turning and turrets, with `landcollide.js`.
16. Orders, groups and formations, marching, `attackGroup`.
17. Build sites, buying, upgrades, selling.
18. Reinforcing and transports.
19. The base (`landbase.js`) and garrisons (`landgarrison.js`).
20. Abilities (`landabilities.js`).
21. Hero clashes (`landclash.js`).
22. The step (`update`).

Then `landcommands.js`, `campaignland.js` and `landgame.js`'s rules; Battlefront (`shooter.js` and its rows) after.
