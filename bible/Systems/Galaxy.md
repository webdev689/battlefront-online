# Galaxy

Galactic conquest's rules: `crates/galaxy`, the room a conquest's galaxy runs in ([[Architecture]], Rooms). So far the
galaxy's record and its leaves; this note holds the order the reference's rows come over in, and a section for each
slice ported.

## What the galaxy rows call

`galactic.js`'s `GalacticGame` holds the conquest: its `simulate` steps, in order, income (`galacticeconomy.js`),
politics (`galacticpolitics.js`), detection (`galacticdetect.js`), corruption (`galacticcorruption.js`), hero
respawns, production (`galacticproduction.js`), the AI (`galacticai.js`), fleets (`fleets.js`), battles
(`galacticbattles.js`), the story (`galacticstory.js`) and victory (`galacticvictory.js`). The rest of its 4,900 lines
draw, take input and run the network; only `simulate`, `applyResult`, `battleSetup`, `landBattleSetup`,
`startBattle`, `land`, `raid` and `mergeFleets` are rules ([[Galactic Conquest]]).

The galaxy itself is a plain record that `galaxy.js`'s `startingGalaxy` makes from a campaign: planets (their type,
owner, station, structures, garrison, production queues, corruption and politics), routes and the links between
planets, fleets (owner, units, planet, path, leg), players (faction, credits, tech, unlocked and locked types) and the
time. Every other row reads and changes that record. What the reference keeps module-wide becomes the galaxy's own:
relations and their cache (`galacticrelation.js`), whether a story has overridden an ability (`abilityoverride.js`),
the roster stealth reads (`galacticfog.js`'s `useGalaxy`) and the random stream (`simrandom.js`, `game`'s `Random`).

What each row imports, by file (leaves first):

- No galaxy imports: `planetstats.js`, `galacticowner.js`, `abilityoverride.js`, `galacticspeed.js`, `panelside.js`;
  `planetabilities.js` and `galacticspy.js`'s `spyMask` draw only on the stream and the database.
- `galacticfog.js` (stealth, intelligence, what a viewer may know): `abilityoverride.js`, `planetstats.js`,
  `galacticspy.js`'s `spyMask`, and `galacticeconomy.js`'s `planetIncome` for what it shows.
- `galacticrelation.js`: `galacticfog.js`'s `strategicStealth`.
- `galacticeconomy.js`: `planetstats.js`, `planetabilities.js`.
- `galacticpolitics.js`: `galacticeconomy.js`, `planetstats.js`, `galacticowner.js`.
- `galaxy.js`'s `startingGalaxy` and `placeStartingForce`: `galacticfog.js`, `galacticrelation.js`,
  `abilityoverride.js`, `galacticpolitics.js`'s `surfaceReachable`, `galacticproduction.js`'s `unlockBelowTech`, and
  `unitnames.js` (`game`'s `UnitNames`).
- `galacticproduction.js`: `planetabilities.js`, `galaxy.js`, `invasion.js`'s `planetAllowsCompany`,
  `galacticeconomy.js`, `galacticfog.js`, `planetstats.js`.
- `galacticbribe.js`, `humanroute.js`, `fleetretreat.js`: `galacticeconomy.js`, `galacticfog.js`.
- `fleets.js`: `galaxy.js`, `galacticbribe.js`, `humanroute.js`, `galacticrelation.js`, and `airoute.js` (the AI's
  route filter, mapped to `ai`).
- `invasion.js`: `galaxy.js`, `galacticbounty.js`, `galacticpolitics.js`, `fleetretreat.js`, `fleets.js`.
- The abilities (`galacticcorruption.js`, `galacticherorespawn.js`, `galacticdetect.js`, `galacticslicer.js`,
  `galacticsabotage.js`, `galactichack.js`, `galacticspy.js`, `blackmarket.js`, `planetdestruction.js`,
  `abilityslots.js`, `galacticsell.js`, `galacticbounty.js`, `galacticobliterate.js`): the economy, politics,
  production, fog and one another.
- `galacticbattles.js` and `galacticautoresolve.js`: invasion, fleets, retreat, bounty, and `galacticforces.js`'s
  `strategicPower` (mapped to `ai`).
- `galacticvictory.js`: `galaxy.js`, `galacticherorespawn.js`.

## The order

Claude's call, for the owner to change: each slice a pull request, ported before what calls it, each compared with the
reference's own functions on random galaxies built from random databases, as the space world is.

1. **The galaxy's record and its leaves:** planets, routes, fleets, units and players as the reference shapes them;
   `planetstats.js`, `galacticspeed.js`'s steps and multipliers, `galacticowner.js`, `abilityoverride.js`.
2. **Stealth and relations:** `galacticfog.js`'s `effects`, `cloaked` and `strategicStealth`, with `galacticspy.js`'s
   `spyMask`; `galacticrelation.js`.
3. **The economy:** `planetabilities.js`, then `galacticeconomy.js` (income, fiscal cycles, the credit cap, credits).
4. **Politics:** `galacticpolitics.js`.
5. **The starting galaxy:** `galaxy.js`'s `startingGalaxy`, `placeStartingForce`, `replaceFirstFleet`, `stampIds`,
   `nameGalacticUnits` and `isHumanFaction`, with `galacticproduction.js`'s `unlockBelowTech` and tech levels.
6. **Production:** the rest of `galacticproduction.js`, with `invasion.js`'s `planetAllowsCompany`.
7. **Fleets:** `galacticbribe.js`, `humanroute.js`, `fleetretreat.js`, then `fleets.js`. `airoute.js` is the AI's;
   until it is ported, a fleet the AI moves takes the route it is given.
8. **Fog:** the rest of `galacticfog.js`, the intelligence each player holds and what a viewer may know.
9. **Invasion and battles' bookkeeping:** `invasion.js`, `galacticbounty.js`, `raid.js`, `fleetmanagement.js`'s rules,
   `galacticbattles.js`'s finding of conflicts.
10. **The galactic abilities:** corruption, hero respawns, detection, slicer, sabotage, hack, spy, the black market,
    planet destruction, ability slots, selling, obliteration, `panelside.js`.
11. **Victory:** `galacticvictory.js`, `campaignsettings.js`'s rules.
12. **The turn:** `galactic.js`'s `simulate` and the rules around it, once what it calls is ported.

## The galaxy's record

`Galaxy` is the record `startingGalaxy` makes: its planets (`Planet`), routes, links, fleets (`Fleet`, with the jump
under way, `Leg`), players (`Player`) and time. A unit, company or structure is a `GalacticUnit`: its type, the company
it carries, an owner of its own where a story gave it one, its group, whether it is dead or stealthed, and its id.
Types are held by their place among the database's types, factions by name as written. `UnitPlace` names where a
unit is, in a fleet or among a planet's garrison or structures, where the reference holds the unit itself. Fields come
with the slices that read them.

- **A planet's values** (`planetstats.js`): its credit value, political control, largest station and ground structure
  slots are what a campaign or story set, even not a number, else its type's, else 0, 0, 5 and 3 (the last two
  callers may change).
- **Speeds** (`galacticspeed.js`): the steps of 10, 20, 30, 45 and 60 frames a second, each a multiple of the
  reference's 30 (`strategic_multiplier`, not a number for a step there is not), and the step nearest a speed, the
  earlier of two as near and the default, 30, for a speed not a number. The step a player last picked is the client's.
- **Owners** (`galacticowner.js`): a unit given to a faction keeps its place; in a fleet of that faction, named in any
  case, it takes the fleet's owner again, else it keeps the faction as its own. A ship's owner is its own where not
  empty, else its fleet's.
- **Story switches** (`abilityoverride.js`): a switch turns a type's ability off or on for a player, kept by both names
  in capitals, and marks the galaxy as switched; it tells whether it changed the switch, and does nothing with no
  player. A faction reads an ability by its player's switch, found in any case, where the type is named; else by its
  Initially_Enabled, which is yes unless `no`, `false` or `0` in any case. An ability's name is its `Name` attribute
  where not empty, else its `Name` element.

## Claude's calls, for the owner to change

- The order of the slices (above).
- A unit is named by where it is (`UnitPlace`), not held: a fleet found for a unit is the fleet it is in.
- The AI's plans, which the reference refreshes when a unit changes owner (`game.ai.invalidate`), come with the AI.

## What waits on others

- **Battles:** auto-resolve needs `galacticforces.js`'s `strategicPower` (mapped to `ai`); a battle fought is a room
  of its own ([[Architecture]], Rooms), so `startBattle`, `battleSetup` and `applyResult` wait on the battle rooms,
  and linked missions (`linktactical.js`, `linkedmission.js`, `tacticalcampaign.js`) with them.
- **The AI:** `galacticai.js`, `airoute.js` and `galacticforces.js` are `ai`'s rows; the galaxy steps it once ported.
- **The story:** `galacticstory.js` and `galacticbattleevents.js` are `scripts`' rows, on `ScriptHost`, which waits
  ([[Hand-off]], Scripts). The galaxy's hooks into the story (`storyCreditChange`, `victoryCycle` and the like) are
  left as calls the story slice fills.
- **The client:** panels, drawing and the camera are the client's; only the orders they send come here.

## Checked

Tested offline: `galaxy-leaves` at seeds 1 to 3, 20,000 random cases each, through the reference's own
`planetstats.js`, `galacticspeed.js`, `galacticowner.js` and `abilityoverride.js`, on databases read by its
`loadGameData`: planets' values written every way, with campaign values of 0, -0, -1, not a number and none, and
fallbacks; speeds not a number, below the steps, between and past them, and steps there are not; units in fleets and
garrisons given in turn to factions named in any case, empty and none, and every ship's owner after; players of
factions in any case, switches set on types and abilities named in any case and none, by no player, and abilities
named by attribute, element, both and neither, read by owners and type names in any case and empty. 2,692,018
checks, no difference.

Seventeen faults put in on purpose: sixteen caught by the comparison, fifteen by seed 1's quick run: the override
skipped; a default of 1; a fallback ignored; a slot read from another tag; thirds for steps; the later of two as near;
owners compared in their case; the fleet's owner never taken back; an empty owner kept; a switch always changed; the
galaxy not marked; an empty `Name` attribute taken; Initially_Enabled not given read as no; a faction found in its
case; an ability's name not in capitals; a type named by nothing reading the switch (first missed, until reads named
types by nothing). One cannot change a result through the comparison, and the crate's tests catch it: trimming a
value read as yes or no, which the reader has already trimmed.
