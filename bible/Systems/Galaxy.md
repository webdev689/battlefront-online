# Galaxy

Galactic conquest's rules: `crates/galaxy`, the room a conquest's galaxy runs in ([[Architecture]], Rooms). Nothing is
ported yet; this note holds the order the reference's rows come over in, and grows a section for each slice.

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

## What waits on others

- **Battles:** auto-resolve needs `galacticforces.js`'s `strategicPower` (mapped to `ai`); a battle fought is a room
  of its own ([[Architecture]], Rooms), so `startBattle`, `battleSetup` and `applyResult` wait on the battle rooms,
  and linked missions (`linktactical.js`, `linkedmission.js`, `tacticalcampaign.js`) with them.
- **The AI:** `galacticai.js`, `airoute.js` and `galacticforces.js` are `ai`'s rows; the galaxy steps it once ported.
- **The story:** `galacticstory.js` and `galacticbattleevents.js` are `scripts`' rows, on `ScriptHost`, which waits
  ([[Hand-off]], Scripts). The galaxy's hooks into the story (`storyCreditChange`, `victoryCycle` and the like) are
  left as calls the story slice fills.
- **The client:** panels, drawing and the camera are the client's; only the orders they send come here.
