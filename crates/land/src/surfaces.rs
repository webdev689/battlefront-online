//! The surface under a place and what it does to the units on it (`landsurface.js`'s `surfaceAt`, `surfaceEffect`).
//! How a surface's status is shown, its icon and tint, is the client's.

use js::{max, min, round, to_int32};
use maps::{CELL, Ground, Terrain, height_at};
use tactical::Mod;
use xml::LandTables;

/// The surfaces by number, as the terrain's layers and the water give them (`SURFACES`); 9 to 11 have no name.
pub const SURFACES: [&str; 17] = [
    "default",
    "grass",
    "dirt",
    "snow",
    "water",
    "concrete",
    "mud",
    "ice",
    "lava",
    "",
    "",
    "",
    "good_ground",
    "high_ground",
    "slow_ground",
    "damage_ground",
    "infantry_ground",
];

/// The surface each mode of water makes under it, none for mode 0 (`WATER_SURFACE`).
const WATER_SURFACES: [i32; 4] = [-1, 4, 8, 7];
/// How far below the water's level the ground is under water (`WATER_GAP`).
const WATER_GAP: f64 = 0.5;

/// What a surface does to a unit: the modifiers it gives, each with its source, and the damage it does each `delay`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SurfaceEffect {
    pub mods: Vec<(Mod, String, f64)>,
    pub damage: f64,
    pub delay: f64,
}

/// The surface at a place (`surfaceAt`): the water's where the ground is under it, else the kind of the terrain's
/// layer at the nearest point of its grid; 0 on a terrain of no grid or at a place not a number.
#[must_use]
pub fn surface_at(terrain: &Terrain, ground: &Ground, x: f64, y: f64) -> i32 {
    if terrain.size == 0 {
        return 0;
    }
    if let Some(water) = &terrain.water {
        let surface = usize::try_from(water.mode).ok().and_then(|mode| WATER_SURFACES.get(mode)).copied().unwrap_or(-1);
        if surface >= 0 && height_at(terrain, ground, x, y) < water.level - WATER_GAP {
            return surface;
        }
    }
    let last = terrain.size as f64 - 1.0;
    let point = |coordinate: f64| min(last, max(0.0, round(coordinate / CELL)));
    let cell = point(y) * terrain.size as f64 + point(x);
    if cell.is_nan() {
        return 0;
    }
    let layer = terrain.layer_index.get(cell as usize).and_then(|&layer| terrain.layers.get(usize::from(layer)));
    layer.map_or(0, |layer| to_int32(f64::from(layer.kind)))
}

/// How a modifier's value is read from a surface's kind.
type Reading = fn(&xml::Surface) -> f64;

/// The surfaces whose numbers each give modifiers, and which kinds of value give which (`MODS`).
fn modifiers(surface: i32) -> &'static [(Mod, Reading)] {
    match surface {
        12 => &[(Mod::Defense, |kind| kind.defense), (Mod::Damage, |kind| kind.dealt)],
        13 => &[(Mod::Sight, |kind| kind.sight), (Mod::Range, |kind| kind.range)],
        14 | 4 => &[(Mod::Speed, |kind| kind.speed)],
        _ => &[],
    }
}

/// What a surface does to a unit of the surface groups given, its type's `SurfaceFX_Name` list (`surfaceEffect`): the
/// modifiers of each group, in order, that are not 0; and on lava and damaging ground, the last group's damage that is
/// above 0. Nothing on a surface below 0 or of no name.
#[must_use]
pub fn surface_effect(tables: &LandTables, groups: &[&str], surface: i32) -> SurfaceEffect {
    let mut effect = SurfaceEffect::default();
    let Some(name) =
        usize::try_from(surface).ok().and_then(|surface| SURFACES.get(surface)).filter(|name| !name.is_empty())
    else {
        return effect;
    };
    let burns = matches!(surface, 15 | 8);
    for group in groups {
        let group = group.to_uppercase();
        let Some(kind) = tables.surface.get(&group).and_then(|kinds| kinds.kinds.get(*name)) else { continue };
        for &(modifier, value) in modifiers(surface) {
            if value(kind) != 0.0 {
                effect.mods.push((modifier, format!("surface:{group}"), value(kind)));
            }
        }
        if burns && kind.damage > 0.0 {
            effect.damage = kind.damage;
            effect.delay = kind.delay;
        }
    }
    effect
}
