//! The unit name files GameConstants.xml's ShipNameTextFiles lists (`decodeNameFile` and `readNameList` in the
//! reference's `game/unitnames.js`): one name a line, in whatever encoding the file was saved in.

use js::{trim, utf8, utf16, windows_1252};

/// The pairs of bytes looked at to tell UTF-16 saved without a byte order mark.
const SAMPLED_PAIRS: usize = 256;

/// A name file's text: UTF-16 or UTF-8 by its byte order mark, UTF-16 without one when one half of each pair is
/// mostly zero (as Latin names in it are), else windows-1252.
pub fn decode_name_file(bytes: &[u8]) -> String {
    match bytes {
        [0xff, 0xfe, ..] => utf16(bytes, true),
        [0xfe, 0xff, ..] => utf16(bytes, false),
        [0xef, 0xbb, 0xbf, ..] => utf8(bytes),
        _ => match unmarked_utf16(bytes) {
            Some(little_endian) => utf16(bytes, little_endian),
            None => windows_1252(bytes),
        },
    }
}

/// Whether the file is UTF-16 without a mark: little-endian when its odd bytes are mostly zero and its even ones
/// hardly ever, big-endian the other way round.
fn unmarked_utf16(bytes: &[u8]) -> Option<bool> {
    let pairs = SAMPLED_PAIRS.min(bytes.len() / 2);
    if pairs < 2 {
        return None;
    }
    let zeros = |half: usize| (0..pairs).filter(|pair| bytes[2 * pair + half] == 0).count() as f64;
    let (even, odd, pairs) = (zeros(0), zeros(1), pairs as f64);
    // The reference's own thresholds, compared in floating point as it compares them.
    if odd > pairs * 0.6 && even < pairs * 0.1 {
        Some(true)
    } else if even > pairs * 0.6 && odd < pairs * 0.1 {
        Some(false)
    } else {
        None
    }
}

/// The names of a name file: each line trimmed, the empty ones left out.
pub fn name_list(bytes: &[u8]) -> Vec<String> {
    let text = decode_name_file(bytes);
    let lines = text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line));
    lines.map(trim).filter(|line| !line.is_empty()).map(String::from).collect()
}
