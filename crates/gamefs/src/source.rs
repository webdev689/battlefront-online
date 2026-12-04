//! Where the game's files come from. A source is one folder tree: the game's install, or one mod's folder. The bake
//! and the desktop app read one from disk ([`Disk`]); a page reads the player's own copy through a source of its own,
//! from a worker, where a file's bytes can be read without waiting.

use std::io::{self, Read, Seek, SeekFrom};
use std::path::PathBuf;

/// One thing a folder holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub folder: bool,
    /// A file's size in bytes; 0 for a folder.
    pub size: u64,
}

/// One folder tree the game's files are read from. A path is relative to its root, its parts joined by `/` and spelt
/// as the tree spells them; `""` is the root.
pub trait Source {
    /// What a folder holds, or `None` when the path names no folder.
    fn list(&self, folder: &str) -> Option<Vec<Item>>;
    /// `length` bytes of a file, from byte `at`.
    fn read(&self, file: &str, at: u64, length: u64) -> io::Result<Vec<u8>>;
}

/// A folder tree on disk.
#[derive(Debug, Clone)]
pub struct Disk {
    root: PathBuf,
}

impl Disk {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
}

impl Source for Disk {
    fn list(&self, folder: &str) -> Option<Vec<Item>> {
        let entries = std::fs::read_dir(self.root.join(folder)).ok()?;
        let items = entries.filter_map(Result::ok).filter_map(|entry| {
            let kind = entry.file_type().ok()?;
            let size = if kind.is_dir() { 0 } else { entry.metadata().ok()?.len() };
            Some(Item { name: entry.file_name().to_string_lossy().into_owned(), folder: kind.is_dir(), size })
        });
        Some(items.collect())
    }

    fn read(&self, file: &str, at: u64, length: u64) -> io::Result<Vec<u8>> {
        let mut handle = std::fs::File::open(self.root.join(file))?;
        handle.seek(SeekFrom::Start(at))?;
        let mut bytes = vec![0; usize::try_from(length).map_err(io::Error::other)?];
        handle.read_exact(&mut bytes)?;
        Ok(bytes)
    }
}

/// A path as the source spells it, each part matched whatever its letter case, as Windows matches them: an install
/// copied to another system keeps the case it was copied with. Where two names differ only in case, the first in
/// byte order is taken.
pub fn find(source: &dyn Source, path: &str) -> Option<String> {
    let mut found = String::new();
    for part in path.split('/').filter(|part| !part.is_empty()) {
        let wanted = part.to_lowercase();
        let items = source.list(&found)?;
        let name = items.into_iter().map(|item| item.name).filter(|name| name.to_lowercase() == wanted).min()?;
        if !found.is_empty() {
            found.push('/');
        }
        found.push_str(&name);
    }
    Some(found)
}

/// The size of a file, as its folder lists it.
pub fn size_of(source: &dyn Source, file: &str) -> Option<u64> {
    let (folder, name) = file.rsplit_once('/').unwrap_or(("", file));
    source.list(folder)?.into_iter().find(|item| item.name == name && !item.folder).map(|item| item.size)
}

/// A file of a source read as a stream, for the archive reader.
#[derive(Debug)]
pub(crate) struct SourceFile<'a> {
    source: &'a dyn Source,
    path: &'a str,
    size: u64,
    at: u64,
}

impl std::fmt::Debug for dyn Source + '_ {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Source")
    }
}

impl<'a> SourceFile<'a> {
    pub(crate) fn new(source: &'a dyn Source, path: &'a str, size: u64) -> Self {
        Self { source, path, size, at: 0 }
    }
}

impl Read for SourceFile<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let wanted = u64::try_from(buffer.len()).map_err(io::Error::other)?;
        let length = wanted.min(self.size.saturating_sub(self.at));
        if length == 0 {
            return Ok(0);
        }
        let bytes = self.source.read(self.path, self.at, length)?;
        buffer[..bytes.len()].copy_from_slice(&bytes);
        self.at += length;
        Ok(bytes.len())
    }
}

impl Seek for SourceFile<'_> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let (base, by) = match to {
            SeekFrom::Start(at) => (at, 0),
            SeekFrom::End(by) => (self.size, by),
            SeekFrom::Current(by) => (self.at, by),
        };
        let at = base.checked_add_signed(by).ok_or_else(|| io::Error::other("seek before the file's start"))?;
        self.at = at;
        Ok(at)
    }
}
