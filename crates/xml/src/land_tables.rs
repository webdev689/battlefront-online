//! Land battles' tables (`loadLandTables` in `landtables.js`): surfaces, weather and its scenarios, decals, difficulty
//! adjustments, weather sounds, tracks, animation events, the radar's colours, lightning, movement classes and the
//! AI's terrain effectiveness, each read from its file as the reference reads it. A missing file gives an empty table.

use indexmap::IndexMap;
use js::{finite, max, parse_float, sort_by, trim};

use crate::land_tables_text::{animation_events, radar};
use crate::node::Node;
use crate::parse::parse;

pub use crate::land_tables_text::{AnimationCue, AnimationEvent, Radar};

/// The kinds of ground a cell of the land grid may be (`TERRAIN`), as bits.
pub mod terrain {
    pub const CLEAR: u32 = 1;
    pub const STEEP: u32 = 2;
    pub const OBSTACLE: u32 = 4;
    pub const REBEL_WALL: u32 = 8;
    pub const EMPIRE_WALL: u32 = 16;
    pub const WATER: u32 = 32;
    pub const SHIELD: u32 = 64;
    pub const INFANTRY_ONLY: u32 = 128;
    pub const IMPASSABLE: u32 = 256;

    /// A kind by its name in capitals as the files write it (`REBELWALL`); none for any other.
    #[must_use]
    pub fn named(name: &str) -> u32 {
        match name {
            "CLEAR" => CLEAR,
            "STEEP" => STEEP,
            "OBSTACLE" => OBSTACLE,
            "REBELWALL" => REBEL_WALL,
            "EMPIREWALL" => EMPIRE_WALL,
            "WATER" => WATER,
            "SHIELD" => SHIELD,
            "INFANTRYONLY" => INFANTRY_ONLY,
            "IMPASSABLE" => IMPASSABLE,
            _ => 0,
        }
    }
}

/// What one kind of surface does to the units of a surface group, and how it looks and sounds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Surface {
    pub decal: String,
    pub particle: String,
    pub sound: String,
    pub track: String,
    pub speed: f64,
    pub defense: f64,
    /// Damage dealt (`Damage_Mod`).
    pub dealt: f64,
    pub icon: String,
    pub sight: f64,
    pub range: f64,
    /// Damage the ground does (`Terrain_Damage`), each `delay`.
    pub damage: f64,
    pub delay: f64,
}

/// A surface group: its kinds by name in small letters, and the bones its tracks are laid from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SurfaceGroup {
    pub kinds: IndexMap<String, Surface>,
    pub bones: Vec<String>,
}

/// A kind of weather: its changes to sight, speed and aim by name in capitals, and its texts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Weather {
    pub sight: IndexMap<String, f64>,
    pub speed: IndexMap<String, f64>,
    pub aim: IndexMap<String, f64>,
    pub objective: String,
    pub icon: String,
    pub display: String,
    pub class: String,
    pub description: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scenario {
    pub emitter: String,
    pub phases: Vec<Phase>,
}

/// A phase of a weather scenario: the weather by name in small letters, how strong, and how long.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Phase {
    pub name: String,
    pub strength: f64,
    pub seconds: f64,
    pub ease: f64,
    pub lightning: f64,
    pub fog: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Decal {
    pub bump: bool,
    pub additive: bool,
    pub strength: f64,
    pub width: f64,
    pub height: f64,
    pub slots: Vec<[f64; 2]>,
    pub span: f64,
    pub seconds: f64,
    pub keeps: bool,
    pub spin: bool,
    pub vary: f64,
}

/// What a difficulty multiplies.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Difficulty {
    pub build: f64,
    pub credit: f64,
    pub damage: f64,
    pub health: f64,
    pub shield: f64,
    pub sleep: f64,
}

/// A sound weather plays once it is strong enough (`from`), every `low` to `high` seconds when intermittent.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WeatherSound {
    pub weather: String,
    pub from: f64,
    pub event: String,
    pub low: f64,
    pub high: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WeatherAudio {
    pub loops: Vec<WeatherSound>,
    pub intermittent: Vec<WeatherSound>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Track {
    pub width: f64,
    pub segment: f64,
    pub from: f64,
    pub to: f64,
    pub rate: f64,
    pub texture: String,
    pub bump: bool,
    pub opacity: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lightning {
    pub texture: String,
    /// Least and most, as are `fade` and `every`.
    pub width: [f64; 2],
    pub fade: [f64; 2],
    pub displace: Vec<f64>,
    pub detail: f64,
    pub bolts: f64,
    pub every: [f64; 2],
    /// Colours from 0 to 1.
    pub from: Vec<f64>,
    pub to: Vec<f64>,
}

/// Every land table, each keyed as the reference keys it and in the order it first meets each key.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LandTables {
    /// By group name in capitals.
    pub surface: IndexMap<String, SurfaceGroup>,
    /// By name in small letters.
    pub weather: IndexMap<String, Weather>,
    /// By name in capitals.
    pub scenarios: IndexMap<String, Scenario>,
    pub decals: IndexMap<String, Decal>,
    /// By name in small letters, without a `_Default` ending.
    pub difficulty: IndexMap<String, Difficulty>,
    pub weather_audio: WeatherAudio,
    pub tracks: IndexMap<String, Track>,
    /// By animation in capitals.
    pub animation_events: IndexMap<String, Vec<AnimationEvent>>,
    pub radar: Radar,
    pub lightning: IndexMap<String, Lightning>,
    /// Each movement class's kinds of ground ([`terrain`]), by name in capitals; a class of none is left out.
    pub moves: IndexMap<String, u32>,
    /// Each class's effectiveness on each terrain, by names in capitals.
    pub terrain_effectiveness: IndexMap<String, IndexMap<String, f64>>,
}

/// `x || fallback` for a number: the fallback where it is 0 or not a number.
fn or(number: f64, fallback: f64) -> f64 {
    if number.is_nan() || number == 0.0 { fallback } else { number }
}

/// Whether a text has a word in it, whatever the letter case of its ASCII letters (`/word/i`).
pub(crate) fn has(text: &str, word: &str) -> bool {
    text.as_bytes().windows(word.len()).any(|window| window.eq_ignore_ascii_case(word.as_bytes()))
}

fn yes(text: &str) -> bool {
    text.eq_ignore_ascii_case("yes") || text.eq_ignore_ascii_case("true")
}

fn text(node: &Node, tag: &str) -> String {
    node.val(tag).unwrap_or("").to_owned()
}

fn number(node: &Node, tag: &str, fallback: f64) -> f64 {
    node.num(tag).unwrap_or(fallback)
}

fn attribute(node: &Node, name: &str) -> String {
    node.attr(name).unwrap_or("").to_owned()
}

/// The two numbers least first, as `[a, b].sort((a, b) => a - b)` leaves them.
fn ordered(first: f64, second: f64) -> [f64; 2] {
    let mut pair = [first, second];
    sort_by(&mut pair, |a, b| a - b);
    pair
}

/// The children of a file's first top element that has children.
fn entries(tree: Option<&Node>) -> &[Node] {
    tree.and_then(|tree| tree.children.iter().find(|child| !child.children.is_empty()))
        .map_or(&[], |top| top.children.as_slice())
}

impl LandTables {
    /// The tables of the data folder.
    pub fn load(read: &dyn Fn(&str) -> Option<Vec<u8>>) -> Self {
        let bytes = |name: &str| read(&format!("Data/XML/{name}")).filter(|bytes| !bytes.is_empty());
        let tree = |name: &str| bytes(name).map(|bytes| parse(&bytes));
        let source = |name: &str| bytes(name).map(|bytes| js::windows_1252(&bytes)).unwrap_or_default();
        let lightning_tree = tree("LightningEffectTypes.xml");
        Self {
            surface: entries(tree("SurfaceFX.xml").as_ref()).iter().map(surface_group).collect(),
            weather: entries(tree("WeatherModifiers.xml").as_ref()).iter().map(weather).collect(),
            scenarios: entries(tree("WeatherScenarios.xml").as_ref()).iter().map(scenario).collect(),
            decals: entries(tree("TerrainDecalFX.xml").as_ref()).iter().map(decal).collect(),
            difficulty: entries(tree("DifficultyAdjustments.xml").as_ref()).iter().map(difficulty).collect(),
            weather_audio: weather_audio(entries(tree("WeatherAudio.xml").as_ref())),
            tracks: entries(tree("DynamicTrackFX.xml").as_ref()).iter().map(track).collect(),
            animation_events: animation_events(&source("AnimationSFXMaps.txt")),
            radar: radar(&source("RadarMap.xml")),
            lightning: entries(lightning_tree.as_ref()).iter().map(lightning).collect(),
            moves: entries(tree("MovementClassTypeDefs.xml").as_ref()).iter().filter_map(movement_class).collect(),
            terrain_effectiveness: entries(tree("AITerrainEffectiveness.xml").as_ref())
                .iter()
                .map(|group| (group.tag.to_uppercase(), group.children.iter().filter_map(effectiveness).collect()))
                .collect(),
        }
    }
}

fn surface_group(group: &Node) -> (String, SurfaceGroup) {
    let named = |kind: &Node, tag: &str| {
        let value = text(kind, tag);
        if value.eq_ignore_ascii_case("none") { String::new() } else { value }
    };
    let kinds = group.children.iter().map(|kind| {
        let surface = Surface {
            decal: named(kind, "Decal_Name"),
            particle: named(kind, "Particle_Name"),
            sound: named(kind, "SoundFX_Name"),
            track: named(kind, "Dynamic_Track_Name"),
            speed: number(kind, "Speed_Mod", 0.0),
            defense: number(kind, "Defense_Mod", 0.0),
            dealt: number(kind, "Damage_Mod", 0.0),
            icon: named(kind, "Status_Icon_Name"),
            sight: number(kind, "FOW_Reveal_Range_Mod", 0.0),
            range: number(kind, "Fire_Range_Mod", 0.0),
            damage: number(kind, "Terrain_Damage", 0.0),
            delay: number(kind, "Terrain_Damage_Delay", 0.0),
        };
        (attribute(kind, "name").to_lowercase(), surface)
    });
    let bone = |tag: &str| {
        Some(text(group, tag))
            .filter(|bone| !bone.is_empty())
            .or_else(|| group.children.iter().map(|kind| text(kind, tag)).find(|bone| !bone.is_empty()))
    };
    let bones = [bone("Dynamic_Track_Left_Bone"), bone("Dynamic_Track_Right_Bone")].into_iter().flatten().collect();
    (attribute(group, "name").to_uppercase(), SurfaceGroup { kinds: kinds.collect(), bones })
}

fn weather(modifier: &Node) -> (String, Weather) {
    let mut weather = Weather::default();
    for change in &modifier.children {
        let texts = match change.tag.to_uppercase().as_str() {
            "OBJECTIVE_TEXT" => Some(&mut weather.objective),
            "ICON_NAME" => Some(&mut weather.icon),
            "DISPLAY_TEXT" => Some(&mut weather.display),
            "CLASS_TEXT" => Some(&mut weather.class),
            "DESCRIPTION_TEXT" => Some(&mut weather.description),
            _ => None,
        };
        if let Some(texts) = texts {
            trim(&change.text).clone_into(texts);
            continue;
        }
        let name = change.attr("name").unwrap_or("");
        let Some(value) = finite(parse_float(&change.text)).filter(|_| !name.is_empty()) else { continue };
        let starts = |word: &str| change.tag.get(..word.len()).is_some_and(|start| start.eq_ignore_ascii_case(word));
        let into = if starts("Sight_Range") {
            &mut weather.sight
        } else if starts("Speed") {
            &mut weather.speed
        } else if starts("Weapon_Accuracy") {
            &mut weather.aim
        } else {
            continue;
        };
        into.insert(name.to_uppercase(), value);
    }
    (attribute(modifier, "name").to_lowercase(), weather)
}

fn scenario(scenario: &Node) -> (String, Scenario) {
    let phases = scenario.children.iter().filter(|phase| has(&phase.tag, "phase")).map(|phase| Phase {
        name: phase.attr("name").filter(|name| !name.is_empty()).unwrap_or("clear").to_lowercase(),
        strength: number(phase, "Emitter_Intensity", 0.0),
        seconds: max(1.0, number(phase, "Duration", 20.0)),
        ease: max(0.1, number(phase, "Ease_Out_Duration", 5.0)),
        lightning: number(phase, "Lightning_Intensity", 0.0),
        fog: number(phase, "Fog_Plane_Interpolation_Alpha", 0.0),
    });
    let emitter = attribute(scenario, "emitter_name");
    (attribute(scenario, "name").to_uppercase(), Scenario { emitter, phases: phases.collect() })
}

/// The finite numbers of a text split at spaces and commas.
fn numbers(text: &str) -> Vec<f64> {
    text.split(|character| js::is_space(character) || character == ',')
        .filter(|word| !word.is_empty())
        .filter_map(|word| finite(js::number(word)))
        .collect()
}

fn decal(decal: &Node) -> (String, Decal) {
    let scale = numbers(&text(decal, "Scale"));
    let slots: Vec<[f64; 2]> =
        numbers(&text(decal, "UV_Slot")).chunks_exact(2).map(|pair| [pair[0], pair[1]]).collect();
    let mode = text(decal, "Render_Mode");
    let first = or(scale.first().copied().unwrap_or(f64::NAN), 20.0);
    let entry = Decal {
        bump: has(&mode, "BUMP"),
        additive: has(&mode, "ADDITIVE"),
        strength: number(decal, "Intensity", 0.5),
        width: first,
        height: or(scale.get(1).copied().unwrap_or(f64::NAN), first),
        slots: if slots.is_empty() { vec![[0.0, 0.0]] } else { slots },
        span: number(decal, "Slot_Scale", 1.0),
        seconds: number(decal, "Fadeout_Time", 20.0),
        keeps: yes(&text(decal, "Permanent")),
        spin: yes(&text(decal, "Random_Rotate")),
        vary: number(decal, "Random_Size_Offset", 0.0),
    };
    (attribute(decal, "Name").to_uppercase(), entry)
}

fn difficulty(adjustment: &Node) -> (String, Difficulty) {
    let mut name = attribute(adjustment, "Name");
    let ending = "_Default";
    if name.len() >= ending.len()
        && name.as_bytes()[name.len() - ending.len()..].eq_ignore_ascii_case(ending.as_bytes())
    {
        name.truncate(name.len() - ending.len());
    }
    let entry = Difficulty {
        build: number(adjustment, "Land_Build_Time_Multiplier", 1.0),
        credit: number(adjustment, "Credit_Multiplier", 1.0),
        damage: number(adjustment, "Damage_Multiplier", 1.0),
        health: number(adjustment, "Health_Multiplier", 1.0),
        shield: number(adjustment, "Shield_Multiplier", 1.0),
        sleep: number(adjustment, "Land_AI_Goal_Cycle_Sleep_Duration", 0.0),
    };
    (name.to_lowercase(), entry)
}

fn weather_audio(sounds: &[Node]) -> WeatherAudio {
    let mut audio = WeatherAudio::default();
    for sound in sounds {
        let fields: Vec<&str> = sound.text.split(',').map(trim).collect();
        if fields.len() < 3 || fields[2].eq_ignore_ascii_case("none") {
            continue;
        }
        let at = |place: usize| fields.get(place).map_or(f64::NAN, |field| parse_float(field));
        let entry = WeatherSound {
            weather: fields[0].to_lowercase(),
            from: or(at(1), 0.0),
            event: fields[2].to_owned(),
            low: or(at(3), 8.0),
            high: or(at(4), 15.0),
        };
        if has(&sound.tag, "Intermittent") { &mut audio.intermittent } else { &mut audio.loops }.push(entry);
    }
    audio
}

fn track(track: &Node) -> (String, Track) {
    let value = |tag: &str, fallback: f64| finite(parse_float(&text(track, tag))).unwrap_or(fallback);
    let entry = Track {
        width: value("width", 20.0),
        segment: max(0.25, value("segment_length", 10.0)),
        from: value("fade_begin_distance", 100.0),
        to: value("fade_end_distance", 150.0),
        rate: value("fade_distance_per_second", 10.0),
        texture: text(track, "texture_name"),
        bump: has(&text(track, "Render_Mode"), "BUMP"),
        opacity: value("opacity", 1.0),
    };
    (attribute(track, "name").to_uppercase(), entry)
}

fn lightning(effect: &Node) -> (String, Lightning) {
    let list = |tag: &str, fallback: &[f64]| {
        let values: Vec<f64> = text(effect, tag).split(',').filter_map(|word| finite(parse_float(word))).collect();
        if values.is_empty() { fallback.to_vec() } else { values }
    };
    let pair =
        |least: &str, most: &str, low: f64, high: f64| ordered(number(effect, least, low), number(effect, most, high));
    let colour = |tag: &str, fallback: &[f64]| list(tag, fallback).into_iter().map(|part| part / 255.0).collect();
    let entry = Lightning {
        texture: Some(text(effect, "Texture_Name"))
            .filter(|texture| !texture.is_empty())
            .unwrap_or_else(|| "lightning_default.tga".to_owned()),
        width: pair("Width_Min", "Width_Max", 1.0, 1.0),
        fade: pair("Fadeout_Time_Min", "Fadeout_Time_Max", 0.2, 0.4),
        displace: list("Displace", &[0.3, 0.3, 0.0]),
        detail: number(effect, "Detail", 1.0),
        bolts: max(1.0, number(effect, "Number_Bolts", 3.0)),
        every: pair("Bolt_Creation_Interval_Min", "Bolt_Creation_Interval_Max", 0.1, 0.3),
        from: colour("Color_Start", &[100.0, 100.0, 255.0, 255.0]),
        to: colour("Color_End", &[0.0, 0.0, 0.0, 0.0]),
    };
    (attribute(effect, "name").to_uppercase(), entry)
}

fn movement_class(class: &Node) -> Option<(String, u32)> {
    let mask = class.text.split('|').fold(0, |mask, word| mask | terrain::named(&trim(word).to_uppercase()));
    (mask != 0).then(|| (class.tag.to_uppercase(), mask))
}

fn effectiveness(terrain: &Node) -> Option<(String, f64)> {
    finite(parse_float(&terrain.text)).map(|value| (terrain.tag.to_uppercase(), max(0.0, value)))
}
