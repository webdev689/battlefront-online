//! Map files built in memory, and a database of the few types they name.

#![cfg(test)]

mod ground;
mod header;
mod land;
mod ted;

use xml::Database;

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

/// Text in UTF-16, little-endian, with its NUL.
fn wide(value: &str) -> Vec<u8> {
    value.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// The CRC a map names a type by.
fn crc(name: &str) -> u32 {
    xml::crc32(&name.to_uppercase())
}

/// The name of a type by its place.
fn type_name(database: &Database, place: usize) -> &str {
    database.types.at(place).unwrap().name()
}

/// Two skies, one for space and one for land, and a unit.
fn database() -> Database {
    let files = [
        ("Data/XML/GameConstants.xml", "<GameConstants><Max_Players>8</Max_Players></GameConstants>"),
        ("Data/XML/GameObjectFiles.xml", "<Files><File>Things.xml</File></Files>"),
        (
            "Data/XML/Things.xml",
            "<Things>\
             <Sky Name=\"Stars\"><Space_Model_Name>stars.alo</Space_Model_Name></Sky>\
             <Sky Name=\"Clouds\"><Land_Model_Name>clouds.alo</Land_Model_Name></Sky>\
             <Unit Name=\"Trooper\"></Unit>\
             </Things>",
        ),
    ];
    let read = |path: &str| files.iter().find(|(name, _)| *name == path).map(|(_, text)| text.as_bytes().to_vec());
    Database::load(&read).unwrap()
}
