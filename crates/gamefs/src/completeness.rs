//! How complete a copy of the game is, for choosing among several (`missing_game_files` in the reference's
//! `src-tauri/src/vfs.rs`, for the desktop app's setup).

use crate::game::{EXPANSION_FOLDERS, whole};
use crate::languages::names_a_language;
use crate::megafiles::listed;
use crate::source::{Source, find};

/// More missing archives than a complete install ever misses: the copy has lost files.
pub const MISSING_IN_A_BROKEN_COPY: usize = 3;

/// The archives each part of the game lists in its MegaFiles.xml that the copy lacks, leaving out those named for a
/// language, as an install holds only its own languages. A complete install can still miss one or two (the Steam
/// release has no expansion Cinematics.meg, and the game skips a listed archive that is not there), so this measures a
/// copy; it is not a verdict.
pub fn missing_archives(install: &dyn Source) -> Vec<String> {
    let mut parts = vec![("GameData".to_owned(), find(install, "GameData").unwrap_or_else(|| "GameData".to_owned()))];
    for name in EXPANSION_FOLDERS {
        if let Some(root) = find(install, name) {
            parts.push((root.rsplit('/').next().unwrap_or(&root).to_owned(), root));
        }
    }
    let mut missing = Vec::new();
    for (shown, root) in parts {
        let Some(list) = find(install, &format!("{root}/Data/megafiles.xml")) else {
            missing.push(format!("{shown}/Data/MegaFiles.xml"));
            continue;
        };
        for archive in whole(install, &list).map(|xml| listed(&xml)).unwrap_or_default() {
            if !names_a_language(&archive) && find(install, &format!("{root}/{archive}")).is_none() {
                missing.push(format!("{shown}/{archive}"));
            }
        }
    }
    missing
}

/// Of several copies of the game, the one missing the fewest archives; the first on a tie.
pub fn most_complete<T>(copies: Vec<T>, source: impl Fn(&T) -> &dyn Source) -> Option<T> {
    let mut best: Option<(usize, T)> = None;
    for copy in copies {
        let missing = missing_archives(source(&copy)).len();
        if best.as_ref().is_none_or(|(fewest, _)| missing < *fewest) {
            best = Some((missing, copy));
        }
    }
    best.map(|(_, copy)| copy)
}
