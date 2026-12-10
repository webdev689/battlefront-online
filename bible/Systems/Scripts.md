# Scripts

The game's script API, which its Lua calls: `crates/scripts`. The Lua machine itself is `lua` ([[Lua]]); what is
left of `lua.js`, `require` and engine objects passed to and from Lua, comes here, then the story and battle script
hosts that stand on it.

## The scripts' machine

`ScriptMachine` is `lua.js`'s `LuaVM`: the `lua` machine with the base, table, string and math libraries,
`math.random` drawing from the room's stream, and the engine's calls into it.

- **A script's globals** (`environment`): a table of its own whose metatable's `__index` is the machine's globals,
  with `_G` itself, a `require` of its own and the engine's values set in a record's order. A script's globals are
  kept in the registry with the scripts it has required, and freed together.
- **Running** (`run`): a script's compiled chunk, or its text compiled, named `@name`, run in its globals; its error's
  message where the error is text or a number. An error of any other value reads as none, as in the reference.
- **Calling** (`call`, `callRef`): a function of a script's globals by name, read through `__index`, or one the engine
  holds, called with the engine's values; its first result, "missing" where the name holds no function, or the error
  written as `tostring` writes it. `ref` holds a function by name.
- **Values** (`set`, `read`): set and read through `__index` and `__newindex`, as `lua_setfield` and `lua_getfield`.
- **Threads** (`thread`, `resume`): a thread of a function of a script's globals; its arguments are given on the
  first resume alone; a yield gives the last value yielded.
- **References** (`LuaRef`): a function the engine holds is kept in the registry. `sameRef` compares the functions,
  `free` lets one go now, and one the engine drops is let go at the machine's next call.

## Values across the bridge

`push` and `get`. The engine's values (`HostValue`) are what the reference's JavaScript holds: nil, booleans,
numbers, text, lists, records and held functions.

- **Into Lua**: a list becomes a table numbered from 1 and a record a table by its keys as text, in the record's order;
  nil sets nothing.
- **Out of Lua**: a function is held; threads read as nil. A table is a list where its keys are the numbers 1 to
  their count; an empty one is an empty list; any other is a record by its keys as JavaScript writes them
  (`String(1.5)` is `"1.5"`). Values under keys of other kinds follow a list's numbered values, in the table's order,
  and are dropped from a record. Tables deeper than six read as nil, so a table holding itself ends.
- **Records** keep their keys as a JavaScript object does: array indices (whole numbers from 0 to 2^32 - 2, written
  plainly) first, in ascending order, then the rest in the order each was first set.

## Require

Each script's `require` loads the game's scripts by name into its globals, once each (`requireFunction`). A name's key
is the name without a last `.lua` in any case, with `.` and `\` as `/`, in capitals. A script loaded gives what it
returned, or true for nothing; it is marked loaded before it runs, so one that requires itself, or failed, gives true.
A name not found raises "module 'name' not found".

## The engine's hash order

`crc32` and `EngineHash` are `enginehash.js`. `crc32` is zlib's CRC-32 over the low byte of each UTF-16 unit, as the
reference reads `charCodeAt`. `EngineHash` keeps ids in the order the original engine's hash table visits them, on
which the order story plots and events fire depends:

- An id's bucket is its CRC scrambled (`scramble`, one step of Park and Miller's generator on it with `0xdeadbeef`)
  and masked by the bucket count less one.
- Each bucket's entries sit together, in ascending CRC; a new entry goes into the first run of its bucket, moved back
  past those of greater CRC, or at the end when its bucket has none.
- An add that would put more entries than buckets grows the table: eight times while under 512, else enough for the
  size, rounded up to a power of two; every entry is placed again in the old order.
- An id added again is refused and keeps its place. The bucket count may be set, as a save sets it on an empty table
  so that its list added again keeps its order.

## Story flags

`StoryFlags` is `storyflags.js`: whole numbers of 32 bits kept by the CRC-32 of a flag's name in capitals, over its
UTF-8 bytes, in the order each key was first set. `set` keys by the name's first 31 bytes, as the original keeps a
flag's name, while `get` and `increment` key by the whole name, so a longer name set is not found again; the reference
does the same. Values are read as `parseInt`, not numbers as 0, and an increment wraps at 32 bits. A saved list is a
list of keys and values; a key given twice takes the later value in the earlier place.

## Story parameters

`story_parameter` is `storyenums.js`'s `STORY_PARAM`: the number a parameter's name in capitals stands for (what to
flash, slots, ship classes, regions). Rewards read 0 for a name it lacks.

## Where the reference departs from 5.0

The bridge follows 5.0 where Fengari departs from it, as the machine does ([[Lua]]):

- Text crosses as Lua's bytes, as the original engine's C strings do, where Fengari decodes UTF-8 and loses invalid
  bytes, eating the byte after a bad lead byte. Keys and module names in capitals are JavaScript's capitals where the
  text is UTF-8, and ASCII's where it is not.
- Numbers cross as doubles: Fengari refuses to push a whole number past 32 bits ("invalid argument") and wraps its
  sums.
- Errors carry no traceback: the reference adds one to a call's and a thread's error for its log.

## Claude's calls, for the owner to change

- Names and values are taken as text: the reference turns what it is given to text first (`String`, `parseInt`), and
  the callers that hand it numbers are not ported yet.
- The tables came first, then values and environments; engine objects (`member`, `fn`, `raw`, `Multi`,
  `engineLacksMethod`, light userdata) come next, as they need the machine to make userdata.
- `require` never waits: a room has every script at hand, where the reference yields while a browser fetches one.
- A reference the engine drops is let go at the machine's next call, where the reference lets it go when JavaScript
  collects it, at no fixed time; so a saved state holds the same registry on every machine.
- `set`, `read` and the calls read globals through two small Lua functions of the machine's own (`t[k]` and
  `t[k] = v`), so `__index` and `__newindex` run as Fengari's API runs them; an error in one reads as nil.
- `luaTrace`, the reference's log of every call, is a tool for debugging, and is not ported.

## Checked

Tested offline: `scripts-bridge` at seeds 1 to 3, 2,000 random cases each, through the reference's own `lua.js` on
its Fengari: scripts building tables of every kind of key and value, nested past six, holding themselves, functions
and holes, read back; the engine's values set and walked by Lua; functions called by name and by reference,
returning, failing and missing; references compared and freed; scripts required under every spelling, missing,
failing, requiring each other and themselves; threads resumed to their ends and errors. 55,802 checks, no
difference. Left out, as Fengari's own (above and [[Lua]]): whole numbers past 32 bits, invalid UTF-8, syntax
errors' and indexing nil's messages, 5.0's quotes, a number raised as an error with its position, tracebacks and a
dead thread resumed, which throws in the reference.

Twenty-three faults put in on purpose, each caught by seed 1's run: tables read one deeper; values under other keys
dropped from a list; a record with them made a list; an empty table a record; a list's last key not checked; array
indices not first; 2^32 - 1 an index; numbers written plainly to 1e20 (a panic); record keys pushed as numbers;
lists from 0; `.lua` cut in lower case alone; `.` kept in keys; a script not marked loaded before it runs; nothing
not made true; `_G` not set; a thread given arguments on every resume; its first yielded value given; references
the same only when one; never the same; a number error not a message; a thread's error read as its end; a call's
last result given; globals read raw. Four were first missed (numbers to 1e20, arguments on every resume, a number
error, the last result), and the cases were widened until each was caught.

`scripts-tables` at seeds 1 to 5, 5,000 random cases each, through the reference's own
`enginehash.js`, `storyflags.js` and `storyenums.js`: CRCs of text from ASCII names to any character; hash runs of up
to 1,000 steps, ids added with their own CRCs or any, added again, deleted, tables set to any bucket count at the
start and midway, the size after every step and the order after every step of a small table and every 25th of a large
one (1,095,079 adds, 249,668 deletes); flag runs restored from saved lists with repeated keys and long names' keys,
names set, read and incremented in any case and length, values whole, decimal, out of range or not numbers; and every
parameter by name. 9,461,849 checks, no difference. The reference's `test-engine-hash.mjs` cases came over as tests.

Thirteen faults put in on purpose, each caught by seed 1's run: CRCs over UTF-8 bytes; the scramble's correction off
by one; equal CRCs placed after; no break after a bucket's first run; growth eightfold below 256; growing one entry
early; the bucket count not set; flags keyed by 32 bytes; an increment keyed as `set` keys; capitals of ASCII alone; a
saved list's first value kept; not-numbers incremented by 1; a parameter's value changed. Three of these were first
missed (growth below 256, the break, the increment's key), and the cases were widened until each was caught.
