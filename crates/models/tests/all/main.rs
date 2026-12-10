//! Model and animation files built in memory.

#![cfg(test)]

mod ala;
mod alo;
mod bounds;
mod collision;
mod particles;
mod pose;

/// A chunk of a kind around its bytes.
fn chunk(kind: u32, body: &[u8]) -> Vec<u8> {
    let mut out = kind.to_le_bytes().to_vec();
    out.extend(u32::try_from(body.len()).unwrap().to_le_bytes());
    out.extend(body);
    out
}

/// A chunk holding other chunks.
fn holder(kind: u32, parts: &[Vec<u8>]) -> Vec<u8> {
    let body = parts.concat();
    let mut out = kind.to_le_bytes().to_vec();
    out.extend((u32::try_from(body.len()).unwrap() | 0x8000_0000).to_le_bytes());
    out.extend(body);
    out
}

/// A mini chunk of a kind around its bytes.
fn mini(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![kind, u8::try_from(body.len()).unwrap()];
    out.extend(body);
    out
}

fn floats(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_le_bytes()).collect()
}

fn text(value: &str) -> Vec<u8> {
    let mut out = value.as_bytes().to_vec();
    out.push(0);
    out
}
