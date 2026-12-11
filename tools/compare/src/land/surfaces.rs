//! `surfaceAt` and `surfaceEffect` (`reference/land/surfaces.mjs`): each case's terrain asked its surface at places,
//! and its tables asked what surfaces do to units of the groups given, every modifier compared in order.

use indexmap::IndexMap;
use land::{surface_at, surface_effect};
use maps::{Ground, Layer, Terrain, Water};
use serde_json::Value;
use tactical::Mod;
use xml::{LandTables, Surface, SurfaceGroup};

use crate::cases::{Tally, list, number, numbers, whole};

fn layer(kind: u32) -> Layer {
    Layer {
        texture: String::new(),
        bump: String::new(),
        tile: 0.0,
        shininess: 0.0,
        turn: 0.0,
        tilt: 0.0,
        diffuse: [0.0; 3],
        specular: [0.0; 3],
        kind,
        hole: false,
    }
}

fn water(given: &[f64]) -> Water {
    Water {
        mode: given[0] as u32,
        level: given[1],
        reflect: 0.0,
        bend: 0.0,
        bend_under: 0.0,
        tint_alpha: 0.0,
        tint: [0.0; 3],
        glint: [0.0; 3],
        textures: Default::default(),
        fade: 0.0,
        least: 0.0,
        ripples: Vec::new(),
    }
}

pub fn terrain(case: &Value) -> Terrain {
    let heights: Vec<f32> = numbers(&case["heights"]).into_iter().map(|height| height as f32).collect();
    Terrain {
        size: whole(&case["size"]),
        width: 0,
        depth: 0,
        shade: vec![0; heights.len()],
        heights,
        layer_index: list(&case["layerIndex"]).iter().map(|layer| whole(layer) as u8).collect(),
        layers: list(&case["kinds"]).iter().map(|kind| layer(whole(kind) as u32)).collect(),
        water: (!case["water"].is_null()).then(|| water(&numbers(&case["water"]))),
        clouds: None,
        passability: None,
    }
}

pub fn tables(table: &Value) -> LandTables {
    let kind = |values: &[f64]| Surface {
        speed: values[0],
        defense: values[1],
        dealt: values[2],
        sight: values[3],
        range: values[4],
        damage: values[5],
        delay: values[6],
        ..Surface::default()
    };
    let surface = list(table).iter().map(|group| {
        let kinds: IndexMap<String, Surface> = list(&group[1])
            .iter()
            .map(|entry| (entry[0].as_str().unwrap_or("").to_owned(), kind(&numbers(&entry[1]))))
            .collect();
        (group[0].as_str().unwrap_or("").to_owned(), SurfaceGroup { kinds, bones: Vec::new() })
    });
    LandTables { surface: surface.collect(), ..LandTables::default() }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let terrain = terrain(case);
        let ground = Ground::default();
        for place in list(&case["places"]) {
            let [x, y, surface] = numbers(place)[..] else { panic!("not a place: {place}") };
            tally.number(index, "surface", f64::from(surface_at(&terrain, &ground, x, y)), surface);
        }
        let tables = tables(&case["table"]);
        for asked in list(&case["effects"]) {
            let groups: Vec<&str> = list(&asked["groups"]).iter().map(|group| group.as_str().unwrap_or("")).collect();
            let effect = surface_effect(&tables, &groups, number(&asked["surface"]) as i32);
            let mods = list(&asked["mods"]);
            tally.number(index, "modifiers", effect.mods.len() as f64, mods.len() as f64);
            for ((modifier, source, amount), reference) in effect.mods.iter().zip(mods) {
                let place = Mod::ALL.iter().position(|kind| kind == modifier).unwrap_or(usize::MAX);
                tally.number(index, "modifier", place as f64, number(&reference[0]));
                tally.text(index, "modifier's source", source, reference[1].as_str().unwrap_or(""));
                tally.number(index, "modifier's amount", *amount, number(&reference[2]));
            }
            tally.number(index, "damage", effect.damage, number(&asked["damage"]));
            tally.number(index, "damage's delay", effect.delay, number(&asked["delay"]));
        }
    }
}
