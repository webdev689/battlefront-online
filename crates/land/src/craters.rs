//! Craters dug into the ground by blasts (`terraindig.js`): their size, and the fine grid of height changes they are
//! dug into, which the ground's height adds to the terrain's ([`maps::height_at`]).

use js::{hypot, max, min};
use maps::{CELL, Dig, Ground, Terrain};

/// The points of the dig grid in a cell of the terrain's (`DIG.sub`).
const SUBDIVISIONS: usize = 5;
/// The lowest and highest a point of the grid may be changed to (`DIG.floor`, `DIG.top`).
const FLOOR: f64 = -26.0;
const TOP: f64 = 5.0;
/// The height of a crater's rim, as a share of its depth (`DIG.rim`).
const RIM: f64 = 0.24;

/// What a blast that digs is: a laser's crater is smaller and shallower.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraterKind {
    Laser,
    Blast,
}

/// The crater a blast of a radius leaves, its radius and depth (`craterFor`); none for a blast of no radius, or one
/// too shallow to see.
#[must_use]
pub fn crater_for(blast_radius: f64, kind: CraterKind) -> Option<[f64; 2]> {
    if blast_radius.is_nan() || blast_radius <= 0.0 {
        return None;
    }
    let (shallower, smaller) = if kind == CraterKind::Laser { (0.5, 0.7) } else { (1.0, 1.0) };
    let radius = max(5.0, min(48.0, blast_radius * 0.42)) * smaller;
    let depth = radius * 0.25 * shallower;
    (depth >= 1.0).then_some([radius, depth])
}

/// The ground's dig grid, made flat the first time (`digGrid`).
pub fn dig_grid<'ground>(terrain: &Terrain, ground: &'ground mut Ground) -> &'ground mut Dig {
    ground.dig.get_or_insert_with(|| {
        let size = terrain.size.saturating_sub(1) * SUBDIVISIONS + 1;
        Dig { cell: CELL / SUBDIVISIONS as f64, size, heights: vec![0.0; size * size] }
    })
}

/// Digs a crater into the dig grid: a bowl to its radius, a rim round it to 1.4 times that, each point kept between
/// the floor and the top (`addCrater`). Gives the box of the grid it touched: its least x and y, then its most.
pub fn add_crater(terrain: &Terrain, ground: &mut Ground, x: f64, y: f64, radius: f64, depth: f64) -> [f64; 4] {
    let dig = dig_grid(terrain, ground);
    let (cell, last) = (dig.cell, dig.size as f64 - 1.0);
    let reach = radius * 1.4;
    let first_column = max(0.0, ((x - reach) / cell).floor());
    let last_column = min(last, ((x + reach) / cell).ceil());
    let first_row = max(0.0, ((y - reach) / cell).floor());
    let last_row = min(last, ((y + reach) / cell).ceil());
    let mut row = first_row;
    while row <= last_row {
        let mut column = first_column;
        while column <= last_column {
            let out = hypot(&[column * cell - x, row * cell - y]) / radius;
            if out.is_nan() || out < 1.4 {
                let bowl = if out < 1.0 { -depth * 0.5 * (1.0 + libm::cos(core::f64::consts::PI * out)) } else { 0.0 };
                let from_rim = (out - 0.95) / 0.2;
                let rim = depth * RIM * libm::exp(-(from_rim * from_rim));
                let point = (row * dig.size as f64 + column) as usize;
                let changed = f64::from(dig.heights[point]) + bowl + rim;
                dig.heights[point] = max(FLOOR, min(TOP, changed)) as f32;
            }
            column += 1.0;
        }
        row += 1.0;
    }
    [first_column * cell, first_row * cell, last_column * cell, last_row * cell]
}
