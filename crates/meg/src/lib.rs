//! Petroglyph's MEG archives as Empire at War and Forces of Corruption ship them: an archive's index of files and
//! each file's bytes. Which archives the game mounts, in which order, and how loose files lie over them is the game's
//! file system, not this crate's (the reference's `tools/megfs.mjs`, `openGame`).
//!
//! An archive opens with two little-endian `u32`: how many names it holds, then how many files. The names follow, each
//! a `u16` length and that many Latin-1 bytes; then a 20-byte record for each file: a checksum, its place, its size,
//! its offset from the archive's start, and the place of its name among the names, each a `u32`.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, BufReader, Read, Seek, SeekFrom};

/// Bytes ahead of the names: the two counts.
const HEAD: u64 = 8;
/// Bytes of one file's record.
const RECORD: u64 = 20;
/// The fewest bytes a name takes: its length alone, for an empty name.
const NAME_LEAST: u64 = 2;

/// One file in an archive: its name as the archive spells it, and where its bytes lie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub offset: u32,
    pub size: u32,
}

/// An archive's index: every record in the archive's order, and each file found by its [`key`]. Where two records
/// share a key the later is found, as the reference's index keeps the later.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Index {
    entries: Vec<Entry>,
    by_key: BTreeMap<String, usize>,
}

impl Index {
    /// Every record, in the archive's order.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The file a path names, however its slashes and letters are written.
    pub fn get(&self, path: &str) -> Option<&Entry> {
        self.by_key.get(&key(path)).and_then(|&place| self.entries.get(place))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// A path as the game looks it up: each run of slashes, either way, one backslash, and the whole in capitals.
pub fn key(path: &str) -> String {
    let mut joined = String::with_capacity(path.len());
    for character in path.chars() {
        let slash = character == '/' || character == '\\';
        if !slash {
            joined.push(character);
        } else if !joined.ends_with('\\') {
            joined.push('\\');
        }
    }
    joined.to_uppercase()
}

/// Why an archive's index could not be read.
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// The counts at the archive's head ask for more bytes than the archive holds.
    Counts {
        names: u32,
        files: u32,
        length: u64,
    },
    /// A file's record names a name the archive does not hold.
    NoSuchName {
        record: u32,
        name: u32,
    },
    /// A file's bytes run past the archive's end.
    PastEnd {
        name: String,
        end: u64,
        length: u64,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "{error}"),
            Self::Counts { names, files, length } => {
                write!(formatter, "{names} names and {files} files cannot fit in {length} bytes")
            }
            Self::NoSuchName { record, name } => {
                write!(formatter, "file {record} names name {name}, which is not there")
            }
            Self::PastEnd { name, end, length } => {
                write!(formatter, "{name} ends at byte {end}, past the archive's {length}")
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// An archive's index, every record checked to lie inside the archive.
pub fn read_index<R: Read + Seek>(archive: &mut R) -> Result<Index, Error> {
    let length = archive.seek(SeekFrom::End(0))?;
    archive.seek(SeekFrom::Start(0))?;
    let mut reader = BufReader::new(archive);
    let names_count = read_u32(&mut reader)?;
    let files_count = read_u32(&mut reader)?;
    // Checked before anything is kept, so counts a damaged archive claims cannot ask for memory it does not back.
    if HEAD + NAME_LEAST * u64::from(names_count) + RECORD * u64::from(files_count) > length {
        return Err(Error::Counts { names: names_count, files: files_count, length });
    }
    let mut names = Vec::new();
    for _ in 0..names_count {
        let mut size = [0; 2];
        reader.read_exact(&mut size)?;
        let mut bytes = vec![0; usize::from(u16::from_le_bytes(size))];
        reader.read_exact(&mut bytes)?;
        names.push(bytes.iter().map(|&byte| char::from(byte)).collect::<String>());
    }
    let mut index = Index::default();
    for record in 0..files_count {
        let mut bytes = [0; 20];
        reader.read_exact(&mut bytes)?;
        let (size, offset, name_place) = (word(&bytes, 8), word(&bytes, 12), word(&bytes, 16));
        let name = usize::try_from(name_place)
            .ok()
            .and_then(|place| names.get(place))
            .ok_or(Error::NoSuchName { record, name: name_place })?
            .clone();
        let end = u64::from(offset) + u64::from(size);
        if end > length {
            return Err(Error::PastEnd { name, end, length });
        }
        index.by_key.insert(key(&name), index.entries.len());
        index.entries.push(Entry { name, offset, size });
    }
    Ok(index)
}

/// One file's bytes, read from the archive its index came from.
pub fn read_file<R: Read + Seek>(archive: &mut R, entry: &Entry) -> io::Result<Vec<u8>> {
    archive.seek(SeekFrom::Start(u64::from(entry.offset)))?;
    let size = usize::try_from(entry.size).map_err(io::Error::other)?;
    let mut bytes = vec![0; size];
    archive.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn read_u32(reader: &mut impl Read) -> io::Result<u32> {
    let mut bytes = [0; 4];
    reader.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

/// The little-endian `u32` at `at` in a file's record.
fn word(record: &[u8; 20], at: usize) -> u32 {
    u32::from_le_bytes([record[at], record[at + 1], record[at + 2], record[at + 3]])
}
