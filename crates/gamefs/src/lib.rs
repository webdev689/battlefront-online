//! The game's file system: every file the game can open, from its install and the mods laid over it, found by the
//! game's own path whatever its slashes or letter case. How the layers lie: [`Game`]. The reference has three copies of
//! it (the browser's `mods.js`, `tools/megfs.mjs`, the desktop app's `vfs.rs`); where they differ, the browser's is
//! followed, as the game the players play (`bible/Systems/Game Files.md`).

mod completeness;
mod fonts;
mod game;
mod languages;
mod megafiles;
mod source;
#[cfg(test)]
mod tests;

pub use completeness::{MISSING_IN_A_BROKEN_COPY, missing_archives, most_complete};
pub use fonts::{EmbeddedFont, embedded_fonts};
pub use game::{EXPANSION_FOLDERS, Entry, Game, PROGRAMS, Skipped};
pub use languages::{LANGUAGES, language_id, language_name, names_a_language, text_file, text_languages};
pub use megafiles::listed;
pub use source::{Disk, Item, Source, find, size_of};
