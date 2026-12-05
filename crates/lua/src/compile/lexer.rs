//! 5.0's lexer (`llex.c`): a chunk's bytes read into tokens, with its errors in 5.0's words.

use std::rc::Rc;

use super::CompileError;
use crate::number::string_to_number;

/// The room 5.0 gives a chunk's name in a syntax error (`MAXSRC`).
const NAME_SIZE: usize = 80;

/// 5.0's reserved words, in its order (`ORDER RESERVED`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Word {
    And,
    Break,
    Do,
    Else,
    ElseIf,
    End,
    False,
    For,
    Function,
    If,
    In,
    Local,
    Nil,
    Not,
    Or,
    Repeat,
    Return,
    Then,
    True,
    Until,
    While,
}

const WORDS: [(&[u8], Word); 21] = [
    (b"and", Word::And),
    (b"break", Word::Break),
    (b"do", Word::Do),
    (b"else", Word::Else),
    (b"elseif", Word::ElseIf),
    (b"end", Word::End),
    (b"false", Word::False),
    (b"for", Word::For),
    (b"function", Word::Function),
    (b"if", Word::If),
    (b"in", Word::In),
    (b"local", Word::Local),
    (b"nil", Word::Nil),
    (b"not", Word::Not),
    (b"or", Word::Or),
    (b"repeat", Word::Repeat),
    (b"return", Word::Return),
    (b"then", Word::Then),
    (b"true", Word::True),
    (b"until", Word::Until),
    (b"while", Word::While),
];

/// A token: a byte standing for itself, a reserved word, a name, a number, a string, or one of 5.0's operators of
/// more than a byte.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Token {
    Byte(u8),
    Word(Word),
    Name(Rc<[u8]>),
    Number(f64),
    String(Rc<[u8]>),
    Concatenate,
    Dots,
    Equal,
    GreaterEqual,
    LessEqual,
    NotEqual,
    EndOfStream,
}

impl Token {
    /// The token as 5.0 names it in a message (`luaX_token2str`).
    pub(super) fn describe(&self) -> Vec<u8> {
        let text: &[u8] = match self {
            Self::Byte(byte) => return vec![*byte],
            Self::Word(word) => WORDS.iter().find(|(_, each)| each == word).map_or(b"", |(text, _)| text),
            Self::Name(_) => b"*name",
            Self::Number(_) => b"*number",
            Self::String(_) => b"*string",
            Self::Concatenate => b"..",
            Self::Dots => b"...",
            Self::Equal => b"==",
            Self::GreaterEqual => b">=",
            Self::LessEqual => b"<=",
            Self::NotEqual => b"~=",
            Self::EndOfStream => b"<eof>",
        };
        text.to_vec()
    }
}

/// A token and the text 5.0 shows for a string or number near an error: its bytes as read, to the first zero byte.
#[derive(Debug, Clone)]
pub(super) struct Lexeme {
    pub(super) token: Token,
    pub(super) text: Vec<u8>,
}

pub(super) struct Lexer<'source> {
    source: &'source [u8],
    /// The place of the byte after `current`.
    place: usize,
    /// The byte being looked at, none at the end (`EOZ`).
    current: Option<u8>,
    pub(super) line: usize,
    /// The bytes of the token being read (`buff`).
    buffer: Vec<u8>,
    /// The chunk's name as a syntax error gives it.
    chunk: Vec<u8>,
}

const fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

impl<'source> Lexer<'source> {
    /// A lexer at the chunk's start, past a first line starting `#` (`luaX_setinput`).
    pub(super) fn new(source: &'source [u8], name: &[u8]) -> Self {
        let chunk = crate::error::chunk_name_in(name, NAME_SIZE);
        let mut lexer = Self { source, place: 0, current: None, line: 1, buffer: Vec::new(), chunk };
        lexer.advance();
        if lexer.current == Some(b'#') {
            while !matches!(lexer.current, Some(b'\n') | None) {
                lexer.advance();
            }
        }
        lexer
    }

    fn advance(&mut self) {
        self.current = self.source.get(self.place).copied();
        self.place += 1;
    }

    fn save_and_advance(&mut self) {
        if let Some(byte) = self.current {
            self.buffer.push(byte);
        }
        self.advance();
    }

    /// An error at the lexer's line (`luaX_errorline`): the chunk, the line, the message and what it is near, which
    /// ends at its first zero byte as C's strings do.
    pub(super) fn error(&self, message: &[u8], near: &[u8]) -> CompileError {
        let near = &near[..near.iter().position(|&byte| byte == 0).unwrap_or(near.len())];
        let line = self.line.to_string();
        CompileError([&self.chunk[..], b":", line.as_bytes(), b": ", message, b" near `", near, b"'"].concat())
    }

    /// An error while reading a token, near the end of the chunk or the token's bytes so far (`luaX_lexerror`).
    fn token_error(&self, message: &str, at_end: bool) -> CompileError {
        if at_end { self.error(message.as_bytes(), b"<eof>") } else { self.error(message.as_bytes(), &self.buffer) }
    }

    /// A new line (`inclinenumber`).
    fn new_line(&mut self) {
        self.advance();
        self.line += 1;
    }

    /// The next token (`luaX_lex`).
    pub(super) fn next_token(&mut self) -> Result<Lexeme, CompileError> {
        let token = self.token()?;
        let text = match token {
            Token::Number(_) | Token::String(_) => self.buffer.clone(),
            _ => Vec::new(),
        };
        Ok(Lexeme { token, text })
    }

    fn token(&mut self) -> Result<Token, CompileError> {
        loop {
            let Some(byte) = self.current else { return Ok(Token::EndOfStream) };
            let doubled = |lexer: &mut Self, token: Token| {
                lexer.advance();
                if lexer.current == Some(b'=') {
                    lexer.advance();
                    token
                } else {
                    Token::Byte(byte)
                }
            };
            return Ok(match byte {
                b'\n' => {
                    self.new_line();
                    continue;
                }
                b'-' => {
                    self.advance();
                    if self.current != Some(b'-') {
                        return Ok(Token::Byte(b'-'));
                    }
                    self.advance();
                    if self.current == Some(b'[') && {
                        self.advance();
                        self.current == Some(b'[')
                    } {
                        self.long_string(false)?;
                    } else {
                        while !matches!(self.current, Some(b'\n') | None) {
                            self.advance();
                        }
                    }
                    continue;
                }
                b'[' => {
                    self.advance();
                    if self.current != Some(b'[') {
                        return Ok(Token::Byte(b'['));
                    }
                    Token::String(self.long_string(true)?.into())
                }
                b'=' => doubled(self, Token::Equal),
                b'<' => doubled(self, Token::LessEqual),
                b'>' => doubled(self, Token::GreaterEqual),
                b'~' => doubled(self, Token::NotEqual),
                b'"' | b'\'' => Token::String(self.string(byte)?.into()),
                b'.' => {
                    self.advance();
                    match self.current {
                        Some(b'.') => {
                            self.advance();
                            if self.current == Some(b'.') {
                                self.advance();
                                Token::Dots
                            } else {
                                Token::Concatenate
                            }
                        }
                        Some(digit) if digit.is_ascii_digit() => Token::Number(self.numeral(true)?),
                        _ => Token::Byte(b'.'),
                    }
                }
                byte if is_space(byte) => {
                    self.advance();
                    continue;
                }
                byte if byte.is_ascii_digit() => Token::Number(self.numeral(false)?),
                byte if byte.is_ascii_alphabetic() || byte == b'_' => self.name(),
                byte => {
                    if byte < 32 || byte == 127 {
                        let near = format!("char({byte})");
                        return Err(self.error(b"invalid control char", near.as_bytes()));
                    }
                    self.advance();
                    Token::Byte(byte)
                }
            });
        }
    }

    /// A name or reserved word (`readname`).
    fn name(&mut self) -> Token {
        self.buffer.clear();
        while self.current.is_some_and(|byte| byte.is_ascii_alphanumeric() || byte == b'_') {
            self.save_and_advance();
        }
        match WORDS.iter().find(|(text, _)| *text == self.buffer.as_slice()) {
            Some(&(_, word)) => Token::Word(word),
            None => Token::Name(self.buffer.as_slice().into()),
        }
    }

    /// A number (`read_numeral`), after a `.` already read where `point`.
    fn numeral(&mut self, point: bool) -> Result<f64, CompileError> {
        self.buffer.clear();
        if point {
            self.buffer.push(b'.');
        }
        let digits = |lexer: &mut Self| {
            while lexer.current.is_some_and(|byte| byte.is_ascii_digit()) {
                lexer.save_and_advance();
            }
        };
        digits(self);
        if self.current == Some(b'.') {
            self.save_and_advance();
            if self.current == Some(b'.') {
                self.save_and_advance();
                return Err(self.token_error("ambiguous syntax (decimal point x string concatenation)", false));
            }
        }
        digits(self);
        if matches!(self.current, Some(b'e' | b'E')) {
            self.save_and_advance();
            if matches!(self.current, Some(b'+' | b'-')) {
                self.save_and_advance();
            }
            digits(self);
        }
        string_to_number(&self.buffer).ok_or_else(|| self.token_error("malformed number", false))
    }

    /// A string in `[[` and `]]`, which nest (`read_long_string`); a comment's bytes are not kept. The text near an
    /// error is the string with its brackets.
    fn long_string(&mut self, kept: bool) -> Result<Vec<u8>, CompileError> {
        self.buffer.clear();
        self.buffer.push(b'[');
        self.save_and_advance();
        if self.current == Some(b'\n') {
            self.new_line();
        }
        let mut depth = 0_usize;
        loop {
            match self.current {
                None => {
                    let message = if kept { "unfinished long string" } else { "unfinished long comment" };
                    return Err(self.token_error(message, true));
                }
                Some(b'[') => {
                    self.save_and_advance();
                    if self.current == Some(b'[') {
                        depth += 1;
                        self.save_and_advance();
                    }
                }
                Some(b']') => {
                    self.save_and_advance();
                    if self.current == Some(b']') {
                        if depth == 0 {
                            break;
                        }
                        depth -= 1;
                        self.save_and_advance();
                    }
                }
                Some(b'\n') => {
                    self.buffer.push(b'\n');
                    self.new_line();
                    if !kept {
                        self.buffer.clear();
                    }
                }
                Some(_) => self.save_and_advance(),
            }
        }
        self.save_and_advance();
        Ok(if kept { self.buffer[2..self.buffer.len() - 2].to_vec() } else { Vec::new() })
    }

    /// A string in quotes, its escapes read (`read_string`). The text near an error is the string as read so far,
    /// from its opening quote.
    fn string(&mut self, quote: u8) -> Result<Vec<u8>, CompileError> {
        self.buffer.clear();
        self.save_and_advance();
        while self.current != Some(quote) {
            match self.current {
                None => return Err(self.token_error("unfinished string", true)),
                Some(b'\n') => return Err(self.token_error("unfinished string", false)),
                Some(b'\\') => {
                    self.advance();
                    let escaped = match self.current {
                        Some(b'a') => 0x07,
                        Some(b'b') => 0x08,
                        Some(b'f') => 0x0c,
                        Some(b'n') => b'\n',
                        Some(b'r') => b'\r',
                        Some(b't') => b'\t',
                        Some(b'v') => 0x0b,
                        Some(b'\n') => {
                            self.buffer.push(b'\n');
                            self.new_line();
                            continue;
                        }
                        None => continue,
                        Some(digit) if digit.is_ascii_digit() => {
                            self.decimal_escape()?;
                            continue;
                        }
                        Some(_) => {
                            self.save_and_advance();
                            continue;
                        }
                    };
                    self.buffer.push(escaped);
                    self.advance();
                }
                Some(_) => self.save_and_advance(),
            }
        }
        self.save_and_advance();
        Ok(self.buffer[1..self.buffer.len() - 1].to_vec())
    }

    /// `\ddd`: up to three digits, at most 255.
    fn decimal_escape(&mut self) -> Result<(), CompileError> {
        let mut code = 0_u32;
        for _ in 0..3 {
            match self.current {
                Some(digit) if digit.is_ascii_digit() => {
                    code = code * 10 + u32::from(digit - b'0');
                    self.advance();
                }
                _ => break,
            }
        }
        let Ok(byte) = u8::try_from(code) else {
            return Err(self.token_error("escape sequence too large", false));
        };
        self.buffer.push(byte);
        Ok(())
    }
}
