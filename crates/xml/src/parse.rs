//! The reference's lenient XML reader (`parseXML` in `xml.js`), token for token. It reads what the game's files and
//! mods actually hold rather than what XML allows: no entities are decoded, comments, declarations and CDATA are
//! dropped, an end tag closes the nearest open element of its name, and a stray one closes an element holding no
//! others. Text after the last tag is dropped.

use crate::js::{is_space_byte, windows_1252};
use crate::node::Node;

enum Token {
    /// A comment, declaration or CDATA section: nothing kept.
    Skipped,
    Close(String),
    Open {
        tag: String,
        attrs: Vec<(String, String)>,
        empty: bool,
    },
}

/// The tree of a file's bytes, read as windows-1252, under a root tagged `#root`.
pub fn parse(source: &[u8]) -> Node {
    let mut stack = vec![Node::new("#root".to_owned(), Vec::new())];
    let (mut last, mut from) = (0, 0);
    while let Some((start, end, token)) = next_token(source, from) {
        if start > last {
            top(&mut stack).text.push_str(&windows_1252(&source[last..start]));
        }
        (last, from) = (end, end);
        match token {
            Token::Skipped => {}
            Token::Close(tag) => close(&mut stack, &tag.to_lowercase()),
            Token::Open { tag, attrs, empty: true } => top(&mut stack).children.push(Node::new(tag, attrs)),
            Token::Open { tag, attrs, empty: false } => stack.push(Node::new(tag, attrs)),
        }
    }
    while stack.len() > 1 {
        pop(&mut stack);
    }
    stack.pop().unwrap_or_default()
}

fn top(stack: &mut [Node]) -> &mut Node {
    let last = stack.len() - 1;
    &mut stack[last]
}

/// Closes the element on top, adding it to the one it is in.
fn pop(stack: &mut Vec<Node>) {
    if let Some(node) = stack.pop() {
        top(stack).children.push(node);
    }
}

fn close(stack: &mut Vec<Node>, tag: &str) {
    let open = (1..stack.len()).rev().find(|&at| stack[at].tag.to_lowercase() == tag);
    match open {
        Some(at) => {
            while stack.len() > at {
                pop(stack);
            }
        }
        None if stack.len() > 1 && top(stack).children.is_empty() => pop(stack),
        None => {}
    }
}

/// The first token at or after `from`: where it starts and ends, and what it is.
fn next_token(source: &[u8], from: usize) -> Option<(usize, usize, Token)> {
    let mut at = from;
    loop {
        at += source.get(at..)?.iter().position(|&byte| byte == b'<')?;
        if let Some((end, token)) = token_at(source, at) {
            return Some((at, end, token));
        }
        at += 1;
    }
}

fn token_at(source: &[u8], at: usize) -> Option<(usize, Token)> {
    let rest = &source[at..];
    let skipped = |open: &[u8], close: &[u8]| {
        let inside = rest.strip_prefix(open)?;
        let end = find(inside, close)?;
        Some((at + open.len() + end + close.len(), Token::Skipped))
    };
    if rest.starts_with(b"<!--") {
        skipped(b"<!--", b"-->")
    } else if rest.starts_with(b"<?") {
        skipped(b"<?", b"?>")
    } else if rest.starts_with(b"<![CDATA[") {
        skipped(b"<![CDATA[", b"]]>")
    } else if rest.starts_with(b"</") {
        end_tag(source, at)
    } else {
        start_tag(source, at)
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window == needle)
}

/// `</`, spaces, a name, spaces, `>`.
fn end_tag(source: &[u8], at: usize) -> Option<(usize, Token)> {
    let spaces = |from: usize| from + source[from..].iter().take_while(|&&byte| is_space_byte(byte)).count();
    let start = spaces(at + 2);
    let end = start + source[start..].iter().take_while(|&&byte| !is_space_byte(byte) && byte != b'>').count();
    let after = spaces(end);
    (end > start && source.get(after) == Some(&b'>'))
        .then(|| (after + 1, Token::Close(windows_1252(&source[start..end]))))
}

/// `<`, a name, then quoted strings or other characters up to the first `>` outside quotes, with a `/` before it when
/// the element is empty. Should no `>` close it, a shorter name is tried, as the reference's pattern backtracks into
/// a name holding a quote.
fn start_tag(source: &[u8], at: usize) -> Option<(usize, Token)> {
    let name_byte = |byte: &u8| !is_space_byte(*byte) && !matches!(byte, b'>' | b'/' | b'!' | b'?');
    let longest = source[at + 1..].iter().take_while(|byte| name_byte(byte)).count();
    (1..=longest).rev().find_map(|length| {
        let name_end = at + 1 + length;
        let (attrs_end, end, empty) = attributes_end(source, name_end)?;
        let tag = windows_1252(&source[at + 1..name_end]);
        Some((end, Token::Open { tag, attrs: attributes(&source[name_end..attrs_end]), empty }))
    })
}

/// Where the attributes end, where the tag ends, and whether it is empty.
fn attributes_end(source: &[u8], from: usize) -> Option<(usize, usize, bool)> {
    let mut at = from;
    loop {
        match source.get(at..)? {
            [b'/', b'>', ..] => return Some((at, at + 2, true)),
            [b'>', ..] => return Some((at, at + 1, false)),
            [quote @ (b'"' | b'\''), rest @ ..] => at += 2 + rest.iter().position(|byte| byte == quote)?,
            [_, ..] => at += 1,
            [] => return None,
        }
    }
}

/// Each `name = "value"` or `name = 'value'`; text that is neither is passed over.
fn attributes(text: &[u8]) -> Vec<(String, String)> {
    let mut attrs: Vec<(String, String)> = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let name_length = text[at..].iter().take_while(|&&byte| !is_space_byte(byte) && byte != b'=').count();
        if name_length == 0 {
            at += 1;
            continue;
        }
        let name_end = at + name_length;
        match value_after(text, name_end) {
            Some((value, end)) => {
                let (name, value) = (windows_1252(&text[at..name_end]), windows_1252(value));
                match attrs.iter_mut().find(|(named, _)| *named == name) {
                    Some(kept) => kept.1 = value,
                    None => attrs.push((name, value)),
                }
                at = end;
            }
            None => at = name_end,
        }
    }
    attrs
}

/// After a name: spaces, `=`, spaces and a quoted value; the value and where it ends.
fn value_after(text: &[u8], from: usize) -> Option<(&[u8], usize)> {
    let spaces = |from: usize| from + text[from..].iter().take_while(|&&byte| is_space_byte(byte)).count();
    let equals = spaces(from);
    if text.get(equals) != Some(&b'=') {
        return None;
    }
    let open = spaces(equals + 1);
    let quote = *text.get(open).filter(|byte| matches!(byte, b'"' | b'\''))?;
    let length = text[open + 1..].iter().position(|&byte| byte == quote)?;
    Some((&text[open + 1..open + 1 + length], open + 2 + length))
}
