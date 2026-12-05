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

## Survivors

`survivor_picks` is `survivors.js`: a dying object's Destruction_Survivors pairs types with chances. Each chance
above 0 adds to the total, its type's row kept when the type exists. The count is drawn from the room's stream
between Minimum_Destruction_Survivor_Count (1 if unset) and Maximum_Destruction_Survivor_Count, each cut to a whole
number; then each survivor's draw takes the first row whose sum it does not pass, or none when it passes the total.
An object whose table names no type that exists draws nothing.

## Combat modifiers

`CombatMods` is `combatmods.js`'s class: a unit's bonuses to defense, damage, health, shield, energy, speed, fire
rate, sight, range, ability recharge and build time, each from a source in a stacking category (a number; either
zero is one). In each category only the highest counts; the categories add in the order of their numbers, and the
sum is held to its kind's limits: defense at most 0.75; damage, shield and energy at least -1; health, speed, fire
rate, recharge and build time at least -0.99; defense, sight and range with no floor. A unit's side may hold modifiers too: for each category the higher
of the unit's and the side's counts, but never for speed, recharge or build time. What a kind multiplies by is one
more than its sum (`factor`). Setting a source's value to the one it holds (0 to -0 alike) changes nothing.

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

Claude's calls, for the owner to change:

- Sums are worked out each time, the unit's and the side's categories merged in order, where the reference keeps
  each until a modifier changes. Whether keeping them pays is measured with the room.
- A modifier's source is whatever the room names its givers by, where the reference tells sources apart by object.
- The side's modifiers are handed to each sum by its caller, where the reference keeps them with the unit.
- The curve is built once by its caller from the room's constants, where the reference keeps one for the page and
  builds it again when the constants change.
- An ability is given to the fire modes as whether it is on and its kind (`ModeAbility`), all they read of it.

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
