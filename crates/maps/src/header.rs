//! What the game reads of a map without reading it all (`ted.js`): the header at its start, which the skirmish list
//! and the map's title read, and the markers the galactic base layout places structures and companies by.

use models::chunks::Reader;
use xml::Database;

use crate::Error;
use crate::read::utf16_to_nul;

/// A map's header (`parseMapHeader`): the mini chunks of its first chunk, when that chunk's type is 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// 1 for a land map, 2 for a space map; -1 when the header does not say.
    pub kind: i32,
    pub players: i32,
    /// The header's third number, whose meaning the reference does not know; a skirmish map has it not below 0.
    pub third: i32,
    /// The text its title is, in the game's strings.
    pub text_id: String,
    pub planet: String,
    /// In capitals: a map whose tag holds `CONTROL` is one of capturing points.
    pub tag: String,
    /// 1 for a player's own map, 0 for the game's.
    pub custom: u8,
}

/// A marker the galactic base layout reads from a map: an object's place across the map, 0 to 1 each way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marker {
    pub id: u32,
    pub crc: u32,
    /// The place of its type among the database's types.
    pub object_type: usize,
    pub x: f64,
    pub y: f64,
}

/// What the base layout reads of a land map (`parseMapLayoutHeader`): its markers, and how far it reaches, the cells
/// of its grid along a side, times 20.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub markers: Vec<Marker>,
    pub extent: f64,
}

/// A map's header, read from the first bytes of its file: a header the file does not have reads as the defaults.
pub fn parse_map_header(bytes: &[u8]) -> Header {
    let mut header = Header {
        kind: -1,
        players: 1,
        third: 0,
        text_id: String::new(),
        planet: String::new(),
        tag: String::new(),
        custom: 0,
    };
    let Some(raw) = first_chunk_size(bytes) else { return header };
    let end = chunk_end(bytes, raw & 0x7fff_ffff);
    let number = |at: usize| i32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let wide = |at: usize, size: usize| utf16_to_nul(bytes, at, size).unwrap_or_default();
    let mut place = 8;
    while place + 2 <= end {
        let (kind, size, at) = (bytes[place], usize::from(bytes[place + 1]), place + 2);
        if at + size > end {
            break;
        }
        match (kind, size) {
            (1, 4) => header.kind = number(at),
            (2, 4) => header.players = number(at),
            (3, 4) => header.third = number(at),
            (8, _) => header.text_id = wide(at, size),
            (9, _) => header.planet = wide(at, size),
            (10, _) => header.tag = wide(at, size).to_uppercase(),
            (11, 1..) => header.custom = bytes[at],
            _ => {}
        }
        place = at + size;
    }
    header
}

/// How many players a map is for, from the first bytes of its file (`parseMapPlayers`); none when its header does
/// not say.
pub fn parse_map_players(bytes: &[u8]) -> Option<i32> {
    let raw = first_chunk_size(bytes).filter(|raw| raw & 0x8000_0000 == 0)?;
    let end = chunk_end(bytes, raw);
    let mut place = 8;
    while place + 2 <= end {
        let (kind, size) = (bytes[place], usize::from(bytes[place + 1]));
        if kind == 2 && size == 4 && place + 6 <= end {
            let at = place + 2;
            return Some(i32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]));
        }
        place += 2 + size;
    }
    None
}

/// The size word of the file's first chunk, when that chunk's type is 0.
fn first_chunk_size(bytes: &[u8]) -> Option<u32> {
    let reader = Reader::new(bytes);
    match (reader.u32(0), reader.u32(4)) {
        (Ok(0), Ok(raw)) => Some(raw),
        _ => None,
    }
}

/// Where a chunk at the file's start of a size ends, or the file if sooner.
fn chunk_end(bytes: &[u8], size: u32) -> usize {
    bytes.len().min(usize::try_from(size).unwrap_or(usize::MAX).saturating_add(8))
}

/// A map's markers (`parseMapMarkerHeader`): each of a type in the database, with an id and a finite place. They lie
/// in the chunks of type 2 before any chunk of a type but 0, 2 or 3.
pub fn parse_map_marker_header(bytes: &[u8], database: &Database) -> Result<Vec<Marker>, Error> {
    let reader = Reader::new(bytes);
    let mut markers = Vec::new();
    for chunk in reader.top() {
        if chunk.kind == 2 && chunk.holds_chunks {
            for child in reader.chunks(chunk.start, chunk.end).iter().filter(|child| child.kind == 0xb) {
                let (mut id, mut crc, mut x, mut y) = (None, 0, 0.0, 0.0);
                for mini in reader.minis(child).iter().filter(|mini| mini.size == 4) {
                    match mini.kind {
                        0xc => id = Some(reader.u32(mini.start)?),
                        0xd => crc = reader.u32(mini.start)?,
                        0xe => x = f64::from(reader.f32(mini.start)?),
                        0xf => y = f64::from(reader.f32(mini.start)?),
                        _ => {}
                    }
                }
                let found = database.type_by_crc(crc).map(|found| found.place());
                if let (Some(id), Some(object_type)) = (id, found)
                    && x.is_finite()
                    && y.is_finite()
                {
                    markers.push(Marker { id, crc, object_type, x, y });
                }
            }
        } else if chunk.kind != 0 && chunk.kind != 3 {
            break;
        }
    }
    Ok(markers)
}

/// A land map's markers and extent, read from its whole file. The extent is that of the first chunk of type 0 in
/// each terrain chunk, the last of them kept; 0 when there is none.
pub fn parse_map_layout_header(bytes: &[u8], database: &Database) -> Result<Layout, Error> {
    let markers = parse_map_marker_header(bytes, database)?;
    let reader = Reader::new(bytes);
    let mut extent = 0.0;
    for root in reader.top().iter().filter(|root| root.kind == 1 && root.holds_chunks) {
        for terrain in
            reader.chunks(root.start, root.end).iter().filter(|chunk| chunk.kind == 0x101 && chunk.holds_chunks)
        {
            let children = reader.chunks(terrain.start, terrain.end);
            if let Some(head) = children.iter().find(|child| child.kind == 0 && !child.holds_chunks) {
                for mini in reader.minis(head).iter().filter(|mini| mini.kind == 0 && mini.size == 4) {
                    extent = f64::from(reader.u32(mini.start)?) * 20.0;
                }
            }
        }
    }
    Ok(Layout { markers, extent })
}
