//! A machine's whole state written as bytes and read back (the reference's `luapersist.js`): its heap, its threads,
//! suspended ones in the middle of their calls, and what each native is, by name. Everything is kept in its place,
//! so a value restored names what it named, and `tostring` writes it the same; a place the collector freed is kept
//! free, and the collector's count of bytes kept, so the restored machine collects when the saved one would.

mod read;
mod threads;
mod write;

use std::fmt;

/// What every saved state begins with. A change to the format is a new signature, so an older state is refused
/// rather than misread.
const SIGNATURE: &[u8] = b"\x1bLua 5.0 collected state 2\n";

/// Each value's kind, as written.
const NIL: u8 = 0;
const FALSE: u8 = 1;
const TRUE: u8 = 2;
const NUMBER: u8 = 3;
const STRING: u8 = 4;
const TABLE: u8 = 5;
const FUNCTION: u8 = 6;
const THREAD: u8 = 7;
const USERDATA: u8 = 8;

/// Why a state is not saved or not restored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateError {
    /// A state is saved and restored between runs, not during one.
    RunUnderway,
    /// Two of the machine's natives share this name, so a saved state could not tell them apart.
    SharedName(String),
    /// The state calls a native of this name, which the machine lacks.
    UnknownNative(String),
    /// Not a saved state, or a damaged one: what was found wrong.
    Damaged(&'static str),
}

impl fmt::Display for StateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RunUnderway => formatter.write_str("a state is saved and restored between runs, not during one"),
            Self::SharedName(name) => write!(formatter, "two natives are named `{name}'"),
            Self::UnknownNative(name) => write!(formatter, "the state calls the native `{name}', which is not here"),
            Self::Damaged(what) => write!(formatter, "not a saved state, or a damaged one: {what}"),
        }
    }
}

impl std::error::Error for StateError {}

/// Bytes being written: counts and places as unsigned LEB128, numbers as their 8 bytes, little-endian.
#[derive(Default)]
struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    fn byte(&mut self, byte: u8) {
        self.bytes.push(byte);
    }

    fn count(&mut self, count: usize) {
        self.big(count as u64);
    }

    fn big(&mut self, mut count: u64) {
        loop {
            let low = (count & 0x7f) as u8;
            count >>= 7;
            if count == 0 {
                self.bytes.push(low);
                return;
            }
            self.bytes.push(low | 0x80);
        }
    }

    fn flag(&mut self, flag: bool) {
        self.byte(u8::from(flag));
    }

    fn number(&mut self, number: f64) {
        self.bytes.extend_from_slice(&number.to_bits().to_le_bytes());
    }

    fn text(&mut self, text: &[u8]) {
        self.count(text.len());
        self.bytes.extend_from_slice(text);
    }

    fn optional(&mut self, count: Option<usize>) {
        match count {
            None => self.byte(0),
            Some(count) => {
                self.byte(1);
                self.count(count);
            }
        }
    }
}

/// Bytes being read, each refused past the end or out of range rather than read past.
struct Reader<'bytes> {
    bytes: &'bytes [u8],
    at: usize,
}

type Read<T> = Result<T, StateError>;

impl Reader<'_> {
    fn byte(&mut self) -> Read<u8> {
        let byte = *self.bytes.get(self.at).ok_or(StateError::Damaged("it ends too soon"))?;
        self.at += 1;
        Ok(byte)
    }

    fn take(&mut self, size: usize) -> Read<&[u8]> {
        let end = self.at.checked_add(size).filter(|&end| end <= self.bytes.len());
        let end = end.ok_or(StateError::Damaged("it ends too soon"))?;
        let taken = &self.bytes[self.at..end];
        self.at = end;
        Ok(taken)
    }

    fn count(&mut self) -> Read<usize> {
        usize::try_from(self.big()?).map_err(|_| StateError::Damaged("a count too large"))
    }

    fn big(&mut self) -> Read<u64> {
        let mut count: u64 = 0;
        for shift in (0..64).step_by(7) {
            let byte = self.byte()?;
            count |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(count);
            }
        }
        Err(StateError::Damaged("a count too long"))
    }

    /// A count of things each taking a byte at least: refused where the rest cannot hold them, before room is made.
    fn length(&mut self) -> Read<usize> {
        let count = self.count()?;
        if count > self.bytes.len() - self.at {
            return Err(StateError::Damaged("a count past its end"));
        }
        Ok(count)
    }

    /// A place among `count` things.
    fn place(&mut self, count: usize) -> Read<usize> {
        let place = self.count()?;
        if place >= count {
            return Err(StateError::Damaged("a place out of range"));
        }
        Ok(place)
    }

    fn flag(&mut self) -> Read<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(StateError::Damaged("a flag neither 0 nor 1")),
        }
    }

    fn number(&mut self) -> Read<f64> {
        let mut bits = [0; 8];
        bits.copy_from_slice(self.take(8)?);
        Ok(f64::from_bits(u64::from_le_bytes(bits)))
    }

    fn text(&mut self) -> Read<Box<[u8]>> {
        let size = self.length()?;
        Ok(self.take(size)?.into())
    }

    fn optional(&mut self) -> Read<Option<usize>> {
        Ok(if self.flag()? { Some(self.count()?) } else { None })
    }
}
