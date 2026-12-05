# Lua

The machine that runs the game's Lua 5.0: `crates/lua`, our own ([[Lua Machine]], [[The Lua Machine Is Claude's
Call]]). It follows the reference's Lua (`lua.js` over Fengari, a Lua 5.3); where that departs from 5.0, it follows
5.0 ([[Porting]], step 7), and each such departure is listed here. Built so far: values and tables.

## Values

A value is nil, a boolean, a number, a string, a table, a function, a userdata or a thread. Every number is a
double, as in 5.0. Strings and tables live in the machine's heap and a value names them by number, so a value is
plain data, copied freely and written into a save as it is. Each string is kept once, as 5.0 keeps it, so two strings
are equal exactly when they are the same one.

## Tables

A table keeps its keys in the order they were first set, as Fengari keeps them (`ltable.js`):

- `next` walks them in that order. A key set again keeps its place; a key removed and set again goes last.
- A key removed can still be walked on from, so a loop may clear the key it stands on, until a new key is set: then
  `next` from it is refused, as from a key never set.
- A nil key is refused, even to set nil, and so is NaN; neither finds a value.
- The length, `#t` in the reference (`luaH_getn`): a whole number n with t[n] set and t[n + 1] not, found by halving
  between 0 and one more than the count of keys. In a table with holes it may stop short of the first hole or go
  past it.

`pairs` walks a table as the reference's does (`pairsLua50`), as 5.0 walks its array part first: the whole numbers
from 1 to the length when the walk began, those set, in order; then the other keys in the table's order, passing over
those whole numbers. The walk's state is plain data, so a walk can be saved mid-way. A walk asked again after its
end begins its other keys anew, as the reference's does.

Where the reference departs from 5.0, the machine follows 5.0:

- A key keeps the form it was first set in: -0 stays -0, where Fengari makes it 0.
- `next` from NaN is an invalid key, where Fengari calls it a NaN index.
- What a table refuses is said in 5.0's words: "table index is nil", "table index is NaN", "invalid key for `next'".

Claude's calls, for the owner to change:

- Tables walk in the reference's order, not 5.0's own. 5.0 walks by hash, strings in an order that could be copied
  and tables and functions by their address in memory, which no other machine shares; the reference's order lets
  whole battles be checked against the reference.
- A table drops the slots of removed keys once they outnumber its keys, when a new key is set. Its order is kept.

## Checked

24,500 random programs of setting, reading and clearing keys (whole numbers, fractions, -0, large numbers, strings,
booleans, tables, nil and NaN), lengths, `next`, and walks by `pairs` and by `next` that clear, set and add keys as
they go, run by the reference's own Lua (its Fengari, with `pairsLua50`) and by the machine: no differences, but
`next` from NaN, where the machine gives 5.0's answer, checked against 5.0 itself, built from Lua's own source.
