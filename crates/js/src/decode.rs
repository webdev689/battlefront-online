//! Bytes decoded as the reference's `TextDecoder` decodes them: a byte order mark at the start is dropped, and a
//! broken sequence becomes U+FFFD.

/// The characters of 0x80 to 0x9f in windows-1252, as browsers decode it; the rest are Latin-1.
const HIGH: [char; 32] = [
    '\u{20ac}', '\u{81}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{2c6}', '\u{2030}',
    '\u{160}', '\u{2039}', '\u{152}', '\u{8d}', '\u{17d}', '\u{8f}', '\u{90}', '\u{2018}', '\u{2019}', '\u{201c}',
    '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}', '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{9d}',
    '\u{17e}', '\u{178}',
];

pub fn windows_1252(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&byte| match byte {
            0x80..=0x9f => HIGH[usize::from(byte - 0x80)],
            _ => char::from(byte),
        })
        .collect()
}

/// UTF-16, little- or big-endian. A surrogate without its other half, or a last byte without its pair, is U+FFFD;
/// a lone surrogate at the end and a last odd byte make one between them.
pub fn utf16(bytes: &[u8], little_endian: bool) -> String {
    let pairs = bytes.chunks_exact(2);
    let odd = !pairs.remainder().is_empty();
    let mut text = String::with_capacity(bytes.len() / 2);
    let mut leading: Option<u16> = None;
    for pair in pairs {
        let unit =
            if little_endian { u16::from_le_bytes([pair[0], pair[1]]) } else { u16::from_be_bytes([pair[0], pair[1]]) };
        if let Some(high) = leading.take() {
            if (0xdc00..0xe000).contains(&unit) {
                let code = 0x10000 + ((u32::from(high) - 0xd800) << 10) + (u32::from(unit) - 0xdc00);
                text.push(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
                continue;
            }
            text.push(char::REPLACEMENT_CHARACTER);
        }
        match unit {
            0xd800..0xdc00 => leading = Some(unit),
            0xdc00..0xe000 => text.push(char::REPLACEMENT_CHARACTER),
            _ => text.push(char::from_u32(u32::from(unit)).unwrap_or(char::REPLACEMENT_CHARACTER)),
        }
    }
    if leading.is_some() || odd {
        text.push(char::REPLACEMENT_CHARACTER);
    }
    without_mark(text)
}

pub fn utf8(bytes: &[u8]) -> String {
    without_mark(String::from_utf8_lossy(bytes).into_owned())
}

fn without_mark(text: String) -> String {
    match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text,
    }
}
