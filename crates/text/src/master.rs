//! The MasterTextFile: every string the game shows, by its id (`parseText`, `loadText` and `db.t` in the reference's
//! `gamedata.js`, `resolveLanguageText` in its `language.js`).
//!
//! The file is a count, then a record of 12 bytes for each string (a CRC, the string's length in UTF-16 units and
//! its id's length in bytes, each four bytes little-endian), then every string in UTF-16, then every id in Latin-1.

use gamefs::{text_file, text_languages};
use js::{trim, utf16};
use std::borrow::Cow;
use std::collections::BTreeMap;

const RECORD: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The file is shorter than the records its count says it holds.
    Records,
    /// The file is shorter than the strings and ids its records say it holds.
    Strings,
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Records => "the text file is cut short in its records",
            Self::Strings => "the text file is cut short in its strings",
        })
    }
}

impl std::error::Error for Error {}

/// The game's strings, by id in capitals.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Text {
    strings: BTreeMap<String, String>,
}

impl Text {
    /// The strings of a MasterTextFile. A later string of an id replaces the earlier.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let number =
            |at: usize| bytes.get(at..at + 4).map(|four| u32::from_le_bytes([four[0], four[1], four[2], four[3]]));
        // Without its count the reference cannot read the file at all.
        let count = number(0).ok_or(Error::Records)? as usize;
        if count > (bytes.len() - 4) / RECORD {
            return Err(Error::Records);
        }
        let lengths: Vec<(u64, u64)> = (0..count)
            .map(|at| {
                let record = 4 + at * RECORD;
                (u64::from(number(record + 4).unwrap_or(0)), u64::from(number(record + 8).unwrap_or(0)))
            })
            .collect();
        let start = 4 + count * RECORD;
        let needed: u64 = lengths.iter().map(|(string, id)| string * 2 + id).sum::<u64>() + start as u64;
        if needed > bytes.len() as u64 {
            return Err(Error::Strings);
        }
        // Every length now fits within the file.
        let lengths: Vec<(usize, usize)> =
            lengths.into_iter().map(|(string, id)| (string as usize, id as usize)).collect();
        let mut at = start;
        let mut strings = Vec::with_capacity(count);
        for (length, _) in &lengths {
            strings.push(utf16(&bytes[at..at + length * 2], true));
            at += length * 2;
        }
        let mut text = Self::default();
        for ((_, length), string) in lengths.iter().zip(strings) {
            let id: String = bytes[at..at + length].iter().map(|&byte| char::from(byte)).collect();
            at += length;
            text.strings.insert(id.to_uppercase(), string);
        }
        Ok(text)
    }

    /// The strings of the language asked for, or of the first language whose file the game has: the one asked for,
    /// then English, then the rest in order. `read` gives a file's bytes by its game path. The language read, and its
    /// strings; none when the game has no text file at all.
    pub fn load(read: &dyn Fn(&str) -> Option<Vec<u8>>, asked: usize) -> Result<(usize, Self), Error> {
        for language in text_languages(asked) {
            if let Some(bytes) = text_file(language).and_then(|file| read(&file)) {
                return Ok((language, Self::parse(&bytes)?));
            }
        }
        Ok((text_languages(asked)[0], Self::default()))
    }

    /// A string by its id exactly as stored, in capitals.
    pub fn raw(&self, id: &str) -> Option<&str> {
        self.strings.get(id).map(String::as_str)
    }

    /// A string by its id, trimmed and in any case. An id with no string reads as itself without a leading `TEXT_`,
    /// its underscores as spaces, as the reference shows it.
    pub fn get<'a>(&'a self, id: &'a str) -> Cow<'a, str> {
        if id.is_empty() {
            return Cow::Borrowed("");
        }
        match self.strings.get(&trim(id).to_uppercase()) {
            Some(string) => Cow::Borrowed(string),
            None => Cow::Owned(id.strip_prefix("TEXT_").unwrap_or(id).replace('_', " ")),
        }
    }

    pub fn len(&self) -> usize {
        self.strings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.strings.is_empty()
    }
}
