//! The game's typefaces, which its program carries inside it rather than as files. Found as the reference's browser
//! finds them (`scanGame` in `mods.js`): at every place in the program a TrueType font's header could start, a font of
//! 8 to 40 tables lying wholly inside the program, whose PostScript name is `EmpireAtWar-` and then letters, digits or
//! underscores.

/// A typeface inside the program: its PostScript name, and where its bytes lie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedFont {
    pub name: String,
    pub offset: u64,
    pub size: u64,
}

const HEADER: [u8; 4] = [0, 1, 0, 0];
const TABLES: std::ops::RangeInclusive<u64> = 8..=40;
/// The name record that holds the PostScript name.
const POSTSCRIPT: u64 = 6;
/// The Macintosh platform, whose names are single bytes; every other platform's are two, big-endian.
const MACINTOSH: u64 = 1;

pub fn embedded_fonts(program: &[u8]) -> Vec<EmbeddedFont> {
    let mut fonts = Vec::new();
    let mut from = 0;
    while let Some(found) = program.get(from..).and_then(|rest| rest.windows(4).position(|four| four == HEADER)) {
        let start = from + found;
        from = start + 1;
        if let Some(font) = font_at(program, start as u64) {
            fonts.push(font);
        }
    }
    fonts
}

fn font_at(program: &[u8], start: u64) -> Option<EmbeddedFont> {
    let length = program.len() as u64;
    let tables = big(program, start + 4, 2)?;
    if !TABLES.contains(&tables) || start + 12 + tables * 16 > length {
        return None;
    }
    let (mut end, mut name_table) = (0, None);
    for table in 0..tables {
        let record = start + 12 + table * 16;
        let tag = bytes(program, record, 4)?;
        let (offset, size) = (big(program, record + 8, 4)?, big(program, record + 12, 4)?);
        if !tag.iter().all(|byte| (b' '..=b'~').contains(byte)) || start + offset + size > length {
            return None;
        }
        if tag == b"name" {
            name_table = Some(start + offset);
        }
        end = end.max(offset + size);
    }
    // As the reference reads it, a name table at the program's very first byte is none.
    let name = postscript_name(program, name_table.filter(|&at| at != 0)?)?;
    let rest = name.strip_prefix("EmpireAtWar-")?;
    let good = !rest.is_empty() && rest.chars().all(|character| character.is_ascii_alphanumeric() || character == '_');
    good.then_some(EmbeddedFont { name, offset: start, size: end })
}

/// The first PostScript name the name table holds that is not empty.
fn postscript_name(program: &[u8], table: u64) -> Option<String> {
    let count = big(program, table + 2, 2)?;
    let strings = table + big(program, table + 4, 2)?;
    for record in 0..count {
        let at = table + 6 + record * 12;
        if big(program, at + 6, 2)? != POSTSCRIPT {
            continue;
        }
        let (platform, size, offset) = (big(program, at, 2)?, big(program, at + 8, 2)?, big(program, at + 10, 2)?);
        // A byte past the program's end reads as 0, as it does in the reference.
        let raw: String = (0..size)
            .map(|place| {
                let at = usize::try_from(strings + offset + place).ok();
                char::from(at.and_then(|at| program.get(at)).copied().unwrap_or(0))
            })
            .collect();
        let name = if platform == MACINTOSH { raw } else { raw.replace('\0', "") };
        if !name.is_empty() {
            return Some(name);
        }
    }
    None
}

fn bytes(program: &[u8], at: u64, size: u64) -> Option<&[u8]> {
    let start = usize::try_from(at).ok()?;
    program.get(start..start.checked_add(usize::try_from(size).ok()?)?)
}

/// A big-endian number of `size` bytes.
fn big(program: &[u8], at: u64, size: u64) -> Option<u64> {
    Some(bytes(program, at, size)?.iter().fold(0, |number, &byte| number << 8 | u64::from(byte)))
}
