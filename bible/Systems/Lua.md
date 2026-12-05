# Lua

The machine that runs the game's Lua 5.0: `crates/lua`, our own ([[Lua Machine]], [[The Lua Machine Is Claude's
Call]]). It follows the reference's Lua (`lua.js` over Fengari, a Lua 5.3); where that departs from 5.0, it follows
5.0 ([[Porting]], step 7), and each such departure is listed here. Built so far: values, tables, and reading compiled
chunks.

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

## Compiled chunks

The game's scripts ship compiled by 5.0. The machine reads a chunk as 5.0 loads it (`lundump.c`), checks its code
as 5.0 does (`luaG_checkcode`), and will run it as it is, where the reference turns it back into source for Fengari
(`lua50.js`). A chunk refused is refused in 5.0's words, naming it.

Read as the reference reads them, beyond what 5.0 reads: version 0x51; a signature ending `p`, with a number more
after each function's line; true and false among the constants; numbers of 4 bytes, made doubles.

Where the reference departs from 5.0, the machine follows 5.0:

- A chunk written big-endian is read, where the reference refuses it.
- Bytes after the chunk are left unread, where the reference refuses the chunk.
- Refused, where the reference reads on unchecked: sizes in the header other than 5.0's, a test number in the header
  not 5.0's, a count below 0, upvalue names not one for each upvalue, and code 5.0 refuses: a register past 250, a constant,
  upvalue or function the function lacks, a jump out of its code, a test not followed by its jump.

Claude's calls, for the owner to change:

- A function using more registers than it counts runs with those it uses, where 5.0 refuses it. 5.0.0's compiler
  counts one too few for a `local function` inside a function (69 of 283 chunks compiled from random programs), and
  the reference, which checks no code, runs it.
- Refused, where 5.0 lets it through and would then read outside the function: no code, an operation past the 35,
  parameters past the 250 registers, the start of a `for ... in` jumping out of the code, and the chunk's own
  function asking for upvalues.
- Functions nest 200 deep at most, counting the chunk's own. What 5.0 compiles nests less deeply; 5.0's loader and
  the reference read deeper, until each runs out of stack.
- A count of locals, constants or functions larger than the rest of the chunk can hold is refused when the chunk
  ends, where 5.0 may first run out of memory making room for them.

## Checked

24,500 random programs of setting, reading and clearing keys (whole numbers, fractions, -0, large numbers, strings,
booleans, tables, nil and NaN), lengths, `next`, and walks by `pairs` and by `next` that clear, set and add keys as
they go, run by the reference's own Lua (its Fengari, with `pairsLua50`) and by the machine: no differences, but
`next` from NaN, where the machine gives 5.0's answer, checked against 5.0 itself, built from Lua's own source.

Compiled chunks: 1,743 chunks compiled by 5.0 from random programs, read and written back as 5.0 writes them, the same
to the byte, and read as the reference's `lua50.js` reads them, every count, constant, function and instruction the
same. About 22,000 damaged chunks judged by 5.0 and by the machine: the same verdict and message, but where listed
above, and where 5.0 says it expects version 5.0 at most and the machine 5.1. Against the reference on 5,490 damaged
chunks: every chunk both read is read the same; the machine refuses what the reference reads unchecked. Not checked
against a later 5.0 than 5.0.0, such as 5.0.3, which the game may have been compiled with.
