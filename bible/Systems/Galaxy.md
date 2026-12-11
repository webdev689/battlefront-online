# Galaxy

Galactic conquest's rules: `crates/galaxy`, the room a conquest's galaxy runs in ([[Architecture]], Rooms). So far the
galaxy's record and its leaves, then stealth and relations, then the economy, then politics, then the starting galaxy,
then production, then fleets; this note holds the order the reference's rows come over in, and a section for each slice
ported.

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
  `strategicPower` (in `galaxy`, [[AI]]).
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
   with `galacticcorruption.js`'s `ownerChanged`, which invasion calls; then `galacticbattles.js`'s finding of
   conflicts, a pull request of its own.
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

## Planets' abilities

`planetabilities.js`: what a planet's abilities give its holder, its political holder where one is set (even empty),
else its owner. Its abilities serve the holder (`planet_bonuses_on`) where it is held, not destroyed, not of the first
kind of corruption, and its holder is no neutral faction. A type's abilities of a tag are those among its Abilities
blocks whose tag in capitals is the tag and whose Initially_Enabled is not `no`, `false` or `0`.

- **Technology** (`tech_factor`): 1 less each Reduce Technology Price ability's Price_Reduction_Percentage, each at most
  1, of the planets whose holder is the faction, named trimmed in any case; never below 0.0001.
- **Upgrades in battle** (`galaxy_wide_upgrades`, `battle_upgrades`): each Galaxy Wide Upgrade ability's space and land
  upgrade types, by the names written, where the database has them, kept by holder in a JavaScript object's order
  (names that are array indices first, ascending); then for each player the faction's
  Automatic_Planetary_Corruption_Upgrade_Type at the place of the planet's kind of corruption, by its own name, in both.
- **Free upgrades** (`give_free_upgrades`, in `tactical`, which both battles read): each named type of the faction's
  Affiliation with no Previous_Upgrade_Level_Type is given unless the faction holds it or a later one along
  Next_Upgrade_Level_Type, each looked at once.
- **Gambling** (`step_gambling`): on a planet held and not destroyed, each live ground structure of its owner (named
  trimmed in any case) brings its Planet Income Gambling abilities. Once the arenas' time comes (within 10⁻⁷ s), each
  in turn draws: at or above its Chance_To_Win it takes its Min_Income_Modifier times a second draw, else its
  Max_Income_Modifier times one; the sum is the planet's share of income from gambling, and the arenas play again
  after the last one's Evaluation_Interval_In_Secs, at least 1. A planet with none forgets its arenas.

## The economy

`galacticeconomy.js`. Owners are compared as written in income, as the reference compares them.

- **A planet's income** (`planet_income`): nothing for a planet with no owner, or whose income is halted for good,
  until a time not yet come, or below 0. Else its base, its credit value (or Planet_Destroyed_Credit_Value, destroyed)
  times this cycle's black market multiplier, plus: the base times its gambling share; where its political holder's
  faction has a Force_Alignment other than neutral and the planet a Force_Strength, the base times the strength times
  MaxCreditIncomeAlignmentBonus where it matches The_Force (in capitals) or less MaxCreditIncomeAlignmentPenalty where
  it does not (0.5 each where none); the base times the political factor less 1, for a holder not neutral, where
  politics has run and the factor is above 0; the base times each trade route's Credit_Gain_Factor (at least 0) to a
  planet of the same holder, for a holder not neutral; and each Planet Income Bonus ability (the base times its
  Percentage_Income_Modifier, plus its Absolute_Income_Modifier, times its Additional_Multiplier_On_Mining_Colonies on
  a mining colony) of the faction's own structures, garrison, station and ships in orbit, the company a transport
  carries in its place. Each non-zero part is named for the breakdowns, an ability's by its type's Text_ID or else its
  name. The sum is rounded to a single's precision.
- **The political factor**: the Political_Income_Curve's pairs of control and factor (0 0, 1 1, 5 1 where none),
  straight between them, the first pair's factor below it and the last value past the end; not a number where the
  curve runs short.
- **Siphons** (`net_income`): a planet siphoned keeps its income less the siphon's share, where the share is from 0 to
  1, each to a single's precision; the siphon takes that amount. A siphon whose time is up on a planet no longer
  corrupted ends there.
- **A faction's income** (`player_income`): its planets' net incomes; where it benefits from corruption, each other
  planet's income times its kind of corruption's Corruption_Choice_Income_Percentage (the first eight kinds alone) where
  both are above 0, and the credits pirates took for it, cleared when the cycle pays; and what it siphons. Summed at a
  single's precision. `income_breakdown` and `planet_breakdown` give the same by part, as the reference's panels show.
- **The cap** (`credit_cap`): the campaign's where set; else Credit_Cap_Per_Planet (40,000 where none) for each planet
  held not in the background, at least one; none where that is below 0. `adjust_credits` multiplies a gain by the
  player's credit multiplier and holds the credits, at a single's precision, between 0 and the cap.
- **The cycle** (`step_income`): time passes, the arenas play and each player's credits are held to the cap. Once the
  cycle's end comes (within 10⁻⁷ s), each player in turn is paid its income, each planet whose type is
  Planet_Black_Market_Influences and not destroyed draws its next multiplier between Black_Market_Income_Mult_Min and
  Max (1 each where none; else 1), and the next cycle begins: Fiscal_Cycle_Time_In_Secs (45 where none), in whole
  thirtieths of a second, at least one.

## Politics

`galacticpolitics.js`: how firmly a planet's owner holds it (its control, up to MaximumPoliticalControl, 5 where none),
and who holds it by presence. Factions are compared in capitals, as written.

- **Presence** (`presence_controller`): the owner of its first live ground structure; else of its first live company;
  else its station's (or the planet's) where the station stands, of level above 0; else whoever queued its first space
  production, then ground; else, where its surface cannot be reached (destroyed, or Planet_Surface_Accessible no), the
  first fleet in orbit with an owner and a live unit; else its owner, where it is not destroyed and keeps residual
  influence (Planet_Retains_Residual_Influence not no); else the Political_Faction it leans to, where its political
  control, held to 0 to 5, is above 0; else the neutral faction.
- **The goal** (`political_goal`): for a planet with an owner, the sum of its type's political control (held to 0 and
  the most, against it where it leans to another faction); the owner's level there (the most of its ground structures
  up to 5, 1 for a company, its station's level, 1 held by orbit or residual influence, 1 for ships whose control sums
  above 0), less 1 where ships' control sums below 0 (each ship's or company's Political_Control, for or against by its
  own owner or its fleet's); its structures' Political_Control; each trade route's Political_Control_Gain to a planet
  of the same owner, where both are held at least 1 (or not yet run); and the strongest effect of each group. Held
  between 1 (0 for a holder only by leaning or neutrality, or with no presence known a neutral faction) and the
  faction's most (Planet_Max_Political_Control_For_Faction, as a whole number, 5 where none or below the least). It
  moves slower by the Force (1 less, or more, Force_Strength times MaxInfluenceTransitionAlignmentBonus or Penalty),
  times the least Time_Reduction_Percentage of each Stacking_Category of the owner's Political Transition Bonus
  abilities there; a Political Control Protection ability keeps it from falling.
- **Effects** (`political_effects`, `political_groups`, `add_political_effect`): an ability puts its Political_Change
  (at least 1, against) on a planet for Change_Duration_In_Seconds or for good, in place of the same group's from the
  same source; one sabotage (group 14) at a time. Heroes there bring theirs by themselves: each live company or ship,
  and its company's members, with Political Control Bonus abilities on (strictly yes, by Initially_Enabled), not
  ground activated, for the planet's owner (group 3), and Sabotage Political Control ones against it (group 14).
- **Changing hands** (`change_controller`): unless the faction holds it already, the planet is the faction's, the
  structures left from battles not its own go, its political holders are forgotten and its control starts from 0;
  where the reference is given the galaxy, a playable faction is paid the planet's Planet_Capture_Bonus_Reward, as a
  whole number, the first time it takes it.
- **The step** (`step_politics`): each planet not in the background is looked at every quarter second, or at once
  when asked or time ran back. Its holder by presence takes it: outright where politics has not run there, else as a
  capture. A planet with an owner then has its goal set, held to the most, and control starts there where it had none.
  Control moves towards the goal by the step's seconds over Political_Control_Change_Time_Seconds (7 where none, at
  least 0.001) times its rate (at least 10⁻⁶), unless protected from falling. Each capture is told as it happens
  (`step_politics_with`), and the fleets in orbit are found again after it, as the turn merges them then.

## The starting galaxy

`starting_galaxy` is `galaxy.js`'s `startingGalaxy`: the galaxy a campaign (`CampaignData`) starts with.

- **Planets**: each Locations type the database has, once, in order, by its type's name: its Galactic_Position's first
  three numbers (0 where missing or not a number), in the background where In_Background or no Behavior is PLANET,
  selectable where one is SELECTABLE, uncorrupted, of radius Scale_Factor (1 where none) times 4.92, owned by the
  neutral faction. A Corruption_Level_Override of 1 or more corrupts a planet with the fourth kind (3), else none.
  Special_Case_Production rows note, in capitals, the types needing Build_Requires_Initial_Placement a planet alone may
  build. Planets are named trimmed in any case; a row's missing value reads as JavaScript's `undefined`.
- **Trade routes**: each of Trade_Routes the campaign data has whose Point_A and Point_B are planets.
- **Starting forces**: planet by planet, in the order of the planets, each Starting_Forces row there whose faction and
  type the database has: the planet notes it among its forces, is the faction's, and the type is placed.
- **Players**: each faction named by Starting_Credits, AI_Player_Control or Home_Location (in that order, in capitals,
  a later row taking an earlier's values) that the database has: its AI, credits and technology (each a number, else
  0), most technology (5 where not named), home planet (or -1), and the advisor's hints on.
- **Jumps** (`links`): between each two planets not in the background, along a trade route between them at their
  distance over its HS_Speed_Factor (1 where none or 0), else where they lie within MaximumFleetMovementDistance (100
  where none) at their distance.
- Then each planet of a faction that benefits from corruption, uncorrupted, takes the fourth kind; each player
  unlocks the types below its technology; and the galaxy keeps the campaign's Starting_Active_Player, its
  Planet_Auto_Reveal where given, and the constants' Initially_Enable_AI_Fleet_Pathfinder.

## Forces placed

`place_starting_force` is `placeStartingForce`, as the campaign, production, stories and respawns place a type. What a
type becomes (`force_kind`, in `tactical`) is the first of its behaviours, in capitals, among a ground base (passed
over), a station, a ground or orbital structure, a company, a squadron and a starship.

- A station takes the planet's station, its owner and its Base_Level. A ground structure joins the planet's where its
  surface can be reached and its ground level is not above 5; an orbital one where its station's level is not above 5.
  A ground base or ground structure on a surface out of reach is passed over.
- A company lands in the garrison where the surface can be reached, it need not wait in orbit (a member
  Always_Spawn_In_Orbit, the company stealthed or no live, unhidden fleet of a faction it is not allied to there) and
  the garrison's live, unhidden companies are fewer than Max_Ground_Forces_On_Planet (10 where none). Else it waits in
  orbit, in a fleet of its own, on its first Company_Transport_Unit (itself where none), carrying itself: a stealthed
  company on a transport not stealthed takes the first slot, 1 or 2, no other fleet there holds (else 0).
- A squadron or starship makes a fleet of its own. Each placed unit in a fleet takes the planet's next group.
- The type's Create_Additional_Object is then placed for the same faction, each type once.
- Fleets that entered orbit (`OrbitEntry`) are told to the caller, for the story.
- `replace_first_fleet` moves the first fleet in orbit at a planet with units, or the units of its first unit's group,
  to a fleet of its own at the end, in its old slot where free of the owner's other fleets there, else 1, 2 or 0.
- `stamp_ids` gives each fleet and unit (fleets with their units, then each planet's garrison, ground and orbital
  structures) an id: one with none or one taken takes the next; the next is past every id kept. `name_galactic_units`
  gives each unit, in that order, its name from the deal (`game`'s `UnitNames`), once.
- `is_human_faction`: a faction among the galaxy's humans, or else its active player, in capitals.
- **Technology** (`set_tech_level`, `unlock_below_tech`, `tech_advance`, `galacticproduction.js`): a player's level is
  held between 0 and its most, as a whole number; types that start locked, a slicer may unlock and its faction (in any
  case) may build unlock below it, in the database's order, each once.

## Production

`galacticproduction.js`, with `invasion.js`'s `planetAllowsCompany`. Owners are compared as written.

- **What a faction holds** (`owned_types`): its planets, stations (its own or the planet's owner's), structures and
  garrisons, then its fleets' units, a transport counted as the company it carries. `current_count` adds the most of the
  type's members, first transport and squadron members held, each type once; `limit_count` adds what it queued.
  `production_snapshot` takes both once, by type name in capitals.
- **Population** (`population_cap`, `population_used`): the campaign's cap where set, else the faction's
  Base_Population_Capacity and each held type's Additional_Population_Capacity, with its allies' in a game of humans;
  used, each held and queued type's Population_Value, rounded half up.
- **Queues** (`production_kind`, `strategic_production_kind`, `kind_of`): a type needing a ground base goes to the
  ground queue, else one needing a star base to space; a station or orbital structure to space and a ground structure to
  ground; a structure or technology advance is built strategically.
- **Cuts** (`production_context`, `discount`): Reduce Production Price and Time abilities of what a faction holds, two
  members deep: galaxy-wide ones (Galaxy_Wide starting `yes` or ending `true`) everywhere, but a planet's own where it
  is of the first kind of corruption; local ones where they are. Each applies to its types by name, or by category
  (`ALL` or the type's) unless excluded; the largest of each Stacking_Category is summed, at most 0.999999, or 0.99 with
  a galaxy-wide one, and the price or time is what is left.
- **Price** (`production_cost`): Build_Cost_Credits less cuts, times the faction's
  Corruption_Galactic_Production_Price_Multipliers (the second where the planet is corrupted; none for a faction that
  benefits from corruption) and, for an advance, technology's price; rounded, at least 1 where above 0.
- **Time** (`production_time`): Build_Time_Seconds times Production_Speed_Factor, in whole seconds; for space, times
  Production_Speed_Mod_Base_Vs_Tech_ of the station's lead over the type's Tech_Level less one, at most 4; shared among
  the owner's factories it names where Build_Time_Reduced_By_Multiple_Factories; less cuts, times the time multiplier
  for corruption, in thirtieths of a second.
- **What may be built** (`prerequisite`, each refusal by the reference's text): a planet the faction owns, a player, a
  ship, company, squadron, advance or (strategically) structure, and a queue; not ground on a destroyed planet; not
  cinematic, not restricted by the planet (`planet_allows_company`); the faction's Affiliation; a price and a time; its
  technology level; an advance only at its own level and within the most; not disabled for the AI, locked or not
  unlocked; the ground base, star base (1 at least for an orbital structure), planets, special structures (groups joined
  by `|`, a name the database lacks counting as built), orbiting live units; structure slots for what stands and is
  queued; strategically, a station of the next level with no enemy in orbit (`next_starbase_level`, `enemy_in_orbit`);
  special production; its instances per planet; and its limits for the player's lifetime and at a time.
  `ai_type_blocked` and `ai_production_block` add the population where AI_Uses_Galactic_Pop_Cap; `production_block` the
  population, a price paid up front and a human's full queue (Max_Build_Queue, 5); `available_units` the types on a
  build tab produced in a queue and allowed.
- **Queues** (`queue_unit`, `queue_ai_production`, `cancel_production`): an item is paid up front, or as it goes for a
  human where Pay_As_You_Go is not no; the AI's are paid as they go by the AI (`ProductionAi`), their time times its
  multiplier. Cancelling gives back what was paid.
- **The step** (`step_production`): items whose owner lost the planet or has no player go, and, where the owner's base
  levels fell since the last step, those it now lacks the bases, structures or orbiting units for. A ship or orbital
  structure first in a queue with no station of its owner's, or a station an enemy in orbit interrupts outside a battle
  there, goes and halts the planet's production. Else each queue's first item is built: paid for as it goes, by its
  owner (where the credits suffice) or the AI (where it pays), and done within 10⁻⁷ s; a station below level 2 clears
  the orbital structures; it is placed (`place_starting_force`), counted, refunded where it should have placed something
  and did not, or raises its owner's technology to its advance.

## Bribes, routes and retreats

`galacticbribe.js`, `humanroute.js` and `fleetretreat.js`. Factions are compared trimmed in capitals.

- **Who controls a planet's space** (`controller_of`): its station's owner (or the planet's) where one stands; else
  the owner of the first fleet in orbit not wholly stealthed, else of the first.
- **Bribes**: a faction that benefits from corruption may bribe. Passing a planet it does not control costs its live
  units' Cheap_Bribe_Cost where the planet's owner is Easily_Bribed, else their Expensive_Bribe_Cost (`order_cost`); for
  the AI, times its player's bribe multiplier, as a whole number. A human's order pays each planet's owner along its
  path but the last (`bribe_run`, `pay_bribes`), where it can pay it all. `hud_quote` shows a viewer what a path's
  corrupted planets others control would cost. A fleet blocked at a corrupted planet another controls may pay to pass
  (`pass_by_bribe`).
- **A human's route** (`human_penalty`, `human_reach`): where the fog runs, an undiscovered planet is closed. The
  target, any planet for a fleet wholly stealthed, and a planet with nothing hostile are free; a corrupted one costs 100
  to a faction that may bribe; any other is closed. Hostile (`hostile_presence`): a planet with a station not held, with
  control above 0 and not by a neutral faction, by an ally; else, where the fog shows fleets there or knows nothing, a
  fleet in orbit not an ally's. Allies (`allied`): both named and the same, or among the first's Allies.
- **Retreat** (`retreat_destination`): the nearest planet held, not destroyed or in the background, of the first kind
  that has one: where the owner holds space, where it holds the ground (its ground base owner, or the owner of a
  planet with a garrison or structure) or the station, an unowned or neutral one, any; a forced landing looks to the
  ground first, and the planet itself counts only for a landing and never as any. Else it stays.

## Fleets

`fleets.js`, but the AI's route filter (`airoute.js`), which is the AI's (`AiRoutes`).

- **Speed** (`hyperspace_speed`, `base_speed`): the slowest Hyperspace_Speed (1 where none) of the units that may jump,
  a squadron by its members; times the units' least speed scale, the faction's Hyperspace_Speed_Factor (0.07) and
  Object_Max_Speed_Multiplier_Galactic (5). A jump goes faster (`leg_factor`) along a trade route by its
  HS_Speed_Factor, or between two corrupted planets by Corruption_Hyperspace_Bonus for a faction that may bribe.
- **Paths** (`find_path`): A* over the links, each link's cost plus a route's penalty for entering a planet, the
  estimate the straight distance over the fastest trade route, the open list a binary heap that breaks ties as the
  reference's does.
- **Orders** (`order_move`): along a path given where it is one, else the cheapest by a human's route, the AI's, or any
  open one. A player's order bounces off a restricted planet unless the story lets it in or the faction is the AI's
  (`barred`). A human pays the bribes along the way unless the order is free. The fleet keeps its slot to leave from
  and the one it is bound for, pays pirates' tariff leaving a planet of the second kind of corruption (its units'
  Piracy_Value_Credits, for the faction that benefits from corruption unless it is that or its ally), and starts its
  jump: from the edge of the planet to the edge of the next, at its speed (`start_leg`). `retreat_fleet` sends it
  straight on.
- **Jumps** (`step_fleets`, one fleet at a time `step_fleet`, `leg_frames`): a jump takes its length over its speed, less two, whole, plus one steps, at
  least one. At its end a player's fleet bounces off a restricted planet back where it came from; a fleet stops at the
  last planet of its path, or where an enemy blocks it (`blocks`) unless it may bribe and goes on by a human's or free
  order, or pays to pass; the AI finds its way again from each planet. A fleet stopping takes the slot it was bound for
  at its destination, else the one it left from, 1, 2 or 0, the first its owner's fleets there leave free
  (`arrival_slot`). `pull_in` brings into orbit at once the fleets bound for a planet that its arriving fleet's owner or
  the planet's owner sends.

## Fog

The rest of `galacticfog.js`. Factions are compared in capitals, untrimmed.

- **Stepping** (`step_visibility`, `advance`): a viewer's fog steps by whole frames, the fraction carried. Each planet
  the viewer controls (`politicalOwner` before owner) unless its controller is neutral, each one corrupted for a side
  that gains from corruption, and each one its unstealthed fleet has watched past 30 times Planet_Reveal_Delay_Time
  (0.5) frames is found; with it, unless the galaxy turns that off (`autoReveal`), each neighbour within
  MaximumFleetMovementDistance (100; any distance at 0) or along a trade route. A planet in the background, or any for
  an observer, is found; a story may have revealed one first.
- **What a viewer sees** (`VIS` bits, `vis`): all at a planet it targets (`politicalTargetOwner`) or controls, else
  0x11 for the Rebel and Underworld sides; its spies' (`spy_masks`: its planets', stations', structures', garrisons'
  and ships' automatic spy abilities, at their planet or within Galactic_Influence_Range); stories' grants until they
  expire; all where corrupted for it. Losing sight of an owner remembers it. A stealthy ground base or starbase
  (Planet_Groundbase_Stealth, Planet_Starbase_Stealth) not the viewer's hides its level and contents unless corrupted;
  a level shows at Minimum_Visible_Base_Level (1). Whether the owner is known follows the reference's rule
  (`ownerKnown`).
- **Told**: a planet found shows on the next step of at least a frame (`revealed`, `reveal_pending`).
- **Humans** (`stepOtherVisibility`): in a game of humans each keeps its own fog by faction in capitals; switching
  viewer keeps the last one's. Otherwise a new viewer keeps only what was found.
- **Shown** (`unit_visible`, `display_owner`, `display_income`, `connection_owner`, `visible_transit`): a unit by the
  mask, heroes by their kind and stealth; the owner where found and known, else the neutral faction; income where it
  shows, else credit value; a link's owner known or remembered; a fleet in hyperspace that is the viewer's, bound for
  its planet, or, from a found planet and not all stealthed, within reveal range of the viewer's planets
  (Hyperspace_Fleet_Reveal_Range) or of a planet of corruption 5 (Bribery_Fleet_Reveal_Range) for a side that gains
  from corruption.

## Invasion

`invasion.js`, `galacticbounty.js`, `raid.js`, `fleetmanagement.js`'s rules and `galacticcorruption.js`'s
`ownerChanged`. Owners in `invasion.js` and `fleetmanagement.js` are compared exactly, as the reference does.

- **Companies in space** (`carried_company`, `company_transport` in `tactical`, `space_battle_type`): a transport
  carries a company; a company's transport is its first Company_Transport_Unit; in a space battle it is its members'
  first Unique_Space_Unit, else its transport.
- **Embarking and raising** (`embark_ground`, `raise_ground`): the owner's live companies with a transport go aboard,
  into the fleet or slot given, else its first fleet there, else a new one that enters orbit.
- **Landing** (`can_land`, `land_friendly`): a fleet in orbit at a planet not in the background, its own or open to
  invasion, its surface reachable, carrying a company the planet allows; but for a raid, no enemy station or fleet
  not hidden there. On its own planet companies land while the garrison has room (Max_Ground_Forces_On_Planet, 10).
- **A land battle's result** (`invasion_forces`, `apply_invasion_result`): the attacker's dead go; where it won, its
  living come down, the defender's living companies with a transport take off and are ordered, free, to where it
  would retreat, the planet changes hands (with its capture bonus), the garrison and structures keep only the
  attacker's, and another's station and orbital structures go; the planet keeps the battle's structures of its owner.
- **Corruption as a planet changes hands** (`owner_changed`): a side that gains from corruption starts racketeering
  there over 10 seconds; one that takes it from such a side starts removing it; a siphon the new owner held ends.
- **Raids** (`is_raid_force`, `raid_capable`): a fleet of live companies only, of Raid_Force_Required_Faction where
  named, with no more than Raid_Force_Max_Heros heroes, each of the free categories or of the limited ones up to
  Raid_Force_Max_Limited_Objects, at least one limited; to a planet elsewhere, reachable, not a friend's, that allows
  them all.
- **Bounties** (`galactic_bounty`): a killer that gains from corruption is paid at a planet of corruption 3; one that
  holds a NalHutta is paid for killing such a side's units; the bounty value (`tactical`'s `bounty_value`), rounded.
- **Fleets in orbit** (`transfer_fleet_units`, `orbital_fleet`, `ai_pathfinder`, `mark_pathfinder`,
  `reachable_fleet_planets`): units move between the owner's fleets at a planet, into a slot's fleet or a new one;
  the AI's pathfinder is the first of Preferred_Pathfinder_Types, not a hero before a hero.

## Battles found

`galacticbattles.js`'s bookkeeping (`Battles`): fighting a battle is the turn's (`BattleTurn`), which holds the
battles its step looks at and fights with (`battles`).

- **Arrivals** (`arrive`): a fleet with units arriving at a planet marks it to be looked at, its owner among those
  that arrived there, in order. Every planet is looked at first.
- **The step** (`update`), unless paused or a battle is under way: a battle a load waited on begins again; raids end
  unless the turn is busy; each planet marked is looked at, its arrivals' fleets first: the first fleet in orbit, not
  raiding or hidden, that meets an enemy (`conflict_at`) fights the faction it would (`defender_of`: the first fleet
  of another faction, its enemy, with a unit alive, not hidden or raiding; else an enemy's station of a level above
  0), each pair once. A pair with a human waits for the player (`engage`, unless the turn is busy or no battle may
  wait), and if none waits the planet is looked at again, its first arrival kept; any other pair is fought at once.
- **Landings** (`land_records`, `land_forces`): a battle by ids finds its companies; a landing sends those that lead,
  then the rest the attacker could invade with.
- **Retreat** (`retreat`): a faction's fleets in orbit go straight to where it would retreat.
- **Saved** (`snapshot`, `restore`): who arrived where, and the battle a player was asked about, its attacker first
  among those that arrived in space.

### Fighting

`galacticbattles.js`'s fighting (`battles_fight`, `battles_invade`), on auto-resolve. Factions compare in capitals,
but for the landing fleet's and companies' owners, as written.

- **Rosters** (`roster`): in space, each side's units alive in orbit, not in a jump, by their own owners else their
  fleets', transports as such, and the station of the planet where the side holds it; on land, the companies given
  that are alive; else, where the side holds the planet and has structures there, its ground base (of no power,
  fighting as the structures the last battle left it), then its garrison and ground structures alive.
- **Resolving** (`resolve`): the AI's conflict begins and the story's tactical scores reset; the sides fight, on land
  with the attacker's land bomber, drawing from the galaxy's stream; the planet, the defender's player and the
  attacker's note when; the battle is kept, the last 100 (`history`), and the last's sides and result (`last`).
- **In space** (`space`): a station not kept goes, with its orbital structures, its holder's bounty paid where a story
  runs; one kept falls to the type kept, at its Base_Level. Each unit not living dies. The fleets there keep their
  living, those of the two sides stopping; the loser retreats.
- **On land** (`invade`): only where the attacker has a fleet there, by its owner as written, carrying a company given
  that may land (a raid where every one given raids), and, unless a player asked, neither side is human. The
  companies given that the planet allows fight, named by their ids; the defender's that lived are named by their
  places in the garrison (`g:`) or structures (`s:`). Where the attacker won, the defender's companies that lived and
  have a transport escape: they leave the garrison before the result is applied (`apply_invasion_result`), then go
  up on their transports into a fleet of the defender's that retreats. Each unit not living, and each of a beaten
  defender's that did not escape, is told killed (and whether it died). A beaten attacker retreats.
- **The rest:** whether a battle waiting would be an overrun (`overrun`); auto-resolving one (`resolve_for`), on land
  as a player asked, with the companies it sends; and testing a space battle for the AI (`test_space`): none where the
  owner has no fleet with units there or meets no enemy, one waiting begun where a side is human, else fought.

## Auto-resolve

`galacticautoresolve.js` (`autoresolve`, `autoresolve_fight`). Categories' bits are the database's, from
Enum/GameObjectCategoryType.xml; without it a type is of a category its strategic categories name. The contrast table
(`Contrast`) comes from the AI's plans, as the reference's does; this side orders and reads it.

- **The table's order** (`native_auto_contrast`): as the engine's hash table keeps it. Each entry is keyed by its
  name's categories' bits, and an entry whose bits an earlier one holds is dropped. Its bucket is a Park–Miller step
  of its low 32 bits xored with 0xdeadbeef, and buckets grow eightfold up to 512, then to the next power of two. An
  entry goes after the last of its bucket with bits not above its own, else before the first of its bucket, else
  last.
- **A type's weight against a list** (`contrast_weight`): as the list weighs the type itself; else the mean of the
  weights other than 1 of the categories it is of, 1 where those it is of are all weighed 1, else 0.
- **Combatants** (`auto_combatant`): the type that fights for another is the stronger of it and the unique unit one
  of its members names for the battle's kind. A transport fights only where it carries a company that fights as
  itself, and then with no parts or spawns. Otherwise it fights as that type, with what that type spawns at its
  owner's technology, their power summed at a single's precision. A combatant is a hero where it is a named hero or
  leads one; a superweapon by its first member's categories or its own; and a killer where a member kills
  superweapons (`special_combatant`).
- **Bombers** (`land_bomber`, `orbit_bombing_run`): the bomber a land battle's attacker calls is that of the first unit
  alive in its fleets in orbit there whose spawned squadrons, at each technology level up to its own (at most 5), or
  whose own members name a Land_Bomber_Type. A bombing run counts every bomber (Ship_Class Bomber) among those units,
  their members, and the members of what they spawn; it is a run where the last bomber's Land_Bomber_Type is a type.
- **Power by category** (`buckets`): each side's whole power, and its power in the first category of the table each
  of its parts and spawns is of.
- **Strikes** (`subtract_forces`): each unit strikes the other side's power, those that only attack (the land
  bomber) first, then each unit by its first spawn or part. Its power is strengthened by the best Unit_Strength_Factor
  its side's abilities give its categories. It strikes the category it contrasts with best for its power, scored by
  the contrast weight less the square of their gap. The whole power loses what it struck and what was left of its
  blow, or all of it where it contrasts with none.
- **The battle** (`resolve_auto_battle`):
  - **Who wins:** the side with more power left, unless both have some left and only one is playable, which then
    wins. Two empty sides in space with no superweapon keep everything, the side with more units winning. A side
    Overrun_Auto_Resolve_Multiple times stronger than a weak side with no hero overruns it, and the weak side
    retreats. A superweapon without the enemy's killer wins outright, its enemy retreating.
  - **The budget:** each side's budget is its power left plus what it lost, less its attrition (the constants'
    Winner/Loser/RetreatWinner/RetreatLoser attrition), at a single's precision; a loser not playable has none.
  - **Who lives** (`casualties`): transports, heroes first: all where the side won, else its share where it is
    playable and has more than one. Then the rest, heroes and ground structures first, else at random from the
    galaxy's stream, each paying from the budget, by AutoResolveAttritionAllowanceFactor, what it spawns and is. A
    ground base lives where its side won; a superweapon where its side won, or is playable and the enemy has no
    killer. A station lives where its side won, as the first type, taking a letter off its name at a time, that the
    budget pays for. A winner left with none keeps its weakest.
  - **Superweapons:** the loser's superweapon is destroyed where the winner has a killer.

## Heroes respawning and panels

`galacticherorespawn.js` and `panelside.js`.

- **A kill scheduled** (`schedule_hero_respawn`): a named hero, one whose company or squadron a named hero leads, one
  tied to a structure (Respawn_Tied_To_Structure), or any an ability respawns, is due back after the time given, else
  Default_Hero_Respawn_Time (none below 0), by frames of 30 a second; one tied to a structure only while its owner
  holds more of the structure than it has of the hero besides; once for each type and owner at a planet.
- **Coming back** (`step_hero_respawns`): each due hero is placed (`place_starting_force`) at the nearest planet of its
  owner not in the background that takes it, or, tied to a structure, the nearest it controls holding one while it
  holds more of those than of the hero. With nowhere to go, or of a type there is not, it is forgotten; where none
  took it, it tries again next frame. `force_hero_respawn` makes a type due now; `ability_respawn_time` draws between
  an ability's Min_Respawn_Time and Max_Respawn_Time.
- **Panels** (`panel_side`, `PanelOffers`): a choice goes to the AI, the local player's panel or a remote player's;
  what a human's panel offered is kept, so a pick from the network can take only a row the game rolled.

## Selling

`galacticsell.js`, with `abilityslots.js`'s `isHero`. A faction may sell (`can_sell`) a unit alive, its own (a fleet's
owner, else the unit's or its planet's, in capitals), at a planet: as its type's Is_Sellable says (Sellable_Never,
Sellable_Always), else unless it is a hero (`is_hero`: it, the company it carries or a member, named or generic) or a
super weapon (CategoryMask Super). A sale (`sell_record`) removes it, and its fleet left empty, and pays half its
build cost, whole (`sell_price`); it reports at least 1.

## The slicer

`galacticslicer.js`, with production's `raiseTech` and `engineRoll`. Factions compare trimmed, in capitals.

- **What may be unlocked** (`pool`): types a slicer may unlock (Build_Can_Be_Unlocked_By_Slicer), locked at first, of
  the player's affiliation and technology, not unlocked, nor locked by a story where those count.
- **Rows** (`slice_options`): each type's cost, Slice_Cost_Credits times the ability's curve by the planet's
  Planet_Tech_Availability_Rating, plus its affinity; its chance, 1 plus the curves by the base level the type is judged
  by and by Planet_Slice_Difficulty_Rating, plus its affinity, within 0 and 1. A curve (`Curve`) is read from pairs of
  numbers, a fallback where fewer than two.
- **Who may slice** (`can_slice`): a player of the Rebels, Empire or Underworld at a planet controlled by another of
  them, not its ally, not destroyed or in the background.
- **A slice** (`execute_slice`): a vigilant planet (Planet_Vigilance) catches a generic hero; else, by a draw, the type
  is unlocked for its cost (raising technology where it was the only one), or it fails one of three ways (captured,
  respawning twice as long; lost effort; cheated of its cost). The slicer leaves to respawn (`respawn_roll`, by the
  player's technology level).
- **Activating** (`activate_slicer`): with nothing left to unlock, technology rises and it tries again unless at the
  highest; a human's panel is offered the rows; the AI slices a row it can pay, by the engine's roll.

## Sabotage

`galacticsabotage.js`. Factions compare trimmed, in capitals; a yes is yes, true or 1.

- **What it may do** (`sabotage_options`): 0 lower the ground base (its live structures, at most 5), 1 lower a standing
  starbase, 2 cancel production, 3 destroy a structure of a corrupted planet, 4 halt income from another of the
  Rebels, Empire and Underworld; each where the ability can (`Can_*`). A hero may sabotage (`can_sabotage_with`) a
  planet controlled, not in the background, not by a friend, where there is something to do.
- **Prices** (`sabotage_price`): Sabotage_Cost_Credits times the ability's Sabotage_Cost_Increase_Factor (2) for each
  sabotage there before, rounded half away from 0; the tutorial's own price there; -1 where none.
- **Activating** (`activate_sabotage`): one thing, by a draw; a vigilant planet catches a generic hero. Lowering the
  ground base drops structures needing more and then the last; lowering the starbase gives back a queued upgrade and
  takes the level below, or none; production loses its first item, space before ground; income halts for
  Duration_Of_Credit_Halt (10); a structure is offered a human's panel with its prices, or the AI destroys one it can
  pay. Done, the hero leaves to respawn by the ability's time. `sabotage_structure` destroys one chosen, paid or free
  (`sabotage_reward`).

## Corruption

The rest of `galacticcorruption.js`. Factions compare trimmed, in capitals.

- **Choices** (`choices_of`, `type_named`): a planet type's Corruption_1 to 3, each naming one of eight kinds, with
  its cost, the units, missions and planets it needs, its mission's map, script and mode, its speeches, bonus and
  unlock.
- **Who may corrupt** (`can_corrupt`): a planet controlled by a side not neutral and not the actor's ally, not barred,
  destroyed or in the background, of a type keeping residual influence and offering a way, clean and with no work
  under way. **Requirements** (`requirements`): credits, missions done of a kind, a planet of a type named, and units
  of the types named (those in jumps only where the type is not spent, Destroy_When_Used_As_Corruption_Prereq).
- **Corrupting** (`activate_corruption`, `execute_corruption`, `ai_pick`): a human's panel is offered the choices;
  the AI picks one it meets by weight, by a draw. A choice is paid for; a named hero it needs leaves to respawn and
  goes, other units are despawned by draws, made only where a story runs (the reference draws inside the story's
  call, skipped without one); a human's choice with a map and mode fights a tactical mission where
  missions may be (`CorruptionMission`, `mission_result`), else corruption begins over 5 seconds and the player
  counts a mission of the kind. The actor leaves to respawn.
- **The step** (`step_corruption`, `set_corruption_now`): work due completes; the side that gains from corruption
  loses the old kind's unlock and is paid the new kind's bonus and unlock. Corrupt militia leaving (4 to none) starts
  a revolt: other factions' companies rise into orbit, their fleets retreat, their garrison, structures and station
  go, and the neutral faction takes the planet.
- **Removal and siphons** (`activate_removal`, `activate_siphon`): removal costs the planet's
  Planet_Corruption_Removal_Base_Cost (2000) times the ability's multiplier, over its time (10); a siphon takes a share
  between the ability's least and most, by a draw, for its cycles of Fiscal_Cycle_Time_In_Secs (45), vigilance
  catching a generic hero.

## Hacking, spying and destroying planets

`galactichack.js`, `galacticspy.js`, `planetdestruction.js`'s `destroyPlanet`, and `galacticvictory.js`'s `allied`
(victory's own test: the second named, and the first or among its Allies, in capitals, untrimmed).

- **Hacking** (`can_hack`, `activate_hack`, `execute_hack`): a planet not destroyed or in the background holding a
  live unit of the constants' Hack_Super_Weapon_Required_Type in a fleet in orbit, not the hacker's ally. A human
  pays Hack_Super_Weapon_Cost (0) and is offered the panel; the AI hacks free. Hacking starts removing the planet's
  corruption over 5 seconds, sends the hacker to respawn, kills every unit in orbit not the hacker's ally (heroes to
  respawn) and their fleets, destroys the planet and hands it to the neutral faction, which is paid its capture bonus.
- **Spying** (`can_spy`, `activate_spy`, `spy_duration`): on a planet not destroyed, in the background or an ally's,
  the owner sees what the ability shows (`spy_mask`) for Duration_In_Secs (30), at the planet or every planet not in
  the background within the type's Galactic_Influence_Range; a spy whose ability Causes_Despawn leaves to respawn by
  the ability's time.
- **Destroying a planet** (`destroy_planet`): its garrison, ground structures and structures left from battles die,
  heroes among them to respawn (counted while still there, as the reference counts them); its ground base, structure
  slots, corruption and siphon are gone.
- **The planet destruction ability** (`has_planet_destruction`, `planet_destruction_allowed`,
  `activate_planet_destruction`): a type, or a member of its company, holding a ground-activated
  Planet_Destruction_Ability; a planet counting for victory, not destroyed, not turning to the hero's side, with no
  fleet in orbit not the hero's ally holding a unit alive and seen (unless the hero ignores it). Destroying a planet
  whose owner's Faction_Leader is in its garrison's companies wins the hero's side its 7.
- **Political abilities** (`activate_political`): a bonus (group 3) on a planet the hero's side holds; sabotage (group
  14) on one not its or its ally's, which a vigilant planet refuses a generic hero (read from the hero's own type, a
  transport where carried, as the reference reads it).
- **Every ground-activated ability** (`ground_activated`): a hero alive in a fleet at a planet, of the type asked for,
  uses each ability its company's or squadron's members hold (else its own), ground-activated (by default for the
  galactic abilities), enabled, not disabled, not locked until bought; sabotage not where a story bars it. What each
  did comes back (`GroundOutcome`), with whether any fired and whether the story despawns the hero.

## Victory

`galacticvictory.js`. Names compare in capitals, untrimmed.

- **The conditions** (`Victory::new`): each player not neutral plays to those its campaign's
  `Human_Victory_Conditions` or `AI_Victory_Conditions` name, read with `Human_Victory_` or `AI_Victory_` and the
  condition's tag (faction, leader or planet names; a credit target, a share, 1 by default; a cycle limit), and to 0
  and 6 (and 1, for the AI). A saved game's state replaces it (`VictorySaved`).
- **Tests** (`test`, `matches`): while held back (`enable`) a test waits; once there is a winner, only its own holds;
  else a condition met wins (`declare_condition`) with 30 frames before the campaign ends. 0: every planet held by
  the player's side, the first not neutral; 1: no planet held by an opponent named, two AIs neither playing not counted
  as opponents (`has_ai`); 2: credits reaching the target; 4: the share of planets turning to the player reaching the
  target (a single's precision); 5: the primary enemy's home turning to the player and its leader's company killed;
  8: an enemy's leader killed by the player; 9: the planets named the player's; 10: the cycles past the limit. A planet
  counts (`campaign_planet`) owned and of a type with the Behavior PLANET.
- **What it hears**: planets changing hands test 0, 1, 4, 5 and 9 (`ownership_changed`); a hero killed respawns, and a
  faction leader's death tests its enemies' 5 and 8 (`hero_killed`, `hero_spawned`); a battle's dead (`tactical_deaths`)
  and superweapons (`superweapon_battle`, 3 and 6, from a `BattleOutcome`); a story's victory, 16
  (`story_victory`). Each frame (`update`) heroes come back, credits changed test 2, each second tests 8, and the
  winner's frames run down until the campaign ends.

## Campaign settings

`campaignsettings.js`'s rules; its dialog controls (`popCapRowsLayout`, `popCapSliders`, `optionBoxes`) are the
client's. Faction names compare trimmed, in capitals.

- **Limits and defaults** (`campaign_limits`, `campaign_defaults`): whether the campaign supports custom settings
  (yes), its custom tech levels (1 to 5) and starting credits (0 to 10,000); a faction's Starting_Credits (0),
  Starting_Tech_Level (0) and Max_Tech_Level (5) rows, read as `+` reads them (0 where not a number), auto-resolve 2
  and random events on.
- **The slider and tech** (`credit_steps`, `credits_at`, `tech_range`): steps of 1,000; the credits at a place rounded
  up to a thousand; the tech levels shifted by the faction's Displayed_Tech_Level_Adjustment.
- **Applying** (`apply_ground_auto_resolve`, `set_pop_caps`, `apply_campaign_settings`): a shared setup's ground
  auto-resolve, random events and pop caps (land in steps of 5 up to 1,000, space in steps of 50 up to 10,000, 0 where
  not finite), each where given; custom settings give every player the credits and tech levels, a level lower for a
  faction whose levels are shown shifted, unlock the types below, and set the campaign's auto-resolve.

## The black market

`blackmarket.js`. Names compare trimmed, in capitals; a yes is yes, true or 1.

- **Items** (`black_market_items`, `item_for`): each element of `BlackMarketItems.xml`'s root with a Name, with its
  faction, tech level, abilities, cost, uncommon multiplier (1), name, description, units and tutorial values; none
  where the file is missing.
- **Locks** (`market_locked`, `galactic_ability_locked`): an ability that Must_Be_Bought_On_Black_Market is locked,
  by its GUI_Activated_Ability_Name or its Name, while an item grants it that the owner has not bought.
- **Prices** (`item_price`, `offers`): the item's cost and the planet's Planet_Black_Market_Modifier, times the
  ability's Price_Modifier and the buyer's tech factor (the tutorial's own cost in a tutorial); times the uncommon
  multiplier where the item's tech is above every other player's for a human buyer, else above its own faction's;
  rounded, at least 0. A planet offers the items of its owner's faction.
- **Buying** (`roll_respawn`, `ai_choice`, `buy_item`, `complete_purchase`, `activate_black_market`): on a planet held
  by black market corruption (6), of a playable owner, not the buyer's or its ally's. The buyer is gone for a time
  between its displayed tech level's Min_Respawn_Times and Max_Respawn_Times, by a draw; a human is offered the rows;
  the AI picks one it can pay that costs something, by price, by a draw.

## Ability slots

`abilityslots.js`. Names compare trimmed, in capitals.

- **The slots** (`SLOTS`): planet destruction (6), slicing (1), the black market (9), sabotage (2), spying (3),
  neutralizing a hero (4), siphoning credits (5), corrupting (7), removing corruption (8) and hacking (10), in that
  order, each with the constant listing the abilities it takes and their tag.
- **The slot a unit offers** (`slot_for`): none where a story bars the galactic abilities at the planet; else the first
  slot, not barred there (the black market by `marketRestricted`), with an ability of the unit's, its carried
  company's or their members', of its tag and listed Name, enabled for the owner by the unit's type (its carried
  company's), not locked until bought, ground-activated (by default), and usable there by the slot's own test.
  Sabotage needs the planet corrupted, not barred, and sabotage on; neutralizing asks the story, yes where it has no
  answer; siphoning a planet of another of the Rebels, Empire and Underworld, not an ally's, not destroyed, not
  siphoned.

## Detection

`galacticdetect.js`. Factions compare in capitals, none matching none; an ally is one the first counts among its
Allies.

- **A unit's abilities** (`abilities`): those of its type, or the company's it carries, and its members' (the
  Company_Units and Squadron_Units that are types); of a tag, those enabled at first (Initially_Enabled, yes by
  default). Its hero is the first of those types that is a named or generic hero.
- **Seeing through stealth** (`anti_stealth`): of the living units on a planet and in orbit there, not in a jump, those
  the caller calls hostile to the viewer each miss with one less their best Detection_Chance, kept between 0 and 1;
  the chance is one less the chance all miss. The AI asks it.
- **The step** (`step_detection`): at each planet not in the background nor destroyed where a living unit has a
  detection ability, each living unit there, in the garrison's order then the fleets' in orbit, looks with each of
  its detection abilities whose Detect_Interval_In_Seconds is above 0: the first time it marks the time the interval
  ends, keyed by the ability's Name in capitals (`detect_next`), and looks once the time reaches the mark, marking
  the next. It looks at every other unit there alive, not its ally, a hero, stealthed as for its own owner: a named
  hero is not found by a generic one's; a generic hero finds a named one surely; else a draw below its
  Detection_Chance finds it unless a second draw falls below the hero's best Evade_Detection_Chance among all its
  abilities. A hero found is killed by the detector's first eliminating ability styled Hero_Detected, if any: sent to
  respawn there (as by an ability, at the default time), and the detector too, where the ability Causes_Despawn,
  after the ability's respawn time, by a draw; the dead then leave the planet's garrison and every fleet, and fleets
  left empty go. Then, where the ability detects siphons, the planet is siphoned and held by the detector's ally, a
  draw below its chance finds the siphon, which the first eliminating ability clears, despawning the detector where
  it says. What the story is to despawn is given, in order.

## Wipes

`galacticobliterate.js`, which the story calls. Factions compare in capitals.

- **Wiping a faction at a planet** (`obliterate`): its station and orbital structures where the station is the
  faction's (its owner's, else the planet's), its ground structures where its ground base is the faction's (its
  holder's, else the planet's), its fleets' units in orbit there, not in a jump, and its garrison. In each list
  touched the units whose own owner is the faction are despawned and the dead dropped; a unit in a fleet is taken by
  its own owner, as the reference does, so one with none stays. Fleets left empty go; a station that stood at a level
  above 0 is told lost.
- **Handing a planet over** (`planet_faction_change`): unless the faction holds it, its ground structures are
  despawned, its station taken away (told lost where its level was above 0) and it changes hands as
  `change_controller` says, paying the capture bonus.

## Pauses

`galacticpause.js`'s counting (`Pause`): each pause asked for counts; the first stops time and letting the last go
starts it, where the client restarts the music; letting go with none asked does nothing. The player's pause is one
of them, taken only where it changes and, pausing, while no other pause holds; the interface's pause and shell follow
it on the client. The game's own wrappers (no pausing in a network game, fast-forward stopped) are the turn's.

## Battles waiting

`galacticpending.js`'s rules (`Pending`): whether a battle may be auto-resolved, and the vote on it in a game of
humans. Factions compare in capitals.

- **Barred** (`forbidden`): where the galaxy's campaign does not allow auto-resolve (Is_Autoresolve_Allowed, yes by
  default); in a story campaign, at a planet and kind of battle (Land or Space) its Autoresolve_Exclusion_Locations
  name as a pair, read two at a time, or in space where a unit of either side there bars it (`story_locked`): one
  alive in their fleets in orbit, not in a jump, of a type or carrying a company with
  Prevents_Story_Campaign_Autoresolve; an orbital structure of theirs alive of such a type; or the planet's station,
  where the planet is theirs. A story can bar a planet itself (`disable`); a battle may be auto-resolved where
  neither bars it (`allowed`). It may only be fought (`single`) where the constants always bypass auto-resolve, it
  may not be auto-resolved, the viewing player plays the tutorial, or a story's linked battle waits. A land battle
  settles by itself where the galaxy auto-resolves ground battles and it need not be fought (`ground_auto`).
- **Playable** (`playable`, `galactic.js`'s): two human sides always; one where the campaign is for one player or a
  human seat still in the game plays it; none never.
- **The vote** (`net_begin`): auto-resolved at once where the human sides are not playable, the game's option is
  never to ask (0; 2 by default), or it settles by itself; else a vote numbered from 1, of the human seats still in
  the game playing either side, locked to fighting where it may not be auto-resolved, waiting
  AutoResolveVoteDefaultTimeOut seconds (10 by default, at least 1) of 30 steps, a silent seat choosing to fight where
  locked or AutoResolveVoteDefaultToTactical says, else to auto-resolve. Each step not held for the story counts
  (`tick`); at its time the silent seats take the fallback. A seat answers once, of the vote's number, only to fight
  where locked (`answer`). Once all have answered (`tally`) it is fought where locked, no longer allowed, or any seat
  chose to fight; else auto-resolved. A seat leaving drops out, its side too where it left the game (`left`); where
  no human side is playable then, it is auto-resolved.

## A space battle's record

`galactic.js`'s `battleSetup`, its space part's `campaign` record (`space_setup`; `Game::battle_setup` gives the battle
under way's, `BattleSetup::Space` or `BattleSetup::Land`). Types are held by their place.

- **Each side's ships** (`units`): those of the fleets in orbit at the planet, not in a jump, whose own owner, else
  their fleet's, is the side as written, in the fleets' order, each by its id `fleet:unit`, the type it fights as
  (`space_battle_type`), its name where it has one not empty, the company it carries where that company fights as this
  ship (`company_space_form`) or rides the flagship (`rides_flagship`: it has members, and each says
  Attach_To_Flagship_During_Space_Battle, has no Unique_Space_Unit and no Space_Model_Name), and whether it leads: its
  own `pathfinder`, or the AI's pathfinder among the side's ships (`ai_pathfinder`).
- **The defender** also brings the planet's station, where its holder (the station's owner, else the planet's) is the
  defender as written, and its orbital structures of the defender as written, by `o:structure`, type and name.
- **The rest**: the planet and its type, each faction's upgrades (`battle_upgrades`), the two sides, the planet's
  owner, and the types of its ground structures alive that fire into space (Is_Special_Weapon_In_Space, a
  Special_Weapon_Index of 0 or more).
- **Waiting**: the story's plots and map, the galaxy's snapshot and the view, the players, auto-resolve's word, the
  AI's perceptions, global values, powers, treasuries, technology, the black market, corruption and spawns, which the
  story, the AI and the battle rooms give.
- **Joined by the room**: galaxy does not depend on space, so the battle room copies this record into `crates/space`'s
  own: each `SetupUnit` of a side's ships into a `Roster` field by field (id as `gid`), the station's type and each
  orbital structure into an `Orbital` by its type's name, and the upgrades and planet's weapons as they are.

## A land battle's record

`galactic.js`'s `landBattleSetup`, its `campaign` record (`land_setup`, `BattleSetup::Land`).

- **The attacker's companies** (`units`): those it could invade with from its fleets in orbit (`invasionForces`), in
  the fleets' order, kept where the battle holds them (`records`, by their marks), else where its ids name them
  (`invasionIds`), else all; each leads (`lead`) where the battle's leads hold it. Whether it raids (`raid`).
- **The defender's** garrison (`g:`) and ground structures (`s:`) of the defender as written, dead or not, each with
  its type, marker (-1 where none) and name where it has one not empty; every structure a battle left on the map
  (`tacticalStructures`), whoever's; its technology, of the player of its faction as written, not a number or 0 read
  as 0, negative kept.
- **The rest**: the planet and its type, the owners of the fleets in orbit, not in a jump and not empty, each once in
  the fleets' order (`orbitOwners`), the attacker's bombing run (`orbitBombingRun`), the sides and each faction's
  upgrades.
- **The sides on the map** (`side`): the attacker's 0 where the local team is 0, else 1, the defender's the other.
  The local team (`local_team`, `myTeam`) is 0 in a game of humans where either side is human (the battle's `humans`,
  set by `MpBattles.begin`), else 0 where the turn acts as the attacker as written, else 1.
- **Waiting**: as for space, the story's plots and map, the snapshot and view, the players, auto-resolve's word, the
  AI's perceptions, global values, powers, treasuries, technology levels, the black market, corruption and spawns.
- **Joined by the room**: the land battle room copies the record into `crates/land`'s own, as space's is.

## A space battle's result

`galactic.js`'s `applyResult` for a space battle (`Game::apply_space_result`, on a `SpaceResult`), with
`applyTacticalCredits`, `battleTally` and `battlepowers.js`'s `takeBattlePowers`, in the reference's order:

- **Powers and upgrades**: each player's story powers are taken back by its faction's id, trimmed in capitals
  (`take_battle_powers`), the galaxy marked as having switches; each upgrade built is kept on the planet once, by type
  and owner (`upgrades`).
- **Credits**: each player with an entry by its id in capitals holds what the battle gives, never below 0; a computer's
  budget is told its parts and change (`Told::Budget`).
- **Victory**: superweapons destroyed (`superweapon_battle`), which leaves them out of the ids alive for what follows,
  then the heroes and leaders killed (`tactical_deaths`).
- **The log's tally** (`battle_tally`, `Told::Logged`), counted before anything is taken out: the ships of the sides
  in orbit not alive, as lost by the seat's side (the seat's where it fought, else the attacker) or the others, and
  whether that side or an ally won; none without sides or a winner.
- **Ships lost**: of the fleets in orbit, not in a jump, the ships of the sides not alive are taken out, then every
  empty fleet; each dies for the story (killed by the other side, else the defender) where the result has sides and the
  fleet's owner is one of them. Won by retreat (victory types 11 and 12), the loser's fleets retreat.
- **The station**: only the defender's fought, and only the type the result names where it names one. It is lost
  where none stands or its level is 0 or less, its owner then forgotten; lowered by its Prev_Level_Base, a level at a
  time, to a level given below its own; its level kept. The story is told of a change, by the side that is not its
  holder. The orbital structures go down with it, else those that fought and are not alive, each dying for the story.
- **The planet destroyed** where the result says (`destroy_planet`, its story events not fired: `Told::Destroyed`'s
  `notify`), then the AI told the battle ended, the deaths, and the battle finished (`Fought::Finished`, the attacker 0
  where it won, else 1).
- **Waiting**: the story's global values, rewards, delayed events and battle context; the result kept (`lastResult`)
  and the land battle's part. Space's `BattleResult` gives the planet, ids alive, station and orbital structures and
  who won; the room adds the sides, how it was won, credits, powers, upgrades, superweapons and the planet destroyed.

## History

`galacticlogdata.js`'s `sampleHistory` and `updateHistory`: each faction's history, for the galactic log's chart
(`history`, by the faction's name as written).

- **Combat power** (`combatPower`): a type's company's or squadron's members' together, else its AI_Combat_Power; a
  type met again within its own members counts nothing. Each type's is kept once worked out (`combat_powers`), so
  what a loop of members gives depends on where it was first met, as in the reference.
- **A sample** (`sample_history`), once a frame: for each player, its credits and military to a single's precision,
  the planets it holds not in the background (named exactly), and its technology. A faction's military counts twice
  the power of each planet it holds not in the background, of its station (the station's owner, else the planet's),
  of its units on planets, a transport and its company once each; and its fleets' units, by type and carried
  company, and again as on a planet. A history of 100 rows or more, even, is first halved, each two rows averaged,
  the frame, planets and technology to whole numbers.
- **Brought up to date** (`update_history`): frames 0, 1 and 2, then 30 and each 30th, from the one after the last
  sampled, up to the galaxy's frame.

## Orbits

`orbitpanes.js`'s `fleetStealthed`, `orbitController` and `fleetsVisibleAt`, which the pending battle, the story's
witnesses and the client read.

- **A fleet stealthed** (`fleet_stealthed`): one with units, each dead or stealthed for the fleet's owner.
- **Who holds an orbit** among fleets given (`orbit_controller`): the holder of a station standing at a level above 0
  (its own owner, else the planet's); else the owner of the first fleet with units not stealthed, else of the first
  with units.
- **Whether a viewer sees the fleets given** (`fleets_visible_at`): where it sees the fleets' overlay at the planet;
  else not where the planet's starbase hides fleets (Planet_Starbase_Stealth) and its standing station's holder,
  named, is not the viewer's ally; else where one of them holds a unit alive of the Super category, or carrying a
  company of it.

## Base layouts

`baselayoutdata.js`'s rules: which of a land map's markers (`LayoutMarker`: type, place on the map, id) each of a
planet's owner's structures and companies stands at. A unit keeps the marker it was given (`marker_id`; -1 for none
given, as the reference saves it). Types' names compare in capitals, a marker's type normalized (runs of underscores
and spaces one space).

- **Markers grouped** (`layout_marker_groups`): special structures inside the base, sorted nearest the middle of them
  first (by V8's sort, the squares summed as the reference sums them), and outside; defenders' positions; and the
  rest that are for types of their own (Marker_For_Specific_Object_Type).
- **The layout** (`assign_base_layout`): its slots are the markers inside, for types of their own (fixed), then
  outside. Of the owner's structures: one placing another type at every marker of its own fills each free one fixed;
  each names its Tactical_Additional_Structure_Type once; then, last first, each at the first free marker of its own
  type, fixed and faint (192 of 255); each additional type, last first, at the first free marker of its own; then,
  last first, at the marker it was given, among the ordinary ones (outside first where its Base_Position is OUT_BASE,
  else inside first); then, first first, at the first free ordinary one. Companies stand at the defenders' markers
  they were given, then the first free. Where kept, each structure and company placed but not fixed keeps its marker.
- **Who may see it** (`can_view_base_layout`): its surface reachable, and the viewer its owner or seeing its ground
  forces.
- **Companies in orbit** (`layout_orbit_companies`) are those the owner's fleets there, not in a jump, are or carry.
- **Embarking** (`embark_layout_company`): a company of the owner's on its planet, with a transport, goes up on its
  first Company_Transport_Unit, keeping its marker, into the owner's first fleet there not in a jump, or a new one.
- **Landing** (`land_layout_company`): onto a defenders' marker of the owner's planet, from its fleet that may land
  there, a company the planet allows, with room in the garrison (Max_Ground_Forces_On_Planet, 10 by default); the
  company at the marker, where there is one, goes up on its transport (it must have one); fleets left empty go.

## The turn

`galactic.js`'s rules the turn runs. So far its tidying of fleets: fleets in orbit, not in a jump, of one owner as
written in one slot (0 where none) at a planet merge into the first such, its units after the first's
(`merge_fleets`); empty fleets in orbit go (`sweep_empty_fleets`). Their views are the client's.

The game the turn runs on (`Game`, `galactic.js`'s `GalacticGame` as its rules read it): the galaxy, its battles
(`Battles`), the battle waiting for players (the vote in `Pending`, or the prompt shown and the one deferred for the
story), the battle under way, the pause and the story's holds on it, victory and whether the campaign is over, the
faction the turn acts as (`me`), the deal of units' names, and the setup: the seats, whether the campaign is for one
player, whether it is a game of several humans (`net`), the lobby's auto-resolve option and the player's own.

- **Who is human** (`is_human`): a faction of the galaxy's humans, else its active faction. **Playable**
  (`playable`) as Battles waiting says, above.
- **Busy** (`busy`): a battle under way, a vote, a prompt shown or one deferred. **Held** (`held`): the story's
  pauses and dialogs waited on.
- **Acting as a faction** (`as_faction`): the turn acts as it, named alike but for case or not, then as before.
- **The path a battle waiting takes** (`battle_path`): the vote in a game of several humans; else the setup's
  (`lone_human`), the open question below.
- **A fleet moved** (`move_fleet`, `moveFleet`): not while busy; its units' abilities waiting for its arrival
  (`pending_ability`) and its raid (`raid`) are dropped, and it is ordered on by a human's route where it is the
  acting faction's. A fleet also keeps the planet it lands on as it arrives (`land_on`).

A battle waiting for its players, begun and settled as the game runs it (`galacticpending.js`'s `begin`, `show`,
`click`, `resolve`, `fight`, `tick`, `netBegin`, `answer`, `left`, and `galactic.js`'s `startBattle`). What the turn
asks of the story, the AI and the client goes through `TurnHooks`; what it tells comes back in order as `Told`.

- **Begun** (`begin`, and `engage`, which finds the companies sent first): not while busy. Where votes are taken it
  goes to a vote (Battles waiting, above). Else it is deferred while the story says (controls locked, a movie); fought
  where Strategic_Queue_Tactical_Battles is no; auto-resolved where the player's option says, the campaign's
  auto-resolve is 0, or it settles by itself; auto-resolved silently where an overrun at a planet the story has not
  barred; else put to the player, the galaxy paused, offering only fighting where it may only be fought then.
- **The player's answer** (`choose`, `click`): fighting lets the galaxy go and fights; auto-resolving, where offered,
  keeps the pause until presented.
- **A step** (`tick`): a battle deferred begins once the story no longer defers it; the vote counts the step unless
  the story holds the galaxy. A vote's decision is fought or auto-resolved, the galaxy held as it is.
- **Auto-resolved** (`resolve`): every player's bounty cleared, then fought out (`resolve_for`) and presented, what
  fighting told told first; fought by the players where it could not be. On one machine the galaxy is paused while
  it is, unless the prompt held it already; votes never pause it.
- **Fought by its players** (`fight`, `startBattle`): the planet's last conflict of its kind, and the defender's and
  attacker's, stamped with the time; the AI told of the conflict; the battle under way, for a battle room.
- **The battles changed** (`galacticBattleChanged`): what fighting tells as changed merges the fleets, after the AI
  is told.

Landing companies as the game does it (`galactic.js`'s `land`, `computerRaid`, `raidLanding`, and `applyResult` for a
planet nobody defends). What it tells goes through `Told`, as fighting's does (`Fought`), and the AI's plans to be
worked out again as `Told::Invalidated`.

- **Landed by the turn's faction** (`land`): not while busy, nor a fleet not the acting faction's, nor one that may not
  land (`can_land`); of the companies chosen (all where none), those the planet allows, else nothing. On another's
  planet the story may bounce them (`invasion_bounced`). Nobody defending it (no garrison or ground structures), it
  is taken at once: the base cleaned up, the result applied with every company landing and living, victory told where
  it changed hands and the story of the capture, the AI's conflict ended, the battle finished for the attacker, the
  fleets merged and the AI told. Defended, a land battle begins for its player where the planet's type names a
  Land_Tactical_Map, else none. On the fleet's own planet they join the garrison (`land_friendly`).
- **The computer's raid** (`computer_raid`): not once the campaign is over nor where the fleet may not land as a raid.
  On its own planet the units join the garrison; on one nobody defends it is taken at once (base cleaned up, result
  applied, the AI told, then the story of the capture, the fleets merged; victory is not told); a human's planet waits
  for its player, unless busy; any other's is fought out (`invade`).
- **A raid arriving** (`raid_landing`): the first fleet in orbit there, not in a jump, holding any of its units (by
  their ids) lands them, a human's as its faction, the computer's as its raid; where none landed, they raid no longer,
  wherever they are.

The galaxy's step (`galactic.js`'s `simulate`, with the arrival it hands `stepFleets`), each row in the reference's
order; what it tells comes back as `Told`, the AI's step (`ai_update`) and the story's activating a slot
(`activate_slot`) asked through `TurnHooks`.

- **The step** (`simulate`): ids given (`stamp_ids`), units named; income, its payments told; corruption; politics,
  each capture told to the story or, where none runs, to victory, then the AI, and the fleets merged; detection; the
  AI; production, not interrupting a station at the planet of the battle under way or waiting, and where anything was
  built the fleets merged and the planets looked at; empty fleets swept; the fleets in a jump as the step began flown
  one at a time, by id, each arrival handled before the next flies; the battles stepped; the turn's faction's fog,
  and every human's in a game of several; victory, its heroes come back and its winner ending the campaign; ids given
  again.
- **An arrival** (`arrival`): a fleet sent to raid here that is a raiding force raids, its units raiding; the story
  told it entered; not raiding and blocked, the fleets bound here of its owner or the planet's are pulled in and told.
  The fleets merge; the fleet it is now part of (its owner's, in its slot) is looked at for battles (`checkConflict`)
  and fires its units' abilities waiting for this planet (`fireArrival`): each waits no longer, and, unless the turn
  is busy, the campaign over, the fleet not a human's or blocked, the story activates its slot, the fleets merging
  where it did. Sent to land here, it lands as its owner where the turn is not busy, the planet is its ally's, the
  fleet as it arrived is not blocked (hidden, or with no enemy there) and the fleet it joined has units. A raid then
  lands.

The room's step (`galactic.js`'s `netStep`, `step`): nothing once the campaign is over, nor while paused in a game of
several humans, whose pump steps nothing then. The story steps (`story_step`: `updateStoryNet`, then
`storyMoviesDone`), given no game time where the galaxy was paused, busy or held, and a frame of its own time unless
held and not paused; the galaxy steps (`simulate`) unless paused, busy, held or over, before or after the story's step;
the battle waiting steps (`tick`); every fleet and unit is given an id; and an outcome auto-resolved is presented. A
story's linked battle (`startNetLinked`) waits on the story, and the battle rooms' step (`mpBattles.tick`) on them.

## Orders

A player's orders as the room runs them (`galactic.js`'s `execute`, `galacticnet.js`'s `runCommand`): an `Order` for
each of `runCommand`'s cases ported so far, naming fleets (`FleetRef`) and units (`RecordRef`) by the id the room
stamped or by place, as the reference's `fleetRef` and `recordRef` do; planets, slots and places in lists as whole
numbers, none where not given. How an order travels is the protocol's; one that does not read as an order
(`validCommand`) never becomes one. What an order tells comes back through `Told` (a fleet entering orbit, a seat's
side beginning a jump, a unit sold), and what it came to as an `Answer` (nothing, refused with the reference's text,
done, or a type queued or cancelled), for the sender's client.

- **Run for a seat** (`execute`): nothing for a seat with no faction; else as the seat's faction (`as_faction`), and
  the fleets merge after every order, as `syncFleetViews` merges them.
- **Found** (`fleetOf`, `fromRecordRef`, `records`): a fleet by id or place; a unit by id (the fleets first, then each
  planet's garrison, ground and orbital structures) or by its place. An order naming a fleet or unit that is gone
  (`lostFleet`, `lostRecords`) is dropped where the reference drops it. A unit is held by a faction (`ownsRecord`)
  where it is alive and its fleet's owner, or on a planet its own owner else the planet's, is the faction in any case.
- **Move**: the sender's fleet, to a planet, along the path sent (a planet that is none refuses the path); where it
  moved, it raids there where asked, a hero of it waits to use its ability there, and the story is told the seat's
  side began a jump (`start_hyperspace`).
- **Transfer**: between the sender's fleets in orbit, into the fleet named or the slot (`transfer_fleet_units`); the
  battles changed where it did.
- **Embark**: companies sent up into the sender's fleet (`embark_ground`), not while busy; fresh, into a new fleet sent
  on along the path given, landing there where asked (`land_on`). A new fleet tells the story it entered orbit.
- **Land**: the sender's fleet's companies landed (`land`), raiding only where the fleet is a raiding force.
- **Drop** (`dropOverviewUnits`): units dragged in the overview, not while busy, over or with the story's controls
  locked, both sides at the planet named. Ground to a fleet embarks; fleet to fleet transfers, a superweapon in space
  refused into the pathfinder's cell, a lone unit dropped there leading its fleet (`mark_pathfinder`), else the units
  moved leading no more; a fleet to the ground lands, on the sender's own planet as friends (`land_friendly`), else as
  `land` does. The battles changed where it did.
- **Build, cancel**: a type by name queued (`queue_unit`), or refused with its text; an item taken from a queue where
  its type's name is the one sent, as written (`cancel_production`).
- **Slot**: a hero the sender holds activates its ability slot at a planet, through the story (`activate_slot`).
- **Marker, base layout**: a unit the sender holds at its own planet given a marker; a company of the garrison sent up
  (`embark_layout_company`); a company of a fleet landed onto a marker (`land_layout_company`), the story told it
  landed.
- **Sell** (`sellRecord`): sold where it fetched a price, the story told, the battles changed.
- **Battle**: a seat's answer to the vote (`answer`). **Left**: nothing here; the takeover is the room's.
- **Pop caps**: set (`set_pop_caps`), in a game of several humans only by the host's seat (`Game::host`).
- **Panel** (`panel`): a pick from a hero's ability panel, where the hero is alive and the sender's and its panel was
  offered it (`Game::offer_panel`, `offerPanel`, kept in `Game::panels` by the hero's id) of the kind at the planet,
  for the sender: corruption by its slot (`execute_corruption`, missions only outside a game of humans); a type
  sliced by name, in any case, at the cost and chance rolled (`execute_slice`, done where it unlocked); a hack
  (`execute_hack`, the story told corruption's removal, then the planet destroyed as `planet_destroyed` follows one);
  a structure offered, by its id, at the price rolled (`sabotage_structure`, the story's signal, the AI's plans
  again); an item by name (the story's signal first, then `complete_purchase`). The offer closes where done, or for a
  slice the sender could pay; what was done merges the fleets and is told (`Told::Picked`).
- **The story's orders**: a planet selected or zoomed (`STORY_SELECT_PLANET`, `STORY_ZOOM_INTO_PLANET`,
  `STORY_ZOOM_OUT_PLANET`, given the seat), where there is one at the place read as `p | 0`; a button clicked
  (`script_click`); a choice of heroes answered (`neutralize_answer`); a dialog read (`dialog_done`). Each goes to
  the story through `TurnHooks`.
- **Dialogs** (`holdForDialog`, `dialogDone`): in a game of humans, a story dialog with an id holds the galaxy
  (`Game::held`) until each human seat of its audience still playing has read it; then the story closes it
  (`close_story_dialog`).
- **A player leaving** (`takeOver`, the room's, before the seat's order to leave): the seat is gone and has read its
  dialogs; where another human plays its side, the battle rooms are told; else the side is no longer human, its
  faction's Basic_AI plays it, and the battle rooms and the AI are told (`Told::Left`). A seat already gone sends
  nothing more.
- **Left for later**: saving (`save`) and a battle room's result (`result`).

## Campaign data

`xml`'s `CampaignData` is `galaxy.js`'s `loadCampaignData`: the campaigns of the files CampaignFiles.xml lists, the
trade routes of those TradeRouteFiles.xml lists, and TradeRouteLines.xml, read apart from the object database
(`readNamed`). Each element with a `Name`, inside each top-level element, is an object by its name in capitals, a later
one taking an earlier's place; a child holding elements is a block of its tag, any other a value, trimmed. There are no
variants, and a value list wrapped in its own tag is a block alone, unlike the database's reading. A route's type is
its place among the trade routes.

## Claude's calls, for the owner to change

- The order of the slices (above).
- A unit is named by where it is (`UnitPlace`), not held: a fleet found for a unit is the fleet it is in.
- A battle waiting holds its companies as the reference holds the records, by a mark each unit takes as it is held
  (`Held`), found again wherever fleets merged, swept or moved it. A unit gone from the galaxy is not found; the
  reference still counts such a record, which only a living company sold, despawned or wiped while a landing waits
  would be.
- `ridesFlagship` (`campaignbattle.js`'s) is ported in galaxy for the battle's record, as galaxy does not depend on
  space; space has its own (`campaign_fleet`). The two could meet in `tactical`.
- A battle's tally for the log is counted for the room's own faction (`me`); the reference counts it for its one
  local player, and each seat's waits on the room serving each its own.
- A result's station type that fought, and its station level, are given or not: the reference tells `null` from
  left out there, which a battle room does not send.
- What the reference keeps for the page is the galaxy's: its relations set by stories, whether abilities were switched,
  and its types' effects. The reference also caches each relation worked out until a story sets one; working each out
  again gives the same answer.
- An owner the reference holds as `null` or `undefined` is none either way: the reference tells them apart only where a
  record lacks an owner a caller gives as `null`, which its galaxies do not.
- The calls the reference makes as credits change and cycles end (`victoryCreditChange`, `storyCreditChange`,
  `budgetCreditChange`, `victoryCycle`) are the turn's to make, with victory and the story: `adjust_credits` gives the
  credits after and `step_income` the payments.
- Politics' listeners (`onControllerChange`, the captured callback) are the turn's: `change_controller` gives the
  owner before, whether it changed and the bonus paid, and `step_politics` the captures.
- The deal of units' names is the room's, handed to `name_galactic_units`, as one deal runs through a conquest and its
  battles.
- The story's hook on fleets entering orbit (`onOrbit`) is the caller's: `place_starting_force` gives the entries.
- An item paid up front keeps no count of what is paid (`paid` not a number), as the reference's has none.
- A structure a station built later in the same step clears is no longer held: its record is none, where the
  reference keeps the dead unit.
- Production's listener (`onProductionEvent`, begin and cancel) is the client's; `step_production` gives what it
  built, what was interrupted and the fleets that entered orbit; the AI's hooks are `ProductionAi`.
- A planet's space level is 0 before a station stands, where the reference's is unset; they part only for a type of
  Tech_Level below 0 built there.
- The galaxy's hooks for fleets (`onBounce`, `onDepart`, `storyEntry`) are the caller's: `order_move` says whether a
  fleet moved, bounced or was denied its bribes, `step_fleets` which arrived and bounced, and the story's entry rule is
  handed in (`MoveHooks`).
- A fleet's view of the fog is the galaxy's `visibility`, as the reference holds one viewer's; `step_visibility`
  fills it.
- The fog's neighbours are worked out at each step, where the reference keeps them for the galaxy: planets and routes
  do not move, so the answer is the same.
- `visible_transit` tests stealth as the reference's `every` does, handing each unit its place as owner: the first by
  its type, the rest as for an owner no player is. Kept, as the reference does it.
- A viewer is a name, never none; the reference's never is either.
- The listeners for fleets entering orbit and companies landing (`onOrbit`, `onLanded`) are the turn's:
  `embark_ground`, `raise_ground`, `land_friendly` and `apply_invasion_result` give what entered and landed, in order.
- A unit chosen from a garrison or fleet is named by its place there, as the reference names it by the record.
- A siphon cleared has no owner, where the reference's is -1; no faction is either.
- Dragging units in the overview and the raid slot's label are the client's; the drop it sends is the galaxy's
  (`dropOverviewUnits`, Orders above), the pathfinder's cell always shown (`pathfinderCell`).
- The battles' calls into the game (`isHuman`, `pendingBattle.begin`, and fighting at once, which auto-resolves) are
  the turn's (`BattleTurn`); the battle waiting for a player is saved by the turn, which hands it to `restore`.
- The turn tells what a hero's return does (`fleetView`, the battles' arrivals, its sound and the tutorial's flash,
  the AI's stores, the story's cache, victory's `heroSpawned`): `step_hero_respawns` gives what came back.
- The panel's offers are kept by the game (`Game::panels`), keyed by the hero's id, and a structure offered for
  sabotage by its id; the reference keys them by record. A hero or structure with no id can't be offered or picked:
  the room names units by the ids it stamps.
- A pick's actor is the hero's unit, as the story's object for it would be; the reference asks the story first.
- The story hears sabotage's signal once the structure is gone, where the reference signals just before; a hack's
  `decrease_corruption` once the hack is done, where the reference tells it before the units in orbit die.
- Corruption's missions are refused only in a game of humans; the setup's switch (`noCorruptionMission`) waits for the
  lobby's options.
- A force is placed for no faction where the reference's owner is none, as for a hero killed with none.
- The slicer's sounds and messages, the slice dialog, the story's `despawn` and `signalTech` are the turn's:
  `activate_slicer` and `execute_slice` say what happened (`SliceActivation`, `SliceOutcome`).
- A hero acting is its unit's record, as the reference's story object holds one: a company it carries is read for
  sabotage's vigilance; the slicer's vigilance reads the unit's own type, as the reference reads the object's.
- Sabotage's messages, particle effects, sounds, menu and the story's signals and caches are the turn's:
  `activate_sabotage` says what it did (`Sabotaged`).
- Corruption's speeches, holograms, sounds, messages, dialog, the story's signals and despawns, and the tactical
  mission's launch are the turn's: corrupting says what it did (`Corrupted`, `CorruptionMission`), and the step what
  changed and revolted (`CorruptionChanged`, `Revolt`).
- Hacking's and spying's sounds, dialog and the story's signals and despawns are the turn's: `activate_hack` and
  `execute_hack` say what they did (`Hacked`), `activate_spy` whether the spy landed and left (`Spied`). Destroying a
  planet's story events, the battle, the battles, the AI and the client are the turn's, which tells the story first;
  the reference's `corruptionOwner` of -1 is only saved, and is not kept.
- Victory's notices, the story's STORY_VICTORY signal (11 to 22) and the campaign's end are the turn's: the winner
  says which, `update` returns the winner once the campaign ends, and a percentage short of its target, tested while
  announcing for the game's own faction, is left in `percentage_notice`. The running AI's factions are given as
  `ai_controllers`; a battle's result comes as a `BattleOutcome`, which the battle rooms fill.
- A condition with no tag of its own reads its value from `Human_Victory_undefined` (or the AI's), as the reference
  does; no campaign has one.
- The black market's items are read from `BlackMarketItems.xml` by whoever loads the game's files and passed in; the
  reference keeps them once loaded. Its dialog, the story's despawn and the panel's offer are the turn's:
  `activate_black_market` says what it did (`MarketActivation`).
- Neutralizing a hero is the story's, given to `ground_activated` as a call; the story's events for a planet
  destroyed (`destroyPlanetStory`) are the story's, which the turn tells before destroying it.
- Activating a slot (`activateSlot`) goes through the story host's object for the unit, and is the story's; the
  slot's label is the client's text.
- The trade routes' types are read once, with the database, as the room reads its data; the reference reads them
  once for the page.
- The story's despawns as detection finds heroes are the turn's: `step_detection` gives the units in order. A
  detector killed while it looks keeps no marks, which nothing reads again.
- The story's despawns and stations lost to its wipes are the turn's to tell: `obliterate` and
  `planet_faction_change` give them in order (`Wiped`), and the handover for politics' listener.
- The pause is the turn's (`Pause`), as the reference's is the game's; the music, the interface's pause and the pause
  shell are the client's, told by what `pause` and `user_pause` return.
- A battle waiting in a game of humans is the turn's to begin, show and settle: `net_begin`, `tick`, `answer` and
  `left` give the `Decision`, which the turn fights or auto-resolves; the vote's dialog, sounds and music, and
  `begin`'s path for one machine (the prompt, deferring for the story's movies), are the client's and the turn's.
- The history is the galaxy's (`history`, `history_frame`), as the reference keeps it in the galaxy's log; the log's
  messages, rows, legend, chart and tech tree are the client's, and its summary screen with them. Types' combat
  powers are kept by the galaxy, where the reference keeps them for the page.
- What fighting tells the story, the AI and victory comes back in order (`Fought`): the AI's conflict, the story's
  scores, stations, deaths, captures and the battle's end, victory's condition 3 for a superweapon destroyed, and the
  AI's plans and the client to refresh. The story's `deaths` batch and `battleContext` are the story's, around them.
  The AI's `block` answer to a test is the AI's, from `SpaceTest`.
- Grouping the fleets in orbit into the panes a viewer sees (`orbitPanes`) is the client's, on what the room sends.
- Drawing the base layout, dragging on it and swapping its markers (`swapLayoutMarkers`, `layoutMarkerPoint`) are
  the client's; a swap reaches the room as the order setting a unit's marker. A landing's listener (`onLanded`) is
  the turn's: `land_layout_company` gives the company's place in the garrison.
- Categories' bits are read with the database, where the reference reads them as the AI's plans load
  (`nativeAutoContrast`); a value `BigInt` refuses would stop the reference's load, and the database passes it over.
  The contrast table is the AI's to build, a category given twice in a list keeping its first place and last weight,
  as the reference's `Map` does; auto-resolve's caches are not kept, as working a weight out again gives the same.
- The AI's plans, which the reference refreshes when a unit changes owner (`game.ai.invalidate`), come with the AI.
- The game the turn runs on (`Game`) holds the rules' state of the reference's `GalacticGame` and none of its views.
- An outcome auto-resolved on one machine is presented as the step that resolved it ends (`presented`): until then the
  game is busy with it (`presenting`, the reference's `resolution`) and the galaxy paused, as the reference's are
  until its player has seen it.
- The faction the turn acts as (`me`) starts as the galaxy's active faction, as the reference's single player's does;
  in a game of several humans the reference's is each machine's own, and the room's is the setup's to give.
- A battle put to a player is always prompted: the reference fights at once where it has no interface to ask with.
- The step gives every fleet and unit an id (`stamp_ids`) at its start as well as its end, where the reference's
  network game gives them at its end: the step finds the fleets it flies and a raid's units by id. An object a
  command made between steps takes its id before those the step makes, where the reference numbers them together.
- A fleet gone from the galaxy while the fleets fly (an empty one in a jump that a landing swept) is flown no more,
  where the reference flies it on, unseen.
- Politics finds the fleets in orbit again after a capture merges them, where the reference counts a fleet merged then
  both in the fleet it joined and as it was, for the planets after.
- The AI's hooks into production (`productionHooks`) wait for the AI: the step builds as for no AI.
- A lone human's bounties are a single player's whichever path its battles take (`Setup::net`, several humans), where
  the reference's are a network game's in any network game.
- A landing on a planet nobody defends is applied at once, as the reference's network game does it; on one machine
  the reference reloads its page with the result.
- A fleet with no owner never lands or raids: the reference's would land for an owner of none, which no galaxy holds.
- A raid's units are found by their ids (`id`), as the reference finds them by record; the room stamps every unit.
- The room steps a game of one human as `netStep` does, paused or not, where the reference's one machine runs its
  frame (`frame`), which also steps the galaxy while a battle waits unpaused; a game of several humans is not stepped
  while paused, as its pump steps nothing then.
- An order is typed (`Order`), as `runCommand` reads it, with the wire left to the protocol. A slot, path planet or
  place given as null on the wire is the protocol's to read; an order's absent value is none, where the reference
  tells some apart from null (a null embark slot is refused, a missing one is any).
- A move's slot below 0 is none, where the reference keeps it as the fleet's slot to arrive in; its client never
  sends one.
- The orders the room runs are each seat's (`execute`); the reference's one-machine path (`order`) is not ported.
- What the client does with an answer (`commandResult`'s sounds and refreshes) is the client's.
- How a lone human's battles wait (`Setup::lone_human`) is the room's to give, until the owner decides it ([[Hand-off]],
  Open questions); a game of several humans always votes, as the reference's network game does.

## What waits on others

- **Battles:** a battle fought is a room
  of its own ([[Architecture]], Rooms), so `startBattle`, `battleSetup` and `applyResult` wait on the battle rooms,
  and linked missions (`linktactical.js`, `linkedmission.js`, `tacticalcampaign.js`) with them.
- **The AI:** `galacticai.js`, `airoute.js` and `galacticforces.js`'s `GalacticForces` are `ai`'s rows; the galaxy steps it once ported.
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

Forty-two faults put in on purpose, each caught by the comparison, thirty-eight of forty-one by seed 1's quick run: `1`
not yes; a need not seen; a mask's bits; a stealth company not stealthed; a later ability's setting taking an earlier's
place; tags in their case; styles with a space; durations of 0 lasting, or none; a spy that sees nothing kept; a range
of 1; members followed nine deep, or only companies', or one left out; a type kept only after its members (the port
fails outright); members' spies dropped; no members read as all stealthed; a company uncovered; cloaks followed two
deep; no members read as all cloaked; a carried company not read; an empty owner taken; switches read though none was
set; a set stealth read only when true; names not trimmed, or a faction told from itself in its case, or none named read
as named; stories' relations skipped; the second faction's neutrality skipped; Allies before Enemies; no relation read
as neutral; a fleet with no units hidden; units' own owners for a fleet's; a hidden fleet meeting; the station's owner
skipped; stations of level 0; the station's relation read the other way; the fleet itself met; fleets in jumps met;
fleets met only where all live; hidden fleets met; a fleet's relation read the other way. The three the quick run missed
(an empty owner, a faction told from itself in its case, units' own owners) the full run caught.

`galaxy-economy` at seeds 1 to 3, 10,000 random cases each, through the reference's own `planetabilities.js` and
`galacticeconomy.js`, on databases read by its `loadGameData` and campaign files by `galaxy.js`'s `loadCampaignData`
(made to read each case's files afresh): planet types with values, alignments, mining, black markets and price-cut and
upgrade abilities; structures with income bonuses and gambling arenas written every way; upgrades in lines and loops;
factions neutral, aligned, benefiting from corruption and bringing upgrades; constants of every kind and none, curves
short, odd and not numbers; trade routes in two files, named twice and nested; campaigns of every kind of value and
block, and unnamed; galaxies of planets owned, held politically, corrupted of every kind, destroyed, halted, siphoned,
gambling, pirated and in the background, with structures, garrisons, stations and fleets in orbit and jumps, owners
named in any case, with spaces, as numbers, empty and none; then up to 14 steps of price cuts, upgrades in battle and
free, incomes and their parts, net and player incomes, breakdowns, caps, credits changed by any amount, gambling,
cycles stepped and tenths of a second stepped ten times; and the campaign data, each planet's siphon, gambling,
multiplier and piracy, each player's credits, the cycle, the time and the random stream after. 1,641,928 checks, no
difference.

Seventy-four faults put in on purpose: sixty-seven caught by the comparison, sixty by seed 1's quick run, one more by
the crate's tests (a ninth kind of corruption given a share), after the cases were widened for nine first missed (the
numbers the constants and routes were written with, numeric owners, trimmed owners, tenths of a second, empty
campaign names, a second routes file). Six cannot change a result: trimming a corruption upgrade's name, which a list
never holds with spaces; a draw equal to the chance to win; a curve's span of 0, which its earlier pairs rule out;
checking a planet has an owner before its corruption pays, where an unowned planet earns nothing; checking a siphon
still holds after it is worked out, where one ended took nothing; and passing over an empty file, which holds nothing.

`galaxy-politics` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticpolitics.js`, on
databases read by its `loadGameData` and trade routes by `galaxy.js`'s `loadCampaignData`: planet types leaning to
factions named every way, unreachable, keeping influence or not, aligned with the Force, paying for capture, with
most control for factions written every way; heroes, saboteurs, builders and protectors with abilities written every
way, companies naming members; factions playable, neutral and aligned; constants of every kind and none; galaxies of
planets held by structures (up to seven), companies, stations, production, fleets and leanings, with politics run and
not, effects, political holders and structures left from battles; then up to 16 steps of claims, goals, groups,
effects added, planets given to factions with and without a reward, most control read, time passing and politics
stepped by any time, 0, below 0 and not a number; and each planet's owner, control, goal, rate, protection, last look,
effects, holder and structures, and each player's credits and rewards after. 1,917,536 checks, no difference.

Seventy-eight faults put in on purpose: seventy-one caught by the comparison, sixty-seven by seed 1's quick run, after
the cases were widened for two first missed (a sixth structure, a political holder set). Seven cannot change a result:
a Force_Strength of 0 read as some, which moves nothing; the leaning held to 0 to 5 before it is asked whether above
0; trimming the faction a planet leans to, which the database trims; naming an automatic effect by its type where its
ability is named empty, which groups never read; passing over a route that gains nothing; the least change time,
which moves control past any goal in a tenth of a second either way; and leaving out fleets with no units, which
hold nothing.

`galaxy-start` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galaxy.js` (its
`loadCampaignData` made to read each case afresh, and its own `onOrbit` listened to), `galacticproduction.js`'s
`setTechLevel` and `unitnames.js`'s names: databases of planets placed every way, in the background and selectable or
not, scaled, out of reach; forces of every kind, with two kinds named, in any case, placing others and themselves, of
companies on transports, in orbit, stealthed; types locked by technology; factions neutral, allied and benefiting from
corruption; constants of every kind and none; campaigns of locations named twice, in any case and missing, overrides,
routes, credits, technology, AI, homes, special production and starting forces written every way; then up to ten
steps of forces placed with the fleets entering orbit, garrisons filled, units killed, first fleets moved, ids
stamped over kept ones, units named, technology set and humans asked after; and the galaxy at the start and the end,
whole. 711,842 checks, each a whole part of the galaxy, no difference.

Sixty-eight faults put in on purpose: sixty-one caught by the comparison (some by the port failing outright where
its galaxy lost a fleet or loops without end), fifty-four by seed 1's quick run, after the cases were widened for
three first missed (two kinds named, dead units, full garrisons); one more by the crate's tests (a first unit with no
group). Six cannot change a result: a ground structure's own check that the surface can be reached, which placing has
made; a slot above 2, which no fleet holds; trimming behaviours and planet names, which lists and values already are;
reading a missing value as `undefined`, unless a type or planet is so named; and corrupting a planet already of the
fourth kind.

`galaxy-production` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticproduction.js` (its
candidates read afresh for each case's database) and `invasion.js`: planets restricting companies and categories,
with slots, most stations, members and production abilities; types of every kind with every requirement, limit, lock,
category, transport and stealth; factions with population, allies and corruption's multipliers; constants of every
kind and none; galaxies of planets owned, corrupted, destroyed, with stations, structures (up to seven), garrisons,
special production and queues (up to five) of items paid up front, as they go and by the AI, fleets in orbit and
jumps, players with technology, locks, disabled types and counts, and humans; then up to 12 steps of what may be built
and why not, by the AI with and without a snapshot and room, prices and times, populations and counts, available
types, units queued (often ones offered), AI items queued with multipliers, items cancelled, structures razed and
stations lost, and production stepped with and without an AI paying within a budget, inside battles and not; and the
galaxy after. 427,338 checks, each a whole answer or part of the galaxy, no difference.

Seventy-nine faults put in on purpose: seventy-five caught by the comparison, fifty-two by seed 1's quick run, after
the cases were widened for nine first missed (two transports, members of planets two deep, stealthed fleets, full
orbits and queues, tenths of a second, a fifth ground level); four cannot change a result: an advance's own strategic
flag, which a structure's kind already gives; a snapshot taken just before reading as the galaxy; truncating credits
against a whole price; and passing over a ground base among the types offered, which production refuses anyway.

`galaxy-fleets` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticbribe.js`,
`humanroute.js`, `fleetretreat.js` and `fleets.js` (routes by `galaxy.js`'s `loadCampaignData`, relations cleared for
each case as a galaxy's start clears them): units that jump or not at speeds written every way, squadrons of members,
bribe costs, piracy and stealth; factions that bribe, are easily bribed, allied, enemies, neutral and fast; galaxies
of planets placed apart and at one place, linked by jumps and trade routes, corrupted, restricted, with stations,
politics, ground bases, fog and humans; fleets slowed, of dead units and companies carried; players with credits, AI
and bribe multipliers; then up to 14 steps of controllers, bribes, quotes and passing, hostility, reach and retreats,
speeds, paths, slots, orders by human routes, by none, given and free, retreats, fleets pulled in and fleets stepped
any number of steps; and every fleet's place, jump, path, slots and orders, credits and piracy after. 315,227 checks,
no difference. The AI's moves are left out, with the AI.

Sixty-two faults put in on purpose: fifty-nine caught by the comparison, forty-two by seed 1's quick run, after the
cases were widened for five first missed (enemies to block fleets, names with spaces, planets at one place); three
cannot change a result: a trade route's speed of 0 read as 1, which the fastest route's at least 1 already is; fleets
in jumps left out of a planet's slots, which planet -1 already leaves out; and a jump's steps left below 0, which
only a jump loaded without its steps could have.

`galaxy-fog` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticfog.js` (routes by
`galaxy.js`'s `loadCampaignData`, switches cleared and the roster set for each case): planet types with stealthy
ground bases and starbases, reveal ranges and spies; units stealthed, spying, heroes named and generic, squadrons;
factions that gain from corruption, allied, neutral, with base levels shown; constants of range, delay and bribery
reveal written every way; galaxies of planets on a grid and off it, owned, held politically and targeted, corrupted,
with stations, structures to past five, garrisons, the background, stories' reveals and grants of sight expiring;
fleets in orbit and in hyperspace; humans, a viewer's fog held or not and each human's; then up to 12 steps of fog
stepped by fractions and whole frames, other humans' fog, units, owners, incomes, sight levels named in text and fleets
in transit asked about, switches set, and planets and fleets changed between. 146,438 checks, no difference.

Ninety-seven faults put in on purpose: ninety-one caught by the comparison, seventy-eight by seed 1's quick run, after
the cases were widened for nine first missed (planets a range apart, spying planets, six structures, masks of the most
powerful ship and of the income breakdown alone, frames summing near a whole one, delays of fractions of a frame,
grants expiring at the galaxy's time, heroes asked about for another side); three more, stealth read for the owner
whose cloak a story switched in orbit and by place in hyperspace, and a fleet at exactly the reveal range, are caught
by the crate's tests; three cannot change a result: neighbours and spies reaching planets in the background, which are
found anyway, and a fleet's watch past the delay without the sum past it, which it then always is.

`galaxy-invasion` at seeds 1 to 3, 10,000 random cases each, through the reference's own `invasion.js`,
`galacticbounty.js`, `raid.js`, `fleetmanagement.js` and `galacticcorruption.js`'s `ownerChanged` (relations and
switches cleared for each case; its orbit and landing listeners heard): companies whose kind, transports and members
are written every way, members with ships and heroes, ships cloaked; planets restricting companies by type and
category, closed to invasion and unreachable, worth a capture bonus, NalHutta among them; factions that gain from
corruption, playable, allied, enemies and neutral; raids' and pathfinders' constants written every way; galaxies of
planets held, corrupted, at work on corruption, siphoned, with stations, garrisons, structures and battles' structures;
fleets in orbit and in jumps of transports, companies and ships, dead, raiding, named and leading; humans and AI
pathfinders; then up to 10 steps of types asked, companies embarked, raised, landed and sent to invade, land battles'
results won and lost with forces living and dying, raids, bounties, owners changed, corruption started and removed,
pathfinders chosen and marked, planets reached, orbital fleets found and units moved between fleets; with what
entered orbit and landed, and the galaxy after each. 386,893 checks, no difference.

A hundred and four faults put in on purpose: ninety-four caught by the comparison, eighty-four by seed 1's quick run,
after the cases were widened for one first missed (playable factions, for the capture bonus); three more, a fleet
wholly cloaked in orbit, the garrison's room where no constant sets it, and the free order that sends a defender's
survivors from an unowned planet, are caught by the crate's tests; seven cannot change a result: three for fleets in
jumps, which are at no planet; an empty fleet, which the galaxy never keeps; an order to the planet a fleet is at,
which does nothing; the dead mark on units the planet drops; and moving a fleet's units into itself, which keeps
their order. The catches before the last widening were on the cases as they then were.

`galaxy-battles` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticbattles.js`
(`GalacticBattles` on a stand-in game whose fight at once is the defender's retreat and whose battles waiting for a
player begin or not as each case says; relations and switches cleared for each case): factions enemies and allies of
each other in any case, cloaked ships, transports and companies; galaxies of planets with stations of levels 0 to 2
and not a number, fleets in orbit and in jumps, raiding or not, alive or dead; humans; then up to 10 steps of fleets
arriving, the battles stepped paused, under way, busy or not with battles that may wait or not, battles engaged by
ids and by records, records found by ids written every way, retreats, hostility asked and states saved and taken up;
with the battles begun and fought, and the planets to look at, arrivals, the battle waiting and the fleets after each.
451,328 checks, no difference.

Fifty-four faults put in on purpose: forty-three caught by the comparison, forty-one by seed 1's quick run; three
more, ids not whole, a battle engaged with both records and ids, and a pair found from its other side, are caught by
the crate's tests; eight cannot change a result: three for fleets in jumps, which are at no planet; two for a faction
fighting itself, which is never its own enemy; a station's level not a number, never above 0; and two for hidden
fleets, which meet no enemy anyway.

`galaxy-respawn` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticherorespawn.js`
(its orbit listener heard, and a stand-in game's battles and victory told what came back) and `panelside.js`:
heroes named and not, leading companies and squadrons, tied to structures written in any case or to none there is,
of every force kind; respawn times and ability respawn times written every way; galaxies of planets held, held
politically, in the background and closed, by factions holding none, with structures heroes are tied to, companies
led by heroes, and heroes already due; then up to 12 steps of kills scheduled with times given or not, by abilities,
killers and final blows, time passing by whole and part frames, heroes forced back, abilities' respawn times drawn
and panels chosen; with what came back and the galaxy after each. 500,370 checks, no difference.

Forty-one faults put in on purpose: thirty-eight caught by the comparison, thirty-four by seed 1's quick run, after
the cases were widened for six first missed (part frames, delays of part frames, factions holding no planet, closed
planets, heroes led in companies); one more, a tied hero trying further planets than the nearest holding its
structure, is caught by the crate's tests; two cannot change a result: a hero of a type there is not, which has no
planets anyway, and an ability's respawn times not numbers, which the database never gives.

`galaxy-sell` at seeds 1 to 3, 20,000 random cases each, through the reference's own `galacticsell.js` and
`abilityslots.js`'s `isHero`: types of build costs written every way, below 0 and in parts, sellable always, never
and by default in any case, super weapons by category written every way, heroes named and generic and companies led
by them; galaxies of garrisons, structures and fleets in orbit and in jumps, owned or not, and players with credits
whole and not; then up to 10 steps of units located, asked about and sold by factions in any case; with the galaxy
after each sale. 479,384 checks, no difference.

Twenty faults put in on purpose: nineteen caught by the comparison, all by seed 1's quick run, after the cases were
widened for two first missed (odd costs below 0, credits not a single's); one cannot change a result: Is_Sellable
not trimmed, which the database already trims.

`galaxy-slicer` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticslicer.js` and
production's `raiseTech` and `engineRoll` (its random stream seeded for each case): types a slicer may unlock or not,
of affiliations, technology levels, slice and build costs written every way, stations and ground structures; slicers
generic heroes and companies led by one; abilities with curves written every way, some broken, affinities and respawn
times by technology level; planets of ratings, affinities and vigilance; players of whole and part technology,
credits and types unlocked and locked; a default hero respawn time or none; then up to 10 steps of pools, options,
respawn rolls, engine rolls, checks, vigilance, slices executed and slicers activated for the AI and for local and
remote humans; with the rows offered, the players, the killed heroes and the random stream after each slice. 229,200
checks, no difference.

Fifty-seven faults put in on purpose: fifty-three caught by the comparison, thirty-six by seed 1's quick run, after
the cases were widened for eight first missed (engine rolls asked alone, curves with words among the numbers, a space
level not a number, part technology levels, a hero respawn time for vigilance to show, curves by base level that
change); one more, a draw just above the chance, is caught by the crate's tests; three cannot change a result: a
curve's point left of the one before, which the walk never reaches; a planet with no controller, which no side is; and
the engine's roll taken by floor, which differs only at the ends the pick is held within.

`galaxy-sabotage` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticsabotage.js` (its
random stream seeded for each case; the actor a story object holding the unit's record, as the game's is): structures
of sabotage prices, tutorial prices and ground levels needed written every way; starbases with levels above and below,
some above 5; saboteurs generic heroes, companies led by one, and carried in transports; abilities that can each thing
or not, written every way, with cost factors, halts and respawn times; planets vigilant or not; galaxies of planets
controlled, corrupted, halted, sabotaged before, with stations, structures alive and dead, and production queued by
players and the AI; then up to 10 steps of prices, options, checks, structures sabotaged with prices, free, and dead,
sabotage activated for the AI and for local and remote humans, and a story's rewards; with the rows offered and the
galaxy and random stream after each. 348,784 checks, no difference.

Fifty-one faults put in on purpose: forty-nine caught by the comparison, forty-seven by seed 1's quick run, after the
cases were widened for three first missed (dead structures, a level above 5 reached by lowering, saboteurs carried);
two cannot change a result: a yes not trimmed, which the database already trims; and a halt already past kept, which
the new end, from now, passes anyway.

`galaxy-corruption` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticcorruption.js`
(its random stream seeded for each case; battles' retreats by its `GalacticBattles`; the story heard despawning):
planet types offering up to three kinds of corruption named every way, with costs, units, missions, planets, maps,
modes, bonuses and unlocks, worth a capture bonus; companies, squadrons, heroes and units spent or not; factions that
gain from corruption, allied, neutral and playable; abilities that remove and siphon; galaxies of planets
controlled, corrupted, at work ending on and just after a step, barred, siphoned, with stations, garrisons and
structures; fleets in orbit and in jumps; players with credits whole and not, missions done and types unlocked; then
up to 10 steps of choices, kinds named, checks, requirements, the AI's picks, corruption activated and executed by
units in the galaxy and out of it for the AI and humans with missions allowed, barred or under way, the step,
corruption set at once, missions' results, removal and siphons; with the units despawned, the mission queued and the
galaxy and random stream after each. 488,375 checks, no difference.

Sixty-nine faults put in on purpose: sixty-two caught by the comparison, fifty-three by seed 1's quick run, after the
cases were widened for six first missed (work ending a hair after a step, credits not a single's, a playable neutral
faction, squadrons needed, fleets in jumps holding what is needed); two more, a dead actor and a fleet emptied by its
hero's spending, are caught by the crate's tests; five cannot change a result: work under way with no kind pending,
which work never lacks; a dead unit's side raised, which raises none; a cost below 0 against credits never below 0; a
pick on a weight's very edge; and a removal multiplier below 0, which costs nothing either way.

`galaxy-hack` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galactichack.js`,
`galacticspy.js` and `planetdestruction.js`'s `destroyPlanet` (its random stream seeded for each case; an owner left
out rather than null, as the reference keeps it, since its counts of a faction's units tell the two apart):
superweapon types named every way, costs and respawn times; heroes named, tied to structures, in companies and carried
in transports; spy abilities seeing each thing or not, with durations, ranges and despawns; factions allied, neutral
and playable; galaxies of planets held, corrupted, siphoned, destroyed and in the background, with garrisons,
structures, structures left from battles and fleets in orbit and in jumps; then up to 10 steps of checks, hacks
activated for the AI and for local and remote humans and executed paid and free by live and dead actors, spies and
planets destroyed; with the galaxy and random stream after each. 338,666 checks, no difference.

Seventy faults put in on purpose: sixty-seven caught by the comparison, fifty-nine by seed 1's quick run; two more by
crate tests (a fleet in a jump left empty, kept; and a planet whose owner is a blank name, which victory's `allied`
counts as no one's); one cannot change a result: an empty superweapon type not refused, which no type's name matches.
The comparison also found that `clear_siphon` kept a siphon found (`creditSiphonFound`), which the reference clears;
fixed here.

`galaxy-victory` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticvictory.js` (its
random stream seeded for each case; the campaign's tags read off an object of the database, as the reference reads a
campaign's; an owner left out rather than null, and a battle's sides named): campaigns naming conditions for humans
and the AI every way, with factions, credit targets, shares (one met only at a single's precision), leaders, planets and
cycle limits; factions allied, enemies, neutral and playable, with primary enemies, home planets, leaders and AIs;
galaxies of planets counting for victory or not, held, held politically, turning, destroyed and in the background, with
heroes killed there; fleets in orbit and in jumps of leaders, companies, superweapons and their killers; players human
and AI, the active one either, with credits whole, fractional and not a number; saved games with a leader dead, a
winner and a test held; then up to 12 steps of tests, planets changing hands, tests held back and let go, conditions
declared, a story's victory, heroes killed and come back, battles' dead and superweapons, planets changed and frames
passing; with the percentage notices, victory's state and the galaxy after each. 534,454 checks, no difference.

Seventy-one faults put in on purpose: sixty-five caught by the comparison, thirty-five by seed 1's quick run, after the
cases were widened for four first missed (a leader dead before a save, an active faction the AI plays, credits between
a target and the whole below it, credits not a number); one more by a crate test (a share met only at a single's
precision); five cannot change a result: a planet of a type there is not, a Basic_AI written empty, a record's frames
(always 30), a leader company written empty, and time running back or a player joining, which do not happen.

`galaxy-settings` at seeds 1 to 3, 10,000 random cases each, through the reference's own `campaignsettings.js` (the
campaign's tags read off an object of the database, as the reference reads a campaign's): campaigns that support
custom settings or not, with tech and credit limits and per-faction starting credits, tech levels and most tech levels
written every way (hexadecimal, exponents, spaces, not numbers); factions with displayed tech adjustments; types locked
for the slicer at tech levels; then up to 8 steps of limits, defaults, the credits slider, tech ranges, shared setups
with options missing, of every kind and infinite, and custom settings applied or not; with the galaxy after each.
135,004 checks, no difference.

Thirty-four faults put in on purpose: all caught by the comparison, after the cases were widened for one first missed
(an infinite pop cap).

`galaxy-market` at seeds 1 to 3, 10,000 random cases each, through the reference's own `blackmarket.js` (a fresh copy
of it for each case, as it keeps its items once loaded; its random stream seeded for each case): `BlackMarketItems.xml`
files, some missing, of items of every faction, some unnamed, with tech levels, costs, multipliers, abilities and
tutorial values written every way; abilities that must be bought or not, named by their GUI name or their own, with
price modifiers and respawn times by tech level; planets with market modifiers and technology price cuts, corrupted by
the black market or not, held politically, of playable factions or not, owners written with spaces; players with tech
levels whole and not, adjustments, tutorials, credits and items bought, human and AI; then up to 10 steps of locks,
prices, offers, respawns, the AI's picks, checks, the market used by the AI and humans by live and dead actors, and
purchases completed; with the rows offered and the galaxy and random stream after each. 300,714 checks, no difference.

Sixty-five faults put in on purpose: sixty caught by the comparison, fifty-four by seed 1's quick run, after the cases
were widened for two first missed (owners written with spaces, technology price cuts); one more by a crate test (an
item beyond the buyer's credits, which its callers never offer); four cannot change a result: an empty name, which
no caller passes; rounding half away from 0, which differs only below 0, where the price is 0 anyway; a seller written
empty, which a planet with no owner never is; and the AI's pick on a draw landing exactly on a price's edge.

`galaxy-destruction` at seeds 1 to 3, 10,000 random cases each, through the reference's own `planetdestruction.js`
(its random stream seeded for each case; victory by its `GalacticVictory`; the story left out; the black market's
items, which the reference loads once, the same for every case): heroes, companies and squadrons, carried or not,
holding planet destruction, political, spy, removal, neutralizing, sabotage, black market, hack, siphon and slicer
abilities, styled every way, enabled or not; planets counting for victory or not, vigilant, corrupted, barred from
sabotage, held politically and turning, with leaders in their garrisons; fleets in orbit and in jumps, alive and dead;
factions allied and playable with leaders; campaigns playing to a superweapon killing a leader; superweapons to hack;
then up to 10 steps of which types destroy planets, where they may, planets destroyed, and every ground-activated
ability a hero holds, by fleets' and garrisons' heroes, filtered, disabled and with sabotage turned off; with
victory's winner and the galaxy after each. 288,695 checks, no difference.

Forty-nine faults put in on purpose: forty-four caught by the comparison, twenty-five by seed 1's quick run, after the
cases were widened for six first missed (units carried, leaders in garrisons won by, the black market's items loaded,
and siphon, slicer and hack abilities); one more by a crate test (a carried generic hero's political sabotage);
four cannot change a result: a leader written empty or a Faction_Leader trimmed, which the database trims; a test that
the hero's side plays to 7, which declaring tests again; and an empty Activation_Style read with a fallback, which the
reference reads as empty.

`galaxy-slots` at seeds 1 to 3, 10,000 random cases each, through the reference's own `abilityslots.js` (the black
market's items, which the reference loads once, the same for every case; owners left out rather than null): constants
listing each slot's abilities every way; heroes, companies and squadrons, carried or not, holding abilities of every
slot's tag, named or not, styled every way, enabled or not, some to be bought; planets counting for victory or not,
held, held politically and turning, corrupted, siphoned, destroyed, in the background, offering corruption or not,
barring the galactic abilities, the market or sabotage; fleets in orbit and in jumps with superweapons to hack, at a
price or not; factions allied, neutral and playable; players with items bought and abilities switched by a story;
then up to 12 steps of the slot a unit offers at a planet for an owner, for the AI and humans, with the story's answer
on neutralizing or none, and whether the unit is a hero. 387,628 checks, no difference.

Thirty-six faults put in on purpose: thirty-three caught by the comparison, twenty-two by seed 1's quick run, after the
cases were widened for two first missed (a hack's price, abilities switched by a story); three cannot change a result:
a siphon's owner written empty, which none is; and the black market's bar, tested twice, once by the slot and once by
its test, either alone enough.

`galaxy-detect` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticdetect.js`: heroes
named, generic and neither, stealthed by an ability, a stealth company or as set on the unit, evading by their
abilities' chances; detectors alone and in companies and squadrons, with detection abilities named alike or not,
enabled or not, at intervals of every sign, detecting siphons or not, and eliminating abilities styled every way,
despawning their user or not; factions allied; planets held, held politically, siphoned, in the background or
destroyed, with garrisons and fleets in orbit and in jumps, some units dead; then up to 10 steps of time passing and
detection stepped, or the chance units hostile to a viewer see through stealth. 290,212 checks, no difference; 2,314
heroes killed, 4,503 despawns, 1,302 siphons found.

Twenty-six faults put in on purpose, each caught by the comparison and by seed 1's quick run: allies none matching
none, abilities enabled by default, generic heroes, the chance kept between 0 and 1, the dead dropped from garrisons
and fleets and where the living move to, empty fleets dropped, eliminators' style, despawning, its draw, respawning as
by an ability, the siphon cleared and found, named and generic heroes' rules, the evasion draw, stealth, the siphon's
holder, planets destroyed, marks first and after, intervals of 0, fleets in jumps, fleets' owners, squadrons' members,
and whose evasion counts.

`galaxy-obliterate` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticobliterate.js`:
planets held by factions in any case, with stations owned by themselves or the planet at levels of 0 and above, ground
bases held apart, structures and garrisons of every owner, some dead, structures left from battles, fleets in orbit,
in jumps and elsewhere, units of their own owners or none; players, playable or not, rewarded for the planet before or
not; then up to 6 steps of a faction's forces wiped at a planet, or a planet handed to a faction. 315,108 checks, no
difference; 53,907 despawns, 12,217 stations lost.

Fifteen faults put in on purpose, each caught by the comparison, fourteen by seed 1's quick run (all but fleets in
jumps wiped): owners in capitals, the dead dropped, stations told lost and at which levels, a station's owner and level
cleared, a station's owner given empty, the ground base's holder, fleets' owners and jumps, empty fleets, the garrison,
a planet held handed over, the station taken on a handover, and the capture bonus.

`galaxy-pause` at seeds 1 to 3, 30,000 random cases each, through the reference's own `galacticpause.js` (its music a
count of restarts): pauses from every count, paused or not, by the player or not; then up to 12 pauses asked for or
let go, by the player or not. 1,165,600 checks, no difference.

Six faults put in on purpose, each caught by the comparison and by seed 1's quick run: the first pause stopping time,
the last restarting the music, letting go with none asked (which the port refuses outright), the player's pause
while another holds and while already so, and the player's pause kept.

`galaxy-pending` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticpending.js` (its
fighting and auto-resolving recorded) and `galactic.js`'s `playable`, read from its source: constants bypassing
auto-resolve or not and votes timed every way; campaigns allowing auto-resolve or not, telling stories or not,
excluding planets' battles of either kind; galaxies with or without a campaign, ground battles auto-resolved or not,
tutorial players, planets with stations, orbital structures and fleets in orbit and in jumps whose types bar a
story's auto-resolve; seats human or not, left or not; then up to 14 steps of battles begun, votes counted on,
answered, held and left, auto-resolving barred at planets, and what bars a battle's auto-resolve. 717,353 checks, no
difference; 16,355 votes, 2,934 fought, 31,774 auto-resolved.

Twenty-seven faults put in on purpose, each caught by the comparison, twenty-five by seed 1's quick run (all but a
seat that left still playing one side, and a vote no longer allowed when counted), after the cases were widened for
one first missed (exclusions read two at a time): one human side playable, the campaign's allowing and telling a
story, space battles locked by stories, carried companies, sides' fleets and stations, the constants' bypass, the
tutorial, linked battles, ground battles settling, the game's option, seats left, the vote's time and fallback, held
steps, locked answers, the vote's number, a choice to fight or a ban counted, the galaxy held, sides gone, a seat
leaving counted, planets barred once, and the tutorial's player. A side of no faction counted human, which the
reference's `isHuman` never says, cannot change a result.

`galaxy-history` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticlogdata.js`: types of
combat powers written every way, companies and squadrons of members, some missing, some looping back on themselves;
planets held or not and in the background, stations owned by themselves or the planet, structures and garrisons,
transports carrying companies, fleets of every owner; players of factions alike in name but for case, with credits
and technology; then up to 8 steps of time passing and the history brought up to date, frames sampled, and credits,
technology and owners changed between. 101,957 checks, no difference; 2,671,271 rows, halved many times over.
The first run found the port working out a carried company's power before its transport's, which changes what the
kept powers give in a loop; it now follows the reference's order.

Twenty-three faults put in on purpose: nineteen caught by the comparison, eighteen by seed 1's quick run (all but
the order above); four cannot change a result: adding a power of 0 (powers are finite), a history of 100 rows or
more but odd (it grows a row at a time and halves at 100), and the frame after one past 2 never under 30, nor one
under 30 then.

`galaxy-orbit` at seeds 1 to 3, 20,000 random cases each, through the reference's own `orbitpanes.js`: types
stealthed by an ability or a stealth company or not, of the Super category written every way or not, carried or
carrying; planets whose starbase hides fleets or not, with stations at levels of 0 and above owned by themselves or the
planet; factions allied, enemies and neutral, relations set by a story, abilities switched for players; fleets of
every owner, units dead or stealthed as set; viewers who see the fleets' overlay or not; then up to 8 questions of
whether a fleet is stealthed, who holds an orbit among fleets given, and whether a viewer may see them. 270,224
checks, no difference.

Fourteen faults put in on purpose, each caught by the comparison, twelve by seed 1's quick run (all but stealth read
for the fleet's owner, and the relation's order), after the cases were widened for the first (abilities switched for
players): fleets with no units, the dead, a station's level and owner, fleets with units, stealth, the overlay, the
starbase's hiding, Super in any case, and dead or carried units.

`galaxy-layout` at seeds 1 to 3, 10,000 random cases each, through the reference's own `baselayoutdata.js`: markers
inside and outside the base and for defenders, named with underscores and spaces every way, markers for types of their
own, ids repeated, placed anywhere; structures placing other types at every marker of their own, adding structures,
standing outside the base or not; companies with transports or not, planets barring them or not, reachable or not,
with room or not, enemies in orbit or not; then up to 10 steps of the markers grouped, the base laid out (its markers
kept or not), who may see it, the companies in orbit, and companies embarked and landed. 262,089 checks, no
difference. The first runs found the port summing the squares as `a - (b)` where the reference sums left to right,
and the cases giving planets a null owner and their units none, which the reference tells apart and its galaxies do
not; both mended.

Thirty-one faults put in on purpose: thirty caught by the comparison, twenty-five by seed 1's quick run, after the
cases were widened for three first missed (outside markers for types of their own, enemies at a landing, the landed
company's marker); one cannot change a result: Base_Position trimmed, which the database trims.

`galaxy-autoresolve` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticautoresolve.js`:
categories' bits at the low bits or spread up to bit 30, some shared, some past 32 bits, written in hex or not, or no
enumeration; types of categories and powers, squadrons and companies of members (none looping), members naming
unique units, spawning units at technology levels, named heroes, superweapons and their killers, bombers naming land
bombers, abilities strengthening categories, stations falling back letter by letter; factions playable or not;
constants for overruns, attrition and transports' losses; contrast tables of up to 700 entries, of categories and
types weighed every way; then up to 8 steps of a type's weight against a list, combatants, superweapons, named heroes,
a fleet's bombers and bombing runs, overruns, and whole battles in space and on land, with bombers or not, besides the
table's order. 164,742 checks, no difference; 67,668 battles. The first run found the cases building a list's weights
without a `Map`'s keeping of a category given twice; mended in the cases.

Seventy-seven faults put in on purpose: seventy-three caught by the comparison, sixty-two by seed 1's quick run, after
the cases were widened for three first missed (the hash's xor and its wrap, which only bits above the twelfth show;
two bonuses on one striker); four cannot change a result: each bucket's sort on growing (a growing table only splits
buckets, whose entries are sorted already), a Land_Bomber_Type trimmed (the database trims), a score kept above 0
(both powers are positive, so it is), and a station's names looping (they only fall).

`galaxy-fight` at seeds 1 to 3, 10,000 random cases each, through the reference's own `galacticbattles.js` on a stand-in
game recording what it tells the story, the AI and victory: ships, squadrons and their bombers, spawns, transports
carrying companies with transports or not, stations that fall back level by level, orbital and ground structures,
superweapons and their killers, stealthed ships; factions enemies, playable or not, gaining from corruption or not;
linked planets with stations, structures, garrisons, structures left from battles, corruption and a NalHutta; fleets
in orbit, leaving and in jumps, units of their own owners, raiding or dead; humans, a story or none, bounties on or
off, in multiplayer or not; then up to 6 steps of rosters, space and land battles fought out, overruns, battles
waiting auto-resolved and space battles tested for the AI. 264,493 checks, no difference; 26,452 space battles, 1,640
on land, 23,552 deaths told. The first run found the cases naming companies for a battle asked for without them;
mended in the cases.

Fifty-one faults put in on purpose: forty-nine caught by the comparison, after the cases were widened for nine first
missed (spawns, a planet's power, land bombers, fleets leaving, stealthed fleets, owners differing in case, escapes,
and the planets to look at); two cannot change a result: a fleet in a jump at a planet, which a jump never is, and a
ground base named among those that lived, whose id names none.

`galaxy-merge` at seeds 1 to 3, 30,000 random cases each, through `galactic.js`'s own `mergeFleets` and
`sweepEmptyFleets`, read from its source as methods of a stand-in game with no views: fleets of owners alike but for
case, or none, in slots or none, in orbit, in jumps and nowhere, with units or none; then up to 3 merges or sweeps.
180,225 checks, no difference. Seven faults put in on purpose, each caught by the comparison and by seed 1's quick run:
jumps, planets, slots, owners, the merged units' order, and what a sweep keeps.

`galaxy-waiting` at seeds 1 to 3, 3,000 random cases each, through `galacticpending.js`'s own `PendingBattle` and
`galactic.js`'s `startBattle`, `isHuman` and `playable`, read from its source, on a stand-in game with the real
battles and pause, in `fight.mjs`'s random galaxies (its generator now shared, `world.mjs`): one machine or a game of
humans; seats human, computer or gone; the player's, the lobby's and the campaign's auto-resolve, ground battles
auto-resolved, battles that may not be queued, AlwaysBypassAutoResolve; bounties held; then up to 8 steps of battles
engaged or begun directly, prompts answered, votes cast and left, planets barred, the story deferring and steps
counted or held. 97,519 checks, no difference. The first runs found begin refusing a battle while another was under
way, where the reference's own busy is the pending battle's alone, and the prompt's choice read when answered, where
the reference's is fixed when shown; mended.

Sixteen faults put in on purpose: twelve caught, nine by seed 1's quick run too, after bounties and a direct begin
were added to the cases for two first missed; two cannot change a result: a battle deferred begun while the story
still defers it, as it is deferred again, and a vote's decision held, as votes never pause; two are not reached here
and wait for the turn's comparison: the battles' step fighting at once, and victory's condition 3 for a superweapon,
whose state this comparison does not read.

`galaxy-landing` at seeds 1 to 3, 3,000 random cases each, through `galactic.js`'s own `land`, `computerRaid`,
`raidLanding`, `applyResult`, `asFaction` and `mergeFleets`, read from its source (`land` as a network game's), on a
stand-in game with the real battles, battle waiting and victory, in `world.mjs`'s random galaxies stamped with ids,
planets counting for victory and campaigns of conquest and percentages: up to 6 steps of fleets landing as the turn's
faction or not, all their companies or some, raiding or not, planets with land maps or none, the story bouncing
invasions; raids arriving with units of other fleets; the computer's raids; a battle under way and the campaign over.
80,683 checks, no difference. The first run found the case's sides for a raid's calls taken from the wrong fleet;
mended in the cases. `galaxy-waiting`'s stand-in now merges fleets when the battles change, as the game does; the
port did not, and does now: 64,776 checks at seeds 5 and 6, no difference.

Ten faults put in on purpose, each caught: busy ignored, victory not told, a raid's capture not merged, raids kept,
the companies chosen ignored, the land map not looked at, the AI told after the capture, the story's bounce ignored,
the campaign's end ignored, and a human's raid taken as the computer's. Not merging when the battles change was
caught by `galaxy-waiting`.

`galaxy-simulate` at seeds 1 to 3, 3,000 random cases each, through `galactic.js`'s own `simulate`, `checkConflict`
and `fireArrival` with what they call, read from its source, on `turn.mjs`'s stand-in game (now `landing.mjs`'s too),
in `world.mjs`'s random galaxies stamped with ids: planets held politically or not and building ships, companies or
stations; a battle under way or none; fleets in orbit merged or not, some empty; fleets in jumps, half raiding forces,
bound for a slot or not, sent to raid or land, by a player's order or not, their units waiting to use an ability;
the Empire not always naming the Hutts its enemies; one machine or a game of humans; a story or none; then up to 4
steps of 0.05, 0.2 or 1 seconds, each stamping ids at its end as a network game does, the fog, queues, political
control, time, ids, raids, landings and victory read after each. 45,160 checks, no difference. The first runs found
an auto-resolved outcome let go at once, where the reference keeps the game busy and paused until it is presented,
after the step (mended: `presented`); the cases' recorder not answering the story's bounties, and its stand-in story
taking production's objects for slots activated (mended in the cases). With outcomes presented as the step ends, `galaxy-landing`
at seeds 1 to 3 (80,683 checks) and `galaxy-waiting` at seeds 1 and 2 (64,677 checks) agree, no difference.

Eighteen faults put in on purpose: sixteen caught (after the cases were widened for five first missed: raiding forces,
empty fleets, stations, fleets bound for a slot, galaxies not merged): politics not merging or not telling victory,
production not marking planets, not merging, or interrupting stations at a battle's planet, empty fleets not swept,
raids not marked or not landed, fleets not pulled in or not arriving, landing on arrival ignored, abilities kept
waiting or fired while busy, ids not given at the end, every human's fog stepped in a game of one, and victory not
stepped. Two cannot change a result: landing on arrival while blocked, and judging that by the fleet joined rather
than the fleet arriving, as `can_land` refuses wherever the fleet is blocked, unless a story's diplomacy departs from
the factions' lists.

The room's step (`step`, `netStep`) is in `galaxy-simulate` since: six cases in ten step by it, a fifth paused, a fifth
held by the story, one in twenty over, the story holding the galaxy as it steps in some, and in a game of humans four
in ten with a vote open on space or land, a few steps short of its time; the pump not stepping a paused game of
humans. At seeds 1 and 2, 10,000 cases each: 50,410 and 50,146 checks, no difference, with 14,846 and 14,901 of the
room's steps, 9,361 and 9,455 of the story's, and 455 and 451 votes settled. Ten faults put in on purpose: nine
caught (two after the votes and the story's hold were added): a paused game of humans stepped, a game over stepped,
the story's frame given without regard to the pause, its game time given while held, the galaxy stepped while busy or
held, held read without the story's holds, the battle waiting not stepped, not presented, and the galaxy stepped where
the story held it as it stepped. One cannot change a result here: the ids given at the step's end, which only a fleet or unit made while the
galaxy stands still needs, and no case made one.

`galaxy-orders` at seeds 1 to 3, 10,000 random cases each, through `galactic.js`'s own `execute`, `moveFleet`,
`transferUnits`, `embark`, `embarkFresh`, `dropUnits`, `queueBuild`, `cancelBuild`, `sellRecord` and
`syncFleetViews` and `galacticnet.js`'s own `runCommand`, on `turn.mjs`'s stand-in game, in `world.mjs`'s random
galaxies with queues, ships that may jump or not, superweapons in space or not and units leading their fleets, stamped
with ids: up to 8 steps each of every ported kind of order from seats of each faction and an empty one, naming fleets
and units by id, by place, as none and gone, sides dragged in the overview (lone units into the pathfinder's cell
among them), votes answered in games of humans, pop caps from the host or not; a battle under way, the campaign over
and the story's controls locked between. 124,231 orders; 394,485 checks, no difference.

Twenty-five faults put in on purpose: twenty-four caught, after the cases were widened for five first missed (units
leading at the start, superweapons in space, lone units dropped to lead, votes answered, landing a company of another
fleet onto a marker); that last is caught at the full size, not the quick run. Not merging after an order; a move's
raid or hero's ability not kept; embarking while busy; landing on arrival ignored; raiding by a fleet that is no
raiding force; a cancelled type's name in any case; a marker for a unit held elsewhere; pop caps from any seat; a sale
not told; a gone fleet not dropping the order; a dead unit held; owners told apart by case; the garrison not searched
by id; a drop while the controls are locked or across planets; a superweapon let into the pathfinder's cell; a lone
unit's place or leading mistaken; units dropped keeping their lead; landing as friends on another's planet; a vote's
answer changed; a fresh embarking taking the units named. One cannot change a result: telling the story of a jump
only where the fleet is the seat's, which every fleet an order moves is.

The panel, the story's orders, dialogs and the takeover are in `galaxy-orders` since, through `runCommand`'s own
`panel` with `panelside.js`'s own `offerPanel`, and `galactic.js`'s own `storySelect`, `storyZoom`,
`holdForDialog`, `dialogDone` and `takeOver`, the story's partner and the battle rooms stood in: the Moon offering
two corruptions (one paid, one spending Troopers), the Death Star hackable, factions with or without a Basic_AI;
offers to heroes with ids of every kind at their planet or another, for their holder or another, with rows of types,
structures and items at prices rolled; picks of every kind by offers made or not, in any case; planets selected and
zoomed at places none, -1 and 2^32 + 1; dialogs held and read; seats leaving, again. Up to 12 steps a case. At seeds
1 to 3, 10,000 cases each: 136,062 orders, 30,922 offers, 2,018 picks done (776 at the market, 553 sabotages, 360
slices, 136 hacks, 193 corruptions), 4,021 takeovers; 524,626 checks, no
difference. `galaxy-corruption` and `galaxy-destruction` at seeds 1 and 2, 2,000 cases each, `galaxy-simulate` and
`galaxy-landing` at seed 1, 300 each, after: no difference. Seven faults put in on purpose, all caught: the offer's
owner not checked; a slice the sender could pay not closing its offer; a dialog read by the wrong seat; a side left
human; a place not read as `p | 0`; units spent by draws without a story (caught at seed 6, 3,000 cases, not at
1,000); sabotage not working out the AI's plans again.

A battle waiting holds its companies by mark (`Held`), not by place, since. `galaxy-orders` at seed 12, 1,000 cases
(17,819 checks), and at seeds 1 to 3, 10,000 each (524,626 checks); `galaxy-battles`, `galaxy-landing`,
`galaxy-simulate` and `galaxy-waiting` at seed 1, 10,000 each (396,612 checks): no difference. The panic at seed 12
case 488 no longer comes up on the cases as they stand before the change either; the crate's tests shift the fleets
under a landing waiting and resolve it. Three faults put in on purpose, two caught: the units held found nowhere, by all
four; a new mark each time a unit is held, by `galaxy-landing` and `galaxy-battles`. One cannot change a result:
a fleet's last unit with a mark taken for its first, as no two units carry one mark.

`galaxy-setup` at seeds 1 to 3, 10,000 random cases each, through `galactic.js`'s own `battleSetup` read from its
source, with `fleetmanagement.js`'s `aiPathfinder`, `invasion.js`'s `spaceBattleType`, `carriedCompany` and
`companySpaceForm`, `campaignbattle.js`'s `ridesFlagship`, `planetabilities.js`'s `battleUpgrades` and
`unitnames.js`'s `unitNameField`, the story, snapshot, view and players stood in: `world.mjs`'s galaxies with units
named, empty and not, leading or not, the AI's pathfinders on or off and Preferred_Pathfinder_Types of every case;
companies of members riding the flagship or not, with ships or models of their own, of none and of types not there;
a Hutt corruption upgrade; ground structures firing into space with indices 0, 2, -1 and not a number; battles at each
planet between factions named every way and none. 74,967 battles, 173,433 ships; 74,967 checks, no difference.

Eleven faults put in on purpose, ten caught: a company of no members riding; a model in space ignored; an empty name
kept; a company needing both its ship and the flagship; the AI's pathfinder not leading; the station or the orbital
structures brought whoever holds them; an index of 0 refused; ships by their fleet's owner only; the planet's owner
taken before the station's. One cannot change a result here: ships in a jump brought, as a fleet in a jump has no
planet in these galaxies.

`galaxy-land-setup` at seeds 1 to 3, 10,000 random cases each, through `galactic.js`'s own `landBattleSetup` read
from its source, with `invasion.js`'s `invasionForces`, `galacticautoresolve.js`'s `orbitBombingRun`,
`galacticbattles.js`'s `landRecords`, `galaxy.js`'s `isHumanFaction`, `planetabilities.js`'s `battleUpgrades` and
`unitnames.js`'s `unitNameField`, the story, snapshot, view and players stood in: `world.mjs`'s galaxies with units
named, empty and not, leading or not, garrisons and structures at markers and none, structures left at places of two
and three numbers, fleets empty and in a jump at their planet, bombers of Ship_Class in any case in fleets and in
what they spawn, players' technology of 0, -0, -1, 2.5 and not a number, factions spelled in capitals; battles
between factions named every way and none, raids, the companies sent held (with leads), named by ids or neither, in a
game of one human or several, the turn acting as either side or neither. 75,361 battles, 10,916 companies sent;
75,361 checks, no difference.

Twenty-one faults put in on purpose, all caught at seed 1: empty fleets, fleets in a jump, or an owner more than once,
counted in orbit; technology by faction in any case, below 0 raised, not a number kept; the attacker always first;
never a raid; the battle's records, or its ids, ignored; no leads; dead garrisons left out; structures named `g:`;
markers of none as 0; the defender's bombing run; the game of humans ignored, or needing both sides human; the turn's
faction in any case; only the defender's structures left; empty names kept; the attacker's garrison. The first two
were missed by `world.mjs`'s galaxies, which have neither, and caught once the cases had them.

`galaxy-result` at seeds 1 to 3, 10,000 random cases each, through `galactic.js`'s own `applyResult`,
`applyTacticalCredits`, `battleTally`, `inBattle` and `shipInBattle` on `turn.mjs`'s stand-in game, with the real
victory, battles and `destroyPlanet`, the AI's budget, the story and the log stood in: `world.mjs`'s galaxies with
stations falling back by Prev_Level_Base, missing, to themselves and to types not there; results with and without
sides, won by either side or neither, ids alive and not and of no ship, retreats, stations standing or not at levels
-1 to 3 and halves, the type fought named or not, orbital structures fought, planets destroyed, credits of every kind
and of no player, powers of factions there or not, upgrades built twice, superweapons; a story or none, a battle
under way at the planet or not. 75,004 results, 46,957 deaths; 150,008 checks, no difference (one case at seed 3
first differed: the superweapons destroyed are left out of the ids alive, as the reference writes them back).

Twenty-one faults put in on purpose, all caught at seed 1: the galaxy not marked; powers by the faction as written;
upgrades kept twice; credits below 0; every faction's budget told; the tally always the attacker's; won without
allies; ships killed by the attacker where no other side; no retreat, or the winner's; the station never lowered; its
level kept or its owner kept when lost; the orbital structures standing; any station fought, or any type; no winner
read as the attacker's; empty fleets kept; superweapons destroyed kept alive (11 differences); a destroyed planet not
followed up; the AI told without sides.
