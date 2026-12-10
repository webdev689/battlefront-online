# Game Files

How the port finds a file of the game: `crates/gamefs`, over `crates/meg`.

## Archives

`crates/meg` reads a MEG archive as the reference's `readMegIndex` (`tools/megfs.mjs`) does. It opens with two
little-endian `u32`: how many names it holds, then how many files. The names follow, each a `u16` length and that many
Latin-1 bytes; then a 20-byte record for each file: a checksum, its place, its size, its offset from the archive's
start, and the place of its name among the names. A file is found by its path as the game looks one up (`key`): each
run of slashes, either way, one backslash, and the whole in capitals; a later record of a name is the one found. An
archive whose counts it cannot hold, a record naming no name or a file running past the end is refused rather than
read past.

## Sources

A source is one folder tree: the install, or one mod's folder. It lists a folder and reads a run of a file's bytes,
nothing more. The bake and the desktop app read from disk (`Disk`); the page will read the player's own copy through a
source of its own, from a worker, where reads do not wait. Paths are matched whatever their letter case, as Windows
matches them; where two names differ only in case, the first in byte order is taken.

## Layers

`Game::open` lays the files in layers, from the bottom:

1. For GameData, then the expansion's folder (`corruption`, or `EAWX` in the GOG release), when its `Data` folder has
   a MegaFiles.xml:
   - each archive the list names, in order;
   - `Patch.meg`, `Patch2.meg`, `64Patch.meg`;
   - `sfx2d_non_localized.meg`, `sfx3d_non_localized.meg`, then the speech archive of the language chosen;
   - the folder's loose files.
2. The typefaces inside the game's program, from the expansion's folder first, else GameData's.
3. Each mod in order: the archives its MegaFiles.xml names, then its loose files.

A later layer's file hides an earlier one's. An empty loose file takes a file away, until a later layer names it again.
An archive is mounted once, at its first place in its folder. An archive that cannot be read is skipped and reported
(`Game::skipped`); the rest still mount. Without the expansion, only GameData is read.

## Keys

A file's key is its path from `Data` on, its slashes as `\`, in capitals. Keys are listed in byte order, as every
file search of the reference lists them; the scripts' index is built from that list.

Loose files are walked subfolders first, each folder's names in the order of their capitals, as the reference walks
them and Windows lists them on NTFS. Archives lying loose are not loose files.

## Reading

- `read` and `read_part`: a `.tga` the game asks for opens as the `.dds` of its name when only that is there. A part
  is cut at the file's end.
- `read_base`: the game's own copy of a file, under any mod's (the reference's `readGame`, which its fonts use).
- `Entry::source`: which source serves a file, 0 being the install (the reference's `rank`).
- `set_language`: swaps each folder's speech archive for another language's. A speech archive the folder's list names
  stays where the list put it.

## Typefaces

The game's program carries its typefaces. Every place a TrueType header could start is tried; a font of 8 to 40
tables lying wholly inside the program, whose PostScript name is `EmpireAtWar-` then letters, digits or underscores,
becomes `Data\Fonts\<name>.ttf` and `Data\Fonts\Game\<name>.ttf`.

## Completeness

`missing_archives` lists the archives each part's MegaFiles.xml names that a copy lacks, leaving out those named for a
language. A complete install can miss one or two; `MISSING_IN_A_BROKEN_COPY` (3) or more means lost files, as the
desktop app's setup counts them.
`most_complete` picks the copy missing fewest, the first on a tie. The desktop app's setup uses them.

## Where the reference's copies differ

The reference has three: the browser's `mods.js`, `tools/megfs.mjs`, and the desktop app's `vfs.rs`. Where they
differ, the browser's is followed, as the game the players play:

- An archive listed twice in one folder is mounted once, at its first place.
- A MegaFiles.xml is read as UTF-8, as the browser reads it (`File.text()`), where `megfs.mjs` and `vfs.rs` read it
  as Latin-1: a name outside ASCII differs. Its names are found as the browser's pattern finds them, white space as
  JavaScript's `\s`: the same on 50,004 random lists, 3,849 names.
- The typefaces lie over the game's loose files, under the mods, and replace a `Data\Fonts` file of the same name
  (`megfs.mjs` keeps the loose one).
- The typeface search tries every byte of the program.

Where the reference would stop on a damaged archive or font, the port skips it and goes on.
