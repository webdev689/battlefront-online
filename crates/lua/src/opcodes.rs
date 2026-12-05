/// An instruction of Lua 5.0 (`lopcodes.h`): its operation in the low 6 bits, then C (9 bits), B (9 bits) and A (8
/// bits); Bx is B and C read together, and sBx is Bx less 131,071.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instruction(pub u32);

/// A B or C at this or above names a constant, the number less this, rather than a register.
pub const CONSTANT_BASE: usize = 250;

/// The registers a function may have at most (`MAXSTACK`).
pub const MAX_STACK: usize = 250;

/// The items a list constructor sets with one instruction (`LFIELDS_PER_FLUSH`).
pub const LIST_BATCH: usize = 32;

impl Instruction {
    #[must_use]
    pub fn opcode(self) -> Option<Opcode> {
        Opcode::ALL.get((self.0 & 0x3f) as usize).copied()
    }

    #[must_use]
    pub const fn a(self) -> usize {
        (self.0 >> 24) as usize
    }

    #[must_use]
    pub const fn b(self) -> usize {
        ((self.0 >> 15) & 0x1ff) as usize
    }

    #[must_use]
    pub const fn c(self) -> usize {
        ((self.0 >> 6) & 0x1ff) as usize
    }

    #[must_use]
    pub const fn bx(self) -> usize {
        ((self.0 >> 6) & 0x3ffff) as usize
    }

    #[must_use]
    pub const fn sbx(self) -> isize {
        self.bx().cast_signed() - 131_071
    }

    /// An instruction of three arguments (`CREATE_ABC`).
    pub(crate) const fn abc(opcode: Opcode, a: usize, b: usize, argument_c: usize) -> Self {
        Self(opcode as u32 | (a as u32) << 24 | (b as u32) << 15 | (argument_c as u32) << 6)
    }

    /// An instruction of A and Bx (`CREATE_ABx`).
    pub(crate) const fn abx(opcode: Opcode, a: usize, bx: usize) -> Self {
        Self(opcode as u32 | (a as u32) << 24 | (bx as u32) << 6)
    }

    pub(crate) const fn set_a(&mut self, a: usize) {
        self.0 = (self.0 & 0x00ff_ffff) | (a as u32) << 24;
    }

    pub(crate) const fn set_b(&mut self, b: usize) {
        self.0 = (self.0 & !(0x1ff << 15)) | (b as u32 & 0x1ff) << 15;
    }

    pub(crate) const fn set_c(&mut self, argument_c: usize) {
        self.0 = (self.0 & !(0x1ff << 6)) | (argument_c as u32 & 0x1ff) << 6;
    }

    pub(crate) const fn set_sbx(&mut self, sbx: isize) {
        self.0 = (self.0 & !(0x3ffff << 6)) | ((sbx + 131_071) as u32 & 0x3ffff) << 6;
    }

    pub(crate) const fn set_opcode(&mut self, opcode: Opcode) {
        self.0 = (self.0 & !0x3f) | opcode as u32;
    }
}

/// The 35 operations of Lua 5.0, in its order, each named after its own (`OP_MOVE` and so on).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opcode {
    Move,
    LoadConstant,
    LoadBoolean,
    LoadNil,
    GetUpvalue,
    GetGlobal,
    GetTable,
    SetGlobal,
    SetUpvalue,
    SetTable,
    NewTable,
    /// `OP_SELF`: a method and the object it is called on.
    Method,
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    Negate,
    Not,
    Concatenate,
    Jump,
    Equal,
    LessThan,
    LessEqual,
    Test,
    Call,
    TailCall,
    Return,
    ForLoop,
    /// `OP_TFORLOOP`: a step of `for ... in`.
    GenericForLoop,
    /// `OP_TFORPREP`: the start of 5.0's `for k, v in t do` over a table.
    GenericForPrepare,
    SetList,
    /// `OP_SETLISTO`: a list ending in a call's results, as many as it gives.
    SetListOpen,
    Close,
    Closure,
}

/// How an instruction's arguments are laid out (`OpMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Abc,
    Abx,
    AsBx,
}

/// What 5.0 knows of each operation (`luaP_opmodes`): whether it is a test followed by a jump, whether B is a
/// register, a register or constant, whether C is a register or constant, whether it sets register A, and whether Bx
/// names a constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mode {
    pub test: bool,
    pub b_register: bool,
    pub b_register_or_constant: bool,
    pub c_register_or_constant: bool,
    pub sets_a: bool,
    pub bx_constant: bool,
    pub format: Format,
}

const fn mode(flags: [u8; 6], format: Format) -> Mode {
    Mode {
        test: flags[0] == 1,
        b_register: flags[1] == 1,
        b_register_or_constant: flags[2] == 1,
        c_register_or_constant: flags[3] == 1,
        sets_a: flags[4] == 1,
        bx_constant: flags[5] == 1,
        format,
    }
}

impl Opcode {
    const ALL: [Self; 35] = [
        Self::Move,
        Self::LoadConstant,
        Self::LoadBoolean,
        Self::LoadNil,
        Self::GetUpvalue,
        Self::GetGlobal,
        Self::GetTable,
        Self::SetGlobal,
        Self::SetUpvalue,
        Self::SetTable,
        Self::NewTable,
        Self::Method,
        Self::Add,
        Self::Subtract,
        Self::Multiply,
        Self::Divide,
        Self::Power,
        Self::Negate,
        Self::Not,
        Self::Concatenate,
        Self::Jump,
        Self::Equal,
        Self::LessThan,
        Self::LessEqual,
        Self::Test,
        Self::Call,
        Self::TailCall,
        Self::Return,
        Self::ForLoop,
        Self::GenericForLoop,
        Self::GenericForPrepare,
        Self::SetList,
        Self::SetListOpen,
        Self::Close,
        Self::Closure,
    ];

    /// The operation's mode, from 5.0's table (`lopcodes.c`).
    #[must_use]
    pub const fn mode(self) -> Mode {
        use Format::{Abc, Abx, AsBx};
        match self {
            Self::Move | Self::LoadNil | Self::Negate | Self::Not => mode([0, 1, 0, 0, 1, 0], Abc),
            Self::LoadConstant | Self::GetGlobal => mode([0, 0, 0, 0, 1, 1], Abx),
            Self::LoadBoolean | Self::GetUpvalue | Self::NewTable => mode([0, 0, 0, 0, 1, 0], Abc),
            Self::GetTable | Self::Method | Self::Concatenate => mode([0, 1, 0, 1, 1, 0], Abc),
            Self::SetGlobal => mode([0, 0, 0, 0, 0, 1], Abx),
            Self::SetUpvalue | Self::Call | Self::TailCall | Self::Return | Self::Close => mode([0; 6], Abc),
            Self::SetTable => mode([0, 0, 1, 1, 0, 0], Abc),
            Self::Add | Self::Subtract | Self::Multiply | Self::Divide | Self::Power => mode([0, 0, 1, 1, 1, 0], Abc),
            Self::Jump | Self::ForLoop | Self::GenericForPrepare => mode([0; 6], AsBx),
            Self::Equal | Self::LessThan | Self::LessEqual => mode([1, 0, 1, 1, 0, 0], Abc),
            Self::Test => mode([1, 1, 0, 0, 1, 0], Abc),
            Self::GenericForLoop => mode([1, 0, 0, 0, 0, 0], Abc),
            Self::SetList | Self::SetListOpen => mode([0; 6], Abx),
            Self::Closure => mode([0, 0, 0, 0, 1, 0], Abx),
        }
    }
}
