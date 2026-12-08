# Reading as the Reference Does

The reference reads its data with JavaScript, and the port must read every value the same. Rust's own functions
differ at the edges, so `crates/js` holds JavaScript's:

- `is_space`, `trim`: JavaScript's white space, which takes U+FEFF and leaves U+0085.
- `number`: `Number` of a text, the whole of it one number once its white space is trimmed: empty text is 0, a
  decimal number may have a sign, a fraction, an exponent or be `Infinity`, and a whole number after `0x`, `0o` or
  `0b` has no sign and is rounded to the nearest double, halves to even, as V8 rounds it. Anything else is NaN, where
  `parseFloat` reads what a text starts with.
- `parse_float`: the number text starts with, NaN for none; `5.e3`, `.5` and `Infinity` as JavaScript takes them.
- `parse_int`: base 10, the whole number text starts with, as JavaScript's number: rounded to the nearest double as
  V8 rounds it, infinite past the largest, -0 for a minus sign and zeros, and NaN for none.
- `parse_big_int`: what `BigInt` takes (`0x`, `0o`, `0b`, a sign only in decimal, empty text as 0).
- `windows_1252`, `utf16`, `utf8`: bytes as `TextDecoder` decodes them, its byte order mark dropped and broken
  sequences as U+FFFD.
- `min`, `max`: `Math.min` and `Math.max`, NaN when either number is, and -0 below +0.
- `hypot`: `Math.hypot` as V8 works it out: infinity where any number is, else NaN where any is, else the squares
  scaled by the largest, summed with Kahan's compensation.
- `round`: `Math.round`: halves toward +infinity, where Rust's go away from zero, and -0 for -0.5 up to 0.
- `sort_by`: `Array.prototype.sort` with a comparison, as V8 sorts: its TimSort step for step, gallops and all, so a
  comparison that is no order, as one against NaN is not, puts items where V8 puts them.

## How it was checked

When written, each was run against the reference's own functions on random input (`parseXML`, `parseFloat`,
`parseInt`, `BigInt`, `trim`, `TextDecoder`, `decodeNameFile`, `parseText`): 140,000 inputs over two seeds, no
difference. `sort_by` against V8 12.4's `sort` on 9,000 random lists, 6,252 of them 64 items or more, with NaN,
duplicates, runs that rise and fall, and a comparison answering by a hash of the pair: no difference. `hypot` against
its `Math.hypot` on 2,000,000 random lists of up to five numbers: no difference. `round` against its `Math.round`
on 4,000,000 numbers, halves, edges and random bits: no difference. The runs used Node and a scratch
harness, not kept in the repository; the crates' tests hold the cases that matter.

`number` is kept in `tools/compare` (`js-number`), against V8 12.4's own `Number`: decimal numbers with every part,
sign and exponent, up to 800 digits; the infinities and words almost them; whole numbers in every radix, often just
past a double's 53 bits with the tails that decide their rounding, runs of ones among them; white space of every
kind round them, and characters that are not; texts mangled by a character put in, dropped or doubled; and whole
numbers after a sign and zeros, of up to 30 digits and of 300 to 320. On each, `parse_float` and `parse_int` against
its `parseFloat` and `parseInt` too: 400,000 texts with seed 1, 1,200,000 checks, no difference. Of 11 changes to
`number`, all 11 were caught, and of 5 to `parse_int`, all 5.
