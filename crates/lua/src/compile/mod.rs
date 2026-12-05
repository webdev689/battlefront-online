//! 5.0.3's compiler (`llex.c`, `lparser.c`, `lcode.c`): a chunk's source made into the function 5.0.3's compiler
//! makes of it, instruction for instruction, with its syntax errors in 5.0's words.

mod code;
mod expressions;
mod function;
mod lexer;
mod operators;
mod statements;

use std::rc::Rc;
use std::sync::Arc;

use function::FunctionState;
use lexer::{Lexeme, Lexer, Token, Word};

use crate::chunk::Proto;

/// A chunk's source refused, with 5.0's message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError(pub Vec<u8>);

type Compiled<T> = Result<T, CompileError>;

/// How deep expressions and blocks may nest (`LUA_MAXPARSERLEVEL`).
const MAX_DEPTH: usize = 200;

/// What an expression is while it is compiled (`expkind`), and where its value is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Void,
    Nil,
    True,
    False,
    /// `info` is the constant's place.
    Constant,
    /// `info` is the local's register.
    Local,
    /// `info` is the upvalue's place.
    Upvalue,
    /// `info` is the place of the global's name among the constants.
    Global,
    /// `info` is the table's register; `aux` the key's register or constant.
    Indexed,
    /// `info` is the place of a test's jump.
    Jump,
    /// `info` is the place of an instruction whose register is yet to be set.
    Relocatable,
    /// `info` is the register holding the value.
    NonRelocatable,
    /// `info` is the place of the call.
    Call,
}

/// An expression being compiled (`expdesc`), with the jumps to take where it is true and where false.
#[derive(Debug, Clone, Copy)]
struct Expression {
    kind: Kind,
    info: usize,
    aux: usize,
    when_true: Option<usize>,
    when_false: Option<usize>,
}

impl Expression {
    const fn new(kind: Kind, info: usize) -> Self {
        Self { kind, info, aux: 0, when_true: None, when_false: None }
    }
}

/// Compiles a chunk's source as 5.0 does (`luaY_parser`), each function's source `name`. A first line starting `#`
/// is skipped.
///
/// # Errors
///
/// A syntax error or a limit passed, in 5.0's words: the chunk's name, the line and what the error is near.
pub fn compile(source: &[u8], name: &[u8]) -> Result<Proto, CompileError> {
    let mut parser = Parser {
        lexer: Lexer::new(source, name),
        current: Lexeme { token: Token::EndOfStream, text: Vec::new() },
        lookahead: None,
        last_line: 1,
        functions: Vec::new(),
        depth: 0,
        source: Arc::from(name),
    };
    parser.open_function();
    parser.advance()?;
    parser.chunk()?;
    if parser.current.token != Token::EndOfStream {
        return Err(parser.syntax_error(b"<eof> expected"));
    }
    Ok(parser.close_function()?.0)
}

struct Parser<'source> {
    lexer: Lexer<'source>,
    current: Lexeme,
    lookahead: Option<Lexeme>,
    /// The line of the token before the current one, which instructions take (`lastline`).
    last_line: usize,
    /// The functions being compiled, the innermost last.
    functions: Vec<FunctionState>,
    depth: usize,
    source: Arc<[u8]>,
}

impl Parser<'_> {
    /// The next token, the one looked ahead at if there is one (`next`).
    fn advance(&mut self) -> Compiled<()> {
        self.last_line = self.lexer.line;
        self.current = match self.lookahead.take() {
            Some(lexeme) => lexeme,
            None => self.lexer.next_token()?,
        };
        Ok(())
    }

    fn look_ahead(&mut self) -> Compiled<&Token> {
        let lexeme = self.lexer.next_token()?;
        Ok(&self.lookahead.insert(lexeme).token)
    }

    /// An error near the current token (`luaX_syntaxerror`).
    fn syntax_error(&self, message: &[u8]) -> CompileError {
        let near = match &self.current.token {
            Token::Name(name) => name.to_vec(),
            Token::String(_) | Token::Number(_) => self.current.text.clone(),
            token => token.describe(),
        };
        self.lexer.error(message, &near)
    }

    fn error_expected(&self, token: &Token) -> CompileError {
        self.syntax_error(&[b"`", token.describe().as_slice(), b"' expected"].concat())
    }

    /// Whether the current token is this one, then past it (`testnext`).
    fn test_next(&mut self, token: &Token) -> Compiled<bool> {
        if self.current.token != *token {
            return Ok(false);
        }
        self.advance()?;
        Ok(true)
    }

    fn check(&mut self, token: &Token) -> Compiled<()> {
        if self.test_next(token)? { Ok(()) } else { Err(self.error_expected(token)) }
    }

    /// The token closing what `opener` opened at `line` (`check_match`).
    fn check_match(&mut self, closer: &Token, opener: &Token, line: usize) -> Compiled<()> {
        if self.test_next(closer)? {
            return Ok(());
        }
        if line == self.lexer.line {
            return Err(self.error_expected(closer));
        }
        let (closer, opener, line) = (closer.describe(), opener.describe(), line.to_string());
        let message = [b"`", &closer[..], b"' expected (to close `", &opener, b"' at line ", line.as_bytes(), b")"];
        Err(self.syntax_error(&message.concat()))
    }

    /// A name, then past it (`str_checkname`).
    fn check_name(&mut self) -> Compiled<Rc<[u8]>> {
        let Token::Name(name) = &self.current.token else { return Err(self.syntax_error(b"<name> expected")) };
        let name = Rc::clone(name);
        self.advance()?;
        Ok(name)
    }

    /// An error where a count passes 5.0's limit (`luaX_checklimit`).
    fn check_limit(&self, value: usize, limit: usize, what: &str) -> Compiled<()> {
        if value > limit {
            return Err(self.syntax_error(format!("too many {what} (limit={limit})").as_bytes()));
        }
        Ok(())
    }

    fn enter_level(&mut self) -> Compiled<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.syntax_error(b"too many syntax levels"));
        }
        Ok(())
    }

    const fn leave_level(&mut self) {
        self.depth -= 1;
    }

    fn is_word(&self, word: Word) -> bool {
        self.current.token == Token::Word(word)
    }

    fn is_byte(&self, byte: u8) -> bool {
        self.current.token == Token::Byte(byte)
    }
}
