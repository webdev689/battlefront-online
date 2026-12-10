# Lua

The machine that runs the game's Lua 5.0: `crates/lua`, our own
([[Lua Machine]], [[The Lua Machine Is Claude's Call]]). It follows the reference's Lua (`lua.js` over Fengari, a
Lua 5.3); where that departs from 5.0, it follows 5.0 ([[Porting]], step 7), and each such departure is listed here.
Built so far: values, tables, reading compiled chunks, running and writing them, compiling source, whole states saved
and restored, garbage collected, and the base, coroutine, table, math and string libraries.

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
- A table holds its slots in order and finds a key three ways. The keys 1, 2, 3 and on, set in that order from its
  first slot, are found by their number, as 5.0 finds those in its array part. Up to 8 other slots are looked
  through. Past 8, an index of the other slots by their keys' hashes is kept, never walked, so any hash serves. A
  table that has lost no key and has 8 other slots or fewer keeps no index: 64 bytes and 32 for each slot.

## Compiled chunks

The game's scripts ship compiled by 5.0. The machine reads a chunk as 5.0 loads it (`lundump.c`), checks its code
as 5.0 does (`luaG_checkcode`), and will run it as it is, where the reference turns it back into source for Fengari
(`lua50.js`). A chunk refused is refused in 5.0's words, naming it.

Read as the reference reads them, beyond what 5.0 reads: version 0x51; a signature ending `p`, with a number more
after each function's line; true and false among the constants; numbers of 4 bytes, made doubles.

Where the reference departs from 5.0, the machine follows 5.0:

- A chunk written big-endian is read, where the reference refuses it.
- Bytes after the chunk are left unread, where the reference refuses the chunk.
- Refused, where the reference reads on unchecked: sizes in the header other than 5.0's, a test number in the header not
  5.0's, a count below 0, upvalue names not one for each upvalue, and code 5.0 refuses: a register past 250, a constant,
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

## Running chunks

The machine runs a chunk's 35 instructions as 5.0 runs them (`lvm.c`, `ldo.c`, `ltm.c`, `ldebug.c`), where the
reference turns the chunk back into source and runs that on Fengari (`lua50.js`). A call is a record in the thread,
not a call in Rust, so a thread can stop at a yield and be written into a save; natives, the host's functions, run at
once and return, yield, or ask for a protected call. Errors are raised in 5.0's words, with its positions (`story:3:`)
and its names for what failed (global `` `f' ``, field, method, local). `^` calls the global `__pow`, as 5.0's
does, which the math library gives.

The reference's translation is mended in our fork to run as 5.0 runs
([[The Reference's Lua Translation Is Mended]]). As written, `lua50.js` left a register unset when one instruction
took its value, so a second read found nil and every numeric `for` 5.0 compiles failed; closed no upvalues
(`OP_CLOSE`), so closures made in a loop shared one local; moved a `for`'s index on its last turn too; and gave all
of `(f())`'s results in a list's last place.

Where the reference departs from 5.0, the machine follows 5.0; each is Fengari's own, as 5.3 does it:

- Errors in 5.0's words and positions, where the reference gives Fengari's, with lines of the translated source.
- No thread yields from beneath a protected call, a metamethod or a step of `for ... in`, which 5.0 makes calls of
  C ("attempt to yield across metamethod/C-call boundary"), where Fengari lets a yield cross some of them.
- A string is read as a number only in decimal (below), where Fengari reads `"0x10"` as 16.
- Every number is a double. Fengari's whole numbers are 32-bit integers that wrap (`65536 * 65536` is 0), and it
  writes a whole number that is not one of them with `.0` (`6 / 2 .. ""` is `"3.0"`), and infinity as `Infinity`.
- A string has no metatable, so `("x").k` fails, where Fengari gives strings the string library.
- `__eq`, `__lt` and `__le` are called only when both sides have the same one, where Fengari calls either side's.
- `error` given a number makes it a string, with its position as for a string, where Fengari keeps the number.

Claude's calls, for the owner to change:

- As 5.0 read numbers on the game's own machine, a 32-bit Windows: no hexadecimal, `inf` or `nan` in a string read as
  a number, which Microsoft's `strtod` of the time is taken not to have read (unchecked), where glibc's reads them.
  Numbers are written as glibc writes them: a last digit halfway goes to the even one, and infinity and NaN are `inf`,
  `-inf` and `nan`, which Microsoft's library wrote otherwise. NaN is `nan` whatever its sign, where glibc writes
  `-nan` for one with its sign set, as `0/0` gives.
- `for k, v in t` over a table walks it with the global `pairs`, as the reference's translation does (`__iter`), so
  in the reference's order; 5.0 walks it with the global `next`.
- A list is set first to last, as the reference's translation sets it; a function's extra arguments, `arg`, are set
  `n` first, then last to first, as the reference's `{ n = select("#", ...), ... }` sets them.
- A run from the host stops after 50,000,000 of 5.0's instructions, with the reference's words ("script ran too long
  without yielding"); once stopped, each instruction after fails too, so a protected call cannot go on past it. The
  reference counts 50,000,000 of Fengari's instructions, those of its translated source, so its limit falls
  elsewhere.
- Code a damaged chunk may hold that reads the stack's top below its own registers reads no values there, where 5.0
  reads outside its stack.
- A thread's calls nest 4,096 deep ("stack overflow"), as 5.0's `LUA_MAXCALLS`, and natives calling back into the
  machine 200 ("C stack overflow"), as `LUA_MAXCCALLS`. Calls through metamethods, `pcall` and steps of `for ... in`
  nest as any call does, where 5.0 counts them as calls of C and stops them at 200.
- `rawget` and `rawset` take their key and value from the arguments in place, as 5.0.3 fixed them; 5.0.0 to 5.0.2
  take them from the last arguments given, so `rawget(t, "a", "b")` reads `t.b`.

## Compiling

The machine compiles a chunk's source as 5.0.3's compiler does (`llex.c`, `lparser.c`, `lcode.c`): the same function,
instruction for instruction, so it is written out by `string.dump` the same to the byte, and every syntax error in
5.0's words, with the chunk's name, the line and what it is near. The game's scripts ship compiled; source comes
from `loadstring` and from mods. 5.0's limits are kept: 200 locals in a function, 32 upvalues, 100 parameters, 250
registers, 262,143 constants, and expressions and blocks nested 200 deep, the chunk's own block one of them. A
compiled function is checked as a chunk read is (`luaG_checkcode`) before it runs.

Where the reference departs from 5.0, the machine follows 5.0: the reference compiles source with Fengari, so 5.3's
syntax (`#`, `//`, `goto`, hexadecimal numbers, `...` as a value) and its messages.

Claude's calls, for the owner to change:

- The code generator is 5.0.3's (`lcode.c`), where the machine's calls follow 5.0.2. 5.0.2's gives the wrong value
  for some mixes of `not`, `and` and `or` with a constant (72 of 4,000 random programs): `not ((a and not b) and
  nil)` is 1 where `a` and `b` are 1. 5.0.3 mended it; the two read source the same (`llex.c` and `lparser.c` are
  unchanged).
- Past 262,143 constants, "constant table overflow" is given as `loadstring`'s message, plainly. 5.0 raises it as an
  error of the run, so an `xpcall` handler around the `loadstring` is called on it first.
- `require` comes with the engine ([[Scripts]]): the reference gives each script's globals a `require` of its own that
  loads the game's scripts by name (`requireFunction`), where 5.0's searches `LUA_PATH` for files.

## Saved states

A machine's whole state is written as bytes and read back (`save`, `restore`): its heap, every thread, suspended ones
in the middle of their calls, and each native, named by its name. The reference does it by walking Fengari's objects
(`luapersist.js`). Everything keeps its place, so a restored value names what it named, `tostring` writes a table as
it did, and a restored state saves as the same bytes. Natives are found by name among those of the machine restored
into, so the host opens the same libraries first; that machine keeps its own `math.random` source, run limit and
output. A state is saved and restored between runs, never from a native.

A state may come from anywhere, so all of it is checked before the machine takes any of it: every place and count,
each function's code as a chunk's is checked, each table's keys, and each thread as a state between runs leaves it.
The thread last to run is running, with no calls under way; every other is dead, not begun, or suspended where it
yielded, each of its calls made by a `CALL` of the one below. A damaged state is refused whole.

Claude's calls, for the owner to change:

- The format is the machine's own: places and counts in LEB128, numbers as their 8 bytes. A change to it is a new
  signature, so an older state is refused rather than misread; carrying saves across formats is `saves`' work, as
  `savegame.js` upgrades its own.
- The whole heap is saved, with what scripts no longer reach until it is collected: a host wanting the least
  collects first. The places the collector freed are kept free, and its count of bytes kept, so a restored state
  makes the same places and collects when the saved one would.
- A native that makes functions of another (`pairs`, `gfind`, `coroutine.wrap`) keeps the other as a function, not as
  its place among the machine's natives, which another machine need not share.
- Two natives of one name are refused when a state calls either, as a save could not tell them apart.
- Engine objects in a state come with the bridge to the engine. The reference names the values there when a script
  began (the libraries, the engine's functions) by their path from the globals rather than saving them, and saves a
  value it cannot name as nil, listing it.

## Collecting garbage

What scripts no longer reach is collected as 5.0 collects it (`lgc.c`): whole, never part-way, once the bytes in use
reach twice what was live after the last collection, or when `collectgarbage` asks. What the running threads, the
registry and the machine's own tables reach is kept, and the rest freed. A weak table, its metatable's `__mode` a
string holding `k` or `v` before any zero byte, loses the entries whose keys or values only it reaches; a string is
never weak, and a value its weak key no longer reaches outlives one collection, as 5.0 has no ephemerons. A thread
freed leaves its closures their values. The lengths `table.setn` keeps are held in a table of weak keys, as 5.0's.
The host keeps values between runs by number and releases them (`keep`, `release`, as `luaL_ref` and `luaL_unref`),
as the reference keeps its references to Lua's values.

Where the reference departs from 5.0, the machine follows 5.0: Fengari leaves collection to JavaScript, which keeps
every entry of a weak table, and `gcinfo` and `collectgarbage` there give 0.

Claude's calls, for the owner to change:

- The bytes counted are about what 5.0 built for 32 bits takes for each part, not what Rust allocates, so every
  machine collects at the same moments; `gcinfo` gives these, as kilobytes in C's `int`.
- What is made next takes the lowest place freed, so a run makes the same places each time, and `tostring` names
  them alike.
- A collection runs only where no native holds values on Rust's stack that it cannot see: within a chunk's code at
  5.0's moments (a table, a closure or a concatenation made), as a native returns, and within a coroutine resumed
  from Lua, as in 5.0. Within a function a native calls (`table.sort`'s order, `gsub`'s replacement, a metamethod
  `tostring` calls), it waits until the native returns.
- A call or resume from the host holds what it was given until it returns, and what it gives back stays until the
  next run; any other value the host holds may be freed by a run, unless kept.
- A thread ended by an error keeps nothing on its stack, where 5.0 keeps what its calls held when the error came.
- No `__gc`: 5.0 calls it only for userdata, whose metatables only the host sets ([[Lua#Userdata]]), and it sets none.

## Limiting memory

The host may set a limit on the bytes in use (`set_memory_limit`), counted as the collector counts them. A script
that would hold more meets 5.0's "not enough memory" (`LUA_ERRMEM`), as 5.0 built for 32 bits does where its
allocator fails, rather than the room failing: `pcall` catches it, `xpcall` gives it without calling its handler
(5.0 throws it past `luaG_errormsg`), a thread that meets it ends with it, and a call from the host fails with it,
marked as for want of memory. With no limit set, nothing changes. The reference sets none: in Fengari a script
takes what JavaScript gives it, and where JavaScript fails, Lua is given no error of its own (`luaD_rawrunprotected`
with no `atnativeerror`, which the reference does not set).

Claude's calls, for the owner to change:

- Where 5.0 fails the allocation itself, the machine makes what passes the limit and raises the error at the next
  instruction or as a native returns, once a collection leaves the bytes in use past it. Strings a script can make
  long are refused before they are made, as 5.0 refuses them: those written in a buffer (`string.rep`, `..`,
  `table.concat`, `format`, `gsub`, `upper`, `lower`, `char`, `dump`) though the string is held already, and those
  cut from another (`sub`, captures) unless it is. What else passes is small: a table's slot, a function, a stack
  grown for at most 2,048 values (24 KB counted).
- A collection is due by the time the limit is reached: at twice what is live, as in 5.0, but no later than the
  limit; where what is live leaves less than a sixteenth of it, at a sixteenth of the limit past what is live.
- A run that meets the limit, or begins past it, has a sixteenth more to handle the error, until a collection
  leaves a sixteenth of the limit free: in 5.0 the allocation that fails leaves room for smaller ones by chance.
- What the error let go is collected where it is caught, or at the next instruction outside a native, before it is
  met again. Each collection the limit forces before one is due counts a step of the run for every 16 bytes live,
  so a script meeting the limit over and over runs out of time rather than collecting for ever.

## Userdata

The host makes userdata (`new_userdata`), as 5.0's C API makes them: each holds a number of the host's and a
metatable the host gives, and is compared by identity, may key a table, and is read, called, compared and written
through its metatable (`__index`, `__newindex`, `__call`, `__eq`, `__tostring`) as 5.0 does. Lua cannot set a
userdata's metatable: `setmetatable` takes tables alone, as 5.0's does. A userdata keeps its metatable from the
collector, is collected once nothing reaches it, and leaves weak tables then; a saved state keeps each with its
number and metatable.

The reference's engine objects are Fengari's light userdata, which share one metatable; 5.0's light userdata have
none, so the port's are full userdata ([[Scripts]]).

Claude's calls, for the owner to change:

- A userdata counts 20 bytes to the collector: 5.0's header for 32 bits and the engine's pointer.
- The format of saved states is new with userdata (its signature names it), so a state saved before is refused.

## The host

The host gives its natives a value of its own (`set_host`), which a native reaches through the machine (`host`): the
files `require` loads, the engine a script's calls reach ([[Scripts]]). It is the host's, not the state's: a saved
state does not hold it, and a machine restored into keeps its own.

## Libraries

The base library is 5.0.2's (`lbaselib.c`, with `lauxlib.c` for its checks and errors), the coroutine library within it:
every function but `require`, which the engine will give (below), and `loadfile` and `dofile`, which the reference's
sandbox takes away. `loadstring` compiles its string (above), or reads it as a compiled chunk where it begins with a
chunk's escape byte, refused in 5.0's words, naming it as `luaU_undump` does; the chunk finds its globals in the running
thread's table, as `lua_load` gives it, not its caller's. `print` writes to the machine's output, which the host takes
(`take_output`), as `fputs` writes: a piece at a time, each as far as its first NUL. `xpcall`'s handler is called where
the error was raised, and one that fails is called again on its own error until 5.0's count of calls of C runs out
("error in error handling"). A thread that failed is dead, as 5.0.2 has it.

The table library is 5.0.2's (`ltablib.c`). A list's length is its field `n` if that is a number not below 0, else
the one `table.setn` gave it, else its values counted to the first nil (`luaL_getn`); every function reads and
writes the list raw. `table.sort` is 5.0's quicksort, so equal values, and the values an order that is not one
leaves, come out where 5.0 put them.

The math library is 5.0.2's (`lmathlib.c`), its functions `libm`'s, with `__pow` for `^`, a function of its own as in
5.0. `math.random` takes each number from a source the host gives when it opens the library (`open_math`), as the
reference's draws from the room's seeded stream, and scales it as 5.0 does, a draw taken before the arguments are
checked. `pow`, `atan2`, `mod` and `ldexp` check their second argument first, as C's compilers evaluate a call's
arguments, gcc's (checked) and 32-bit Windows' (not).

The string library is 5.0.2's (`lstrlib.c`), all twelve functions. Its places are C's `long`, 32 bits on the game's
Windows, and its letters and classes C's own locale's. A pattern ends at its first zero byte, and one with none of
`^$*+?.([%-` is searched for as plain text. `string.format` writes each item as glibc's `printf` does (below), cut at
its first zero byte as 5.0 adds it by C's length. `string.dump` writes a 5.0 chunk as the game's machine wrote one
(`write_chunk`): little-endian, C's `int` and `size_t` of 4 bytes and numbers of 8; it dumps the last argument, as
5.0 does, though it checks the first.

Where the reference's library departs from 5.0, the machine follows 5.0; each is Fengari's 5.3 or the reference's
`COMPAT` shims:

- `getfenv` and `setfenv` reach a function's table of globals, or a call's by level, `__fenv` guarding it; the
  reference's `getfenv` gives `_G` and its `setfenv` does nothing.
- `ipairs` steps a list raw, with the global `ipairs`, where Fengari's reads through `__index`.
- `unpack` takes the table alone and its length as `table.getn` does (`n`, cut as C casts it, if not below 0, else
  the values counted); the reference's takes a first and last place and uses `n` as it is.
- `tonumber` in another base reads as 32-bit Windows' `strtoul` (below), where Fengari gives `-ff` in base 16 as
  -255.
- `assert` gives its first value alone, and its message must be a string; Fengari's gives them all and raises any
  value.
- `xpcall` calls its function with no arguments and takes any handler, one that is no function failing only on an
  error ("error in error handling"); Fengari passes the rest on and refuses such a handler at once.
- `coroutine.create` takes a function of a chunk alone; a thread waiting on one it resumed is "suspended", not
  "normal"; a wrapped thread's number error is made a string with where its caller stands; no `running` or
  `isyieldable`.
- `tostring` writes a table, function or thread as `table: 0012FF7C`, eight digits, where Fengari writes `0x` and a
  count.
- `_VERSION` is "Lua 5.0.2", and 5.3's own functions (`select`, `rawlen`, `load` and the rest) are not given.
- The table library goes by the length above; the reference's `table.getn` is `#t`, and its `table.setn` does
  nothing.
- `table.insert` at a place past the end makes that the end, and `insert` and `remove` set the length they leave;
  Fengari's `insert` refuses a place outside 1 to one past the end, and more than three arguments, and the
  reference's `remove` leaves `n` as it was.
- `table.concat` goes to the list's length where its last place is 0 or not given, checks the separator before the
  table, and refuses a value but a string or number as "table contains non-strings"; Fengari's takes 0 as 0.
- `table.foreach` walks by `next` and `table.foreachi` reads raw; the reference's walk by `pairs` and read `t[i]`
  through `__index`, taking any value as the function. Fengari's `insert`, `concat` and `sort` read and write
  through metamethods.
- `table.sort` takes the middle place as its pivot, always, and checks its order function however short the list.
  Fengari's picks pivots by `Math.random` after a lopsided partition, so equal values can come out in another order
  each run, and checks an order that is not one otherwise: 5.0's can run on for ever, until the run limit.
- `math` has 5.0's functions, `mod`, `pow`, `atan2`, `log10`, `frexp` and `ldexp` among them, where Fengari has
  5.3's (`fmod`, `modf`, `huge`, `tointeger` and the rest) and the reference makes `mod` its `fmod`, which refuses
  to divide a whole number by 0 where 5.0 gives NaN. Fengari's `^` is 5.3's own, JavaScript's `Math.pow`, which
  gives NaN for 1 to a NaN and for 1 or -1 to an infinity, where C's gives 1.
- `math.random` cuts its bounds as C casts them and refuses a third argument; Fengari's refuses a bound with a
  fraction and takes no notice of a third.
- `string` has 5.0's functions, where Fengari has 5.3's (`match`, `gmatch`, `reverse` and the rest), and `gfind` is
  5.0's own, where the reference makes it 5.3's `gmatch`. Fengari's `gmatch` and `gsub` skip an empty match where a
  match ended, so `string.gsub("abc", "%w*", "-")` is `"-"`, where 5.0 gives `"--"`.
- `gsub` takes a string or a function, `%0` and a capture the pattern lacks are "invalid capture index", and a
  function's answer that is no string or number is left out with its match. Fengari's takes a table too, `%0` and a
  lone `%1` as the whole match, keeps the match for `nil` or `false`, and refuses any other answer.
- In a pattern, an escaped byte past 127 is never itself, as C's signed `char` has it; Fengari's is.
- `string.format`'s `%s` takes a string or number and cuts it at its first zero byte; Fengari's takes any value by
  `tostring`, keeps a long or plain one whole and refuses one with zeros otherwise. `%c`, `%d` and `%i` cut a number
  as C's `int`, and `%o`, `%u`, `%x` and `%X` as its `unsigned int`; the reference's shim cuts a fraction toward 0.
- `string.char` refuses a byte out of range as "invalid value", and `format` an option as "invalid option to
  `format'", where Fengari's says "value out of range" and names the option.
- `string.dump` writes a 5.0 chunk, where Fengari's writes 5.3's.

Claude's calls, for the owner to change:

- 5.0.2's library, the release the machine's calls follow, but for `rawget` and `rawset` (above).
- `tonumber` in a base but 10 reads as 32-bit Windows' `strtoul` does, from Microsoft's published source (unchecked
  on Windows itself): too large a number is 4294967295, and a minus sign wraps it round, so `"-100000000"` in base
  16 is 1. 64-bit `strtoul`, as 5.0 built here has, reads past 4294967295.
- `tostring`'s eight digits are the value's place in the heap, so two live tables never share them.
- `newproxy`, which 5.0 has but does not document, is left out, as the reference has none.
- "C stack overflow", when a failing `xpcall` handler runs 5.0's count out, has no position, where 5.0 gives the
  handler's line if it failed in its own code.
- Each value the table library's functions step over, and each comparison `table.sort` makes, counts a step of the
  run, so a length set far past a list's end, or a sort that runs on for ever, meets the run limit; 5.0 counts no
  steps in C. Places are C's `int`, and where 5.0's sums of places overflow, undefined in C, they wrap, as 32-bit
  Windows' do.
- The math library's functions are `libm`'s, where 5.0 took the platform's, so that every machine gives the same
  bits (Agree to the Bit, [[Rules]]). On 200,000 random arguments `libm` is within a last bit of glibc's (two for
  `log10`) on 1 to 11 in 100 of them, and of V8's, which the reference takes, the same for `tan`, `asin`, `acos`
  and `atan` and within a last bit (two for `log10`) on up to 6 in 100; `sqrt`, `floor`, `ceil`, `abs`, `mod`,
  `frexp` and `ldexp` agree with glibc on every one.
- `math.randomseed` checks its argument, as 5.0 does, and changes nothing, as the reference's does: the stream is
  the host's, seeded once.
- A match goes at most 200 calls deep ("pattern too complex"), as 5.1's and Fengari's do, where 5.0's goes as deep
  as C's stack.
- A pattern ending in `%` is "malformed pattern (ends with `%')", the message 5.0 means: 5.0's error writer has no
  `%'`, so it writes the message wrong in every 5.0 release.
- `string.format`'s flags end at the format's end or a zero byte, as 5.1 mended it; 5.0 reads past the format's
  end, so a lone `%` is undefined. Items are written as glibc's `printf` writes them, an exponent of two digits,
  where Microsoft's of the time wrote three; NaN is `nan` whatever its sign, as `tostring` writes it.
- Each copy `string.rep` makes, each step of a match, each place a plain search tries and each byte `string.dump`
  writes counts a step of the run, so none holds the machine past the run limit.

## Checked

24,500 random programs of setting, reading and clearing keys (whole numbers, fractions, -0, large numbers, strings,
booleans, tables, nil and NaN), lengths, `next`, and walks by `pairs` and by `next` that clear, set and add keys as
they go, run by the reference's own Lua (its Fengari, with `pairsLua50`) and by the machine: no differences, but
`next` from NaN, where the machine gives 5.0's answer, checked against 5.0 itself, built from Lua's own source.

Compiled chunks: 1,743 chunks compiled by 5.0 from random programs, read and written back as 5.0 writes them, the same
to the byte, and read as the reference's `lua50.js` reads them, every count, constant, function and instruction the
same. About 22,000 damaged chunks judged by 5.0 and by the machine: the same verdict and message, but where listed
above, and where 5.0 says it expects version 5.0 at most and the machine 5.1. Against the reference on 11,150 damaged
chunks: every chunk both read is read the same; the machine refuses what the reference reads unchecked. 5.0.1, 5.0.2
and 5.0.3 load and check chunks with 5.0.0's code (`lundump.c` and `ldebug.c` are unchanged).

Running: 12,200 random programs compiled by 5.0.0 (arithmetic and concatenation on numbers, strings and the rest,
comparisons, numeric and generic `for`, `while` and `repeat`, closures in loops, varargs, multiple results, lists past
32, metatables and their metamethods, methods, `pcall` and `error`), run by 5.0.0 and by the machine, printing what
each gives and how it ends: the same, messages and positions included, but for two walks of a table by hash. 5.0.0
was built to read numbers as the Windows one did. 9,000 random programs each compiled and run by 5.0.1, 5.0.2 and
5.0.3, built from lua.org's releases: the same as the machine, every one. The game came out before 5.0.3 (June 2006).
68,500 damaged chunks the reader accepts, each run to a limit: no failure of the machine itself.

Libraries: 580 programs written to reach each function's edges (types, lengths, bases, levels, tail calls, handlers
that fail, threads dead, running and waiting, too many values, yields across calls), run by 5.0.2 and by the
machine: the same, messages, positions and output included, but `tonumber` past 4294967295, where 5.0 built here
reads 64-bit numbers (above). 60 more on `xpcall` handlers failing up to 230 times from three depths: the same but
the one position listed. 8,288 random programs of threads, protected calls, handlers, errors and levels, wrapped
threads, `getfenv`, `ipairs` and `unpack`: the same, every one. The table library: 56 programs written for its
edges, the same but NaN's sign (above); 18,000 random programs of sorts (numbers, strings, records sorted by a key,
orders that count or list their comparisons, orders that are not one, `<=`) and of inserts, removes, lengths set
and taken, and `concat` over places in and out of the list: the same, every one. 35 of them are sorts that run on for
ever in 5.0, and both stop at the limit, 5.0.2 given the same 50,000,000 instructions. The math library: 24
programs written for its edges, the same but `exp(1)` and `tan(1e22)`, a last bit of `libm`'s; 10,000 random
programs of the functions C gives exactly, with arguments of every kind and `random` given the stream 5.0's `rand`
gives: the same, every one. The string library: 44 programs written for its edges, the same but the three listed
above (NaN's sign, the `%'` message and a lone `%`), and `string.dump` the same to the byte; 24,000 random programs
of `find`, `gsub` (with strings, functions and limits), `gfind`, `format` (every option, flags, widths and
precisions, numbers of every size) and the rest, patterns of classes, sets, captures, `%b`, `%f`, anchors and
repeats over small alphabets with zero bytes and bytes past 127: the same, but one `%'` message.

Compiling: 1,900 random programs (157 of them refused), 6,000 sources made by mangling programs and tokens at
random (about 4,850 refused, in more than 40 messages, nesting near the limits among them) and 4,000 random mixes of
`not`, `and` and `or`, compiled by 5.0.3 and by the machine: the same to the byte, chunk or message, every one; by
5.0.2 the same but 72 of the mixes (above). The library programs above, compiled by the machine rather than by 5.0,
run the same. Huge sources (a jump too long, too many constants, 300 arguments): the same. `loadstring`: 99
programs written for its edges, run by 5.0.3 and by the machine: the same, but a chunk of version 0x51, which the
machine reads (above), and the run limit's position, which the 5.0 run raises from a hook.

Saved states: 2,300 random programs whose state lives between calls (threads suspended deep in calls and loops,
walks of `pairs` and `gfind` part-way, upvalues open on suspended threads, keys removed mid-walk, environments of
their own, `loadstring` and `string.dump` functions, `table.setn` lengths, `math.random`), each called 25 times
straight and again with its state saved and restored into a fresh machine before each call: the same, every one,
and every restored state saved as the bytes it came from. 100,000 damaged copies of their states: 81,940 refused,
each saying what was wrong, and 18,060 restored and run on, none a failure of the machine.

Collecting: 5,300 random programs of tables, functions and strings held strongly, in weak tables of each mode, in
closures and in suspended threads, with holds dropped and collections asked for part-way, run by 5.0.2 and by the
machine: what each weak table held, entry by entry, the same, every one. The 2,300 saved-state programs again, once
as they run and once collecting before each call on both paths: the same, every one. The library programs above:
the same as before collection came. A program making a million tables and strings runs in 13 MB where it took 500 MB
with collection off, and 2.8 times as fast; one holding 200,000 live tables runs 9 in 100 slower.

Numbers as text, written the faster way: the same text as before on 30,000,000 numbers, of random bits, decimals
of every scale, whole numbers, and each side of every power of ten. A whole number is written in 25 nanoseconds
where it took 365, any other in 142 where it took 306; `'k' .. i` runs in 0.32 microseconds where it took 0.72,
the rest making its two strings.

Limiting memory: 20 probes of each way to meet the limit (tables, threads, long strings and copies, handlers,
garbage collected under it), run by 5.0.2 built with an allocator that fails past a limit and by the machine: the
same, every one. The machine, library, weak-table and saved-state programs with no limit: the same as before, every
one. The 10,535 library programs under limits 2, 8, 30 and 120 KB past what each began with: no failure of the
machine; each run ending no more than a sixteenth past its limit but five whose stack grew 24 KB at once; and each
that printed no "not enough memory" printing what it printed without a limit, the places its tables took set
aside, but two that print only how many values a thread gave back, there "not enough memory". 714,000 damaged
copies of the 2,100 saved-state programs' states, restored and run under a 64 MB limit: none a failure of the
machine, each corpus in under a minute. Without a limit, one whose script doubles a string asked for 1.3 GB within
the run limit's steps, which ended the process: a room's machine needs its limit set.

Tables as held now: 60,000 random sets, removals, walks, lengths and reads, in runs from 1 and at random, against a
plain list kept in order: the same, every one (a test). The 12,200 machine programs, the library programs, the
weak-table programs and the 2,300 saved-state programs, plain and collecting: the same as with tables held in hash
maps before, every one. 41,000 random programs of table operations, run by the reference's own Lua: the same but
`next` from NaN, worded as 5.0 words it; 17,000 of them the same as the tables before, line for line.
200,000 tables of one entry take 30 MB where they took 87; a table of 2,000,000 whole-number keys and 200,000
strings, filled, walked and read, runs in 0.9 seconds where it took 3.6, in 96 MB where it took 209.

The reference, on the same 12,200 programs, messages set aside: as written, the same as 5.0.0 on 5,519; mended, on
10,999. Of the other 1,201, 1,117 differ as Fengari does when it runs the program from its source, and the 84 left,
each looked at, are Fengari's too: listed above, or `pow`'s last digit.

Userdata: tested offline through the crate's tests (`tests/all/userdata.rs`): read, called, compared and written
through their metatables, as keys, refused by `setmetatable`, collected from weak tables, keeping their metatables,
their places made again, and saved and restored to the same bytes. Seven faults put in on purpose, each caught: no
metatable for a userdata; its metatable not kept; it left in weak tables; `__eq` not asked; its metatable or number
not saved; its place not freed. Two were first missed (the metatable kept, the place freed) until a test was added.
