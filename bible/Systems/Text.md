# Text

How the port reads the game's text: `crates/text`.

## MasterTextFile

`Data/Text/MasterTextFile_<LANGUAGE>.dat` holds every string the game shows:

- a count, four bytes little-endian;
- a record of 12 bytes for each string: a CRC, the string's length in UTF-16 units, its id's length in bytes;
- every string in UTF-16, then every id in Latin-1.

Ids are kept in capitals; a later string of an id replaces the earlier. A file shorter than its count, its records or
its strings say is refused, as the reference refuses it.

`Text::load` reads the language asked for, else English, else the first language the game has, in the game's order,
and says which it read. `Text::get` finds a string by id, trimmed and in any case. An id with no string reads as
itself, without a leading `TEXT_` and with spaces for underscores, as the reference shows it.

## Unit name files

GameConstants.xml's ShipNameTextFiles names a file of names for each unit type that has them. `name_list` reads one:

- UTF-16 or UTF-8 by its byte order mark;
- UTF-16 without one when, in its first 256 pairs of bytes, one half is mostly zero and the other hardly ever;
- else windows-1252.

Each line is a name, trimmed; empty lines are left out. Dealing the names to units belongs to the rules (`game`).
