# Land

Land battles' rules: `crates/land`, with the leaves it stands on in `xml`, `maps` and `paths` ([[Architecture]], The
battle's objects). So far the tables, the ground, surfaces, land paths and zone routes, and of the world what a type
gives a unit, the world as it starts, with its squads, the room units have on its ground, spawning, the ground as it
changes, routes, sight, capture points, population and the economy, the weather, combat modifiers, energy, bonuses
and the surface under each unit, and choosing a foe with the damage units track; this note holds the order the reference's rows come over in, and a section for each
slice ported.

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
7. The ground's grid: open cells, stamping and blocking (`isOpen` to `mendGround`), shields' cover.
8. Routes and moves: `route`, `reaches`, moves begun, failed and retried, repaths.
9. Sight: `updateSight`, the view cells, sight lines.
10. Economy, population and points.
11. Weather, energy, combat mods and bonuses, and the surface under each unit each step (`tickSurfaces`), which adds combat mods.
12. Targeting: `pickFoe`, `nearestFoe` and priorities, and the damage units track. `attack`, `retaliate` and `advance`
    order the squad (`order`, `teamOf`, `marchGroup`), so they come with orders (slice 16), Claude's call.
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

How the world is to be compared, found while planning it: `spawn` makes a unit only where its model is built (it
returns without one where `buildModel` gives none), and reads bones and meshes from it; land has no headless battle
thread as space has. The reference's own land tests (`tools/test-land-*.mjs`) build a world without its constructor
(`Object.create(LandWorld.prototype)` with the fields a test needs) and make units with `landUnit` directly. The
comparison does the same, slice by slice. `land.js` loads in Node unchanged once a resolve hook (`node:module`'s
`register`) sends the bare `three` that eight files of its graph import to the vendored copy, which was tried; spawning
with models waits for models built in memory on both sides.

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

## Surfaces

`land`'s surfaces are `landsurface.js`'s rules; how a surface's status is shown, its icon and its pulsing tint
(`surfaceStatus`, `surfaceLight`), is the client's.

- `surface_at` (`surfaceAt`): where the ground is more than half a unit under water of mode 1, 2 or 3, the water's
  surface (water 4, lava 8, ice 7); else the kind of the terrain's layer at the nearest point of its grid, as a 32-bit
  whole number. A terrain of no grid, a place not a number, or a point of no layer is 0.
- `surface_effect` (`surfaceEffect`): for a unit of the surface groups its type names (`SurfaceFX_Name`, as
  [[Object Database]]'s `list` reads it), each group's kind of that surface, by the surface's name (`SURFACES`), in
  order: good ground's defence and damage dealt, high ground's sight and range, slow ground's and water's speed, each
  that is not 0 a modifier from `surface:` and the group in capitals; on lava and damaging ground, the last group's
  damage above 0 and its delay. A surface below 0 or of no name does nothing.

The reference keeps each type's effects once worked out; the port works them out each time, the same, and the world
may keep them.

## Land paths

`paths`'s `LandPaths` is `landpath.js`, whole: the grid of rectangles, zones, the search, routes and lines
([[Paths]], Land paths). Its `LandZonePaths` is `landzones.js`, routes between the map's AI zones, which the AI asks for
([[Paths]], Zone routes).

## What a type gives a unit

The first part of slice 6: `land.js`'s helpers on types, in `land`'s `types.rs`.

- `land_health` (`landHealth`): the type's `Tactical_Health`, or the default given, times the constants'
  `Object_Max_Health_Multiplier_Land`.
- `builds_for` (`buildsFor`): the types a structure's build list names after the faction's name, in any case, up to the
  next faction named; the campaign's list in a campaign's battle not played as a skirmish. No faction, or an empty one,
  builds nothing.
- `is_hero_company` (`isHeroCompany`): its tag, or one of its units', holds `hero` in any case, or a unit is in the
  `LANDHERO` category; `is_upgrade` (`isUpgrade`): its tag holds `upgrade`.
- `cost_of` (`costOf`): on a pad of a faction named, the pad's price; else the battle's ([[Tactical]]).
- `land_pop` (`landPop`): its land override where it has the tag, else its population; `member_pop_share`
  (`memberPopShare`): an equal share of the company's for each unit it lists, the whole for a member of the company's
  own type or where it lists none, nothing where the company has none.
- `time_of` (`timeOf`): its build time, 10 seconds by default.
- `pass_bits` (`passBits`): the kinds of ground a wall's text names; `income_split` (`incomeSplit`): what an income
  ability shares with allies, none where it does not say whether it splits.

`missingFor` reads what a side owns, so it comes with the world's sides.

## The world as it starts

The rest of slice 6 so far: `LandWorld::new` is the constructor, short of what later slices fill in (queues, sites,
weather, the map's objects).

- **Sides:** each faction a side, the side after them the wild one (`wild`); each side's team, its place unless given;
  each side's credits, difficulty multipliers (`SideMods`), earnings and reveals. Sides of one team share what they own
  (`owned`), by type name in the order first owned; `missing_for` (`missingFor`) is what a type's prerequisites name
  that the side's team does not own.
- **Unit caps** (`popLimits`): each faction's `Land_Skirmish_Unit_Cap_By_Player_Count`, pairs of a count of players and
  a cap, ordered by count; for the battle's count of sides, the cap at that count or between the two round it, whole
  toward 0, and 0 below the first or past the last; 10 for a table of fewer than two pairs. The reference splits the
  table at commas and at the letter `s` (its pattern lacks a backslash), so a table written with spaces alone has no
  pairs; the port does the same.
- **The ground:** each cell's kinds of ground from the map's passability (clear where it gives none, impassable where
  its layer has no texture), clear dropped where it has others, held in 16 bits as the reference's array holds them;
  every cell open; wet where its kinds hold water or it is below water that is drawn. The kinds as the map gives them
  are kept (`baseKind`), and the paths over the ground ([[Paths]]).
- **Squads** (`LandSquad`) are numbered by the world's count (`SQUAD_ID`), and companies by another (`COMPANY_ID`),
  both reset with the world. A squad is dead with no members and none being made. Its totals over its members: health,
  most health (its own at least), the share of it from 0 to 1, shields, its first member's hit radius, its members'
  longest range, its place (its first member's, else where a script put it), and the type its heroes are of.
- **Units** (`LandUnit`) hold their number in the order made, type, side, squad, place, heading, health, shields, hit
  radius and range, and what spawning gives them.

## The ground's rooms

The part of slice 7 that spawning calls, ported before it: `rooms.rs`, on `LandWorld`, which now holds the land tables
once a battle gives them (`tables`, none at first).

- A need is a width in its two low bits, 1 for a soldier or small vehicle and 2 for a big one, and above them the
  number of a movement class's mask the world has met (`masks`, 0 first).
- `mask_of` (`maskOf`): a class's mask, none for a number the world has not met; else the tables' `TRACKED` class
  for a width of 2 and `INFANTRY` for 1, by default clear and shield ground, and for infantry its own ground too.
- `need_of` (`needOf`): a movement class in any case; the width alone where the class has no mask or the width's own,
  else the width and its mask's number, the world keeping a mask it has not met.
- `rooms` (`rooms`): each cell 3 where it is open and its kinds of ground are all in the mask, else 0; then each 3 by
  a 0 among its eight neighbours on the grid is 1, and each 3 left by a 1 is 2. The map's edge counts as nothing.
  Kept until the ground changes ([[#The ground as it changes]]).
- `is_open` (`isOpen`): the cell a place rounds to is on the grid and has room for the need's width.
- `nearest_open` (`nearestOpen`): the corner of the nearest cell with room and not taken, ring by ring to 39 cells
  out, each ring row by row, the rows between its first and last only at their two ends; none past that.

## The ground as it changes

The rest of slice 7 but stamping: `grid.rs`. Stamping a unit's footprint (`stamp`, `blockObstacle`, `blockWreck`,
`resurface`, `unstamp`) comes with what calls it, structures (slice 17) and wrecks (slice 13), its shapes with models
(Claude's call). The surface under each unit each step is in [[#Weather, combat modifiers and bonuses]].

- **What occupies a cell** (`occupy`, `vacate`): an owner, by its number, adds kinds of ground to cells; leaving, it
  takes them all back and the ground changes. A cell's kinds are the map's with what occupies it, clear dropped where
  there are others (`reKind`).
- **Kept until the ground changes** (`groundChanged`, which counts each change): each mask's rooms, and each mask's
  openness for a width. The reference mends what it keeps round the cells that changed (`mendGround`); the port works
  it out again, which gives the same.
- `openness` (`openness`): how many cells each cell with room for a width is from the nearest without, counting by
  its eight neighbours and the map's edge as without, 24 at most (`OPEN_CAP`): a pass down the grid and one back up.
- `clear` (`clear`): whether a need may walk straight between two places: every cell the line rounds to, by half
  cells, has room; a step to a cell both across and along has room at the two corners it passes; and where a cell is
  more than two from any edge, the line skips ahead by what that leaves.
- **A shield's dome** (`shieldCover`): put up, it occupies the cells whose corners lie within its radius with the
  kinds of ground its type's `SecondaryOccupationPassability` names (a dome naming none covers nothing); taken down,
  it leaves them. Putting it up or down twice does nothing more.

## Routes

The first part of slice 8: `routes.rs`. The AI's danger to keep routes from (`routeDanger`) comes with the AI;
squads' boxes, which `reroute` and `repath` also send round, and failed moves tried again (`moveFailed`,
`retryMoves`, which order the squad again), with formations and orders; a unit holding its team's slot with teams.

- `route`, `reaches` and `move_goal` (`route`, `reaches`, `moveGoal`): the paths' own ([[Paths]], Land paths) for a
  need's mask, with the room asked beside a route.
- `same_zone` (`sameZone`): two places' cells, counted from a half cell back, in one zone of the need's mask; the
  map's edge cells are in none.
- `move_start` (`moveStart`): where a group's move starts: its centre where the lead is in that zone and walks there
  straight, or by a way no more than 1.9 times the line; else where the lead stands.
- `reroute` (`reroute`): after the ground changed round cells (in a box a cell wider, `areaOf`), each unit not dead
  and not flying, within the box by its hard reach (`inArea`), and without room for its need, goes to the nearest
  free cell; one whose way crosses the box (`crossesArea`) waits to be sent round it, each once, in the order it
  began waiting. After a change anywhere every unit is checked and sent round at once.
- `repath_some` (`repathSome`): four waiting units a step (`REPATH_PER_STEP`); `repath` (`repath`): a unit's way
  found again to its last point where a soldier has room there, else to the nearest open cell to it, or none.
- `nearest_open`'s first ring steps by -0, as the reference's does, so a place that rounds to -0 keeps it. The rooms'
  and the ground's comparisons wrote the cells found without -0 till then; both were run again keeping it, no
  difference.

## Sight

Slice 9: `sight.rs` and `view.rs`. Whether a shot is hidden (`shotHidden`) comes with shots (slice 14), and who fires
on whom (`firedOn`'s caller) with firing.

- **Eyes:** a live unit's sees out to its type's `Land_FOW_Reveal_Range` (150 by default), times what its sight is
  multiplied by (`sightMod`, [[#Weather, combat modifiers and bonuses]]) but for a structure, from its aim's height
  times 1.5 above it, 8 at least; a held capture point's out to its type's `Land_FOW_Reveal_Range` (250 by default)
  from 30 above it; a ping's and a script's reveal see out to their radius from a million up. Eyes are
  filed by the 256-wide cells their sight overlaps, those reaching past 1,024 kept apart (`gridEyes`), so a unit asks
  only those of its own cell. An eye sees a unit within its reach that flies, or that is within 60 of it, or where the
  ground at up to seven points along the line rises no more than 4 above it, the unit looked at from its aim's height
  (8 where it has none) times 1.2, 8 at least (`sightLine`).
- **Teams** (`team_sight`, `teamSight`): while the fog is on, every quarter second, each team once: one the battle
  reveals all to sees every live unit; else each live unit of another team, not cloaked, is seen where its firing
  showed it to the team or the team's eyes see it, and notes when and in which fog cell (`DesiredLandFOWCellSize`, 15)
  the team saw it.
- **Whether a side sees a unit** (`sight_of`, `sightOf`): its own team's, the unplayed's (side below 0), a side's out
  of the teams, and types without `HIDE_WHEN_FOGGED` or `TEAM` among their behaviours (as words) always; else one its
  team saw: a structure, or within 0.3 seconds, or while it stays in that fog cell for the regrow time
  (`LandFOWRegrowTime`, 6).
- **Firing** (`fired_on`, `firedOn`): a unit firing on another side's unit, not an ally, is shown to that side round
  its fog cell, out to its model's radius (half its box's widest across, by its scale; 10 for none) in cells, rounded,
  for the regrow time.
- **A player's view** (`update_sight`, `updateSight`): Claude's call, for the owner to change: the reference works out
  one local player's view and keeps its sightings and structures seen on the units; the room keeps a `View` for each
  player, holding them, so no player's view leaks into another's. Its eyes are its allies' live units, their points,
  their pings and its team's reveals; reveals ended or whose script lapsed are dropped from the world; a reveal of a
  million or more, or the battle's revealing all, shows everything. An ally's unit is shown; another, not cloaked, where
  its firing showed it to an ally, an eye sees it, or it was seen and stays in its fog cell for the regrow time; a
  structure once seen stays shown.
- **The fog's cells** (`markViewCells`): over the play area and a cell round it, made anew when those change; each eye
  marks the cells within its reach in cells and a half as seen now, and units' firing those round them. A place is in
  the fog (`view_fogged`, `viewFogged`) off the grid, or where its cell was last seen the regrow time ago or more; not
  before the view is worked out or where it sees everything. A map with no play area has no cells (the reference
  fails there).
- Where the reference's loops never end (an eye or a spot at a place so far that adding one no longer changes the
  count), the port stops counting.

## Capture points

Slice 10: `points.rs`. How a point is drawn and painted as it changes hands (`showOwner`, `paintPoint`) is the
client's; a point's pad or capturable structure (`addCapturePoint`) and a site or garrison holding it (`pointLead`'s
`ground` and `holds`) come with build sites (slice 17) and garrisons (slice 19); the step that updates the points
every fifth of a second with the time gathered (`update`) with the step (slice 22).

- **A point** (`add_point`, `addPoint`): of a type at a place, held by a side or none; it reinforces where its type's
  behaviours hold `REINFORCEMENT_POINT` or its name does, in any case; its radius (`Capture_Point_Radius`, 100), time
  to take (`Capture_Point_Transition_Time_Seconds`, 10), reinforcing reach (`Reinforcement_Enabling_Radius`, 250) and
  population (`Additional_Population_Capacity`, 0).
- **Who leads** (`point_lead`, `pointLead`): the live units within its radius that take points and are not inside
  another. Held, its holder while none there is an enemy's and one is there, or it reinforces or its type's
  `Ownership_Sticks`; else none. Not held, the first such unit's side while every other there is its ally; none where
  two are not.
- **Updating** (`update_points`, `updatePoints`), but locked points and held ones while the countdown to capturing
  runs (`Land_Capture_Allowed_Countdown_Seconds`, 0): where the leader holds it, a taking begun falls back at its
  rate and ends at 0; else the leader, or none (-2), takes it, from 0 again where the taker changes, at the time
  passed over its time to take (a thousandth of a second at least), and holds it, no longer hostile, at 1. Each
  taking begun and point taken is given back (`onCaptureStart`, `onCapture`).

## Population

Slice 10: `population.rs`. Battlefront's counts (`shooter`) come with Battlefront; what a side has bought and not
brought in (`popPlanned`) with buying (slice 17).

- **The cap** (`pop_cap`, `popCap`): the battle's where it sets one; in a campaign the planet's most
  (`Max_Ground_Forces_On_Planet`, 10) for any side but the attacker, and for the attacker its faction's
  `Base_Population_Capacity` with its own points' and live units' `Additional_Population_Capacity`, no more than the
  most; in a skirmish the faction's base with its team's held points' and live units', no more than its unit cap
  ([[#The world as it starts]]), 10 for a side out of the list. A skirmish's caps are kept for the rest of the moment
  they were worked out at, as the reference keeps them, so a unit dying at that moment does not change them.
- **What a side fields** (`pop_used`, `popUsed`): each of its squads' live members' share of the company's
  population ([[#What a type gives a unit]]), or the whole company's while it arrives, leaving out structures', the
  map's own and companies a structure let out; the part past a whole counted as one more only where it is more than
  `Allow_Reinforcement_Percentage_Normalized` (0).
- **Bringing a type in** (`cant_reinforce`, `cantReinforce`): refused, in this order, for a type not in the
  database; one that would pass the cap with what is on its way; a place no reinforcement point its team holds
  reaches; one with no open cell near; one within an enemy structure's reach that keeps reinforcements out
  (`noReinforce`). The reasons are kinds the client words.

## Economy

Slice 10: `economy.rs`. A structure's stream and heals are read from its type as it is built (`finishSite`), and the
build queues and sites `updateEconomy` counts down are built there too, so they come with build sites (slice 17);
Battlefront's income with Battlefront.

- **A stream's multiplier** (`income_mod`, `incomeMod`): of each `Income_Stream_Mod_Ability` of the types a side's
  team owns, in the order owned, aimed at the stream's type in any case, the greatest multiplier of each stacking
  category, all multiplied.
- **Who a stream pays** (`income_shares`, `incomeShares`): one that does not say how it splits, its owner, or its
  owner's team where it stands on a base's site; one not splitting, or of an owner with no allies, its owner; one
  paying everyone in full, each of the team the whole; one not favouring its owner or giving no share, the team
  equally; else the owner its share, kept from 0 to 1, and its allies the rest equally.
- **The losing teams' bonus** (`losing_team_bonus`, `losingTeamBonus`), every half second out of a campaign: where the
  constants give a share (`Multiplayer_Losing_Team_Bonus_Credit_Percentage`) and the players' sides (`playerSides`,
  all by default) of playable factions make three teams, each side's rate of earning from live structures' streams
  is weighed and the two teams behind are paid ([[Tactical]]'s `losing_side_bonus`), times each side's difficulty
  credit, but beaten teams.
- **Each step** (`update_economy`, `updateEconomy`): each live structure of a side, not the wild one's, pays its
  stream each time its interval passes, the time past it kept, to each it shares with, times their multiplier and
  difficulty credit, into credits and earnings; a campaign's skirmish-only streams pay nothing. Each heal, each time
  its interval passes, but held at its interval while the structure's force abilities are kept off (`noForce`): one
  reaching nowhere heals the structure; else the unit within reach of its allies, not a structure and short of
  health, of a category or type it heals and not excluded, of the least share of health, the first where shares tie.
  A heal adds its amount and its share of the most health, no more than the most; each unit healed is given back
  with its sound and effect (`onSound`, `onFx`).

## Weather, combat modifiers and bonuses

Slice 11: `weather.rs`, `combat.rs`, `bonuses.rs` and `standing.rs`. What the weather does to a shot's aim (`wxSpread`)
and the firing delay (`fireDelay`) come with firing (slice 14), with whether a weapon may fire on its energy
(`canShoot`); what makes a side weatherproof (`grant`) and the modifiers upgrades give with upgrades (slice 17); what
cuts a unit off from power (`unpowered`) with the base (slice 19); the step's calls (`update`) with the step (slice 22).

- **The weather** (`set_weather`, `tick_weather`): a scenario of the tables, by its name in any case, runs its phases
  in turn, each its seconds, then easing out over its `ease` into the next, the last followed by the first; while
  easing, its level, lightning and fog go from the phase's to the next's. A phase begun of another name is given back
  (`onWeather`). The weather now (`wxNow`) is the phase's name while the level is above a half, else `clear`.
- **What it does to a unit** (`weather_of`, `wxOf`): nothing on a weatherproof side; else the tables' change of sight
  and of speed for the weather now, by the first of the type's `Weather_Category` list, `MovementClass` and `Default`,
  in capitals, that it names; 1 where none. A unit's sight is multiplied by that and its sight modifiers (`sightMod`).
- **Combat modifiers** (`combatFactor`, `addCombatMod`, `dropCombatMod`): [[Tactical]]'s `CombatMods` on each unit,
  by source (`ModSource`). A health or shield modifier added or taken scales the most health or shields by the
  change in factor, and adding moves what it has by as much, no lower than nothing (health no lower than 1 where it
  had that), unless restored from a save; it never has more than its most (`rescaleCombat`). Adding to a factor of 0
  scales nothing. An energy modifier moves the energy held by the change in its pool. A unit's range is multiplied
  by its range modifiers. The reference also gives each unit its side's modifiers (`sideMods`), which nothing in a
  land battle adds to; the port leaves them out, as empty they change no sum.
- **Energy** (`energy_of`, `service_energy`): a type `POWERED` among its `Behavior` and `LandBehavior` words, in any
  case, has a pool of `Energy_Capacity` by its energy modifiers, starting full, refilled by `Energy_Refresh_Rate` by
  what multiplies its refill (`mod`, which spawning gives) each `EnergyRechargeIntervalInSecs` (5) by what multiplies
  its interval, a thirtieth of a second at least; emptied instead while unpowered.
- **Bonuses** (`bonus_source`, `carry_bonuses`, `drop_carried`, `refresh_bonuses`, `sync_combat_bonuses`): a type's
  sources on land ([[Tactical]]'s `bonus_sources`) are held by a holder for a side, by a unit or none, which gives
  each live unit, not dead or gone, the modifiers of each source that is not its host's own unless it applies to
  itself, is switched on by the battle's story powers or its `Initially_Enabled`, and fits the unit's type and side;
  a modifier held already at that value is not given again. A holder with a host lists the units it gave to. Each
  unit come into the world since last time holds its type's sources and takes every other live holder's; a holder
  whose host is dead or gone takes its modifiers back from the live units it gave to, and goes. A story power
  switched makes the type's holders take theirs back and give again. A unit carries the bonuses of the types it came
  with (`carryBonuses`), until a campaign takes them from it (`dropCarried`).
- **The surface under each unit** (`tick_surfaces`, `tickSurfaces`), once the battle gives the tables: a unit not
  dead and not inside another reads the surface where it stands again only when it has moved, as the reference keeps
  it; any other is on none (-1). On a surface changed, the old surface's modifiers are taken away and the new one's
  added in category 0, unless both give nothing, and it next burns after the new one's delay; on the same surface,
  burning ground burns it each delay. Claude's call, for the owner to change: the burns are given back, in order, for
  the step to deal as damage of no attacker (`hurt`, slice 13), which the reference deals at once.
- The reference keeps its bonus count (`bonusSeen`) as a place among the units, and its step takes gone units out of
  that list without moving the count; the port keeps the same count, to be settled with the step (slice 22).

## Targeting

Slice 12: `targeting.rs` and `tracking.rs`. Whether the line to a foe is clear (`shotBlocked`, `lineBlocked`, asked
only where `clearShooting`) comes with firing (slice 14), and ground marks that are bombarded (`spot`) with orders;
`attack`, `retaliate` and `advance` with orders (slice 16). A unit's weapon (`armed`), turret, and being rooted or set
up are fields later slices give; a hardpoint gun is given as what its target is chosen by (`GunAim`).

- **Foes** (`enemy`, `target_enemy`): units of two sides, not allies, neither of the unplayed side unless the map's
  own; a unit may target one not untargetable nor kept out by a script (`limbo`) and, while the fog is on, that its
  side sees; while confused (`confuseUntil`), one of its own team instead.
- **Near a place** (`foes_near`): every unit for a reach past twelve cells of 128 with 24 added; else the units not
  dead filed by cell, as they stood the first time asked at this time, keyed as the reference keys them, so far cells
  can share a key. The widest live structure's hit radius (`edge_most`) is kept for the moment too. A place or reach
  not finite finds none.
- **The pick** (`pick_foe`): of the units given, in order, not of its own team unless confused, not dead, itself,
  cloaked, retreating, inside, of no side, kept from opportunity (for targets of opportunity), nor flying unless it
  is anti-air (`antiAir`, worked out once: it flies, its turret ranks the air under 9,999, or `ANTIAIR` in its mask or
  `ANTI_AIR` in its name) or a gun is given; within its reach and a structure's hit radius. It takes one low on health
  (its squad's share, of more than one member, else its own, at or below `Health_Low_Percent_Threshold`, 0.33) first,
  then of the better rank by its priority set (a script's, else its type's; 1 for none, 1e18 unranked; one excluded is
  skipped for targets of opportunity, else 1e18), then one it can fire on now (`can_fire_now`), then the nearer; the
  first of equals. Only a target it would take is asked whether it may (`allowed`): one it may target and not skipped,
  not spared by the gun, not of a category barred to it (`Attack_Category_Restrictions`), and inside a fixed gun's
  cone, widened by the turret's reach for a gun on the turret unless the unit turns its body (`headTurns`).
- **Firing now** (`can_fire_now`): a gun always; without a weapon never; else inside the cone
  (`Turret_Rotate_Extent_Degrees`, 360 for none or 0), all round where it is half a turn or more, or, with a turret,
  within its reach and turned to it within 0.12.
- **The nearest foe** (`nearest_foe`): none for targets of opportunity while a script holds its side or the
  computer's units, nor while it retreats; else the pick among those near it, the reach widened by the widest
  structure, or among those given. `beats` weighs a new foe against the current one alike, never one excluded.
- **Damage tracked** (`track_damage`, `DAMAGE_TRACKING`): damage above 0 is summed over periods of a second, the
  first ending at a frame drawn from the stream within a second; an attacker, another live unit, is remembered by
  its squad, or itself. Each period ended (`damageTrack`) makes the rate what was taken and decays each attacker's
  damage by `AI_SpaceThreatDecayStep` (0.05) of the unit's most health and shields, forgetting it at nothing; with
  nothing taken or remembered, the rate is 0 and the period ends next past now. `attacked_by` asks whether an
  attacker's damage is remembered; `time_to_kill` is health and shields over the rate, 1e18 at none.
- **Keeping a target** (`sticky`, `rethink`): a target is kept while the time its squad's live tracked members, or it
  alone, have left is at most the unit's stickiness, else its squad's type's or its own
  `Targeting_Stickiness_Time_Threshold` (0). A unit looks again a second to a second and a half after it last did,
  drawn from the stream (the first ask only sets the time); it keeps a target of rank 1 or near death, else takes the
  nearest foe where it would sooner shoot that.

## Spawning

The rest of slice 6: `spawn.rs`, `member.rs` and `unload.rs`, `spawn` whole but what later slices and models give.

Claude's call, for the owner to change: `spawn` makes a member only where its model is built and reads its model's
bones and meshes, so the port takes from the room each model's box, by the model's file name (`Making`'s
`model_box`), none where it builds none; what the bones and meshes give (a turret, a crusher's reach, muzzles, a
stealth mesh) comes with models. The comparison serves every model empty, which the reference builds with a box of -1
to 1 (`model.js`'s `buildModel`); no game data is needed on either side.

- **The company** (`spawn`): a type's `Company_Units`, each in the database, else the type alone; a member naming a
  `Unique_Ground_Unit` in the database is made as that unit, carrying itself as its rider. A saved battle's members
  instead, those of types in the database, each taking what the save kept of the member at its place in the whole
  saved list, as the reference indexes it. In a mixed company a member with a script that is not `SELECTABLE` (as a
  word) has a squad of its own. The rest fill squads of `Max_Squad_Size` (of all of them where it gives none, or in a
  save), in order. Each squad is numbered, of the company's number, forming while made, and knows how many members it
  expects.
- **Places:** soldiers (the first member's movement class holds `infantry`) stand 14 apart in rows of three, squads
  63 apart; others 55 apart in a row of the squad's size, squads 60 apart; all turned to the heading, with `libm`'s
  sine and cosine, round the place asked.
- **A member** (`spawn`'s `landUnit`): a name dealt ([[Game]]); speed and turning a second (a `LOCOMOTOR`'s `Max_Speed`,
  1 by default, and `Max_Rate_Of_Turn`, 10 degrees, by the constants' land speed multiplier; turning when stopped where
  given); health ([[#What a type gives a unit]], 50 by default), shields, armour, aim height (6), range (140) and least
  range; its kind by category, infantry before air before structure; hit radius (`Custom_Soft_Footprint_Radius`, else
  0.3 of `Select_Box_Scale`, 4 at least); whether it takes capture points; its lift and flying by movement class, a
  locomotor's hover height; crushing and being crushed; its aim's spread by category; a turret's ranks of targets (9999
  by default); wear where it names two thresholds and a sound; on foot by class or category, and its body; its need by
  its movement class, wide where it is not on foot and its model's box, scaled, is wider than a cell.
- Off open ground, a member not a structure goes to the nearest free cell's corner (`nearestFree`): one no other unit
  that is not dead and not flying stands within 1 of, as the reference numbers cells (a place off the grid can share a
  cell's number); else the nearest open; else, for a wide need, a narrow one's.
- A saved member takes its place, heading and formation place; its health and shields where the save kept a finite
  health (restoring), else full health and shields no more than its most. Flying members take no capture points. The
  side's difficulty multiplies most health, and health unless kept; and shields alike where it has any.
- **Bonuses:** each member made, once in the world, has bonuses kept up (`syncCombatBonuses`), and one with a rider
  carries its rider's type's bonuses ([[#Weather, combat modifiers and bonuses]]).
- **After:** each squad with members counts its full health at least its members' most, knows its company's squads
  (`mates`) and what it was made of (`roster`), and joins the world; one with none does not. A company's first member
  carries the bonuses of the company's types that none of its members, nor their riders, is (`carryBonuses`). A spawn gives back the
  first squad made, else the first squad, or none for a type not in the database.
- **Letting out** (`unloadGrid`), unless restored from a save: soldiers of a team (`LAND_TEAM_INFANTRY_LOCOMOTOR`,
  not flying) as one, each other member alone, each taking room by its reach (`Custom_Hard_XExtent` and `YExtent`,
  scaled, else its model's box across, else 2) and its `FormationSpacing`. They stand in rows facing the heading,
  each at the first spot of up to six rings round its own that is open for its need and clear of those placed and of
  other squads' units near (by their hard reach or hit radius, 10 at least), else the nearest open cell, else its own
  spot; each unit kept where it stands in its team, or the nearest open cell to that.

Left to their slices: weapons (`arm`), hardpoints and their guns, deflecting and absorbing blasters, garrisons,
abilities, upgrades owned; scripts' hold on a squad being made (it is made at
once, so no script can reach it); units walking out of a structure (`walkOut`), squads' boxes and units' paths and
units inside others. The reference's single-player spreading of a big spawn over frames, and its waiting for files,
keep the same order, so the port makes the company at once.

## Checked

Land paths and zone routes are checked in [[Paths]], Checked.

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

Surfaces: 60,000 random terrains and tables (seeds 1 to 3, 20,000 each) through the reference's own `surfaceAt` and
`surfaceEffect`: terrains of every size, none among them, layers of every kind, past the surfaces' names and past 31
bits, points of no layer, water of every mode or none, some half a unit above the ground; places inside, on the edges,
off the grid and not numbers; tables of groups and kinds whose values are 0, -0 and not, asked by groups in any case,
some not there and some twice, on every surface number and some past them. 1,038,813 checks, no difference. Of 20
changes to the port, 18 were caught, one only once the cases held water half a unit above the ground. The two missed
cannot change a result: a terrain of no grid answered as one, as its point has no layer either way; and a surface of
no name looked up, as those surfaces give no modifiers and do not burn.

What a type gives a unit: 30,000 random databases (seeds 1 to 3, 10,000 each) read by the reference's own
`loadGameData`, with `land.js` loaded whole: types of every tag, values missing, odd and not numbers, build lists mixing
factions in any case and types, companies of units there and not, land heroes by category, in every rule mode and for
factions named in any case, none and not there; and random income abilities. 2,095,812 checks, no difference. Of 17
changes to the port, 16 were caught, one only once the cases held an upgrade's tag in other letters. The one missed
cannot change a result: an empty faction compared with each name in a build list, which no name matches.

The world as it starts: 30,000 random worlds (seeds 1 to 3, 10,000 each) made by the reference's own `LandWorld`
constructor on databases read by its `loadGameData`: two to five factions in any case, some not in the database, unit
cap tables written every way, teams given or not; terrains of no cells to seven a side, layers textured or not, with
passability or not, of every kind of ground (past 16 bits and 31 among them), water drawn or not; teams taking types,
and every type's missing prerequisites for every side; squads made, some forming, some placed by a script, given up to
four members of odd healths, ranges and radii (-0, not a number, none). 4,565,848 checks, no difference. Of 24 changes
to the port, 22 were caught. The two missed cannot change a result: the cap at the table's first count taken only where
its count is the battle's, as that is the only way to reach it; and a range of -0 kept, as the longest range of it and
0 is 0.

The ground's rooms: 30,000 random worlds (seeds 1 to 3, 10,000 each) made by the reference's own `LandWorld`
constructor: grounds of none to twelve cells a side of every kind of ground, some cells closed, and now and then one of
40 to 90 a side almost all closed; movement classes in the tables or none, masks of 0 and past 31 bits among them.
Needs found for classes, then for each need its mask, rooms, places open or not (inside, on the edges, off the grid,
far and not numbers) and the nearest open cell, some cells taken. 20,733,212 checks, no difference. Of 20 changes to
the port, 19 were caught, one only once the cases held wide grounds almost all closed. The one missed cannot change a
result: a mask found among the world's masks at their first place, which is 0 where a found mask never is.

Spawning: 30,000 random worlds (seeds 1 to 3, 10,000 each) made by the reference's own `LandWorld` constructor, each
asked for one to four spawns through its own `spawn`, every model served empty: databases of units whose every tag
`spawn` reads is given, odd or left out, companies of units there and not, mixed or not, with scripts and selectable
behaviours as words and not, riders, squad sizes whole, fractional, 0 and below; names dealt from lists; grounds of
none to ten cells a side, some cells closed, movement classes in the tables or none, difficulty multiplying health and
shields; places on and off the ground and not numbers, any heading and side, some restored from saved members of
types there and not, with healths and shields kept, odd and not. 4,330,651 checks, no difference. Of 60 changes to the
port, 56 were caught, two only once the cases held a model scaled to a cell's width exactly and 10,000 of them. The
four missed cannot change a result: a rider's name trimmed, as the database trims names itself; a soldier's reach read
across the other axis, and its fallback of 2, as an empty model's box is the same each way and never 0 across; and
a body's fallback of 10, as a body is never 0. The first two come back with models.

The ground as it changes: 15,000 random worlds (seeds 1 to 3, 5,000 each) made by the reference's own `LandWorld`
constructor, grounds of none to 30 cells a side and now and then 50 to 60, with movement classes or none; up to twelve
changes each as the reference's callers make them: cells occupied with kinds of ground, owners leaving, domes of
every radius and passability put up and down, some centred on a corner, cells closed and opened again. After each,
kinds, rooms, openness for widths 0 to 3, lines on and off the grid and not numbers, open places and the nearest open
cells. 126,727,869 checks, no difference. Of 24 changes to the port, 18 were caught, two only once the cases held wide
grounds and domes centred on corners. The six missed cannot change a result: the line's skip taken a little further,
less often or without forgetting the cell before, as it only passes cells its openness shows open; a cell held twice
by an owner left once, as the owner's cells name it twice; a dome's first column found by rounding down, as that
column lies outside its radius; and the two guards on putting a dome up or down, which come to the same.

Routes: 30,000 random worlds (seeds 1 to 3, 10,000 each) made by the reference's own `LandWorld` constructor:
grounds of none to 20 cells a side, some cells closed, movement classes or none; up to six units of every need, three
types of hard reach, on foot or not, flying, dead, with ways of none to three points, on and off the ground. Up to
eight steps each: routes with room beside them or none, reaches, move goals, zones and move starts between places on
and off the ground; cells occupied and the units sent round them, or round the whole ground; waiting units sent
round. After each, every unit's place and way and those waiting. 2,964,363 checks, no difference. Of 23 changes to
the port, 21 were caught. The two missed cannot change a result here: a leg along an axis taken as crossing by
division, whose infinities give the same answer but for a leg starting exactly on the box's edge; and a lead's
straight line not looked at first, as each such line's route in the cases was short enough.

Sight: 30,000 random worlds (seeds 1 to 3, 10,000 each) made by the reference's own `LandWorld` constructor on databases
read by its `loadGameData`: reveal ranges odd, 0, below 0, past 1,024 and not numbers; behaviours hiding the type as
words and not, in any case; fog cells and regrow times given, odd and not numbers; two to four sides, on teams or not,
some outside the list; hilly ground of none to twelve cells a side, with a play area or none; up to ten units of every
side, on and off the ground and not numbers, some dead, flying, cloaked, structures and 200,000 high, with models' boxes
and scales or none; pings and script reveals of every team, some revealing all, some ended or lapsed, and sides revealed
all for a while; up to three capture points of those types, held by a side or none. Up to eight steps each: time
passing, units moving and firing on each other, the teams looking about, every side's sight of every unit, and one
side's view, its eyes, fog cells and ten places asked whether in the fog. Run again with points' eyes: 32,261,302
checks, no difference. Of 42 changes to the port, 39 were caught, one only once the cases were 30,000. The three missed
cannot change a result: the size of the cells eyes are filed in and their keys, as every eye reaching a unit's cell is
filed in it either way; and the height above which an eye looks over all, as no ground reaches an eye that high.


Capture points, population and the economy: 30,000 random worlds (seeds 1 to 3, 10,000 each) made by the reference's
own `LandWorld` constructor on databases read by its `loadGameData`, points added by its `addPoint`: point types
reinforcing by behaviour or name or not, of odd radii, times, reaches, capacities and sticking; unit types of odd
populations, companies, capacities, categories and income multipliers; factions of odd base capacities, playable or
not; the constants odd or missing; two to four sides on teams or not, in a campaign or a skirmish, a cap set or not,
player counts given or not, difficulty credits and beaten teams; points held or not, locked or hostile; squads of
structures, the map's own, arriving or of companies not counted; units dead, inside, not taking points, above their
most health, structures earning by streams shared every way and healing, some exactly at a point's radius or a heal's
reach. Up to eight steps each: time passing, units moving and dying, the points and the economy updated, then every
side's cap and use and up to four places asked whether types may be brought in. 7,205,046 checks, no difference. Of 59
changes to the port (with sight's points' eyes), 55 were caught, three only once the cases held units exactly at a
radius or reach and above their most health. The four missed cannot change a result: a lead taken where it is below 0
rather than -1, as no side is below -1; a bonus paid for four teams, which `losing_side_bonus` pays nothing; the
bonus's leaving out units of no side and campaign-only streams, as it runs only out of a campaign and a side below 0
has no team to pay; and an unheld point's eye, as a side of -1 has no team.

Weather, combat modifiers and bonuses: 30,000 random worlds (seeds 1 to 3, 10,000 each) made by the reference's own
`LandWorld` constructor on databases read by its `loadGameData`: types powered by either list of behaviours or not, of
odd energy pools, refills and intervals, weather categories, movement classes, surface groups and categories, with
combat bonus abilities of every bonus, category, style, target, exclusion, faction and switch, and battlefield
modifiers of sight; weather, scenario and surface tables of every kind; terrains of every surface, water or none; two
to four sides on teams or not; units of odd health, shields, ranges and multipliers, some dead, inside, restoring or
unpowered. Up to ten steps each of: scenarios set, the weather's turn (its text in `update`, run as it is), modifiers
given and taken (half the time the one last given), bonus sources offered, carried and dropped, story powers switched,
units made, moved, dying and gone, sides made weatherproof, bonuses kept up, energy serviced and the surfaces' turn.
After each, every unit's health, shields, energy, factors, range, sight and speed, surface and burns, the weather and
the bonus holders. 20,083,460 checks, no difference. Of 50 changes to the port, 44 were caught, one only once the cases
dropped the modifier last given. The six missed cannot change a result: the easing share kept from 0 to 1, as a
phase eases a tenth at least and its time left never passes its easing; the time between refills not found again, as
nothing yet changes what multiplies it; a holder not giving to its own host when it comes, as it gave it at once; a
gone unit looked at for bonuses, as gone units are dead; the surface read again where a unit has not moved, as the
terrain does not yet change; and a change between two surfaces that give nothing, as nothing is taken or given. Spawning
was run again with members' bonuses (30,000 worlds, 4,537,807 checks, no difference): of 5 changes, 4 were caught; the
one missed, a rider's bonuses not marked carried, is read only by `dropCarried`, which the combat comparison catches.
Sight was run again with eyes by `sightMod` (30,000 worlds, 32,261,302 checks, no difference).

Targeting: 30,000 random worlds (seeds 1 to 3, 10,000 each) made by the reference's own `LandWorld` constructor on
databases read by its `loadGameData` and priority sets read by its `loadPrioritySets`: types of every set, rank and
exclusion, barred categories, anti-air by mask or name, tracking damage by either list of behaviours, odd cones and
stickiness; two to four sides on teams or not, the fog on or not; squads, some the map's own, of odd full health;
units of every side, some dead, flying, cloaked, inside, retreating, untargetable, kept out, kept from opportunity,
confused, armed, turreted, rooted or set up, of odd health, shields, headings and hit radii, some at another's place,
exactly a reach from it or a column back and 4,096 rows on, with priority sets and stickiness given; guns of every
cone, facing and kind spared, some on a turret. Up to eight steps each: time passing or not, units moving, dying and
taking off, the teams looking about, sides calmed and the computer held, then up to twelve asks of `foesNear`,
`edgeMost`, `enemy`, `targetEnemy`, `barred`, `healthShare`, `canFireNow`, `beats`, `pickFoe`, `nearestFoe`,
`trackDamage`, `attackedBy`, `timeToKill`, `sticky` and `rethink`; after each, every unit's damage track, rethink time
and anti-air, and the random stream's draws. 5,455,193 checks, no difference. Of 80 changes to the port, 73 were
caught, seven only once the cases held reaches near twelve cells, units sharing a cell's key, at a reach exactly or at
one place, and units taking off; one more, `headTurns` not asking whether a unit is rooted, is caught by a test. The
six missed cannot change a result: a cone of exactly half a turn not taken as all round, as every bearing is within
it; a gun's cone of a whole turn not taken as all round, alike; the own team not passed over first, as `targetEnemy`
never allows it; a period's end found past a time it already passes; a squad of one member read as a squad, as its
one member is the target; and a foe weighed against itself, which it never beats.
