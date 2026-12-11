# Land

Land battles' rules: `crates/land`, with the leaves it stands on in `xml`, `maps` and `paths` ([[Architecture]], The
battle's objects). So far the tables and the ground; this note holds the order the reference's rows come over in, and a section for
each slice ported.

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

## Tables

`LandTables::load` in `xml` is `loadLandTables` (`landtables.js`): twelve files of the data folder, each read into its
table; a missing or empty file gives an empty one. An XML file's entries are the children of its first top element
that has children. Keys keep the case the reference gives them and the order it first met them, a later entry of a key
taking an earlier one's value. A number the files leave out, or write as anything but a finite number, takes the
reference's default; where the reference writes `x || default`, 0 takes it too.

- **Surfaces** (SurfaceFX.xml), by group in capitals, then kind in small letters (`Surface`): names of effects, `none`
  in any case read as none; changes to speed, defence, damage dealt, sight and range; the ground's damage and its
  delay. A group's track bones are its own, else the first a kind gives.
- **Weather** (WeatherModifiers.xml), by name in small letters: its texts, trimmed; and each change with a `name` and a
  finite number, as sight, speed or aim by how its tag starts, by the name in capitals.
- **Scenarios** (WeatherScenarios.xml): each child whose tag holds `phase` is a phase, `clear` unless named, lasting a
  second at least and easing out a tenth at least.
- **Decals**, **difficulty** (named without a `_Default` ending), **tracks** and **lightning** (its ranges least first,
  its colours from 0 to 1) as the reference reads them.
- **Weather sounds** (WeatherAudio.xml): each entry's text split at commas, three fields at least and a sound not
  `none`; intermittent where its tag says so.
- **Animation events** (AnimationSFXMaps.txt): lines of four words or more starting `SOUND` or `SURFACE`, by animation
  in capitals, timed in hundredths of a frame at 30 a second.
- **The radar** (RadarMap.xml): found by the reference's patterns, not as a tree: comments taken out, then each colour
  set by name and each colour of a kind in small letters; the fog's colour, 10, 10, 10, 100 unless given.
- **Movement classes** (MovementClassTypeDefs.xml): each class the kinds of ground its text names between bars, as
  `terrain`'s bits (`TERRAIN`); a class of none is left out. **Terrain effectiveness**: each class's numbers by
  terrain, none below 0.

The rules read surfaces, weather, scenarios, difficulty, movement classes, terrain effectiveness and lightning's names;
the rest only the client draws and plays, read here so both read the files one way ([[Architecture]], The client).

## The ground

`maps`'s `height_at` is `heightAt` (`terrain.js`): the terrain's height between the four points of its grid round a
place, 20 apart (`CELL`), the place kept just inside the grid; a grid of fewer than two points a side, or a place not a
number, has none. To it are added the craters' changes, found the same way on their own finer grid (`Dig`), and it is
raised to a pad's top and then a rock's (`Tops`) where one is above it. A top's cell is found as the reference finds
it, as a 32-bit whole number, so a place far off can wrap onto the grid. What lies on the terrain is a `Ground`, none
of it in a land battle.

`land`'s craters are `terraindig.js`'s:

- `crater_for` (`craterFor`): a blast's crater is 0.42 of its radius, kept from 5 to 48, and a quarter of that deep; a
  laser's is 0.7 as wide and half as deep for its size. One less than 1 deep, or of a blast of no radius, is none.
- `dig_grid` (`digGrid`): five points to a cell of the terrain's, made flat the first time it is asked for.
- `add_crater` (`addCrater`): each point of the grid within 1.4 radii of the centre is lowered in a bowl to the
  crater's depth at its centre and raised in a rim near its radius, then kept from 26 below to 5 above, held as the
  reference holds it, a 32-bit float. It gives the box of the grid it touched.

Found in the reference, for the slices that call them: Battlefront digs a crater only where the ground is drawn
(`shooter.js`'s `applyCrater` needs the game's ground mesh), and `paveTerrain` changes a cell's layer only where the
terrain is painted, so the surface under a unit can hang on drawing. The room does both without drawing; whether that
parts from the reference headless is settled with the slices that call them.

## Checked

Tables: 60,000 random sets of files (seeds 1 to 3, 20,000 each) through the reference's own `loadLandTables`, made to
read each set afresh: each of the twelve files there or not, its entries' tags and attributes in any letter case,
numbers odd and not numbers, `none`, empty values, the first top element empty, bytes past ASCII, lines of animation
events in any spacing, and the radar's comments, sets and colours whole, cut or misspelt. 14,360,589 checks, no
difference. Each of 34 changes to the port was caught; one, a weather change sorted by a tag holding `Speed` anywhere,
only once the cases held such a tag.

The ground: 30,000 random terrains (seeds 1 to 3, 10,000 each) through the reference's own `heightAt`, `craterFor`,
`digGrid` and `addCrater`, with its cosine and exponential taken from `libm`: grids of none to twelve points a side,
heights odd now and then; pad and rock tops on their own grids; heights asked for inside, on the edges, off the grid,
far enough off to wrap and at places not numbers, before and after up to five craters of every size and depth; each
crater's box and every point of the dig grid it changed; and the craters of random blasts. 4,686,798 checks, no
difference. Of 28 changes to the port, 26 were caught, two only once the cases held a crater whose rim reaches a point
of the grid exactly and the blast whose crater is exactly 1 deep. The two missed cannot change a result, or only
within the last bit: the point before a place found by rounding down rather than toward 0, which differs only on a
grid of fewer than two points, where there is no height either way; and a crater's distances found without
`Math.hypot`'s care, whose last bit the grid's 32-bit floats lose.
