//! A game's folders in memory, and the archives and typefaces laid in them.

#![cfg(test)]

mod completeness;
mod fonts;
mod layers;
mod texts;

use gamefs::{Game, Item, Source};
use std::collections::BTreeMap;
use std::io;

/// A folder tree in memory: each file by its full path. A folder is there when a file lies under it.
#[derive(Debug, Default, Clone)]
struct Memory(BTreeMap<String, Vec<u8>>);

impl Memory {
    fn with(mut self, path: &str, bytes: impl Into<Vec<u8>>) -> Self {
        self.0.insert(path.to_owned(), bytes.into());
        self
    }

    /// A MegaFiles.xml listing `archives`.
    fn listing(self, path: &str, archives: &[&str]) -> Self {
        let files: String = archives.iter().map(|archive| format!("  <File>{archive}</File>\n")).collect();
        self.with(path, format!("<?xml version=\"1.0\"?>\n<Mega_Files>\n{files}</Mega_Files>\n"))
    }

    /// An archive holding each file of `files`.
    fn archive(self, path: &str, files: &[(&str, &[u8])]) -> Self {
        self.with(path, archive(files))
    }
}

impl Source for Memory {
    fn list(&self, folder: &str) -> Option<Vec<Item>> {
        let prefix = if folder.is_empty() { String::new() } else { format!("{folder}/") };
        let mut items: Vec<Item> = Vec::new();
        for (path, bytes) in self.0.range(prefix.clone()..).take_while(|(path, _)| path.starts_with(&prefix)) {
            let rest = &path[prefix.len()..];
            let (name, folder) = rest.split_once('/').map_or((rest, false), |(name, _)| (name, true));
            if items.last().is_none_or(|last| last.name != name) {
                let size = if folder { 0 } else { bytes.len() as u64 };
                items.push(Item { name: name.to_owned(), folder, size });
            }
        }
        (folder.is_empty() || !items.is_empty()).then_some(items)
    }

    fn read(&self, file: &str, at: u64, length: u64) -> io::Result<Vec<u8>> {
        let bytes = self.0.get(file).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        let range = usize::try_from(at).unwrap()..usize::try_from(at + length).unwrap();
        bytes.get(range).map(<[u8]>::to_vec).ok_or_else(|| io::Error::from(io::ErrorKind::UnexpectedEof))
    }
}

/// A MEG archive holding `files`, its records in their order.
fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    let names: usize = files.iter().map(|(name, _)| 2 + name.len()).sum();
    let mut offset = 8 + names + 20 * files.len();
    let mut out = Vec::new();
    out.extend(u32::try_from(files.len()).unwrap().to_le_bytes());
    out.extend(u32::try_from(files.len()).unwrap().to_le_bytes());
    for (name, _) in files {
        out.extend(u16::try_from(name.len()).unwrap().to_le_bytes());
        out.extend(name.as_bytes());
    }
    for (place, (_, bytes)) in files.iter().enumerate() {
        let place = u32::try_from(place).unwrap();
        for number in [0, place, u32::try_from(bytes.len()).unwrap(), u32::try_from(offset).unwrap(), place] {
            out.extend(number.to_le_bytes());
        }
        offset += bytes.len();
    }
    for (_, bytes) in files {
        out.extend(*bytes);
    }
    out
}

/// A TrueType font of eight tables whose PostScript name is `name`, spelt in one byte a letter on the Macintosh
/// platform (1) and in two on any other.
fn font(name: &str, platform: u16) -> Vec<u8> {
    let spelt: Vec<u8> =
        if platform == 1 { name.bytes().collect() } else { name.encode_utf16().flat_map(u16::to_be_bytes).collect() };
    let family = b"Family";
    let mut table = Vec::new();
    for number in [0, 2, 6 + 2 * 12] {
        table.extend(u16::to_be_bytes(number));
    }
    for (name_id, length, offset) in [(1, family.len(), 0), (6, spelt.len(), family.len())] {
        for number in [platform, 0, 0, name_id, u16::try_from(length).unwrap(), u16::try_from(offset).unwrap()] {
            table.extend(number.to_be_bytes());
        }
    }
    table.extend(family);
    table.extend(&spelt);
    let tags = [b"cmap", b"glyf", b"head", b"hhea", b"hmtx", b"loca", b"maxp", b"name"];
    let mut out = vec![0, 1, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0];
    let mut offset = 12 + 16 * tags.len();
    let mut tables = Vec::new();
    for tag in tags {
        let bytes = if tag == b"name" { table.clone() } else { vec![7; 4] };
        out.extend(tag);
        out.extend([0; 4]);
        out.extend(u32::try_from(offset).unwrap().to_be_bytes());
        out.extend(u32::try_from(bytes.len()).unwrap().to_be_bytes());
        offset += bytes.len();
        tables.extend(bytes);
    }
    out.extend(tables);
    out
}

/// The game with no mods and the expansion, in English.
fn open(install: Memory) -> Game {
    Game::open(Box::new(install), Vec::new(), 0, true)
}

fn text(game: &Game, path: &str) -> String {
    String::from_utf8(game.read(path).unwrap()).unwrap()
}
