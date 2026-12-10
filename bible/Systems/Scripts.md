# Scripts

The game's script API, which its Lua calls: `crates/scripts`. The Lua machine itself is `lua` ([[Lua]]); what is
left of `lua.js`, `require` and engine objects passed to and from Lua, comes here, then the story and battle script
hosts that stand on it.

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

## Claude's calls, for the owner to change

- Names and values are taken as text: the reference turns what it is given to text first (`String`, `parseInt`), and
  the callers that hand it numbers are not ported yet.
- The tables come first, before the bridge, as they stand alone.

## Checked

Tested offline: `scripts-tables` at seeds 1 to 5, 5,000 random cases each, through the reference's own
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
