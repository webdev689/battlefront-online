# Tactical

The rules both kinds of battle share: `crates/tactical`. So far those that stand alone.

## Diminishing firepower

`DiminishingFirepower` is `diminishing.js`: GameConstants.xml's Diminishing_Firepower value, split at white space
and commas into numbers (a part not a number is 0, an odd one left over dropped), pairs of seconds since a target's
last normal hit and what a hit is worth then, sorted by seconds as V8 sorts them. Between pairs the worth follows a
natural cubic spline; before the first and after the last it is their worth, and with no pairs it is 1.

- `hit` is `diminishedHit`: what a normal hit is worth now, the target's last normal hit set to now. A target never
  hit, or last hit below 0, was hit 999,999 seconds ago.
- `normal_damage` is `normalDamage`: a projectile's Internal_Damage_Type is none, `DAMAGE_NORMAL`, or not a
  `DAMAGE_` kind. The reference trims the value first; every value is trimmed when the database reads it.

## Fire modes

`firemodes.js`: a hardpoint's modes are five bits, normal attack 1, power to weapons 2, rocket attack 4, turbo 8 and
defend 16, each set unless its Fire_When_In_*_Mode says no (`hardpoint_modes`). Only a unit's first two abilities
are modes. A hardpoint fires (`mode_allows`) when every mode on is one it fires in, and it fires in rocket attack
where that is on, else in normal attack. Its delay multipliers in defend, turbo, power to weapons and full salvo
(`hardpoint_delays`) slow its pulses by their product for the modes on (`mode_delay`), and its recharge the same but
never slower than 1 (`recharge_delay`).

## Weapon swaps

`weaponswap.js`'s rules, in `weapon_swap.rs`:

- `swap_mode` (`swapMode`): a unit swaps weapons where it names more than one projectile, or one of its first two
  abilities, across its Unit_Abilities_Data blocks, is SWAP_WEAPONS in any case.
- `fire_number` (`fireNum`): a swapping unit's fire timings are the projectile's it fires, a projectile naming none
  giving recharge 0, pulse count 1 and pulse delay 1 in place of the caller's default; any other unit's are its own.
- `starting_weapon` (`startingWeapon`): the index of the first permanent weapon swap ability that starts on (or does
  not say) and that the black market does not hold back, rounded down and not below 0; else 0.
- `thrown_reach` (`thrownReach`): a grenade's speed squared over its gravity times its lob, where both are above 0.
- `fixed_muzzle` (`fixedMuzzle`) and `swapped`: a unit of several weapons and muzzles fires each from its own; a swap
  of two or more turns the first to the second and any other to the first.

Which sound a shot makes (`fireSound`, `weaponFireSound`) is the client's.

## Survivors

`survivor_picks` is `survivors.js`: a dying object's Destruction_Survivors pairs types with chances. Each chance
above 0 adds to the total, its type's row kept when the type exists. The count is drawn from the room's stream
between Minimum_Destruction_Survivor_Count (1 if unset) and Maximum_Destruction_Survivor_Count, each cut to a whole
number; then each survivor's draw takes the first row whose sum it does not pass, or none when it passes the total.
An object whose table names no type that exists draws nothing.

## Combat modifiers

`CombatMods` is `combatmods.js`'s class: a unit's bonuses to defense, damage, health, shield, energy, speed, fire rate,
sight, range, ability recharge and build time, each from a source in a stacking category (a number; either zero is one).
In each category only the highest counts; the categories add in the order of their numbers, and the sum is held to its
kind's limits: defense at most 0.75; damage, shield and energy at least -1; health, speed, fire rate, recharge and build
time at least -0.99; defense, sight and range with no floor. A unit's side may hold modifiers too: for each category the
higher of the unit's and the side's counts, but never for speed, recharge or build time. What a kind multiplies by is
one more than its sum (`factor`). Setting a source's value to the one it holds (0 to -0 alike) changes nothing.

The reference makes each land side's modifiers and reads them, but nothing gives to them yet.

## Bonus sources

`bonus_sources` is `bonusSourceDefs`: what a type gives the units around it, in space, on land or both by each
ability's Activation_Style (none set is combat automatic, both; an unknown style, neither).

- Each Combat_Bonus_Ability of its Abilities blocks with a bonus (`combat_bonus`, `combatBonus`): its stacking
  category's whole part, and each bonus percentage not 0, a defense above 1 or any other at -1 or below being none.
  It keeps its name, whether it starts switched on (Initially_Enabled not no or false), the types and categories it
  names and excludes, its faction, and whether its holder takes it (Apply_Special_Ability_To_Self_On_Creation).
- Then each Battlefield_Modifier_Ability with a sight multiplier above 0 and not 1, switched on and not reversed:
  sight to all categories, its holder too.
- Never to its holder's unique units. `fits_type` (`bonusTypeFits`): a type with categories it names, or a variant
  of one; else one of a category it names, not excluded by type or category. `fits_owner` (`bonusOwnerFits`): its
  faction alone where it names one, else allies.

## Projectile flight

`projflight.js`, in `flight.rs`, `lead.rs` and `rocket_paths.rs`:

- `category_of` (`categoryOf`) reads Projectile_Category, any other the default; `aims_off` (`aimsOff`): default,
  grenade, rocket, MPTL rocket and laser shots stray, the rest do not.
- `intercept`: where a shot of a speed meets a target going straight on, by the quadratic's sooner root above 0;
  where the target is now when there is none. `lead_turning` (`leadTurning`): for a target turning on a circle, the
  time halved fifteen times; as `intercept` where the turn is slight, slow or wide or the shot cannot catch it.
  `lead_circle` (`leadCircle`): the circle through a target's last three positions, met by the secant method from
  1,000 and 0.1 seconds; as a target going straight at its last tick's velocity where those lie on a line, the
  circle is over 1,000 wide or the search fails, and none where that cannot meet it either.
- `inaccuracy`: a shot strays by up to a fixed amount on each axis (not up, on land), else by up to its deviation in
  proportion to the distance over the weapon's reach, drawn from the room's stream.
- `turn_toward` (`turnToward`): a homing shot turns by at most a step in yaw and in pitch.
- `rocket_path` and `boomerang_path`: legs of points one for each 1.1 curve distances (at most 64 a leg), each but
  the last scattered about the line by its share of the curve offset, kept above the ground; a rocket goes straight
  for up to its straight distance or half the way, curves to its aim, then flies on to its greatest flight. A
  natural cubic spline goes through the points, each piece's length found by halving until two chords agree with
  one (at most 16 deep), so `Path::at` (`pathAt`) places a shot by the distance it has flown.
- `sweep` and `sweep_box`: when a shot's step first meets an ellipsoid or a box turned to a heading.

## Projectile mods

`projectilemods.js`, in `projectile_mods.rs`:

- `ProjectileMods::of` (`projectileMod`): a projectile's mod, read once: a kind it names (any case; fire range and
  range are one), lasting above 0 seconds, by a value not 0, else none. Its stacking category is 1,000,000 and one
  more for each made before it; its effect type's model in space is the space model, else the land one, and on land
  the other way about; the categories it names are taken in capitals.
- `apply`: none on a dead unit, or one of no category the mod names, where it names any. A unit that has the mod
  already is given more time from now, and the caller told it is not new.
- `tick`: each mod whose time is up is taken off and handed back, in the order put on; those on dead units go
  without.

## The losing sides' bonus

`losingbonus.js`, in `losing_bonus.rs`: `losing_side_bonus` (`losingSideBonus`), for a battle of exactly three teams
of which one earns. The teams are ordered by the reference's own comparisons, so ties and earnings not numbers fall
as they do there; the middle team, then the last, each where it may be paid, is given the lead of the one earning
most over its own, times the share. A team of one gives it all to its player. In a larger team each player is given
it times one less their share of the team's earnings, or evenly where the team earns nothing; beaten players are
given nothing. Those parts add up to one less than the team's players, so a team of three or more earning is paid
more than its bonus, two or more times it: kept as the reference, for the owner to judge. What reads the constant,
the teams and their earnings is space's and land's own.

## Targeting priorities

`priorities.js`'s ranks, in `priorities.rs`, from the sets `xml` reads ([[Object Database]]). `priority_set`
(`prioritySet`) is the set a type's Targeting_Priority_Set names. `priority_of` (`priorityOf`) ranks a target type,
the lower the sooner attacked: -1 where the set excludes its type, one of its categories or one of its property
flags; else its type's rank; else the lowest of its categories' ranks, in the order the database gives them, the
first of equal ranks kept, so 0 and -0 fall as there; else the lowest of its properties'; else infinite. A space
unit's set (`setOf`) is the world's `set_of`, its type's ([[Space]]); the set the AI's plans or a script give a unit
before its type's comes with them.

## Build costs

`tacticalrules.js`'s prices, in `build_costs.rs`, by the room's `RuleMode` ([[Game]]). `tactical_cost`
(`tacticalCost`) is a type's multiplayer price, or by a campaign's rules its campaign price where that is above 0.
`pad_cost` (`padCost`) is that price in whole credits toward 0, by a campaign's rules on a corrupted planet first
times the second of the faction's corruption pad multipliers, where that is a finite number. `build_list_tag`
(`buildListTag`) names the list of what a type may build.

## Map beacons

`beacons.js`'s rules, in `beacons.rs`: `beacon_type` (`beaconType`) is the type a faction's Multiplayer_Beacon_Type
names. `Beacons` (`Beacons`) keeps a battle's: an owner may place one where they have none yet or BeaconPlaceDelay
milliseconds (5,000 unless given, none below 0) have passed since their last (`ready`); a beacon lasts its type's
Beacon_Lifetime_In_Secs (10 unless given) and takes the place of its owner's last, those gone dropped with it
(`place`); `live` gives those standing, oldest first. Who sees them, and their models, are the client's.

## Story powers in battle

`battlepowers.js`'s switches, in `battle_powers.rs`: a story's NEW_POWER_FOR_ALL and REMOVE_POWER_FROM_ALL switch a
faction's ability of one unit type on or off over its Initially_Enabled. `BattlePowers::set` (`setBattlePower`) keeps
the switch by the faction and the type and ability joined by a bar, each trimmed in capitals, saying whether it
changed; a name that is empty sets nothing. `on` (`powerOn`) is the switch where one is set, else the ability's own;
`switched_off` (`powerSwitchedOff`) is whether an activated ability with an interface name was switched off. Handing
switches between the galaxy and a battle (`campaignPowers`, `takeBattlePowers`) waits for the galaxy's ability
overrides (`abilityoverride.js`), replaying its story rewards (`replayGalaxyRewards`) for the galaxy's story host; the
reference's checks on a peer's switches and rewards (`plainPowers`, `plainGalaxyRewards`) are the room's protocol's.

## Victory

`tacticalvictory.js`'s requests, in `victory.rs`: `TacticalVictory::request` (`request`) names a winning team, a
victory type and the frames until the battle ends, refused once a team has won. While victory is held back (a
superweapon's countdown) the request waits; else the team wins, offered a retry where the caller says its player may.
`update` (`update`), each frame: a waiting request is let go once victory is no longer held back, else the caller's
test may find a winner; then the winner's frames count down to 0. A win the player may retry stops at its last frame
and offers the retry once; any other ends the battle when its frames are out and victory is not held back, giving the
win. The sounds, music and text announcing it (`tacticalAnnouncement`) are the client's.

## Bounties

`bounty.js`, in `bounty.rs`:

- `bounty_value` (`bountyValue`): what killing a type is worth, in single player or multiplayer. Its own
  Override_Bounty_SP or Override_Bounty_MP where 0 or above (-0 kept); else the most any of its categories is worth by
  GameConstants.xml's Default_Bounty_By_Category_SP or _MP rows, each a category in capitals and a number, those not
  finite dropped and a category given twice worth its later number; never below 0.
- `round_away` (`roundAway`): halves away from zero, as the whole part of the number plus or minus a half, so
  0.49999999999999994 is 1 and -0 is 0.
- `BountyBook` (`BountyBook`), a battle's bounties. `add`: an owner's Bounty_On_Faction_Ability from a source, its
  Bounty_Percentage_Amount (none below 0, and 0 where not given) against each faction its Target_Faction_Names names
  (split at white space and commas, in small letters), in its Stacking_Category (`parseInt`'s, NaN and either zero
  being 0), for the owner, or for each ally given where Apply_To_All_Allies is yes, true or 1 in any case. A source
  given again in a category takes its own earlier share's place. `percent`: a player's share against a faction, trimmed
  and in small letters, the largest of each category summed in the order the categories came. `payouts`: while
  bounties are on, a kill with a killer and worth above 0 pays each player allied with the killer with a share above
  0 that share of its worth, rounded, at least 1.

Who holds bounty abilities, who is allied and what a payout buys are the worlds': space's and land's add an upgrade's
bounty abilities for its holder's team (`applyUpgrade`), and a kill pays by the victim's worth, times each player's
credit adjustment (`collectBounty`).

## Retreats

`retreat.js`'s `RetreatCoordinator`, in `retreat.rs`, `retreat_flight.rs`, `retreat_losses.rs` and `retreat_saved.rs`: a
battle's retreats (`Retreat`), for a space or a land battle (`BattleKind`, the prefix of the tags it reads), set up with
whether the battle is a campaign's and the factions alone that may retreat where the campaign names them
(`RetreatRules`). The battle answers for its players and what they field, and is told what happens, through
`RetreatBattle`, as the reference's adapter does.

- **May a side retreat** (`can_retreat`, `canRetreat`): 1 outside a campaign, under skirmish rules, once a side has
  gone, for a player that is no side, of a faction the campaign does not name, not playable, or stopped by the campaign
  (`RetreatDisabled`, in any case); 2 before the constants' Space_ or Land_Retreat_Allowed_Countdown_Seconds (30 where
  unset) from the battle's start; 5 while another side counts down; else the battle's own reason (in space an enemy's
  interdictor 3, a unit that prevents retreats 4 (`has_retreat_prevention`: a Retreat_Prevention_Ability in it or a type
  of its company or squadron, not written as off from the start), a tactical superweapon 6). A refusal plays the
  faction's sound for the reason (Not_Allowed_Reason_1 to 3 for 3, 4 and 6), else its sound for any refusal.
- **Asked** (`request`): asking again during one's own countdown cancels it; else the countdown begins, from the
  faction's Retreat_Countdown_Seconds (10 where unset), with its text and colour, for the units the battle gives, each
  once. The first unit's SFXEvent_Retreat_Start plays, else the faction's Begin sound; each enemy side hears its
  Enemy_Begin sound; the line is shown. The AI asks by faction (not while one counts down, nor for a side played here),
  scripts too (only where the side may, no refusal played), and the AI's plans by player (5 while one is under way).
- **Counting down** (`step`): cancelled by itself once its side may not retreat, with the faction's cancel sound (a
  player's cancel plays the first unit's SFXEvent_Retreat_Cancel before it); else it counts down, shown each step, and
  the side goes once it is out.
- **Going** (`go`): the constants' Retreat_Attrition_Factor for the kind (on land with Blockade_Run_Attrition_Factor
  added where the battle says the side is blockaded and nothing it has Prevents_Blockade_Run_Attrition; at most 1), less
  the protection all the side has gives (in each Stacking_Category the best Retreat_Loss_Mitigation from 0 up to but not
  1, summed in the order met), is each unit's chance of being lost, drawn from the battle's stream for each that is not
  a named hero and carries none, through all it holds. In space the rest fly out; on land the battle ends at once, and
  all the side had is lost but for what went where the battle says it could reach a reinforcement point, and what the
  battle keeps anyway.
- **Flying out** (`stepFlight`, `flightFrame`, `finish`): thirty frames a second, for the frames the battle's camera
  gives (89 where none). For 29 frames all move 8.125 a frame; from the 30th to the 88th one more is let go at a time,
  the faction's Space_Retreat_Unit_Increment_Wait_Frames apart, at its Space_Retreat_Flight_Move_Increment (1 and 500
  where unset), each told as it goes; the player's station blows up at frame 181. At the last the battle ends, and all
  the side has is taken, lost but for what flew out.
- **Saved** (`snapshot`, `restore`): the start, whether a side has gone, a countdown's seconds and what goes, and a
  flight's frames; taken up again, what has died since is left out, and a flight flies no less long than saved.
- The retreat under way (`RetreatState`) gives the battle each faction's pursuit and damage factors
  (Retreat_Pursue_Max_Speed_Mod_Factor, Retreat_Units_Damaged_Mod_Factor, 1 where unset).

The space battle's answers are ported ([[Space]], The world: a campaign's battle fought); the land battle's
(`landgame.js`'s adapter) come with its campaign's battle. The countdown's line drawn and the sounds played are the
client's (`showRetreatLine`).

Claude's calls, for the owner to change:

- The sine, cosine and arc tangent are `libm`'s ([[Rules]]), where the reference's are the browser's: the same
  path to the bit as the reference with `libm`'s, and within the last bits of V8's.
- `lead_circle` tries the secant fourteen times: the reference allows fifteen, but falls back whatever its
  fifteenth finds.
- Projectile mods' stacking categories count from each battle's first, in the order it meets them, where the
  reference counts once for the page: two battles side by side, or a battle after another, number them alike.
- A projectile's mod is known by its type's place, where the reference keeps it by object; `apply` and `tick` hand
  their mods back, where the reference calls its caller's functions.
- Whether the black market holds back a weapon swap is asked of the caller (`locked`), as the black market is the
  galaxy's (`blackmarket.js`).
- The wait between beacons is read once for the battle, where the reference reads it at each placing; the constants
  do not change during a battle. A beacon received from another machine (`add`) is server authority's to drop.
- Victory tells its caller what happened, a win and a retry offered, as a list it drains (`told`), where the reference
  calls its caller's functions; the reference's page setting a winner from its battle thread is the room's snapshot.
- Victory keeps only the first request held back: the reference keeps each, once for each team and kind, but only the
  first can win, as those after it are refused once it has.
- Priority sets are each room's, read with its data, where the reference keeps one table for the page that a second
  load adds to and never clears. Ranks are worked out each time, where the reference keeps each set's by type.
- The losing sides' bonus hands back what each player is given, where the reference calls its caller's function;
  a team with no players is given nothing, where the reference gives a player who is not there. No battle of the
  reference's makes such a team.
- Sums are worked out each time, the unit's and the side's categories merged in order, where the reference keeps
  each until a modifier changes. Whether keeping them pays is measured with the room.
- A modifier's source is whatever the room names its givers by, where the reference tells sources apart by object.
- The side's modifiers are handed to each sum by its caller, where the reference keeps them with the unit.
- The curve is built once by its caller from the room's constants, where the reference keeps one for the page and
  builds it again when the constants change.
- An ability is given to the fire modes as whether it is on and its kind (`ModeAbility`), all they read of it.
- The bounty book keeps players by whatever the room names them by, where the reference keeps them by object, and
  is handed the bounty ability's element; its order of players, factions, categories and sources is the reference's.
- The campaign's disabled list is held by whoever holds the campaign (`RetreatDisabled`), where the reference keeps one
  for the page.
- A retreat's countdown line is told as its text's id, its colour and the seconds left, for the client to write (`db.t`
  and the clock), where the reference writes the text.
- A retreat asks its battle through a trait, players and what they field named by whatever the battle names them by;
  what the reference's adapters leave out has a default. A hook the reference would call with no retreat under way
  (`cancelled`, `flightEnd`), which only a save holding both a countdown and a flight brings about, is not called.

## What a conquest brings to its battles

`campaign_forces.rs` is what the galaxy and both battles read alike: what a type becomes when placed (`galaxy.js`'s
`forceKind`, `force_kind`), the transport a company crosses space in (`invasion.js`'s `companyTransport`,
`company_transport`), and the upgrades a faction is given free (`planetabilities.js`'s `giveFreeUpgrades`,
`give_free_upgrades`, with the lines it reads, `free_upgrade_lines`). How each works is in [[Galaxy]]; a campaign's
space battle gives the upgrades as it opens ([[Space]], The world: a campaign's battle).

Claude's call, for the owner to change: they moved here from `galaxy` with the campaign's space battle, which may not
read `galaxy`; `galaxy` re-exports them.

## Checked

20,000 random databases through the reference's own `diminishing.js`, `firemodes.js` and `survivors.js`, read by
its `loadGameData`: curves with parts not numbers, odd counts, repeated seconds and none; hits after none, after
below 0 and after not a number; damage kinds; modes, multipliers and abilities on and off; survivor tables with
missing types, chances not numbers, counts out of order, variants; 2,760,000 checks, no difference. Each of 22
changes to the port was caught, the two ties (a draw on a sum, and on the total) by the tests, as random draws
almost never land on one.

20,000 random scenarios through the reference's `combatmods.js`: 30 changes each to a unit's and its side's
modifiers (set, removed, dropped; categories either zero, large and negative; values not numbers and infinite), and
every sum after each; types with Abilities blocks of combat bonuses and battlefield modifiers in every style,
inherited by variants, read by `loadGameData` with categories from GameObjectCategoryType.xml, and each source fitted
to every type with and without an alias and to factions; 13,606,660 checks, no difference. 27 of 31 changes to the
port were caught; the other four cannot change a result (a tie of 0 and -0, the same test written backwards, and
two guards no input reaches), and the two guards were taken out.

20,000 random scenarios through the reference's `projflight.js`, with its sine, cosine and arc tangent `libm`'s
(the same functions built for WebAssembly), and its projectiles read by `loadGameData`: leads on targets going
straight, turning and circling (on lines, still, at random and too slow to catch), shots straying, homing turns,
rocket and boomerang paths over no ground, flat, sloped and bumpy ground, sampled along their length, and swept
tests on ellipsoids and boxes, from starting on a surface or just past a face to steps too short to measure;
9,706,601 checks, no difference. Each of the changes to the port tried was caught but two that cannot change a
result, which were taken out: the guard on boomerang's ground, and the secant's fifteenth try.

20,000 random scenarios through the reference's `projectilemods.js`, a fresh copy for each so its count starts
again: five projectile types with kinds in any case, unknown and missing, durations of 0, below 0 and not numbers,
values of 0, -0 and not numbers, effects with both models, one or none and missing, and category masks; 40 hits and
ticks on four units, some dying, of matching categories or not; 1,280,258 checks, no difference. Each of 22 changes
to the port was caught.

100,000 random battles through the reference's `losingbonus.js`: three teams mostly, else none to four; teams of one
to four players, earning what their players do or not, ties, 0, -0, below 0, infinite and not numbers; teams not
paid and players beaten; shares of each kind; 300,215 checks, no difference. Each of 17 changes to the port was
caught.

20,000 random databases through the reference's `tacticalrules.js`: six types with multiplayer and campaign prices
missing, 0, -0, below 0, fractions, huge, infinite and not numbers; factions with multiplier lists of one word,
several, none, words not numbers or infinite, given twice, and faction names in other cases, padded, missing and
empty; every type under each of the eight modes; 6,880,000 checks, no difference. Each of 12 changes to the port
was caught.

20,000 random databases through the reference's `priorities.js`, a fresh copy for each, with its types read by
`loadGameData`: set lists missing, with files named twice, in other cases, nested and missing; sets named in any
case, spaced, empty, by `name` and twice, nested and misspelt; ranks of 0, -0, below 0, infinite and not numbers in
odd counts, split every way and at bars; exclusions and hardpoints split every way; types named in either case with
categories sharing bits and property flags; every set looked up by eight names and ranking six types; 514,136
checks, no difference. Each of 25 changes to the port was caught.

20,000 random databases through the reference's `weaponswap.js`, with its own black market of two items loaded:
units naming none to three projectiles, swap abilities first, third or in a second block, in any case, and variants;
fire timings of every kind, missing, 0, -0, below 0 and not numbers, read with each projectile and none; weapon swap
abilities on, off and saying neither, to be bought or not, named for an item or not, with indexes fractional, below
0, -0, huge and not numbers, inside and outside a campaign with five lists bought; grenades in any case with gravity,
lob and speed of each kind; every muzzle and swap of up to three; 2,960,512 checks, no difference. 26 of 28 changes
to the port were caught; the other two cannot change a result (rounding toward 0 for down, where below 0 is 0
anyway, and the platform's maximum for the reference's).

20,000 random battles through the reference's `beacons.js`: waits missing, 0, -0, below 0, fractional, infinite and
not numbers; lifetimes the same; factions naming a type in any case, spaced, missing and none; 40 placings, waits
asked and beacons listed for four owners, time standing, moving on and stepping back; 840,000 checks, no difference.
Each of 14 changes to the port was caught.

100,000 random runs of 30 switches set, read and asked through the reference's `battlepowers.js`: factions, types and
abilities in any case, spaced, empty, blank and holding bars, switched off and on by values of each kind, read with
either default, and asked by type and by name; 3,000,000 checks, no difference. Each of 12 changes to the port was
caught.

100,000 random battles of 60 frames and requests through the reference's `tacticalvictory.js`: three teams, a player
who may or may not retry, requests held back and not, of four types, with frames of 210, few, 0, below 0, -0,
fractional and not a number, quiet or not; victory held back and let go at random, and tests finding a winner;
6,000,000 checks, no difference. Each of 16 changes to the port was caught.

60,000 random databases through the reference's own `bounty.js`, read by its `loadGameData`, 20,000 from each of
seeds 1 to 3: units with categories sharing bits, written in hexadecimal and not numbers, overrides of every kind (0,
-0, below 0, infinite and not numbers), and variants; worth tables with rows of one part and of three, with no
category, in any case and given twice, and numbers of every kind; bounty abilities in upgrades and their variants,
with shares and stacking categories written every way (fractions, signs, padding, past 2^53 and 320 digits), factions
split by commas, spaces, tabs and bars, allies in any word, and runs of several against one faction. Books replayed
with owners, allies given or not, sources given again and in other cases; each player's share against factions asked
in any case and spacing; kills by killers of any team or none, worth 0, -0, below 0, infinite and not a number, with
bounties switched off and on; and numbers rounded away from zero. 3,964,300 checks, no difference, 311,614 kills
paying 36,021 players. Of 40 changes to the port, 39 were caught, each by the tests too; the one left cannot change a
result (a share's sum begun at -0, as every share is +0 or more). Summing the categories last first was caught by
half the runs of 2,000 only, as few kills meet three categories against one faction; the tests hold such a case. The
comparison is kept in `tools/compare` (`tactical-bounty`).

20,000 random battles through the reference's own `retreat.js`, 4,000 from each of seeds 11 to 15, on databases read by
its `loadGameData`: factions with retreat tags for both kinds of battle, now and then left out or not numbers, playable
or not in words of every kind; constants for the time allowed and the attrition, a blockade's too; types with
Retreat_Prevention_Ability and Retreat_Protection_Ability in any case, on or off from the start, their protection and
stacking categories written every way, made of others, named heroes, and units that run blockades. Coordinators for
space and land battles, campaign or not, naming factions or not, with up to five players of three teams, sides or
onlookers, played here or not, fielding up to six units each, some dead, some holding others; battles that fly out or
not, whose camera gives frames or none (0, below 0, fractional, not a number), with reinforcement points reached or not
and units kept anyway. Each case runs up to 60 steps: requests by a player, a faction, a script and a plan, every player
asked and each refusal's sound, cancels of both kinds, single steps and runs of up to 200, changes to what blocks a
side, to skirmish rules, to the campaign's disabled list and to which units live, and saves taken up again. Each call
the battle is given, each answer, the coordinator as saved after each step, and whether each type stops a retreat:
3,206,249 checks, no difference (seed 11 run again on the port as merged). 10,539 retreats began and 110,576 asks were
refused; 4,640 battles ended in a retreat, 2,696 after flights of 274,958 frames in all; 4,928 units were lost going and
6,561 went; 40,358 saves were taken up again. Of 58 changes to the port, 55 were caught: 26 by the crate's first tests,
27 more by the comparison (26 by its first 300 cases), one by the comparison once `request` no longer put its units each
once before `begin` did, and one by a test written after (a draw exactly at the chance keeps the unit); a test of a unit
carrying a hero was added for the change only the larger sets caught. The three left cannot change a result: two leave a
sound untrimmed where the database trims every value it reads, and one lets the AI's plans ask during a flight, which
only follows a side gone, after which none may retreat. The comparison is kept in `tools/compare` (`tactical-retreat`).
