//! `loadLandTables` (`reference/xml/land-tables.mjs`): each case's files read as land tables, written in the shape the
//! reference writes its own, and every entry compared, keys and order with them, numbers to the bit.

use indexmap::IndexMap;
use serde_json::{Map, Value, json};
use xml::{AnimationCue, LandTables};

use crate::cases::{Tally, number};

/// A number as `encode` writes it.
fn encoded(value: f64) -> Value {
    if value.is_nan() {
        json!("NaN")
    } else if value == 0.0 && value.is_sign_negative() {
        json!("-0")
    } else if value.is_infinite() {
        json!(if value > 0.0 { "Infinity" } else { "-Infinity" })
    } else {
        json!(value)
    }
}

fn numbers(values: &[f64]) -> Value {
    Value::Array(values.iter().copied().map(encoded).collect())
}

fn entries<T>(map: &IndexMap<String, T>, written: impl Fn(&T) -> Value) -> Value {
    Value::Array(map.iter().map(|(key, value)| json!([key, written(value)])).collect())
}

fn object(fields: Vec<(&str, Value)>) -> Value {
    Value::Object(fields.into_iter().map(|(key, value)| (key.to_owned(), value)).collect::<Map<_, _>>())
}

fn written(tables: &LandTables) -> Value {
    let surface = entries(&tables.surface, |group| {
        let kinds = entries(&group.kinds, |kind| {
            object(vec![
                ("decal", json!(kind.decal)),
                ("particle", json!(kind.particle)),
                ("sound", json!(kind.sound)),
                ("track", json!(kind.track)),
                ("speed", encoded(kind.speed)),
                ("defense", encoded(kind.defense)),
                ("dealt", encoded(kind.dealt)),
                ("icon", json!(kind.icon)),
                ("sight", encoded(kind.sight)),
                ("range", encoded(kind.range)),
                ("damage", encoded(kind.damage)),
                ("delay", encoded(kind.delay)),
            ])
        });
        json!({ "kinds": kinds, "bones": group.bones })
    });
    let weather = entries(&tables.weather, |weather| {
        object(vec![
            ("sight", entries(&weather.sight, |&value| encoded(value))),
            ("speed", entries(&weather.speed, |&value| encoded(value))),
            ("aim", entries(&weather.aim, |&value| encoded(value))),
            ("objective", json!(weather.objective)),
            ("icon", json!(weather.icon)),
            ("display", json!(weather.display)),
            ("cls", json!(weather.class)),
            ("desc", json!(weather.description)),
        ])
    });
    let scenarios = entries(&tables.scenarios, |scenario| {
        let phases: Vec<Value> = scenario
            .phases
            .iter()
            .map(|phase| {
                object(vec![
                    ("name", json!(phase.name)),
                    ("strength", encoded(phase.strength)),
                    ("seconds", encoded(phase.seconds)),
                    ("ease", encoded(phase.ease)),
                    ("lightning", encoded(phase.lightning)),
                    ("fog", encoded(phase.fog)),
                ])
            })
            .collect();
        json!({ "emitter": scenario.emitter, "phases": phases })
    });
    let decals = entries(&tables.decals, |decal| {
        let slots: Vec<Value> = decal.slots.iter().map(|slot| numbers(slot)).collect();
        object(vec![
            ("bump", json!(decal.bump)),
            ("additive", json!(decal.additive)),
            ("strength", encoded(decal.strength)),
            ("w", encoded(decal.width)),
            ("h", encoded(decal.height)),
            ("slots", Value::Array(slots)),
            ("span", encoded(decal.span)),
            ("seconds", encoded(decal.seconds)),
            ("keeps", json!(decal.keeps)),
            ("spin", json!(decal.spin)),
            ("vary", encoded(decal.vary)),
        ])
    });
    let difficulty = entries(&tables.difficulty, |level| {
        object(vec![
            ("build", encoded(level.build)),
            ("credit", encoded(level.credit)),
            ("damage", encoded(level.damage)),
            ("health", encoded(level.health)),
            ("shield", encoded(level.shield)),
            ("sleep", encoded(level.sleep)),
        ])
    });
    let sounds = |list: &[xml::WeatherSound]| -> Value {
        let written = list.iter().map(|sound| {
            object(vec![
                ("weather", json!(sound.weather)),
                ("from", encoded(sound.from)),
                ("event", json!(sound.event)),
                ("lo", encoded(sound.low)),
                ("hi", encoded(sound.high)),
            ])
        });
        Value::Array(written.collect())
    };
    let tracks = entries(&tables.tracks, |track| {
        object(vec![
            ("width", encoded(track.width)),
            ("segment", encoded(track.segment)),
            ("from", encoded(track.from)),
            ("to", encoded(track.to)),
            ("rate", encoded(track.rate)),
            ("texture", json!(track.texture)),
            ("bump", json!(track.bump)),
            ("opacity", encoded(track.opacity)),
        ])
    });
    let events = entries(&tables.animation_events, |list| {
        let written = list.iter().map(|event| match &event.what {
            AnimationCue::Sound(sound) => object(vec![("t", encoded(event.time)), ("sound", json!(sound))]),
            AnimationCue::Surface { surface, bone } => {
                object(vec![("t", encoded(event.time)), ("surface", json!(surface)), ("bone", json!(bone))])
            }
        });
        Value::Array(written.collect())
    });
    let lightning = entries(&tables.lightning, |effect| {
        object(vec![
            ("texture", json!(effect.texture)),
            ("width", numbers(&effect.width)),
            ("fade", numbers(&effect.fade)),
            ("displace", numbers(&effect.displace)),
            ("detail", encoded(effect.detail)),
            ("bolts", encoded(effect.bolts)),
            ("every", numbers(&effect.every)),
            ("from", numbers(&effect.from)),
            ("to", numbers(&effect.to)),
        ])
    });
    object(vec![
        ("surface", surface),
        ("weather", weather),
        ("scenarios", scenarios),
        ("decals", decals),
        ("difficulty", difficulty),
        (
            "weatherAudio",
            json!({ "loops": sounds(&tables.weather_audio.loops), "now": sounds(&tables.weather_audio.intermittent) }),
        ),
        ("tracks", tracks),
        ("animEvents", events),
        (
            "radar",
            json!({ "sets": entries(&tables.radar.sets, |set| entries(set, |rgba| numbers(rgba))), "fog": numbers(&tables.radar.fog) }),
        ),
        ("lightning", lightning),
        ("moves", entries(&tables.moves, |&mask| json!(mask))),
        ("terrainEff", entries(&tables.terrain_effectiveness, |map| entries(map, |&value| encoded(value)))),
    ])
}

/// A number as written, the odd ones as text among them.
fn numeric(value: &Value) -> bool {
    value.is_number() || ["NaN", "-0", "Infinity", "-Infinity"].contains(&value.as_str().unwrap_or(""))
}

/// Two written values compared a level at a time: lists by length, objects by their keys in order, numbers to the bit.
fn compare_values(case: usize, path: &str, port: &Value, reference: &Value, tally: &mut Tally) {
    match (port, reference) {
        (Value::Array(port), Value::Array(reference)) => {
            tally.number(case, &format!("{path} length"), port.len() as f64, reference.len() as f64);
            for (port, reference) in port.iter().zip(reference) {
                compare_values(case, path, port, reference, tally);
            }
        }
        (Value::Object(port), Value::Object(reference)) => {
            let keys = |map: &Map<String, Value>| map.keys().cloned().collect::<Vec<_>>().join(",");
            tally.text(case, &format!("{path} keys"), &keys(port), &keys(reference));
            for (key, port) in port {
                if let Some(reference) = reference.get(key) {
                    compare_values(case, &format!("{path}.{key}"), port, reference, tally);
                }
            }
        }
        _ if numeric(port) && numeric(reference) => tally.number(case, path, number(port), number(reference)),
        _ => tally.text(case, path, &port.to_string(), &reference.to_string()),
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let files: IndexMap<String, Vec<u8>> = case["files"]
            .as_object()
            .map(|files| {
                files
                    .iter()
                    .map(|(name, text)| {
                        let bytes = text.as_str().unwrap_or("").chars().map(|character| u32::from(character) as u8);
                        (format!("Data/XML/{name}"), bytes.collect())
                    })
                    .collect()
            })
            .unwrap_or_default();
        let tables = LandTables::load(&|path| files.get(path).cloned());
        compare_values(index, "tables", &written(&tables), &case["tables"], tally);
    }
}
