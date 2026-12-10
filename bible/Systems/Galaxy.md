# Galaxy

Galactic conquest's rules: `crates/galaxy`, the room a conquest's galaxy runs in ([[Architecture]], Rooms). So far the
galaxy's record and its leaves, then stealth and relations; this note holds the order the reference's rows come over
in, and a section for each slice ported.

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

## Stealth

`strategic_stealth` is `galacticfog.js`'s `strategicStealth`: whether a unit is stealthed in the galaxy, for an owner.

- A unit set stealthed or not is so. Otherwise its type decides, or the company it carries: by the type's effects,
  or, where a story has switched abilities in this galaxy and there is an owner, by whether it is cloaked for that
  owner.
- **A type's effects** (`effects`): stealthed if a stealth company (Is_Stealth_Company), if any Galactic Stealth ability
  among its Abilities is on at the start (Initially_Enabled not `no`, `false` or `0`), or if it has members (its
  Company_Units and Squadron_Units, itself left out, a name each time it is named) and all are stealthed. Members are
  followed eight deep. Its System Spy abilities that are on at the start, Galactic_Automatic and last for good (a
  Duration_In_Secs below 0; 30 where none) keep spies, each seeing what `spy_mask` gives over its type's
  Galactic_Influence_Range; its members' spies are its own too. Tags and styles match in any case of plain letters.
- **The effects are kept** (`EffectsCache`), each the first time its type is asked for, as the reference keeps them for
  the database's life. A type is kept before its members are worked out, so a type among its members' members reads
  itself half worked out, and a chain read from its middle first is followed further than from its start: which type
  is asked for first can change what another holds, in the reference too.
- **Cloaked for an owner** (`cloaked`): a stealth company; or a stealth ability on for the owner, as its player's
  switch says or else its own Initially_Enabled; or members, eight deep, all cloaked.
- **What a spy sees** (`spy_mask`): each See_ value that is `yes`, `true` or `1` in any case, with what it needs (a
  fleet's contents and its most powerful ship need the number of fleets, a company's contents their number, a
  breakdown its total).

## Relations

`relation` is `galacticrelation.js`'s: how one faction holds another, by names trimmed and in capitals.

- A faction holds itself, and a faction not named holds and is held, allied. Else as a story set it
  (`set_relation`, which keeps it by both names and does nothing for a faction not named or itself); else neutral
  where either faction is neutral; else enemies where the first names the second among its Enemies, allied among its
  Allies; else no relation. Only enemies count as enemies.
- **Hidden** (`hidden`): a fleet with units, all stealthed for its owner.
- **Meeting enemies** (`conflict_at`): a hidden fleet meets none. Otherwise a faction meets an enemy at a planet where a
  station stands there (space level above 0) whose owner, or else the planet's, holds it an enemy; or where another
  fleet orbits there, not in a jump, with a unit alive, not hidden, of a faction it holds an enemy.

## Claude's calls, for the owner to change

- The order of the slices (above).
- A unit is named by where it is (`UnitPlace`), not held: a fleet found for a unit is the fleet it is in.
- What the reference keeps for the page is the galaxy's: its relations set by stories, whether abilities were switched,
  and its types' effects. The reference also caches each relation worked out until a story sets one; working each out
  again gives the same answer.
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

`galaxy-stealth` at seeds 1 to 3, 20,000 random cases each, through the reference's own `galacticfog.js`, its
`effects` made public, and `galacticrelation.js` reading that copy: unit types with stealth companies, Galactic
Stealth and System Spy abilities in tags of any case and none, Initially_Enabled, styles, durations and See_ values
written every way, members named in any case, missing, twice and themselves, in loops, and a chain deeper than members
are followed; factions neutral and naming each other enemies and allies in any case; units, carrying companies and set
stealthed or not, asked about by owners named every way and none, before and after stories switch abilities; relations
set by stories and read; and fleets in orbit, in jumps, dead, hidden and not, and stations, met at planets; then each
type's effects. 3,681,396 checks, no difference.

Forty-two faults put in on purpose, each caught by the comparison, thirty-eight of forty-one by seed 1's quick run: `1` not yes;
a need not seen; a mask's bits; a stealth company not stealthed; a later ability's setting taking an earlier's place;
tags in their case; styles with a space; durations of 0 lasting, or none; a spy that sees nothing kept; a range of 1;
members followed nine deep, or only companies', or one left out; a type kept only after its members (the port
fails outright); members' spies dropped; no members read as all stealthed; a company uncovered; cloaks followed two deep; no
members read as all cloaked; a carried company not read; an empty owner taken; switches read though none was set; a
set stealth read only when true; names not trimmed, or a faction told from itself in its case, or none named read as
named; stories' relations skipped; the second faction's neutrality skipped; Allies before Enemies; no relation read as
neutral; a fleet with no units hidden; units' own owners for a fleet's; a hidden fleet meeting; the station's owner
skipped; stations of level 0; the station's relation read the other way; the fleet itself met; fleets in jumps met;
fleets met only where all live; hidden fleets met; a fleet's relation read the other way. The three the quick run
missed (an empty owner, a faction told from itself in its case, units' own owners) the full run caught.
