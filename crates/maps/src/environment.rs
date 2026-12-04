//! A map's environments (`parseEnvironment` in `ted.js`): the light, fog, weather and skies a battle may be fought
//! under, each a chunk of mini chunks.

use indexmap::IndexMap;
use models::chunks::{Chunk, Error, Reader};
use xml::Database;

use crate::read::{byte, last_of_each, text};

#[derive(Debug, Clone, PartialEq)]
pub struct Environment {
    pub name: String,
    /// The sun, then two fill lights.
    pub lights: [Light; 3],
    pub ambient: [f64; 3],
    pub shadow: [f64; 3],
    pub fog: Fog,
    /// The weather it names, as written; empty for none.
    pub weather: String,
    /// The places among the database's types of the space skies it names.
    pub skydomes: Vec<usize>,
    /// Each sky's turn about x and about z, by the sky's name in capitals.
    pub sky_angles: IndexMap<String, [f64; 2]>,
    /// The places among the database's types of the land skies it names.
    pub land_skies: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Light {
    /// Its colour times its intensity.
    pub color: [f64; 3],
    /// The way it shines from, a turn about z and a tilt up (`lightDir`).
    pub direction: [f64; 3],
    pub intensity: f64,
    pub specular: [f64; 3],
    /// The way it shines from as the game itself turns it, a quarter turn about z from `direction`.
    pub native_direction: [f64; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fog {
    pub on: bool,
    pub start: f64,
    pub end: f64,
    pub color: [f64; 3],
}

/// An environment from its chunk. Each value is the last mini chunk of its type; one of the wrong size is the
/// default. Sines and cosines are `libm`'s, which may differ from the reference's platform in the last bit.
pub(crate) fn parse_environment(reader: &Reader<'_>, chunk: &Chunk, database: &Database) -> Result<Environment, Error> {
    let minis = reader.minis(chunk);
    let mut strings = Vec::new();
    for mini in minis.iter().filter(|mini| mini.size > 3 && mini.size != 4 && mini.size != 12) {
        strings.push(text(reader, mini)?);
    }
    let last = last_of_each(&minis);
    let sized = |kind: usize, size: usize| last[kind].filter(|mini| mini.size == size);
    let triple = |kind: usize| -> Result<Option<[f64; 3]>, Error> {
        sized(kind, 12).map(|mini| Ok(reader.floats::<3>(mini.start)?.map(f64::from))).transpose()
    };
    let number = |kind: usize, default: f64| -> Result<f64, Error> {
        sized(kind, 4).map_or(Ok(default), |mini| Ok(f64::from(reader.f32(mini.start)?)))
    };
    let text_of = |kind: usize| last[kind].as_ref().map(|mini| text(reader, mini)).transpose();
    let name = text_of(0x14)?.unwrap_or_default();
    let ambient = triple(4)?.unwrap_or([0.0; 3]);
    let shadow = triple(0x17)?.unwrap_or([0.5; 3]);
    let fog_on = last[16].map(|mini| byte(reader, mini.start)).transpose()?.is_some_and(|value| value != 0);
    let fog =
        Fog { on: fog_on, start: number(17, 0.0)?, end: number(18, 0.0)?, color: triple(15)?.unwrap_or([0.8; 3]) };
    let weather = text_of(41)?.unwrap_or_default();
    let light = |light: usize| -> Result<Light, Error> {
        let color = triple(light)?.unwrap_or([1.0; 3]);
        let intensity = number(5 + light, 0.5)?;
        let (yaw, pitch) = (number(8 + light, 0.0)?, number(11 + light, 0.7)?);
        let specular = if light == 0 { triple(3)?.unwrap_or([1.0; 3]) } else { [1.0; 3] };
        let (cos_pitch, sin_pitch) = (libm::cos(pitch), libm::sin(pitch));
        Ok(Light {
            color: color.map(|part| part * intensity),
            direction: [cos_pitch * libm::cos(yaw), cos_pitch * libm::sin(yaw), sin_pitch],
            intensity,
            specular,
            native_direction: [libm::sin(yaw) * cos_pitch, -libm::cos(yaw) * cos_pitch, sin_pitch],
        })
    };
    let lights = [light(0)?, light(1)?, light(2)?];
    let mut sky_angles = IndexMap::new();
    for (sky, x, z) in [(25, 29, 31), (26, 30, 32)] {
        if let Some(mini) = last[sky].filter(|mini| mini.size > 1) {
            sky_angles.insert(text(reader, &mini)?.to_uppercase(), [number(x, 0.0)?, number(z, 0.0)?]);
        }
    }
    let types: Vec<_> = strings.iter().filter_map(|name| database.object_type(name)).collect();
    let space = |found: &xml::Object<'_>| found.has("Space_Model_Name");
    let skydomes = types.iter().filter(|found| space(found)).map(xml::Object::place).collect();
    let land_skies =
        types.iter().filter(|found| !space(found) && found.has("Land_Model_Name")).map(xml::Object::place).collect();
    Ok(Environment { name, lights, ambient, shadow, fog, weather, skydomes, sky_angles, land_skies })
}
