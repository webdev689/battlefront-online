# Tactical

The rules both kinds of battle share: `crates/tactical`. So far the three that stand alone.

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

Claude's calls, for the owner to change:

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
