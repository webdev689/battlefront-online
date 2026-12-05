use std::fmt;
use std::sync::Arc;

use crate::check::check_code;
use crate::opcodes::Instruction;

/// A function of a compiled chunk (`Proto` in 5.0), as `lundump.c` loads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Proto {
    /// The chunk's name as compiled, shared by the functions inside it; none when the chunk gives none.
    pub source: Option<Arc<[u8]>>,
    pub line_defined: usize,
    pub upvalue_count: usize,
    pub parameter_count: usize,
    pub is_vararg: bool,
    /// The registers the function counts.
    pub max_stack: usize,
    /// The registers the machine gives it: as many as it counts, or as many as its code uses where that is more.
    pub registers: usize,
    /// The line of each instruction, or none.
    pub lines: Vec<i32>,
    pub locals: Vec<Local>,
    pub upvalue_names: Vec<Box<[u8]>>,
    pub constants: Vec<Constant>,
    pub functions: Vec<Arc<Proto>>,
    pub code: Vec<Instruction>,
}

/// A local variable's name and the instructions it lives over, for messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Local {
    pub name: Box<[u8]>,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Constant {
    Nil,
    Boolean(bool),
    Number(f64),
    String(Box<[u8]>),
}

/// Why a compiled chunk is refused, in 5.0's words (`lundump.c`), with the chunk's name put in by
/// [`ChunkError::describe`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkError {
    BadSignature,
    TooNew(u8),
    TooOld(u8),
    SizeMismatch {
        what: &'static str,
        expected: u8,
        read: u8,
    },
    UnknownNumberFormat,
    UnexpectedEnd,
    BadInteger,
    BadUpvalueNames {
        read: usize,
        expected: usize,
    },
    BadConstantType(u8),
    BadCode,
    /// Functions nested deeper than [`MAX_DEPTH`].
    TooDeep,
}

impl ChunkError {
    /// The message 5.0 gives, naming the chunk.
    #[must_use]
    pub fn describe(self, name: &str) -> String {
        let version = |version: u8| format!("{}.{}", version / 16, version % 16);
        match self {
            Self::BadSignature => format!("bad signature in {name}"),
            Self::TooNew(read) => {
                format!("{name} too new: read version {}; expected at most {}", version(read), version(NEWEST))
            }
            Self::TooOld(read) => {
                format!("{name} too old: read version {}; expected at least {}", version(read), version(OLDEST))
            }
            Self::SizeMismatch { what, expected, read } => {
                format!("virtual machine mismatch in {name}: size of {what} is {expected} but read {read}")
            }
            Self::UnknownNumberFormat => format!("unknown number format in {name}"),
            Self::UnexpectedEnd => format!("unexpected end of file in {name}"),
            Self::BadInteger => format!("bad integer in {name}"),
            Self::BadUpvalueNames { read, expected } => {
                format!("bad nupvalues in {name}: read {read}; expected {expected}")
            }
            Self::BadConstantType(kind) => format!("bad constant type ({kind}) in {name}"),
            Self::BadCode => format!("bad code in {name}"),
            Self::TooDeep => format!("functions nested too deeply in {name}"),
        }
    }
}

impl fmt::Display for ChunkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.describe("binary string"))
    }
}

impl std::error::Error for ChunkError {}

/// The deepest functions of a chunk may nest, counting the chunk's own: what 5.0 compiles nests less deeply, as its
/// parser stops at 200 levels of any nesting. Claude's call: 5.0's loader and the reference's read deeper, until each
/// runs out of stack.
pub const MAX_DEPTH: usize = 200;

/// What every compiled chunk begins with.
pub const SIGNATURE: &[u8] = b"\x1bLu";
const OLDEST: u8 = 0x50;
/// 5.0 reads only its own version; the reference's `lua50.js` reads 0x51 as well.
const NEWEST: u8 = 0x51;
/// The whole part of the number every chunk's header holds, pi times ten million, to tell how its numbers are written.
const TEST_NUMBER: f64 = 31_415_926.0;

/// Reads a compiled Lua 5.0 chunk and checks its code as 5.0 does (`luaU_undump`, `luaG_checkcode`).
///
/// Also read, as the reference's `lua50.js` reads them: version 0x51, a signature ending `p` with a number more after
/// each function's line, true and false among the constants, and numbers of 4 bytes. Bytes after the chunk are left
/// unread, as 5.0 leaves them, where the reference refuses the chunk.
pub fn read_chunk(bytes: &[u8]) -> Result<Proto, ChunkError> {
    let mut reader = Reader { bytes, at: 0, big_endian: false, number_size: 8, extra: false };
    reader.header()?;
    // Each function's nested functions are read before its code, so the functions being read are kept on a stack of
    // their own rather than Rust's.
    let mut parents: Vec<(Proto, usize)> = Vec::new();
    let (mut function, mut waiting) = reader.function_head(None)?;
    loop {
        if waiting > 0 {
            if parents.len() + 2 > MAX_DEPTH {
                return Err(ChunkError::TooDeep);
            }
            let source = function.source.clone();
            parents.push((function, waiting - 1));
            (function, waiting) = reader.function_head(source)?;
            continue;
        }
        let count = reader.word_count()?;
        function.code = (0..count).map(|_| reader.word().map(Instruction)).collect::<Result<_, _>>()?;
        function.registers = check_code(&function).ok_or(ChunkError::BadCode)?;
        match parents.pop() {
            Some((mut parent, parent_waiting)) => {
                parent.functions.push(Arc::new(function));
                (function, waiting) = (parent, parent_waiting);
            }
            // The chunk's function is called with no upvalues, so it may use none.
            None if function.upvalue_count > 0 => return Err(ChunkError::BadCode),
            None => return Ok(function),
        }
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    big_endian: bool,
    number_size: usize,
    extra: bool,
}

impl Reader<'_> {
    fn header(&mut self) -> Result<(), ChunkError> {
        for &expected in SIGNATURE {
            if self.byte()? != expected {
                return Err(ChunkError::BadSignature);
            }
        }
        match self.byte()? {
            b'a' => {}
            b'p' => self.extra = true,
            _ => return Err(ChunkError::BadSignature),
        }
        match self.byte()? {
            version if version > NEWEST => return Err(ChunkError::TooNew(version)),
            version if version < OLDEST => return Err(ChunkError::TooOld(version)),
            _ => {}
        }
        self.big_endian = self.byte()? != 1;
        for (what, expected) in [("int", 4), ("size_t", 4), ("Instruction", 4), ("OP", 6), ("A", 8), ("B", 9), ("C", 9)]
        {
            let read = self.byte()?;
            if read != expected {
                return Err(ChunkError::SizeMismatch { what, expected, read });
            }
        }
        let read = self.byte()?;
        if read != 8 && read != 4 {
            return Err(ChunkError::SizeMismatch { what: "number", expected: 8, read });
        }
        self.number_size = read.into();
        // Only the whole part is compared, disregarding the last bits of the fraction, as 5.0 does.
        if self.number()?.trunc() != TEST_NUMBER {
            return Err(ChunkError::UnknownNumberFormat);
        }
        Ok(())
    }

    /// A function up to its code, and the count of the functions inside it still to read.
    fn function_head(&mut self, parent_source: Option<Arc<[u8]>>) -> Result<(Proto, usize), ChunkError> {
        let source = self.string()?.map(Arc::from).or(parent_source);
        let line_defined = self.int()?;
        if self.extra {
            self.word()?;
        }
        let (upvalue_count, parameter_count) = (self.byte()?.into(), self.byte()?.into());
        let (is_vararg, max_stack) = (self.byte()? != 0, self.byte()?.into());
        let count = self.word_count()?;
        let lines = (0..count).map(|_| self.word().map(u32::cast_signed)).collect::<Result<_, _>>()?;
        let count = self.int()?;
        let locals = (0..count)
            .map(|_| Ok(Local { name: self.string()?.unwrap_or_default(), start: self.int()?, end: self.int()? }))
            .collect::<Result<_, _>>()?;
        let count = self.int()?;
        if count != 0 && count != upvalue_count {
            return Err(ChunkError::BadUpvalueNames { read: count, expected: upvalue_count });
        }
        let upvalue_names = (0..count).map(|_| Ok(self.string()?.unwrap_or_default())).collect::<Result<_, _>>()?;
        let count = self.int()?;
        let constants = (0..count).map(|_| self.constant()).collect::<Result<_, _>>()?;
        let functions = self.int()?;
        let proto = Proto {
            source,
            line_defined,
            upvalue_count,
            parameter_count,
            is_vararg,
            max_stack,
            registers: max_stack,
            lines,
            locals,
            upvalue_names,
            constants,
            functions: Vec::new(),
            code: Vec::new(),
        };
        Ok((proto, functions))
    }

    fn constant(&mut self) -> Result<Constant, ChunkError> {
        Ok(match self.byte()? {
            0 => Constant::Nil,
            1 => Constant::Boolean(self.byte()? != 0),
            3 => Constant::Number(self.number()?),
            4 => Constant::String(self.string()?.unwrap_or_default()),
            kind => return Err(ChunkError::BadConstantType(kind)),
        })
    }

    fn byte(&mut self) -> Result<u8, ChunkError> {
        let byte = *self.bytes.get(self.at).ok_or(ChunkError::UnexpectedEnd)?;
        self.at += 1;
        Ok(byte)
    }

    fn take(&mut self, size: usize) -> Result<&[u8], ChunkError> {
        let end = self.at.checked_add(size).filter(|&end| end <= self.bytes.len()).ok_or(ChunkError::UnexpectedEnd)?;
        let taken = &self.bytes[self.at..end];
        self.at = end;
        Ok(taken)
    }

    fn word(&mut self) -> Result<u32, ChunkError> {
        let mut word = [0; 4];
        word.copy_from_slice(self.take(4)?);
        Ok(if self.big_endian { u32::from_be_bytes(word) } else { u32::from_le_bytes(word) })
    }

    /// An `int` of the chunk, refused below 0 (`LoadInt`).
    fn int(&mut self) -> Result<usize, ChunkError> {
        let int = self.word()?.cast_signed();
        usize::try_from(int).map_err(|_| ChunkError::BadInteger)
    }

    /// A count of words read all at once, as 5.0 reads lines and code: refused when the rest of the chunk cannot
    /// hold them, before anything is made for them. Other things are read one by one, each refused as 5.0 refuses
    /// it, and nothing made for one not read.
    fn word_count(&mut self) -> Result<usize, ChunkError> {
        let count = self.int()?;
        if count.saturating_mul(4) > self.bytes.len() - self.at {
            return Err(ChunkError::UnexpectedEnd);
        }
        Ok(count)
    }

    fn number(&mut self) -> Result<f64, ChunkError> {
        let mut bytes = [0; 8];
        let size = self.number_size;
        bytes[..size].copy_from_slice(self.take(size)?);
        if self.big_endian {
            bytes[..size].reverse();
        }
        Ok(if size == 8 {
            f64::from_le_bytes(bytes)
        } else {
            f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]).into()
        })
    }

    /// A string, its size first counting a closing byte that is dropped unread; none when the size is 0.
    fn string(&mut self) -> Result<Option<Box<[u8]>>, ChunkError> {
        let size = usize::try_from(self.word()?).map_err(|_| ChunkError::UnexpectedEnd)?;
        if size == 0 {
            return Ok(None);
        }
        Ok(Some(self.take(size)?[..size - 1].into()))
    }
}
