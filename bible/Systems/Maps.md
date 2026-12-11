# Maps

How the port reads the game's TED map files: `crates/maps`, ported from the reference's `ted.js`.

A map is a list of chunks, laid out as a model's are ([[Models]]), read with the same chunk reader. A map names its
objects' and markers' types by the CRC-32 of the name in capitals, and its environments name their skies; each is
found in the object database ([[Object Database]]) and given as its place among the database's types. One not there
is left out, as the reference leaves it out.

## Headers

What the game reads of a map without reading it all, from the first bytes of its file:

- `parse_map_header`: the mini chunks of the file's first chunk, when its type is 0: the kind (1 land, 2 space), the
  players, a third number whose meaning the reference does not know (a skirmish map has it not below 0), the title's
  text, the planet, the tag in capitals (`CONTROL` in it marks a map of capturing points) and whether it is a
  player's own map. A file without the header reads as the defaults: no kind, one player.
- `parse_map_players`: the players alone; none when the header's size has its top bit, which the header's reader
  drops.
- `parse_map_marker_header`: the markers the galactic base layout places structures and companies by, each an id, a
  type and a place across the map from 0 to 1, read from the chunks of type 2 before any of another type but 0 or 3.
  A marker needs an id, a type in the database and a finite place.
- `parse_map_layout_header`: the markers and the map's extent, the cells of its grid along a side times 20.

## The whole map

`parse_ted` walks every chunk in order, each kind read where it lies (the top level is depth 0):

- **Title and planet**, from a type 0 chunk at the top, in UTF-16.
- **Corners** (`0x103`), anywhere: the map's corners and those of its play. A map with no corners spans 5,000 each
  way.
- **Environments** (`0x06`), two chunks down or deeper, of more than 100 bytes: a name, three lights (a colour times
  its intensity, and a direction from a turn about z and a tilt up), ambient and shadow colours, fog, weather, the
  skies any of its texts name (a space sky has `Space_Model_Name`; a land sky has `Land_Model_Name` and not that), and
  two skies' angles. A light the file leaves out is white at half strength, tilted 0.7 up.
- **The active environment** (`0x08`), two chunks down, until one gives a number not below 0.
- **Terrain** (`0x101`), one chunk down, the last of them, though it is none: a head of the grid's width and depth and
  of the water and clouds, ripples, texture layers, and the grid, each cell a height in 512ths of 25, a texture layer
  and a shade. A map that is not square is laid into a square of its longer side, the cells past its shorter side
  repeating its last row or column. A grid shaded only 0 and 255 is shaded 254 throughout. A terrain without a grid,
  a width, or cells enough is none.
- **Passability** (`0x10a`), one chunk down: each cell's flags, stored a column at a time; a cell past the shorter
  side is `OUTSIDE_MAP`. Only a chunk holding every cell counts.
- **Zones** (`0x10b`), one chunk down: each a name, a place, cells, values by name and links. A zone's number is its
  place unless it gives another; a link leads to the last zone of its id and takes that zone's number, and a link to
  no zone, or to a number below 0, is dropped. Values keep the order JavaScript gives an object's keys: names that are
  array indexes first, in order, then the rest as first written; one named `__proto__` is lost, as in the reference.
- **Objects** (`0x44c`), anywhere: the type, id, owner, place, turn and scale of its first placement, and the last of
  its hints, the name the map's scripts find it by.
- Any other chunk that holds chunks is walked into.

On a land map, one with terrain, the map spans its grid from 0, 20 to a cell; it is played within the land corners
the file gives, else all over; and it starts in the environment the file makes active, else the first. Any other map
starts in the first.

A value running past the end of the file refuses the map, where the reference throws; within the file, a value runs
on past its chunk into the next, as the reference reads it.

The ground's height a land unit stands at, `height_at`, is `terrain.js`'s `heightAt` ([[Land]], The ground).

Claude's calls, for the owner to change:

- Chunks are walked however deeply they nest. The reference recurses, and its stack gives out some thousands of levels
  down, deeper than any real map.
- A terrain grid larger than memory holds is refused (`TooLarge`), where the reference throws making it. Where that
  falls depends on the machine, in both.
- A broken half of a UTF-16 pair in a title, planet or tag reads as U+FFFD: a Rust string cannot hold it, and no
  game's text has one.
- The lights' sines and cosines are `libm`'s, which may differ from the platform's in the last bit. Only drawing
  reads the lights.
- Choosing a battle's environment (`pickEnvironment`, `environmentRoll`, `startEnvironment`) is the room's, as the
  [[Port Map]] has it. Listing the skirmish maps, a map's title, its preview picture, and finding a map's file by name
  are the client's and the room's.

## Checked

27,000 random and damaged files (every kind of chunk, nested and misplaced, values of the wrong size, running past
their chunks and the file, odd numbers and broken text), read by the reference's own `parseMapHeader`,
`parseMapPlayers`, `parseMapMarkerHeader`, `parseMapLayoutHeader` and `parseTED`, with a database of seven types: no
differences, where the reference threw and where it did not. The only others were the ones expected: lights'
directions within the last two bits, from V8's own sine and cosine, and a broken half of a UTF-16 pair.
