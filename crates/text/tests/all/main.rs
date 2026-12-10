//! Text files built in memory.

#![cfg(test)]

mod master;
mod names;

/// A MasterTextFile holding each `(id, string)` in order.
fn master_file(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(u32::try_from(entries.len()).unwrap().to_le_bytes());
    for (id, string) in entries {
        out.extend(0_u32.to_le_bytes());
        out.extend(u32::try_from(string.encode_utf16().count()).unwrap().to_le_bytes());
        out.extend(u32::try_from(id.len()).unwrap().to_le_bytes());
    }
    for (_, string) in entries {
        out.extend(string.encode_utf16().flat_map(u16::to_le_bytes));
    }
    for (id, _) in entries {
        out.extend(id.bytes());
    }
    out
}
