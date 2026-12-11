//! `heightAt`, `craterFor`, `digGrid` and `addCrater` (`reference/land/ground.mjs`): each case's terrain and tops asked
//! their heights before and after its craters, each crater's box and the dig grid's changed points compared, and the
//! craters random blasts leave.

use land::{CraterKind, add_crater, crater_for, dig_grid};
use maps::{Ground, Terrain, Tops, height_at};
use serde_json::Value;

use crate::cases::{Tally, list, number, numbers, whole};

fn heights(value: &Value) -> Vec<f32> {
    numbers(value).into_iter().map(|height| height as f32).collect()
}

fn tops(value: &Value) -> Option<Tops> {
    (!value.is_null()).then(|| Tops {
        cell: number(&value["cell"]),
        size: whole(&value["w"]),
        tops: heights(&value["a"]),
    })
}

fn terrain(size: usize, heights: Vec<f32>) -> Terrain {
    Terrain {
        size,
        width: 0,
        depth: 0,
        layer_index: vec![0; heights.len()],
        shade: vec![0; heights.len()],
        heights,
        layers: Vec::new(),
        water: None,
        clouds: None,
        passability: None,
    }
}

fn asked(index: usize, what: &str, terrain: &Terrain, ground: &Ground, asks: &Value, tally: &mut Tally) {
    for ask in list(asks) {
        let [x, y, height] = numbers(ask)[..] else { panic!("not a height asked: {ask}") };
        tally.number(index, what, height_at(terrain, ground, x, y), height);
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let terrain = terrain(whole(&case["size"]), heights(&case["heights"]));
        let mut ground = Ground { dig: None, pad_tops: tops(&case["pad"]), rock_tops: tops(&case["rock"]) };
        asked(index, "height before craters", &terrain, &ground, &case["before"], tally);
        if !case["dig"].is_null() {
            dig_grid(&terrain, &mut ground);
        }
        for crater in list(&case["craters"]) {
            let given = numbers(crater);
            let touched = add_crater(&terrain, &mut ground, given[0], given[1], given[2], given[3]);
            for (port, reference) in touched.into_iter().zip(&given[4..]) {
                tally.number(index, "crater's box", port, *reference);
            }
        }
        match (&ground.dig, case["dig"].is_null()) {
            (Some(dig), false) => {
                tally.number(index, "dig cell", dig.cell, number(&case["dig"]["cell"]));
                tally.number(index, "dig size", dig.size as f64, number(&case["dig"]["m"]));
                let changed: Vec<(usize, f64)> = (dig.heights.iter().enumerate())
                    .filter(|(_, height)| height.to_bits() != 0)
                    .map(|(point, &height)| (point, f64::from(height)))
                    .collect();
                let reference = list(&case["dig"]["changed"]);
                tally.number(index, "dig points changed", changed.len() as f64, reference.len() as f64);
                for ((point, height), pair) in changed.into_iter().zip(reference) {
                    tally.number(index, "dig point", point as f64, number(&pair[0]));
                    tally.number(index, "dig height", height, number(&pair[1]));
                }
            }
            (None, true) => {}
            _ => tally.text(index, "dig grid", &format!("{:?}", ground.dig.is_some()), "the other"),
        }
        asked(index, "height after craters", &terrain, &ground, &case["after"], tally);
        for size in list(&case["sizes"]) {
            let kind = if size[1] == "laser" { CraterKind::Laser } else { CraterKind::Blast };
            let port = crater_for(number(&size[0]), kind);
            let reference = (!size[2].is_null()).then(|| numbers(&size[2]));
            tally.number(
                index,
                "crater or none",
                f64::from(u8::from(port.is_some())),
                f64::from(u8::from(reference.is_some())),
            );
            for (port, reference) in port.into_iter().flatten().zip(reference.into_iter().flatten()) {
                tally.number(index, "crater's size", port, reference);
            }
        }
    }
}
