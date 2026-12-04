//! A whole map (`parseTED` and `parseObject` in `ted.js`): its chunks walked in order, each kind read where it lies.

use models::chunks::{Chunk, Reader};
use xml::Database;

use crate::Error;
use crate::environment::{Environment, parse_environment};
use crate::read::{bytes_to_nul, utf16_to_nul};
use crate::terrain::{OUTSIDE_MAP, Terrain, filled, parse_terrain};
use crate::zones::{Zone, parse_zones};

#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    /// The text its title is, in the game's strings.
    pub text_id: String,
    pub planet: String,
    /// Its objects whose types are in the database, in the file's order.
    pub objects: Vec<MapObject>,
    pub environments: Vec<Environment>,
    /// The environment it starts in: on a land map the one the file makes active, else the first.
    pub active_environment: Option<usize>,
    /// A land map's terrain.
    pub terrain: Option<Terrain>,
    /// A land map's zones; none when it has none.
    pub zones: Vec<Zone>,
    /// The corners of the map, and of the part of it that is played.
    pub min: [f64; 2],
    pub max: [f64; 2],
    pub play_min: [f64; 2],
    pub play_max: [f64; 2],
}

impl Map {
    pub fn environment(&self) -> Option<&Environment> {
        self.environments.get(self.active_environment?)
    }
}

/// An object placed on a map.
#[derive(Debug, Clone, PartialEq)]
pub struct MapObject {
    pub id: u32,
    pub crc: u32,
    /// The place of its type among the database's types.
    pub object_type: usize,
    /// The player who owns it; -1 for none.
    pub owner: i32,
    pub position: [f64; 3],
    pub rotation: [f64; 3],
    pub scale: f64,
    /// The name the map's scripts find it by; empty for none.
    pub hint: String,
}

/// What the walk finds besides the map's own values.
struct Found {
    passability: Option<Chunk>,
    land_min: Option<[f64; 2]>,
    land_max: Option<[f64; 2]>,
    active: i32,
}

/// A map from its file. A value running past the end of the file, or a terrain grid larger than memory holds, is
/// refused, as the reference throws on them. Chunks are walked however deeply they nest.
pub fn parse_ted(bytes: &[u8], database: &Database) -> Result<Map, Error> {
    let reader = Reader::new(bytes);
    let mut map = Map {
        text_id: String::new(),
        planet: String::new(),
        objects: Vec::new(),
        environments: Vec::new(),
        active_environment: None,
        terrain: None,
        zones: Vec::new(),
        min: [-5000.0; 2],
        max: [5000.0; 2],
        play_min: [0.0; 2],
        play_max: [0.0; 2],
    };
    let (mut play_min, mut play_max) = (None, None);
    let mut found = Found { passability: None, land_min: None, land_max: None, active: -1 };
    // Each level's chunks and the next to read, as the reference's `visit` recurses through them.
    let mut levels = vec![(reader.top(), 0)];
    while let Some((chunks, next)) = levels.last_mut() {
        let Some(&chunk) = chunks.get(*next) else {
            levels.pop();
            continue;
        };
        *next += 1;
        let depth = levels.len() - 1;
        match (chunk.kind, chunk.holds_chunks) {
            (0, false) if depth == 0 => {
                for mini in reader.minis(&chunk) {
                    match mini.kind {
                        8 => map.text_id = utf16_to_nul(bytes, mini.start, mini.size)?,
                        9 => map.planet = utf16_to_nul(bytes, mini.start, mini.size)?,
                        _ => {}
                    }
                }
            }
            (0x103, false) => {
                for mini in reader.minis(&chunk).iter().filter(|mini| mini.size == 12) {
                    let corner = reader.floats::<2>(mini.start)?.map(f64::from);
                    match mini.kind {
                        4 => map.min = corner,
                        5 => (map.max, found.land_min) = (corner, Some(corner)),
                        6 => found.land_max = Some(corner),
                        7 => play_min = Some(corner),
                        8 => play_max = Some(corner),
                        _ => {}
                    }
                }
            }
            (0x06, false) if depth >= 2 && chunk.end - chunk.start > 100 => {
                map.environments.push(parse_environment(&reader, &chunk, database)?);
            }
            (0x08, false) if depth == 2 && found.active < 0 => {
                for mini in reader.minis(&chunk).iter().filter(|mini| mini.kind == 37 && mini.size == 4) {
                    found.active = reader.i32(mini.start)?;
                }
            }
            (0x101, true) if depth == 1 => map.terrain = parse_terrain(&reader, &chunk)?,
            (0x10a, false) if depth == 1 => found.passability = Some(chunk),
            (0x10b, true) if depth == 1 => map.zones = parse_zones(&reader, &chunk)?,
            (0x44c, true) => map.objects.extend(parse_object(&reader, &chunk, database)?),
            (_, true) => levels.push((reader.chunks(chunk.start, chunk.end), 0)),
            _ => {}
        }
    }
    if let (Some(terrain), Some(passability)) = (&mut map.terrain, found.passability) {
        terrain.passability = read_passability(&reader, terrain, &passability)?;
    }
    let first = (!map.environments.is_empty()).then_some(0);
    let active = usize::try_from(found.active).ok().filter(|&at| at < map.environments.len());
    map.active_environment = if map.terrain.is_some() { active.or(first) } else { first };
    if let Some(terrain) = &map.terrain {
        let side = (terrain.size as f64 - 1.0) * 20.0;
        (map.min, map.max) = ([0.0; 2], [side; 2]);
        (play_min, play_max) = (found.land_min, found.land_max);
    }
    map.play_min = play_min.unwrap_or(map.min);
    map.play_max = play_max.unwrap_or(map.max);
    Ok(map)
}

/// Each cell's passability, stored a column at a time; none unless the chunk holds every cell of the map's width and
/// depth.
fn read_passability(reader: &Reader<'_>, terrain: &Terrain, chunk: &Chunk) -> Result<Option<Vec<u32>>, Error> {
    let (width, depth) = (terrain.width as usize, terrain.depth as usize);
    let cells = u128::from(terrain.width) * u128::from(terrain.depth) * 4;
    if ((chunk.end - chunk.start) as u128) < cells {
        return Ok(None);
    }
    let size = terrain.size;
    let mut grid = filled(size * size, OUTSIDE_MAP)?;
    for y in 0..depth {
        for x in 0..width {
            grid[y * size + x] = reader.u32(chunk.start + (x * depth + y) * 4)?;
        }
    }
    Ok(Some(grid))
}

/// The object of an object chunk, when its type is in the database (`parseObject`). Its hint is the last in its hint
/// chunks; its values are those of the first placement chunk.
fn parse_object(reader: &Reader<'_>, chunk: &Chunk, database: &Database) -> Result<Option<MapObject>, Error> {
    let parts = reader.chunks(chunk.start, chunk.end);
    let mut hint = String::new();
    for hints in parts.iter().filter(|part| part.kind == 0x482) {
        for inner in reader.chunks(hints.start, hints.end) {
            for mini in reader.minis(&inner).iter().filter(|mini| mini.kind == 1 && mini.size > 1) {
                hint = bytes_to_nul(reader, mini.start, mini.size)?;
            }
        }
    }
    let placements = parts.iter().filter(|part| part.kind == 0x459);
    let Some(placed) =
        placements.flat_map(|part| reader.chunks(part.start, part.end)).find(|inner| inner.kind == 0x4b0)
    else {
        return Ok(None);
    };
    let (mut id, mut crc, mut owner, mut scale) = (0, 0, -1, 1.0);
    let (mut position, mut rotation) = ([0.0; 3], [0.0; 3]);
    for mini in reader.minis(&placed) {
        match mini.kind {
            0 => id = reader.u32(mini.start)?,
            1 => crc = reader.u32(mini.start)?,
            2 => owner = reader.i32(mini.start)?,
            3 => scale = f64::from(reader.f32(mini.start)?),
            4 => position = reader.floats::<3>(mini.start)?.map(f64::from),
            5 => rotation = reader.floats::<3>(mini.start)?.map(f64::from),
            _ => {}
        }
    }
    let Some(found) = database.type_by_crc(crc) else { return Ok(None) };
    Ok(Some(MapObject { id, crc, object_type: found.place(), owner, position, rotation, scale, hint }))
}
