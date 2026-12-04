//! A land map's terrain (`parseTerrain` in `ted.js`): its grid of heights, texture layers and shade, its water, its
//! clouds and the layers' textures.

use models::chunks::{Chunk, Reader};

use crate::Error;
use crate::read::{byte, last_of_each, text};

#[derive(Debug, Clone, PartialEq)]
pub struct Terrain {
    /// The cells along each side of the square grid: the map's longer side. A map that is not square is laid into
    /// the square, the cells past its shorter side repeating its last row or column.
    pub size: usize,
    /// The cells along x and along y, as the file gives them; `depth` is 0 where the file says so, and the grid is
    /// then square.
    pub width: u32,
    pub depth: u32,
    /// Each cell's height, row by row along x.
    pub heights: Vec<f32>,
    /// Each cell's texture layer.
    pub layer_index: Vec<u8>,
    /// Each cell's shade, 254 everywhere when the file gives none but 0 and 255.
    pub shade: Vec<u8>,
    pub layers: Vec<Layer>,
    /// The water and the clouds, from the terrain's last chunk of values; none when it has none.
    pub water: Option<Water>,
    pub clouds: Option<Clouds>,
    /// Each cell's passability flags, when the map gives them for every cell; a cell past the shorter side is
    /// [`OUTSIDE_MAP`].
    pub passability: Option<Vec<u32>>,
}

/// The passability flag the land game reads as impassable (`TERRAIN.IMPASSABLE`).
pub const OUTSIDE_MAP: u32 = 256;

#[derive(Debug, Clone, PartialEq)]
pub struct Water {
    /// 1 for water that is drawn.
    pub mode: u32,
    pub level: f64,
    pub reflect: f64,
    pub bend: f64,
    /// How far the bumps bend the view under the water.
    pub bend_under: f64,
    /// The water colour's alpha.
    pub tint_alpha: f64,
    pub tint: [f64; 3],
    pub glint: [f64; 3],
    pub textures: [String; 3],
    pub fade: f64,
    pub least: f64,
    pub ripples: Vec<Ripple>,
}

impl Water {
    pub fn on(&self) -> bool {
        self.mode == 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ripple {
    pub tile: f64,
    pub turn: f64,
    pub speed: f64,
    pub heading: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Clouds {
    pub texture: String,
    pub tile: f64,
    pub drift: [f64; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub texture: String,
    pub bump: String,
    pub tile: f64,
    pub shininess: f64,
    pub turn: f64,
    pub tilt: f64,
    pub diffuse: [f64; 3],
    pub specular: [f64; 3],
    pub kind: u32,
    /// A hole in the ground, which is not drawn.
    pub hole: bool,
}

/// The terrain of a terrain chunk; none when it has no grid, no width, or too few cells for its width and depth. A
/// grid larger than memory holds is refused, as the reference throws making it.
pub(crate) fn parse_terrain(reader: &Reader<'_>, chunk: &Chunk) -> Result<Option<Terrain>, Error> {
    let (mut width, mut depth) = (0, 0);
    let (mut water, mut clouds, mut grid) = (None, None, None);
    let (mut ripples, mut layers) = (Vec::new(), Vec::new());
    for part in reader.chunks(chunk.start, chunk.end) {
        match (part.kind, part.holds_chunks) {
            (0, false) => {
                let head = last_of_each(&reader.minis(&part));
                if let Some(mini) = head[0] {
                    width = reader.u32(mini.start)?;
                }
                depth = match head[1].filter(|mini| mini.size == 4) {
                    Some(mini) => reader.u32(mini.start)?,
                    None => width,
                };
                let text_of = |kind: usize| head[kind].map_or(Ok(String::new()), |mini| text(reader, &mini));
                let number = |kind: usize, default: f64| match head[kind].filter(|mini| mini.size == 4) {
                    Some(mini) => reader.f32(mini.start).map(f64::from),
                    None => Ok(default),
                };
                let triple = |kind: usize, default: [f64; 3]| match head[kind].filter(|mini| mini.size == 12) {
                    Some(mini) => reader.floats::<3>(mini.start).map(|floats| floats.map(f64::from)),
                    None => Ok(default),
                };
                let mode = head[22].map_or(Ok(0), |mini| reader.u32(mini.start))?;
                let third = if head[31].is_some_and(|mini| mini.size > 4) { text_of(31)? } else { String::new() };
                water = Some(Water {
                    mode,
                    level: number(21, 0.0)?,
                    reflect: number(23, 0.5)?,
                    bend: number(24, 0.5)?,
                    bend_under: number(25, 0.5)?,
                    tint_alpha: number(32, 0.5)?,
                    tint: triple(26, [1.0; 3])?,
                    glint: triple(27, [1.0; 3])?,
                    textures: [text_of(29)?, text_of(30)?, third],
                    fade: number(33, 10.0)?,
                    least: number(34, 0.0)?,
                    ripples: Vec::new(),
                });
                clouds = Some(Clouds {
                    texture: text_of(14)?,
                    tile: number(15, 500.0)?,
                    drift: triple(16, [5.0, 5.0, 0.0])?,
                });
            }
            (7 | 8, true) => {
                for ripple in reader.chunks(part.start, part.end) {
                    let values = last_of_each(&reader.minis(&ripple));
                    let number = |kind: usize, default: f64| match values[kind].filter(|mini| mini.size == 4) {
                        Some(mini) => reader.f32(mini.start).map(f64::from),
                        None => Ok(default),
                    };
                    ripples.push(Ripple {
                        tile: number(0, 150.0)?,
                        turn: number(1, 0.0)?,
                        speed: number(2, 0.05)?,
                        heading: number(3, 0.0)?,
                    });
                }
            }
            (5, false) => grid = Some(part),
            (2, true) => {
                for layer in reader.chunks(part.start, part.end).iter().filter(|layer| layer.kind == 3) {
                    layers.push(parse_layer(reader, layer)?);
                }
            }
            _ => {}
        }
    }
    if let Some(water) = &mut water {
        water.ripples = ripples;
    }
    let laid_depth = if depth == 0 { width } else { depth };
    let cells = u128::from(width) * u128::from(laid_depth) * 4;
    let Some(grid) = grid.filter(|grid| width != 0 && (grid.end - grid.start) as u128 >= cells) else {
        return Ok(None);
    };
    let (width_cells, depth_cells) = (width as usize, laid_depth as usize);
    let size = width_cells.max(depth_cells);
    let count = size.checked_mul(size).ok_or(Error::TooLarge)?;
    let (mut heights, mut layer_index, mut shade) = (filled(count, 0.0)?, filled(count, 0)?, filled(count, 0)?);
    for y in 0..size {
        for x in 0..size {
            let at = grid.start + (y.min(depth_cells - 1) * width_cells + x.min(width_cells - 1)) * 4;
            let cell = y * size + x;
            // A height is a whole number of 1/512ths of 25, which a 32-bit float holds exactly.
            heights[cell] = f32::from(reader.i16(at)?) * 25.0 / 512.0;
            layer_index[cell] = byte(reader, at + 2)?;
            shade[cell] = byte(reader, at + 3)?;
        }
    }
    if shade.iter().all(|&value| value == 0 || value == 255) {
        shade.fill(254);
    }
    Ok(Some(Terrain { size, width, depth, heights, layer_index, shade, layers, water, clouds, passability: None }))
}

fn parse_layer(reader: &Reader<'_>, chunk: &Chunk) -> Result<Layer, Error> {
    let mut layer = Layer {
        texture: String::new(),
        bump: String::new(),
        tile: 215.0,
        shininess: 64.0,
        turn: 0.0,
        tilt: 0.0,
        diffuse: [1.0; 3],
        specular: [1.0; 3],
        kind: 0,
        hole: false,
    };
    for mini in reader.minis(chunk) {
        let number = || reader.f32(mini.start).map(f64::from);
        let triple = || reader.floats::<3>(mini.start).map(|floats| floats.map(f64::from));
        match (mini.kind, mini.size) {
            (6, 4) => layer.shininess = number()?,
            (7, 4) => layer.tile = number()?,
            (8, 4) => layer.turn = number()?,
            (9, 4) => layer.tilt = number()?,
            (10, 12) => layer.diffuse = triple()?,
            (11, 12) => layer.specular = triple()?,
            (20, 4) => layer.kind = reader.u32(mini.start)?,
            (12, _) => layer.texture = text(reader, &mini)?,
            (19, _) => layer.bump = text(reader, &mini)?,
            (35, 1..) => layer.hole = byte(reader, mini.start)? != 0,
            _ => {}
        }
    }
    Ok(layer)
}

/// A grid of cells, or `TooLarge` where memory will not hold it.
pub(crate) fn filled<T: Copy>(count: usize, value: T) -> Result<Vec<T>, Error> {
    let mut cells = Vec::new();
    cells.try_reserve_exact(count).map_err(|_| Error::TooLarge)?;
    cells.resize(count, value);
    Ok(cells)
}
