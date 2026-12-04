//! The reads `ted.js` makes beyond the chunk reader's own: text a byte or a UTF-16 unit at a time, which runs to its
//! first NUL and fails only on a read past the file's end.

use models::chunks::{Error, Mini, Reader};

pub(crate) fn byte(reader: &Reader<'_>, at: usize) -> Result<u8, Error> {
    reader.bytes.get(at).copied().ok_or(Error::PastEnd)
}

/// A mini chunk's value as text, as the chunk reader's `str` reads it: all of it must lie in the file.
pub(crate) fn text(reader: &Reader<'_>, mini: &Mini) -> Result<String, Error> {
    reader.text(mini.start, mini.start + mini.size)
}

/// Text a byte at a time, each a Latin-1 character, up to the first NUL within `size` bytes.
pub(crate) fn bytes_to_nul(reader: &Reader<'_>, start: usize, size: usize) -> Result<String, Error> {
    let mut found = String::new();
    for at in start..start + size {
        match byte(reader, at)? {
            0 => break,
            value => found.push(char::from(value)),
        }
    }
    Ok(found)
}

/// Text in UTF-16 units, little-endian, up to the first NUL within `size` bytes (`utf16`). A broken half of a pair
/// reads as U+FFFD: a Rust string cannot hold it, and no game's text has one.
pub(crate) fn utf16_to_nul(bytes: &[u8], start: usize, size: usize) -> Result<String, Error> {
    let mut units = Vec::new();
    let mut at = 0;
    while at + 1 < size {
        let pair = bytes.get(start + at..start + at + 2).ok_or(Error::PastEnd)?;
        let unit = u16::from_le_bytes([pair[0], pair[1]]);
        if unit == 0 {
            break;
        }
        units.push(unit);
        at += 2;
    }
    Ok(char::decode_utf16(units).map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER)).collect())
}

/// The last mini chunk of each type in a chunk, as the reference's maps of them keep it.
pub(crate) fn last_of_each(minis: &[Mini]) -> [Option<Mini>; 256] {
    let mut found = [None; 256];
    for mini in minis {
        found[usize::from(mini.kind)] = Some(*mini);
    }
    found
}
