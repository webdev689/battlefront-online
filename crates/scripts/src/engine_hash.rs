//! The original engine's hash-table order (`enginehash.js`), on which the order story plots and events are visited
//! depends.

use std::collections::HashMap;
use std::hash::Hash;

/// `crc32`: zlib's CRC-32 over the low byte of each of the text's UTF-16 units, as the reference reads
/// `charCodeAt`.
pub fn crc32(text: &str) -> u32 {
    let mut crc = u32::MAX;
    for unit in text.encode_utf16() {
        let mut low = (crc ^ u32::from(unit)) & 0xff;
        for _ in 0..8 {
            low = if low & 1 == 1 { (low >> 1) ^ 0xedb8_8320 } else { low >> 1 };
        }
        crc = (crc >> 8) ^ low;
    }
    crc ^ u32::MAX
}

/// `scramble`: the bucket a CRC falls in before the mask, one step of Park and Miller's generator on it.
fn scramble(crc: u32) -> u32 {
    let seed = i64::from((crc ^ 0xdead_beef) & 0x7fff_ffff);
    let mut mixed = (seed % 127_773) * 16_807 - (seed / 127_773) * 2_836;
    if mixed < 0 {
        mixed += 0x7fff_ffff;
    }
    mixed as u32
}

#[derive(Debug, Clone)]
struct Entry<Id> {
    id: Id,
    crc: u32,
    mix: u32,
}

/// `EngineHash`: ids kept as the engine's table keeps them, each bucket's entries together in ascending CRC, the
/// buckets in the order each was first filled since the table last grew.
#[derive(Debug, Clone)]
pub struct EngineHash<Id> {
    buckets: u32,
    list: Vec<Entry<Id>>,
    crcs: HashMap<Id, u32>,
}

impl<Id: Clone + Eq + Hash> Default for EngineHash<Id> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Id: Clone + Eq + Hash> EngineHash<Id> {
    pub fn new() -> Self {
        Self { buckets: 8, list: Vec::new(), crcs: HashMap::new() }
    }

    pub fn buckets(&self) -> u32 {
        self.buckets
    }

    /// The bucket count, as the reference's field is set: a save sets it on an empty table (`plotBuckets`), so that
    /// adding its list again keeps the order.
    pub fn set_buckets(&mut self, buckets: u32) {
        self.buckets = buckets;
    }

    fn bucket(&self, mix: u32) -> u32 {
        mix & self.buckets.wrapping_sub(1)
    }

    /// `place`: after the last entry of the first run in the entry's bucket, moved back past those of greater CRC;
    /// at the end when the bucket has none.
    fn place(&mut self, entry: Entry<Id>) {
        let bucket = self.bucket(entry.mix);
        let mut run: Option<(usize, usize)> = None;
        for (index, other) in self.list.iter().enumerate() {
            if self.bucket(other.mix) == bucket {
                run = Some((run.map_or(index, |(low, _)| low), index));
            } else if run.is_some() {
                break;
            }
        }
        let Some((low, high)) = run else {
            self.list.push(entry);
            return;
        };
        let mut at = high + 1;
        while at > low && self.list[at - 1].crc > entry.crc {
            at -= 1;
        }
        self.list.insert(at, entry);
    }

    /// `grow`: eight times the buckets while under 512, else enough for the size, rounded up to a power of two; each
    /// entry placed again in the old order.
    fn grow(&mut self, size: usize) {
        let old = u64::from(self.buckets);
        let mut want = (size as u64).max(8);
        if old < 512 && old * 8 >= want {
            want = old * 8;
        }
        self.buckets = u32::try_from(want.next_power_of_two()).unwrap_or(u32::MAX);
        for entry in std::mem::take(&mut self.list) {
            self.place(entry);
        }
    }

    /// `add`: false, the table unchanged, when the id is in it already.
    pub fn add(&mut self, id: Id, crc: u32) -> bool {
        if self.crcs.contains_key(&id) {
            return false;
        }
        let size = self.list.len() + 1;
        if size as u64 > u64::from(self.buckets) {
            self.grow(size);
        }
        self.crcs.insert(id.clone(), crc);
        self.place(Entry { id, crc, mix: scramble(crc) });
        true
    }

    /// `delete`: false when the id is not in the table.
    pub fn delete(&mut self, id: &Id) -> bool {
        if self.crcs.remove(id).is_none() {
            return false;
        }
        self.list.retain(|entry| entry.id != *id);
        true
    }

    pub fn contains(&self, id: &Id) -> bool {
        self.crcs.contains_key(id)
    }

    /// `order`: the ids in the table's order.
    pub fn order(&self) -> Vec<Id> {
        self.list.iter().map(|entry| entry.id.clone()).collect()
    }

    /// The bucket an id falls in, and its CRC.
    pub fn place_of(&self, id: &Id) -> Option<(u32, u32)> {
        self.crcs.get(id).map(|&crc| (self.bucket(scramble(crc)), crc))
    }
}
