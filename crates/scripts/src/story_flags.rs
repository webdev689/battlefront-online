//! Story flags (`storyflags.js`): whole numbers kept by the CRC-32 of a flag's name in capitals.

use indexmap::IndexMap;

/// The CRC-32 of a name in capitals, over its UTF-8 bytes; with `limit`, over the first 31 alone (`flagKey`).
fn flag_key(name: &str, limit: bool) -> u32 {
    let upper = name.to_uppercase();
    let bytes = upper.as_bytes();
    let bytes = if limit { &bytes[..bytes.len().min(31)] } else { bytes };
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc = TABLE[((crc ^ u32::from(byte)) & 0xff) as usize] ^ (crc >> 8);
    }
    crc ^ u32::MAX
}

const TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut index = 0;
    while index < 256 {
        let mut crc = index as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 == 1 { 0xedb8_8320 ^ (crc >> 1) } else { crc >> 1 };
            bit += 1;
        }
        table[index] = crc;
        index += 1;
    }
    table
};

/// `parseInt(text, 10) || 0` taken as a whole number of 32 bits.
fn whole(text: &str) -> i32 {
    js::to_int32(js::parse_int(text))
}

/// `StoryFlags`: kept in the order each key was first set, as a save keeps them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoryFlags {
    values: IndexMap<u32, i32>,
}

impl StoryFlags {
    /// From a saved list of keys and values; a key given again takes the later value in the earlier place.
    pub fn restore(saved: &[(u32, i32)]) -> Self {
        Self { values: saved.iter().copied().collect() }
    }

    /// `get`: by the CRC of the whole name.
    pub fn get(&self, name: &str) -> Option<i32> {
        self.values.get(&flag_key(name, false)).copied()
    }

    /// `set`: by the CRC of the name's first 31 bytes, as the original keeps a flag's name, so a longer name set is
    /// not found by `get`.
    pub fn set(&mut self, name: &str, value: &str) {
        self.values.insert(flag_key(name, true), whole(value));
    }

    /// `increment`: false, nothing changed, when the flag was never set.
    pub fn increment(&mut self, name: &str, amount: &str) -> bool {
        let Some(old) = self.get(name) else {
            return false;
        };
        let amount = js::parse_int(amount);
        let sum = f64::from(old) + if amount.is_nan() { 0.0 } else { amount };
        self.values.insert(flag_key(name, false), js::to_int32(sum));
        true
    }

    /// `snapshot`: every key and value, in order.
    pub fn snapshot(&self) -> Vec<(u32, i32)> {
        self.values.iter().map(|(&key, &value)| (key, value)).collect()
    }
}
