//! The paths comparisons (`reference/paths/`), and the scenes and ships they share, read as `reference.mjs` writes
//! them.

pub mod geometry;
pub mod land;
pub mod pathfinder;
pub mod reading;
pub mod scene;
pub mod search;
pub mod zones;

use paths::{Extent, Field, Scene, Ship, Still, Track, TrackPoint};
use serde_json::Value;

use crate::cases::{list, number, numbers, pair, whole};

fn extent(values: &[f64]) -> Extent {
    Extent { long: values[0], wide: values[1], radius: values[2] }
}

/// A layer or an id: the reference sends them as whole numbers.
fn bits(value: f64) -> u64 {
    value as u64
}

pub fn ship(value: &Value) -> Ship {
    let values = numbers(value);
    Ship {
        id: bits(values[0]),
        x: values[1],
        y: values[2],
        heading: values[3],
        speed: values[4],
        max_speed: values[5],
        turn_rate: values[6],
        acceleration: values[7],
        radius: values[8],
        layer: bits(values[9]) as u32,
        extent: extent(&values[10..13]),
        asteroid_damage: values[13] != 0.0,
        shielded: values[14] != 0.0,
        through: 0,
    }
}

pub fn scene(value: &Value) -> Scene {
    let field = |value: &Value| {
        let values = numbers(value);
        Field {
            x: values[0],
            y: values[1],
            radius: values[2],
            asteroid: values[3] != 0.0,
            ion: values[4] != 0.0,
            nebula: values[5] != 0.0,
        }
    };
    let still = |value: &Value| {
        let values = numbers(value);
        Still {
            id: bits(values[0]),
            x: values[1],
            y: values[2],
            facing: [values[3], values[4]],
            extent: extent(&values[5..8]),
            layer: bits(values[8]) as u32,
            structure: values[9] != 0.0,
        }
    };
    let track = |value: &Value| {
        let bounds = numbers(&value["box"]);
        let point = |value: &Value| {
            let values = numbers(value);
            TrackPoint { time: values[0], x: values[1], y: values[2] }
        };
        Track {
            id: whole(&value["id"]) as u64,
            extent: extent(&numbers(&value["ext"])),
            layer: whole(&value["layer"]) as u32,
            points: list(&value["points"]).iter().map(point).collect(),
            low: [bounds[0], bounds[1]],
            high: [bounds[2], bounds[3]],
            heading: pair(&value["heading"]),
        }
    };
    Scene {
        time: number(&value["time"]),
        min: pair(&value["min"]),
        max: pair(&value["max"]),
        fields: list(&value["fields"]).iter().map(field).collect(),
        still: list(&value["still"]).iter().map(still).collect(),
        tracks: list(&value["tracks"]).iter().map(track).collect(),
    }
}
