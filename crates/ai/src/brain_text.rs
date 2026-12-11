//! The patterns `landbrain.js` reads the AI's files with, each matched as JavaScript's regular expressions match it:
//! white space is JavaScript's, a pattern marked case-blind folds plain letters only, and a global pattern's matches
//! do not overlap.

use js::is_space;

/// A text as characters, matched by place.
pub struct Text(Vec<char>);

/// A match: its start and end, and what it captured.
pub struct Found {
    pub start: usize,
    pub end: usize,
    pub captures: Vec<String>,
}

impl Text {
    pub fn new(text: &str) -> Self {
        Self(text.chars().collect())
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn slice(&self, from: usize, to: usize) -> String {
        self.0[from.min(to)..to].iter().collect()
    }

    fn at(&self, index: usize) -> Option<char> {
        self.0.get(index).copied()
    }

    /// Whether a literal stands at a place, folding plain letters where `blind`.
    pub fn literal(&self, at: usize, literal: &str, blind: bool) -> bool {
        let mut index = at;
        for wanted in literal.chars() {
            match self.at(index) {
                Some(found) if found == wanted || (blind && found.eq_ignore_ascii_case(&wanted)) => index += 1,
                _ => return false,
            }
        }
        true
    }

    /// The first place from `from` where a literal stands (`indexOf`).
    pub fn find(&self, literal: &str, from: usize, blind: bool) -> Option<usize> {
        (from..self.len()).find(|&at| self.literal(at, literal, blind))
    }

    /// Past white space (`\s*`).
    pub fn spaces(&self, mut at: usize) -> usize {
        while self.at(at).is_some_and(is_space) {
            at += 1;
        }
        at
    }

    /// A name of letters, digits and `_` (`[A-Za-z_0-9]+`) and its end.
    pub fn name(&self, at: usize) -> Option<(String, usize)> {
        let mut end = at;
        while self.at(end).is_some_and(|character| character.is_ascii_alphanumeric() || character == '_') {
            end += 1;
        }
        (end > at).then(|| (self.slice(at, end), end))
    }

    /// `\s*([^<]*?)\s*` followed by a literal: the text up to the next `<`, trimmed, where the literal stands there; and
    /// the literal's end.
    pub fn trimmed_before(&self, at: usize, close: &str, blind: bool) -> Option<(String, usize)> {
        let open = (at..self.len()).find(|&index| self.0[index] == '<')?;
        if !self.literal(open, close, blind) {
            return None;
        }
        let words = self.slice(at, open);
        Some((js::trim(&words).to_owned(), open + close.chars().count()))
    }

    /// Every match of a pattern tried at each `<` in turn, a match's end the next place tried (`matchAll`).
    pub fn every(&self, attempt: impl Fn(&Self, usize) -> Option<Found>) -> Vec<Found> {
        let mut found = Vec::new();
        let mut at = 0;
        while at < self.len() {
            if self.0[at] == '<'
                && let Some(matched) = attempt(self, at)
            {
                at = matched.end.max(at + 1);
                found.push(matched);
                continue;
            }
            at += 1;
        }
        found
    }

    /// The first match (`exec`).
    pub fn first(&self, attempt: impl Fn(&Self, usize) -> Option<Found>) -> Option<Found> {
        (0..self.len()).filter(|&at| self.0[at] == '<').find_map(|at| attempt(self, at))
    }
}

/// `<k>\s*([^<]*?)\s*</k>` at a place.
pub fn element(text: &Text, at: usize, tag: &str, blind: bool) -> Option<Found> {
    let open = format!("<{tag}>");
    if !text.literal(at, &open, blind) {
        return None;
    }
    let (inner, end) = text.trimmed_before(at + open.chars().count(), &format!("</{tag}>"), blind)?;
    Some(Found { start: at, end, captures: vec![inner] })
}

/// The first `<k>…</k>`'s trimmed text, or empty (`one`).
pub fn one(text: &Text, tag: &str) -> String {
    text.first(|text, at| element(text, at, tag, true)).map(|found| found.captures[0].clone()).unwrap_or_default()
}

/// Every `<k>…</k>`'s trimmed text, case blind.
pub fn all(text: &Text, tag: &str) -> Vec<String> {
    text.every(|text, at| element(text, at, tag, true)).into_iter().map(|found| found.captures[0].clone()).collect()
}

/// `<k>([\s\S]*?)</k>`, case blind: what the first `<k>` holds up to the next `</k>`, or empty (`part`).
pub fn part(text: &Text, tag: &str) -> String {
    let open = format!("<{tag}>");
    let Some(start) = text.find(&open, 0, true) else { return String::new() };
    let inner = start + open.chars().count();
    text.find(&format!("</{tag}>"), inner, true).map(|close| text.slice(inner, close)).unwrap_or_default()
}

/// `<(name)>\s*([^<]*?)\s*</\1>` at a place: a named element and its trimmed text.
pub fn named_element(text: &Text, at: usize) -> Option<Found> {
    let (name, after) = text.name(at + 1)?;
    if text.at(after) != Some('>') {
        return None;
    }
    let (inner, end) = text.trimmed_before(after + 1, &format!("</{name}>"), false)?;
    Some(Found { start: at, end, captures: vec![name, inner] })
}

/// Comments taken out (`/<!--[\s\S]*?-->/g`).
pub fn strip(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find("<!--") {
        let Some(close) = rest[open + 4..].find("-->") else { break };
        out.push_str(&rest[..open]);
        rest = &rest[open + 4 + close + 3..];
    }
    out.push_str(rest);
    out
}

/// Split at runs of white space (`split(/\s+/)`), the empty words left out.
pub fn words(text: &str) -> Vec<String> {
    text.split(is_space).filter(|word| !word.is_empty()).map(str::to_owned).collect()
}
