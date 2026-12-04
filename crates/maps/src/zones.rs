//! A land map's zones (`parseZones` in `ted.js`): the areas its AI plans by, each a set of cells, values its scripts
//! read, and links to the zones beside it.

use indexmap::IndexMap;
use models::chunks::{Chunk, Reader};

use crate::Error;
use crate::read::bytes_to_nul;

#[derive(Debug, Clone, PartialEq)]
pub struct Zone {
    /// Its number, by which links name it: its place among the zones unless the file gives another.
    pub index: i64,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub cells: Vec<u32>,
    /// Its values by name, in the order JavaScript gives an object's keys: names that are array indexes first, in
    /// order, then the rest in the order first written. A value named `__proto__` is lost, as it is in the reference.
    pub props: IndexMap<String, i32>,
    pub links: Vec<ZoneLink>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoneLink {
    /// The number of the zone it leads to.
    pub to: usize,
    pub flags: u32,
}

/// The zones of a zones chunk. A link leads to the last zone of its id; one to no zone, or to a zone whose number is
/// below 0, is dropped.
pub(crate) fn parse_zones(reader: &Reader<'_>, chunk: &Chunk) -> Result<Vec<Zone>, Error> {
    let mut zones = Vec::new();
    let mut ids: Vec<i64> = Vec::new();
    let mut wanted: Vec<Vec<(i64, u32)>> = Vec::new();
    for zone_chunk in reader.chunks(chunk.start, chunk.end) {
        if zone_chunk.kind != 0 || !zone_chunk.holds_chunks {
            continue;
        }
        let index = i64::try_from(zones.len()).unwrap_or(i64::MAX);
        let mut zone = Zone {
            index,
            name: String::new(),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            cells: Vec::new(),
            props: IndexMap::new(),
            links: Vec::new(),
        };
        let (mut id, mut prop, mut links) = (-1, None, Vec::new());
        let mut written = Vec::new();
        for part in reader.chunks(zone_chunk.start, zone_chunk.end) {
            match (part.kind, part.holds_chunks) {
                (0, false) => {
                    for mini in reader.minis(&part) {
                        let wide = mini.size >= 4;
                        match mini.kind {
                            1 => zone.name = bytes_to_nul(reader, mini.start, mini.size)?,
                            2 if wide => id = i64::from(reader.u32(mini.start)?),
                            5 if mini.size >= 12 => {
                                let [x, y, z] = reader.floats::<3>(mini.start)?;
                                (zone.x, zone.y, zone.z) = (f64::from(x), f64::from(y), f64::from(z));
                            }
                            8 => prop = Some(bytes_to_nul(reader, mini.start, mini.size)?),
                            9 if wide && prop.is_some() => {
                                let value = reader.i32(mini.start)?;
                                written.extend(prop.take().map(|name| (name, value)));
                            }
                            0xd if wide => zone.index = i64::from(reader.i32(mini.start)?),
                            _ => {}
                        }
                    }
                }
                (7, true) => {
                    zone.cells.clear();
                    for cell in reader.chunks(part.start, part.end) {
                        for mini in reader.minis(&cell).iter().filter(|mini| mini.kind == 1 && mini.size >= 4) {
                            zone.cells.push(reader.u32(mini.start)?);
                        }
                    }
                }
                (0xe, true) => {
                    for link in reader.chunks(part.start, part.end) {
                        let (mut to, mut flags) = (-1, 0);
                        for mini in reader.minis(&link).iter().filter(|mini| mini.size >= 4) {
                            match mini.kind {
                                1 => to = i64::from(reader.u32(mini.start)?),
                                2 => flags = reader.u32(mini.start)?,
                                _ => {}
                            }
                        }
                        links.push((to, flags));
                    }
                }
                _ => {}
            }
        }
        zone.props = object_order(written);
        ids.push(id);
        wanted.push(links);
        zones.push(zone);
    }
    let numbers: Vec<i64> = zones.iter().map(|zone| zone.index).collect();
    let number_of = |id: i64| ids.iter().rposition(|&found| found == id).map(|at| numbers[at]);
    for (zone, links) in zones.iter_mut().zip(wanted) {
        zone.links = links
            .into_iter()
            .filter_map(|(id, flags)| Some(ZoneLink { to: usize::try_from(number_of(id)?).ok()?, flags }))
            .collect();
    }
    Ok(zones)
}

/// Values set on a JavaScript object one by one, in the order its keys then come: array indexes first, in order,
/// then the rest as first set. Setting `__proto__` to a number does nothing.
fn object_order(written: Vec<(String, i32)>) -> IndexMap<String, i32> {
    let mut values: IndexMap<String, i32> = IndexMap::new();
    for (name, value) in written.into_iter().filter(|(name, _)| name != "__proto__") {
        values.insert(name, value);
    }
    let mut indexes: Vec<(u32, String, i32)> = Vec::new();
    let mut rest = IndexMap::new();
    for (name, value) in values {
        match array_index(&name) {
            Some(number) => indexes.push((number, name, value)),
            None => {
                rest.insert(name, value);
            }
        }
    }
    indexes.sort_by_key(|(number, _, _)| *number);
    indexes.into_iter().map(|(_, name, value)| (name, value)).chain(rest).collect()
}

/// The number a key is when JavaScript takes it as an array index: digits with no leading zero, below 2^32 - 1.
fn array_index(name: &str) -> Option<u32> {
    let canonical =
        !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_digit()) && (name == "0" || !name.starts_with('0'));
    name.parse::<u32>().ok().filter(|&number| canonical && number < u32::MAX)
}
