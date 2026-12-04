//! Every file the game can open, each found where the layer that last named it put it (the reference's `scanGame` and
//! `openOverlay` in `mods.js`, `openGame` in `tools/megfs.mjs`, `Game::open` in `src-tauri/src/vfs.rs`).
//!
//! The layers, from the bottom: for GameData and then the expansion's folder, each archive its MegaFiles.xml lists,
//! the three patches, the two sound archives with no speech and the language's speech archive, an archive mounted once
//! at its first place, then the folder's loose files; then the typefaces inside the game's program; then each mod in
//! order, its own archives and its loose files. A later layer's file hides an earlier one's; an empty loose file takes
//! the file away.

use crate::fonts::embedded_fonts;
use crate::languages::language_name;
use crate::megafiles::listed;
use crate::source::{Source, SourceFile, find, size_of};
use std::collections::BTreeMap;
use std::io;

/// The expansion's folder in the retail and Steam releases, then in GOG's.
pub const EXPANSION_FOLDERS: [&str; 2] = ["corruption", "EAWX"];
/// The game's program, by the names its releases give it.
pub const PROGRAMS: [&str; 3] = ["StarWarsG.exe", "swfoc.exe", "sweaw.exe"];
const PATCHES: [&str; 3] = ["Data/Patch.meg", "Data/Patch2.meg", "Data/64Patch.meg"];
const SOUNDS: [&str; 2] = ["Data/Audio/SFX/sfx2d_non_localized.meg", "Data/Audio/SFX/sfx3d_non_localized.meg"];
/// The source every game layer comes from; the mods follow it in order.
const INSTALL: usize = 0;

/// Where a file's bytes lie: in which source (0 the install, then the mods in order), in which of the files the game
/// has opened ([`Game::file_path`]), from which byte and how many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub source: usize,
    pub file: usize,
    pub offset: u64,
    pub size: u64,
}

/// An archive or program that could not be read, and why; the files around it are still mounted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub source: usize,
    pub file: String,
    pub why: String,
}

/// What one layer does to each key it names, in order: sets it to an entry, or takes it away.
type Changes = Vec<(String, Option<Entry>)>;

#[derive(Debug)]
struct Layer {
    source: usize,
    changes: Changes,
    /// For a game folder's speech archive: the folder, and the archives it mounted before, as another language's
    /// archive takes this layer's place when the language changes.
    speech: Option<Speech>,
}

#[derive(Debug)]
struct Speech {
    root: String,
    mounted: Vec<String>,
}

#[derive(Debug)]
pub struct Game {
    sources: Vec<Box<dyn Source>>,
    /// Each file opened, as its source spells its path, by the number its entries give it.
    files: Vec<(usize, String)>,
    layers: Vec<Layer>,
    language: usize,
    index: BTreeMap<String, Entry>,
    skipped: Vec<Skipped>,
}

impl Game {
    /// The game's files, from its install and the mods laid over it in order (the last on top), with the speech of
    /// `language`, a number from [`crate::LANGUAGES`]. Without `expansion` only the base game's folder is read.
    pub fn open(install: Box<dyn Source>, mods: Vec<Box<dyn Source>>, language: usize, expansion: bool) -> Self {
        let mut sources = vec![install];
        sources.extend(mods);
        let mut game = Self {
            sources,
            files: Vec::new(),
            layers: Vec::new(),
            language,
            index: BTreeMap::new(),
            skipped: Vec::new(),
        };
        let mut folders = vec!["GameData"];
        if expansion {
            folders.extend(EXPANSION_FOLDERS);
        }
        for folder in folders {
            game.mount_game_folder(folder);
        }
        game.mount_fonts(expansion);
        for source in 1..game.sources.len() {
            game.mount_mod(source);
        }
        game.rebuild();
        game
    }

    fn mount_game_folder(&mut self, name: &str) {
        let install = &*self.sources[INSTALL];
        let Some(root) = find(install, name) else { return };
        let Some(data) = find(install, &format!("{root}/Data")) else { return };
        let Some(list) = find(install, &format!("{data}/megafiles.xml")) else { return };
        let mut archives = whole(install, &list).map(|xml| listed(&xml)).unwrap_or_default();
        archives.extend(PATCHES.into_iter().chain(SOUNDS).map(String::from));
        let mut mounted = Vec::new();
        for archive in archives {
            self.mount_archive(INSTALL, &format!("{root}/{archive}"), &mut mounted);
        }
        let speech = Speech { root, mounted };
        let changes = self.speech_changes(&speech, self.language);
        self.layers.push(Layer { source: INSTALL, changes, speech: Some(speech) });
        self.mount_loose(INSTALL, &data);
    }

    /// The typefaces inside the program of the expansion's folder, or else of GameData: the first program found.
    fn mount_fonts(&mut self, expansion: bool) {
        let install = &*self.sources[INSTALL];
        let folders = if expansion { EXPANSION_FOLDERS.as_slice() } else { &[] };
        let program = folders
            .iter()
            .chain(&["GameData"])
            .find_map(|folder| PROGRAMS.iter().find_map(|name| find(install, &format!("{folder}/{name}"))));
        let Some(program) = program else { return };
        let Some(bytes) = whole(install, &program) else {
            self.skipped.push(Skipped { source: INSTALL, file: program, why: "it could not be read".to_owned() });
            return;
        };
        let file = self.opened(INSTALL, program);
        let mut changes = Changes::new();
        for font in embedded_fonts(&bytes) {
            let entry = Entry { source: INSTALL, file, offset: font.offset, size: font.size };
            for folder in ["Data/Fonts", "Data/Fonts/Game"] {
                changes.push((meg::key(&format!("{folder}/{}.ttf", font.name)), Some(entry)));
            }
        }
        self.layers.push(Layer { source: INSTALL, changes, speech: None });
    }

    fn mount_mod(&mut self, number: usize) {
        let source = &*self.sources[number];
        let Some(data) = find(source, "Data") else { return };
        let list = find(source, &format!("{data}/megafiles.xml"));
        let archives = list.and_then(|list| whole(source, &list)).map(|xml| listed(&xml)).unwrap_or_default();
        let mut mounted = Vec::new();
        for archive in archives {
            self.mount_archive(number, &archive, &mut mounted);
        }
        self.mount_loose(number, &data);
    }

    /// An archive as a layer of its own, unless it is not there, is a folder, or its source mounted it already.
    fn mount_archive(&mut self, source: usize, path: &str, mounted: &mut Vec<String>) {
        let found = find(&*self.sources[source], path);
        let Some(path) = found.filter(|path| !mounted.contains(path)) else { return };
        if size_of(&*self.sources[source], &path).is_some() {
            let changes = self.archive_changes(source, &path);
            self.layers.push(Layer { source, changes, speech: None });
            mounted.push(path);
        }
    }

    fn archive_changes(&mut self, source: usize, path: &str) -> Changes {
        let from = &*self.sources[source];
        let size = size_of(from, path).unwrap_or(0);
        match meg::read_index(&mut SourceFile::new(from, path, size)) {
            Ok(index) => {
                // Mounted again when the language changes back, under the number it had.
                let known = self.files.iter().position(|(from, named)| *from == source && named == path);
                let file = known.unwrap_or_else(|| self.opened(source, path.to_owned()));
                let changes = index.entries().iter().map(|entry| {
                    let at = Entry { source, file, offset: u64::from(entry.offset), size: u64::from(entry.size) };
                    (meg::key(&entry.name), Some(at))
                });
                changes.collect()
            }
            Err(error) => {
                self.skipped.push(Skipped { source, file: path.to_owned(), why: error.to_string() });
                Changes::new()
            }
        }
    }

    /// A game folder's speech archive in a language, unless the folder mounted it already.
    fn speech_changes(&mut self, speech: &Speech, language: usize) -> Changes {
        let Some(name) = language_name(language) else { return Changes::new() };
        let install = &*self.sources[INSTALL];
        let found = find(install, &format!("{}/Data/Audio/SFX/sfx2d_{name}.meg", speech.root));
        match found.filter(|path| !speech.mounted.contains(path) && size_of(install, path).is_some()) {
            Some(path) => self.archive_changes(INSTALL, &path),
            None => Changes::new(),
        }
    }

    /// The loose files under a Data folder, keyed from the Data folder on. Archives are left out: a source mounts only
    /// those its MegaFiles.xml names.
    fn mount_loose(&mut self, source: usize, data: &str) {
        let skip = data.rsplit_once('/').map_or(0, |(parent, _)| parent.len() + 1);
        let mut found = Vec::new();
        walk(&*self.sources[source], data, &mut found);
        let changes = found
            .into_iter()
            .map(|(path, size)| {
                let key = meg::key(&path[skip..]);
                let entry = (size > 0).then(|| Entry { source, file: self.opened(source, path), offset: 0, size });
                (key, entry)
            })
            .collect();
        self.layers.push(Layer { source, changes, speech: None });
    }

    /// The number entries give a file of a source.
    fn opened(&mut self, source: usize, path: String) -> usize {
        self.files.push((source, path));
        self.files.len() - 1
    }

    /// Takes the speech of another language, a number from [`crate::LANGUAGES`].
    pub fn set_language(&mut self, language: usize) {
        let mut layers = std::mem::take(&mut self.layers);
        for layer in &mut layers {
            if let Some(speech) = &layer.speech {
                layer.changes = self.speech_changes(speech, language);
            }
        }
        self.layers = layers;
        self.language = language;
        self.rebuild();
    }

    fn rebuild(&mut self) {
        self.index.clear();
        for (key, change) in self.layers.iter().flat_map(|layer| &layer.changes) {
            match change {
                Some(entry) => {
                    self.index.insert(key.clone(), *entry);
                }
                None => {
                    self.index.remove(key);
                }
            }
        }
    }

    pub fn language(&self) -> usize {
        self.language
    }

    /// Every archive or program that could not be read.
    pub fn skipped(&self) -> &[Skipped] {
        &self.skipped
    }

    pub fn len(&self) -> usize {
        self.index.len()
    }

    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// Every file's key, in byte order, as the reference's file search lists them.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.index.keys().map(String::as_str)
    }

    /// The file an entry's bytes lie in, as its source spells it.
    pub fn file_path(&self, entry: &Entry) -> &str {
        &self.files[entry.file].1
    }

    /// Where a file lies, however its path is written.
    pub fn entry(&self, path: &str) -> Option<&Entry> {
        self.index.get(&meg::key(path))
    }

    /// Where the game's own copy of a file lies, under any mod's: the base the mods change.
    pub fn base_entry(&self, path: &str) -> Option<Entry> {
        let key = meg::key(path);
        let game = self.layers.iter().rev().filter(|layer| layer.source == INSTALL);
        game.flat_map(|layer| layer.changes.iter().rev()).find(|(named, _)| *named == key).and_then(|(_, entry)| *entry)
    }

    /// The key of the file a path opens: its own, or for a `.tga` the `.dds` of the same name when only that is
    /// there, as the game opens it.
    pub fn resolve(&self, path: &str) -> Option<String> {
        let key = meg::key(path);
        if self.index.contains_key(&key) {
            return Some(key);
        }
        let dds = format!("{}.DDS", key.strip_suffix(".TGA")?);
        self.index.contains_key(&dds).then_some(dds)
    }

    /// The whole of the file a path opens.
    pub fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        self.read_entry(self.found(path)?, 0, u64::MAX)
    }

    /// Up to `length` bytes of the file a path opens, from byte `start`, cut at the file's end.
    pub fn read_part(&self, path: &str, start: u64, length: u64) -> io::Result<Vec<u8>> {
        self.read_entry(self.found(path)?, start, length)
    }

    /// The whole of the game's own copy of a file, under any mod's.
    pub fn read_base(&self, path: &str) -> io::Result<Vec<u8>> {
        let entry = self.base_entry(path).ok_or_else(|| missing(path))?;
        self.read_entry(&entry, 0, u64::MAX)
    }

    fn read_entry(&self, entry: &Entry, start: u64, length: u64) -> io::Result<Vec<u8>> {
        let length = length.min(entry.size.saturating_sub(start));
        let (source, path) = &self.files[entry.file];
        self.sources[*source].read(path, entry.offset + start.min(entry.size), length)
    }

    fn found(&self, path: &str) -> io::Result<&Entry> {
        self.resolve(path).and_then(|key| self.index.get(&key)).ok_or_else(|| missing(path))
    }
}

fn missing(path: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("no file {path}"))
}

/// The whole of a file of a source.
pub(crate) fn whole(source: &dyn Source, path: &str) -> Option<Vec<u8>> {
    source.read(path, 0, size_of(source, path)?).ok()
}

/// Each loose file under a folder that is not an archive, with its size: subfolders first, as the reference walks them,
/// each folder's names in the order of their capitals, as Windows lists a folder on NTFS. Of names differing only in
/// case, the one listed later wins.
fn walk(source: &dyn Source, folder: &str, found: &mut Vec<(String, u64)>) {
    let Some(mut items) = source.list(folder) else { return };
    items.sort_by_cached_key(|item| item.name.to_uppercase());
    for item in items.iter().filter(|item| item.folder) {
        walk(source, &format!("{folder}/{}", item.name), found);
    }
    for item in items.iter().filter(|item| !item.folder && !item.name.to_lowercase().ends_with(".meg")) {
        found.push((format!("{folder}/{}", item.name), item.size));
    }
}
