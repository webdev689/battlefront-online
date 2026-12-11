//! The ground's height where land units stand (`heightAt` in `terrain.js`): the terrain's grid, with the craters dug
//! into it, and the tops of pads and rocks that can be walked on, which only Battlefront makes.

use js::{max, min, to_int32};

use crate::terrain::Terrain;

/// The distance between two points of the terrain's grid (`CELL`).
pub const CELL: f64 = 20.0;

/// A grid of height changes finer than the terrain's, added to it: the craters (`terrain.dig`).
#[derive(Debug, Clone, PartialEq)]
pub struct Dig {
    /// The distance between two of its points.
    pub cell: f64,
    /// The points along each side of the square grid.
    pub size: usize,
    /// Each point's change, row by row along x.
    pub heights: Vec<f32>,
}

/// A square grid of tops the ground rises to where they are higher: pads (`padTop`) or rocks (`rockTop`). A cell of
/// no top holds minus infinity.
#[derive(Debug, Clone, PartialEq)]
pub struct Tops {
    pub cell: f64,
    /// The cells along each side.
    pub size: usize,
    pub tops: Vec<f32>,
}

/// What lies on the terrain's grid; none of it in a land battle.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ground {
    pub dig: Option<Dig>,
    pub pad_tops: Option<Tops>,
    pub rock_tops: Option<Tops>,
}

/// A grid's value at a place along it, as an array read in JavaScript: not a number outside it.
fn at(values: &[f32], place: i64) -> f64 {
    usize::try_from(place).ok().and_then(|place| values.get(place)).map_or(f64::NAN, |&value| f64::from(value))
}

/// Where a coordinate falls on a grid of `size` points `cell` apart, kept within it: the point before and how far
/// past it.
fn along(coordinate: f64, cell: f64, size: usize) -> (i64, f64) {
    let kept = min(size as f64 - 1.001, max(0.0, coordinate / cell));
    let point = to_int32(kept);
    (i64::from(point), kept - f64::from(point))
}

/// The height at a place found between the four points of a grid round it.
fn between(values: &[f32], size: usize, x: f64, y: f64, cell: f64) -> f64 {
    let ((column, across), (row, down)) = (along(x, cell, size), along(y, cell, size));
    let width = size as i64;
    let first = row * width + column;
    let next = first + width;
    (at(values, first) * (1.0 - across) + at(values, first + 1) * across) * (1.0 - down)
        + (at(values, next) * (1.0 - across) + at(values, next + 1) * across) * down
}

/// A top's height at a place, when the place is on its grid.
fn top_at(tops: &Tops, x: f64, y: f64) -> Option<f64> {
    if !(x >= 0.0 && y >= 0.0) {
        return None;
    }
    let (column, row) = (i64::from(to_int32(x / tops.cell)), i64::from(to_int32(y / tops.cell)));
    let width = tops.size as i64;
    (column < width && row < width).then(|| at(&tops.tops, row * width + column))
}

/// The ground's height at a place (`heightAt`): the terrain's, kept to its grid, with the craters' change, raised to
/// a pad's or a rock's top above it.
#[must_use]
pub fn height_at(terrain: &Terrain, ground: &Ground, x: f64, y: f64) -> f64 {
    let mut height = between(&terrain.heights, terrain.size, x, y, CELL);
    if let Some(dig) = &ground.dig {
        height += between(&dig.heights, dig.size, x, y, dig.cell);
    }
    for tops in [&ground.pad_tops, &ground.rock_tops].into_iter().flatten() {
        if let Some(top) = top_at(tops, x, y).filter(|&top| top > height) {
            height = top;
        }
    }
    height
}
