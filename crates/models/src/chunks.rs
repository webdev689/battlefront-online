//! The chunk layout ALO, ALA and the game's other binary files share (the reference's `ChunkReader` in `vfs.js`).
//!
//! A chunk is a type and a size, four bytes each, little-endian, the size's top bit saying the chunk holds others.
//! A chunk running past its parent ends the list. A mini chunk, inside a chunk, is a type and a size of one byte
//! each. Reads are bounded by the whole file, not by the chunk they are in, as the reference's are: a value running
//! past its chunk reads on into the next.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// A value runs past the end of the file.
    PastEnd,
    /// An array's bytes are not a whole number of its values.
    Length,
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::PastEnd => "a value runs past the end of the file",
            Self::Length => "an array's bytes are not a whole number of its values",
        })
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chunk {
    pub kind: u32,
    pub holds_chunks: bool,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mini {
    pub kind: u8,
    pub start: usize,
    pub size: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct Reader<'a> {
    pub bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    /// The chunks between two places, in order.
    pub fn chunks(&self, start: usize, end: usize) -> Vec<Chunk> {
        let mut found = Vec::new();
        let mut at = start;
        while at + 8 <= end {
            let (Ok(kind), Ok(raw)) = (self.u32(at), self.u32(at + 4)) else { break };
            let size = (raw & 0x7fff_ffff) as usize;
            if at + 8 + size > end {
                break;
            }
            found.push(Chunk { kind, holds_chunks: raw >> 31 == 1, start: at + 8, end: at + 8 + size });
            at += 8 + size;
        }
        found
    }

    /// Every chunk of the file.
    pub fn top(&self) -> Vec<Chunk> {
        self.chunks(0, self.bytes.len())
    }

    /// The mini chunks of a chunk, in order. A mini chunk's value may run past its chunk.
    pub fn minis(&self, chunk: &Chunk) -> Vec<Mini> {
        let mut found = Vec::new();
        let mut at = chunk.start;
        while at + 2 <= chunk.end {
            let (Some(&kind), Some(&size)) = (self.bytes.get(at), self.bytes.get(at + 1)) else { break };
            found.push(Mini { kind, start: at + 2, size: usize::from(size) });
            at += 2 + usize::from(size);
        }
        found
    }

    pub fn slice(&self, start: usize, end: usize) -> Result<&'a [u8], Error> {
        self.bytes.get(start..end).ok_or(Error::PastEnd)
    }

    fn array<const N: usize>(&self, at: usize) -> Result<[u8; N], Error> {
        let bytes = self.slice(at, at + N)?;
        let mut array = [0; N];
        array.copy_from_slice(bytes);
        Ok(array)
    }

    pub fn u8(&self, at: usize) -> Result<u8, Error> {
        self.bytes.get(at).copied().ok_or(Error::PastEnd)
    }

    pub fn u32(&self, at: usize) -> Result<u32, Error> {
        self.array(at).map(u32::from_le_bytes)
    }

    pub fn i32(&self, at: usize) -> Result<i32, Error> {
        self.array(at).map(i32::from_le_bytes)
    }

    pub fn i16(&self, at: usize) -> Result<i16, Error> {
        self.array(at).map(i16::from_le_bytes)
    }

    pub fn f32(&self, at: usize) -> Result<f32, Error> {
        self.array(at).map(f32::from_le_bytes)
    }

    pub fn floats<const N: usize>(&self, at: usize) -> Result<[f32; N], Error> {
        let mut floats = [0.0; N];
        for (place, float) in floats.iter_mut().enumerate() {
            *float = self.f32(at + place * 4)?;
        }
        Ok(floats)
    }

    /// Text up to its first NUL, each byte a Latin-1 character.
    pub fn text(&self, start: usize, end: usize) -> Result<String, Error> {
        let bytes = self.slice(start, end)?;
        let length = bytes.iter().position(|&byte| byte == 0).unwrap_or(bytes.len());
        Ok(bytes[..length].iter().map(|&byte| char::from(byte)).collect())
    }

    /// A chunk's bytes as 16-bit values, as a typed array over them reads them.
    pub fn u16s(&self, chunk: &Chunk) -> Result<Vec<u16>, Error> {
        let bytes = self.whole(chunk, 2)?;
        Ok(bytes.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect())
    }

    pub fn i16s(&self, chunk: &Chunk) -> Result<Vec<i16>, Error> {
        let bytes = self.whole(chunk, 2)?;
        Ok(bytes.chunks_exact(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]])).collect())
    }

    pub fn u32s(&self, chunk: &Chunk) -> Result<Vec<u32>, Error> {
        let bytes = self.whole(chunk, 4)?;
        Ok(bytes.chunks_exact(4).map(|four| u32::from_le_bytes([four[0], four[1], four[2], four[3]])).collect())
    }

    fn whole(&self, chunk: &Chunk, size: usize) -> Result<&'a [u8], Error> {
        let bytes = self.slice(chunk.start, chunk.end)?;
        if bytes.len() % size == 0 { Ok(bytes) } else { Err(Error::Length) }
    }
}
