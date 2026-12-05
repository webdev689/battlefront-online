# Game

What every rules crate stands on: `crates/game`.

## The random stream

`Random` is `simrandom.js`: four 32-bit words, the first three fixed and the fourth the seed, with fifteen draws
passed over once seeded. Each draw adds the first, second and fourth words, mixes the rest by shifts, a rotation
and sums, and gives the sum over 2³², from 0 up to but not 1. It counts its draws, and its state is read and set as
saves keep it; setting it leaves the count and the seed.

The reference holds one stream for the page, seeded from `Math.random`. Each room holds its own, seeded by its host
(the [[Port Map]]'s calls), so every machine draws the same numbers.

## Unit names

`UnitNames` is `unitnames.js`: GameConstants.xml's ShipNameTextFiles values pair types with files of names (read by
`text`'s `name_list`), and types naming one file, however spelled, share its list; a later pair for a type takes its
place. A deal shuffles each list once from its seed, with a generator of its own (Mulberry32 on the seed mixed with
`0x5bd1e995`) so that dealing never draws from the room's stream, then deals in order. A list run out starts again,
each further round's names carrying a Roman numeral: "Dauntless", then "Dauntless I".

- A deal runs through a whole conquest and its battles; a battle of its own starts another. A name asked for before
  a deal starts one with the room's seed.
- Its state is the seed and each list's file, next name and round; restored, each list's place is held within it.
- What a battle makes from a named unit's record (the unit, its squad's members, its fighters) takes that name with
  `take_name`, and the names those parts were dealt go back, newest first, so the deal keeps its order. The battle
  says which parts carry a name.

Claude's calls, for the owner to change:

- The room deals the names, where the reference deals them on the page alone and its battle workers keep none: the
  room holds every unit, and the original gives each its name as it is made.
- A saved deal's places are whole numbers of 32 bits, as the reference leaves them once read (`| 0`).

## The rule mode

`RuleMode` is `tacticalrules.js`'s mode: whether a battle is a campaign's, played by a skirmish's rules, and on a
corrupted planet. A campaign's prices and build lists apply to a campaign's battle not played as a skirmish
(`campaign_rules`). The reference holds one for the page; each room holds its own ([[Porting]]), and `tactical`
prices by it ([[Tactical]]).

## Checked

42,000 random scenarios through the reference's own `unitnames.js`, its lists read by `loadUnitNames`: files named
two ways, missing or empty, shared by types and replaced; deals, starts, saved deals restored and made-up ones, and
names taken by records with members and fighters, some named, some not. 817,628 operations, 71,088 names dealt: no
difference. 1,000 streams of `simrandom.js` seeded, drawn, saved and set: the same to the bit.
