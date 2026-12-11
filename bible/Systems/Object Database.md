# Object Database

How the port reads the game's data files: `crates/xml`.

## Reading XML

`parse` reads a file as the reference's `parseXML` does, token for token, so a mod's broken XML reads the same:

- Bytes are windows-1252, as the reference's `fetchText` decodes them.
- Comments, declarations and CDATA are dropped; entities are kept as written.
- An end tag closes the nearest open element of its name, whatever its case. A stray end tag closes the element on
  top only when that element holds no others.
- Elements left open end with the file; text after the last tag is dropped.
- An attribute is a name, `=` and a quoted value; anything else in a tag is passed over. A repeated name keeps its last
  value, in its first place.
- Attributes are kept in the order they are written. The reference's object lists names that are array indexes (`0`,
  `20`) first; nothing reads attributes by place, so no difference can show. An attribute named `__proto__` is kept,
  where the reference's object drops it (Claude's call, for the owner to change).
- A `<` that starts no tag is text.

Values are read as JavaScript reads them ([[Reading as the Reference Does]]).

`parse` is compared with the reference's own `parseXML` in `tools/compare` (`xml-parse`): random files of tags with
attributes quoted either way, spaced, unquoted or bare, end tags in any case, words, white space, comments,
declarations and CDATA sections left open or closed, names that are numbers, `#root` and `__proto__`, and bytes past
ASCII, one file in seven cut or doubled at a byte. Each tree's tags, attributes (in the object's order), text and
children are checked. Seeds 1–5, 100,000 files each: 13,212,768 checks, no difference. Of 28 changes to `parse.rs`,
26 were caught; the two left cannot change a result (an empty run of text added, and a byte passed over that the
next look passes over too).

A tree is dropped, and walked for the files a list names and the priority sets a file holds, with a stack of its own,
in the reference's order: a file nested deeper than a thread's stack goes reads the same natively and as WebAssembly.
The reference's walks (`loadFileList`, `loadPrioritySets`) call themselves for each level and fail on such a file
(Claude's call, for the owner to change).

## The database

`Database::load` reads, through a function that gives a file's bytes by its game path:

1. The object types of every file GameObjectFiles.xml lists, then links each variant to the type its
   `Variant_Of_Existing_Type` names.
2. The hardpoints of HardPointDataFiles.xml, linked the same way.
3. The sound events of SFXEventFiles.xml, each linked to its `Use_Preset`.
4. GameConstants.xml, and from it the armour table (`Damage_To_Armor_Mod`). Without it the game cannot be read.
5. The factions of FactionFiles.xml, or of Factions.xml and Expansion_Factions.xml when it names none.
6. The object categories of Enum/GameObjectCategoryType.xml, and the music events of MusicEvents.xml.

A list file names files by `File` elements at any depth. A missing data file is passed over.

## Objects

An object is each element with a `Name` inside each top-level element of a data file. Its values are kept by tag in
small letters, trimmed, every one in order; an element holding elements is kept whole as a block. A block wrapping a
value list in one more copy of its own tag gives the list as values too, as the game reads it.

A table keeps objects by name in capitals, in the order names were first read. A later object of a name takes the
earlier's place; only the last is linked to a parent. A link that would make a loop is refused.

An `Object` reads its own values first, then its parent's, and on up:

- `str`: the last value, `num`: the number it starts with, `bool`: `yes`, `true` or `1`.
- `list`: every word, split at white space, commas and bars. `tuples`: each value split at commas. `vec`: numbers.
- `sub`: blocks. `behaviors`, `own_categories`, `has_property`.
- Its record's `own` values and `own_blocks` are its alone, without its parent's.
- `num` of the two required base levels gives them as the game reads them (`base_levels`): a unit for sale that is
  no hero and no ground structure needs a ground base of 1 when it names no level.

The database adds the armour table (`damage_mod`, 1 by default), categories with every category sharing a bit
(`categories`, `is_category_list`), types by the CRC-32 of their name (`type_by_crc`), and what a skirmish starts
with (`spawn_list`, `skirmish_station`, `skirmish_factions`). A spawn's counts are `parseInt`'s numbers, as the
reference's: one too long for a double rounded as V8 rounds it, and one past the largest not finite, so starting 1
and reserving none.

## Targeting priority sets

`PrioritySets::load` is `loadPrioritySets` (`priorities.js`): each `File` element's text in
TargetingPrioritySetFiles.xml, at any depth, names a file of the data folder, and each `Priority_Set` element with a
`Name` in those files, at any depth, is a set, kept by its name in capitals, a later set of a name taking an earlier
one's place. Attack_Priorities gives pairs of a name and its rank, split at white space and commas, a rank not a
finite number left out and a later rank of a name taking the place; the exclusions and hardpoint priorities are
split at bars too, in capitals, hardpoints without their `HARD_POINT_`. A missing file gives no sets. `named`
(`namedSet`) finds a set by name in any case, spacing around it aside. How sets rank targets is `tactical`'s
([[Tactical]]).

## Campaign data

`CampaignData` is `galaxy.js`'s `loadCampaignData`: the campaigns, trade routes and route lines, read apart from the
database, as the galaxy reads them ([[Galaxy]], Campaign data).

## Land tables

`LandTables` is `landtables.js`'s `loadLandTables`: surfaces, weather, decals, difficulty, movement classes and the
rest, read apart from the database ([[Land]], Tables).

## Not here

- The MasterTextFile strings: `crates/text` ([[Text]]). The language switch: the client.
- Unit names dealt from the name files: `crates/game`.
- Faction colours for the interface: the client.
- The sandbox's live value changes: with the sandbox mode.
