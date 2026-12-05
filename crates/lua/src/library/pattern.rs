//! 5.0's patterns (`lstrlib.c`, `match` and what it calls): a subject matched from a place, the pattern ending at its
//! first zero byte as C reads it. Classes are C's in its own locale, and a byte past 127 escaped by `%` matches
//! nothing, as C compares it as a negative `char`. Each step of matching counts against a budget, the run's steps
//! left, so a pattern that backtracks without end meets the run limit.

/// The most captures a pattern may make (`MAX_CAPTURES`).
const MAX_CAPTURES: usize = 32;

/// Claude's call: matching nests at most this deep, each item that may repeat or capture a level, as 5.2 stops
/// it; 5.0 nests until C's stack runs out.
const MAX_DEPTH: usize = 200;

const ESCAPE: u8 = b'%';

/// How far a capture reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reach {
    /// Opened and not yet closed (`CAP_UNFINISHED`).
    Open,
    /// `()`, which captures its place (`CAP_POSITION`).
    Place,
    Bytes(usize),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Capture {
    pub(super) start: usize,
    pub(super) reach: Reach,
}

/// A capture as Lua is given it: bytes, or a place counted from 1.
#[derive(Debug)]
pub(super) enum Piece {
    Bytes(Vec<u8>),
    Place(usize),
}

/// Why matching stopped short of an answer.
#[derive(Debug)]
pub(super) enum Failure {
    /// 5.0's words for a pattern it refuses.
    Refused(&'static str),
    /// The budget ran out.
    OutOfSteps,
}

/// One match of a pattern against a subject (`MatchState`).
pub(super) struct Matcher<'text> {
    subject: &'text [u8],
    pattern: &'text [u8],
    pub(super) captures: Vec<Capture>,
    depth: usize,
    pub(super) steps: u64,
    budget: u64,
}

impl<'text> Matcher<'text> {
    /// A matcher of the pattern, read to its first zero byte, against the subject, with steps to spend.
    pub(super) fn new(subject: &'text [u8], pattern: &'text [u8], budget: u64) -> Self {
        let end = pattern.iter().position(|&byte| byte == 0).unwrap_or(pattern.len());
        Self { subject, pattern: &pattern[..end], captures: Vec::new(), depth: 0, steps: 0, budget }
    }

    /// Where a match from the subject's place `start` by the pattern from `from` ends, if it does, its captures
    /// made afresh.
    pub(super) fn match_from(&mut self, start: usize, from: usize) -> Result<Option<usize>, Failure> {
        self.captures.clear();
        self.end_of(start, from)
    }

    /// The pattern's byte at a place, 0 past its end, as C reads its terminating zero.
    fn at(&self, place: usize) -> u8 {
        self.pattern.get(place).copied().unwrap_or(0)
    }

    fn step(&mut self) -> Result<(), Failure> {
        self.steps += 1;
        if self.steps > self.budget { Err(Failure::OutOfSteps) } else { Ok(()) }
    }

    /// `match`, one level deeper.
    fn end_of(&mut self, subject: usize, pattern: usize) -> Result<Option<usize>, Failure> {
        if self.depth == MAX_DEPTH {
            return Err(Failure::Refused("pattern too complex"));
        }
        self.depth += 1;
        let end = self.match_here(subject, pattern);
        self.depth -= 1;
        end
    }

    /// `match`: where a match from `subject` by the pattern from `pattern` ends; a single item that must match once
    /// goes on in a loop, as 5.0's `goto init` does.
    fn match_here(&mut self, mut subject: usize, mut pattern: usize) -> Result<Option<usize>, Failure> {
        loop {
            self.step()?;
            let next = self.at(pattern + 1);
            match self.at(pattern) {
                b'(' if next == b')' => return self.start_capture(subject, pattern + 2, Reach::Place),
                b'(' => return self.start_capture(subject, pattern + 1, Reach::Open),
                b')' => return self.end_capture(subject, pattern + 1),
                ESCAPE if next == b'b' => match self.balanced(subject, pattern + 2)? {
                    Some(end) => (subject, pattern) = (end, pattern + 4),
                    None => return Ok(None),
                },
                ESCAPE if next == b'f' => {
                    pattern += 2;
                    if self.at(pattern) != b'[' {
                        return Err(Failure::Refused("missing `[' after `%f' in pattern"));
                    }
                    let class_end = self.class_end(pattern)?;
                    let previous = subject.checked_sub(1).map_or(0, |before| self.subject[before]);
                    let current = self.subject.get(subject).copied().unwrap_or(0);
                    if self.in_brackets(previous, pattern, class_end - 1)
                        || !self.in_brackets(current, pattern, class_end - 1)
                    {
                        return Ok(None);
                    }
                    pattern = class_end;
                }
                ESCAPE if next.is_ascii_digit() => match self.same_as_capture(subject, next)? {
                    Some(end) => (subject, pattern) = (end, pattern + 2),
                    None => return Ok(None),
                },
                0 => return Ok(Some(subject)),
                b'$' if next == 0 => return Ok((subject == self.subject.len()).then_some(subject)),
                _ => {
                    let class_end = self.class_end(pattern)?;
                    let matches = self.subject.get(subject).is_some_and(|&byte| self.single(byte, pattern, class_end));
                    match self.at(class_end) {
                        b'?' => {
                            if matches && let Some(end) = self.end_of(subject + 1, class_end + 1)? {
                                return Ok(Some(end));
                            }
                            pattern = class_end + 1;
                        }
                        b'*' => return self.longest(subject, pattern, class_end),
                        b'+' => return if matches { self.longest(subject + 1, pattern, class_end) } else { Ok(None) },
                        b'-' => return self.shortest(subject, pattern, class_end),
                        _ if matches => (subject, pattern) = (subject + 1, class_end),
                        _ => return Ok(None),
                    }
                }
            }
        }
    }

    /// Where the single item at `pattern` ends (`luaI_classend`).
    fn class_end(&self, pattern: usize) -> Result<usize, Failure> {
        let mut place = pattern + 1;
        match self.at(pattern) {
            ESCAPE if self.at(place) == 0 => Err(Failure::Refused("malformed pattern (ends with `%')")),
            ESCAPE => Ok(place + 1),
            b'[' => {
                if self.at(place) == b'^' {
                    place += 1;
                }
                loop {
                    if self.at(place) == 0 {
                        return Err(Failure::Refused("malformed pattern (missing `]')"));
                    }
                    place += 1;
                    if self.at(place - 1) == ESCAPE && self.at(place) != 0 {
                        place += 1;
                    }
                    if self.at(place) == b']' {
                        return Ok(place + 1);
                    }
                }
            }
            _ => Ok(place),
        }
    }

    /// Whether a byte matches the single item from `pattern` to `class_end` (`luaI_singlematch`).
    fn single(&self, byte: u8, pattern: usize, class_end: usize) -> bool {
        match self.at(pattern) {
            b'.' => true,
            ESCAPE => in_class(byte, self.at(pattern + 1)),
            b'[' => self.in_brackets(byte, pattern, class_end - 1),
            other => other == byte,
        }
    }

    /// Whether a byte is in the set from `[` at `open` to `]` at `close` (`matchbracketclass`).
    fn in_brackets(&self, byte: u8, open: usize, close: usize) -> bool {
        let (mut place, inside) = if self.at(open + 1) == b'^' { (open + 1, false) } else { (open, true) };
        loop {
            place += 1;
            if place >= close {
                return !inside;
            }
            if self.at(place) == ESCAPE {
                place += 1;
                if in_class(byte, self.at(place)) {
                    return inside;
                }
            } else if self.at(place + 1) == b'-' && place + 2 < close {
                place += 2;
                if (self.at(place - 2)..=self.at(place)).contains(&byte) {
                    return inside;
                }
            } else if self.at(place) == byte {
                return inside;
            }
        }
    }

    /// `%bxy` (`matchbalance`): where a run from `x` to its matching `y` ends.
    fn balanced(&mut self, subject: usize, pattern: usize) -> Result<Option<usize>, Failure> {
        let (open, close) = (self.at(pattern), self.at(pattern + 1));
        if open == 0 || close == 0 {
            return Err(Failure::Refused("unbalanced pattern"));
        }
        if self.subject.get(subject) != Some(&open) {
            return Ok(None);
        }
        let mut depth = 1;
        for place in subject + 1..self.subject.len() {
            self.step()?;
            if self.subject[place] == close {
                depth -= 1;
                if depth == 0 {
                    return Ok(Some(place + 1));
                }
            } else if self.subject[place] == open {
                depth += 1;
            }
        }
        Ok(None)
    }

    /// `*` and `+` (`max_expand`): as many as match, then fewer until the rest matches.
    fn longest(&mut self, subject: usize, pattern: usize, class_end: usize) -> Result<Option<usize>, Failure> {
        let mut count = 0;
        while self.subject.get(subject + count).is_some_and(|&byte| self.single(byte, pattern, class_end)) {
            self.step()?;
            count += 1;
        }
        loop {
            if let Some(end) = self.end_of(subject + count, class_end + 1)? {
                return Ok(Some(end));
            }
            let Some(fewer) = count.checked_sub(1) else { return Ok(None) };
            count = fewer;
        }
    }

    /// `-` (`min_expand`): as few as let the rest match.
    fn shortest(&mut self, mut subject: usize, pattern: usize, class_end: usize) -> Result<Option<usize>, Failure> {
        loop {
            if let Some(end) = self.end_of(subject, class_end + 1)? {
                return Ok(Some(end));
            }
            if !self.subject.get(subject).is_some_and(|&byte| self.single(byte, pattern, class_end)) {
                return Ok(None);
            }
            subject += 1;
        }
    }

    /// `(` (`start_capture`).
    fn start_capture(&mut self, subject: usize, pattern: usize, reach: Reach) -> Result<Option<usize>, Failure> {
        if self.captures.len() >= MAX_CAPTURES {
            return Err(Failure::Refused("too many captures"));
        }
        self.captures.push(Capture { start: subject, reach });
        let end = self.end_of(subject, pattern)?;
        if end.is_none() {
            self.captures.pop();
        }
        Ok(end)
    }

    /// `)` (`end_capture`): the latest open capture closed.
    fn end_capture(&mut self, subject: usize, pattern: usize) -> Result<Option<usize>, Failure> {
        let Some(open) = self.captures.iter().rposition(|capture| capture.reach == Reach::Open) else {
            return Err(Failure::Refused("invalid pattern capture"));
        };
        self.captures[open].reach = Reach::Bytes(subject - self.captures[open].start);
        let end = self.end_of(subject, pattern)?;
        if end.is_none() {
            self.captures[open].reach = Reach::Open;
        }
        Ok(end)
    }

    /// `%1` to `%9` (`match_capture`): the same bytes as a closed capture; a place capture's length is C's
    /// `CAP_POSITION` read unsigned, so it never matches.
    fn same_as_capture(&self, subject: usize, digit: u8) -> Result<Option<usize>, Failure> {
        let capture = self.captures[self.capture_index(digit)?];
        let Reach::Bytes(length) = capture.reach else { return Ok(None) };
        let same = self.subject.get(subject..subject + length) == Some(&self.subject[capture.start..][..length]);
        Ok(same.then_some(subject + length))
    }

    /// What a match gives (`push_captures`): its captures, or the bytes from `whole` where it made none and they are
    /// wanted.
    pub(super) fn captured(&self, whole: Option<(usize, usize)>) -> Result<Vec<Piece>, Failure> {
        match whole {
            Some((start, end)) if self.captures.is_empty() => Ok(vec![Piece::Bytes(self.subject[start..end].to_vec())]),
            _ => (0..self.captures.len()).map(|index| self.capture(index)).collect(),
        }
    }

    /// A capture's bytes, or its place counted from 1 (`push_onecapture`).
    pub(super) fn capture(&self, index: usize) -> Result<Piece, Failure> {
        let Capture { start, reach } = self.captures[index];
        match reach {
            Reach::Open => Err(Failure::Refused("unfinished capture")),
            Reach::Place => Ok(Piece::Place(start + 1)),
            Reach::Bytes(length) => Ok(Piece::Bytes(self.subject[start..start + length].to_vec())),
        }
    }

    /// The capture a digit names, from 1 (`check_capture`).
    pub(super) fn capture_index(&self, digit: u8) -> Result<usize, Failure> {
        match usize::from(digit).checked_sub(usize::from(b'1')) {
            Some(index) if index < self.captures.len() && self.captures[index].reach != Reach::Open => Ok(index),
            _ => Err(Failure::Refused("invalid capture index")),
        }
    }
}

/// Whether a byte is in the class a pattern names after `%` (`match_class`), C's classes in its own locale. A class
/// byte past 127 is a negative `char` to C, so it equals no byte.
fn in_class(byte: u8, class: u8) -> bool {
    let found = match class.to_ascii_lowercase() {
        b'a' => byte.is_ascii_alphabetic(),
        b'c' => byte.is_ascii_control(),
        b'd' => byte.is_ascii_digit(),
        b'l' => byte.is_ascii_lowercase(),
        b'p' => byte.is_ascii_punctuation(),
        b's' => matches!(byte, b' ' | b'\t'..=b'\r'),
        b'u' => byte.is_ascii_uppercase(),
        b'w' => byte.is_ascii_alphanumeric(),
        b'x' => byte.is_ascii_hexdigit(),
        b'z' => byte == 0,
        _ => return class < 0x80 && class == byte,
    };
    found == class.is_ascii_lowercase()
}
