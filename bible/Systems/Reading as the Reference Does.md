# Reading as the Reference Does

The reference reads its data with JavaScript, and the port must read every value the same. Rust's own functions
differ at the edges, so `crates/js` holds JavaScript's:

- `is_space`, `trim`: JavaScript's white space, which takes U+FEFF and leaves U+0085.
- `parse_float`: the number text starts with, NaN for none; `5.e3`, `.5` and `Infinity` as JavaScript takes them.
- `parse_int`: base 10, the whole number text starts with.
- `parse_big_int`: what `BigInt` takes (`0x`, `0o`, `0b`, a sign only in decimal, empty text as 0).
- `windows_1252`, `utf16`, `utf8`: bytes as `TextDecoder` decodes them, its byte order mark dropped and broken
  sequences as U+FFFD.
- `min`, `max`: `Math.min` and `Math.max`, NaN when either number is, and -0 below +0.
- `sort_by`: `Array.prototype.sort` with a comparison, as V8 sorts. Below 64 items it is V8's own steps, so a
  comparison against NaN orders as V8 orders; longer lists are sorted stably, which is V8's order when the comparison
  is consistent.

## How it was checked

When written, each was run against the reference's own functions on random input (`parseXML`, `parseFloat`,
`parseInt`, `BigInt`, `trim`, `TextDecoder`, `decodeNameFile`, `parseText`): 140,000 inputs over two seeds, no
difference. The run used Node and a scratch harness, not kept in the repository; the crates' tests hold the cases
that matter.
