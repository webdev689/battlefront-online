//! The land tables read from text rather than as XML trees (`loadLandTables` in `landtables.js`): animation events
//! from AnimationSFXMaps.txt, and the radar's colours, found in RadarMap.xml by the reference's patterns.

use indexmap::IndexMap;
use js::{parse_float, trim};

/// A sound or a surface's effect an animation plays, at a time in seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimationEvent {
    pub time: f64,
    pub what: AnimationCue,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AnimationCue {
    Sound(String),
    /// The surface effect, and the bone it plays at (none when empty).
    Surface {
        surface: String,
        bone: String,
    },
}

/// The radar's colours: each set of passability colours by name in capitals, each colour by its kind, and the fog's.
#[derive(Debug, Clone, PartialEq)]
pub struct Radar {
    pub sets: IndexMap<String, IndexMap<String, Vec<f64>>>,
    pub fog: Vec<f64>,
}

impl Default for Radar {
    fn default() -> Self {
        Self { sets: IndexMap::new(), fog: vec![10.0, 10.0, 10.0, 100.0] }
    }
}

/// Each line of four words or more that starts `SURFACE` or `SOUND`, by its animation in capitals; its time is in
/// hundredths of a frame at 30 a second.
pub(crate) fn animation_events(source: &str) -> IndexMap<String, Vec<AnimationEvent>> {
    let mut events: IndexMap<String, Vec<AnimationEvent>> = IndexMap::new();
    for line in source.split('\n') {
        let words: Vec<&str> = trim(line).split(js::is_space).filter(|word| !word.is_empty()).collect();
        let sound = words.first().is_some_and(|word| word.eq_ignore_ascii_case("SOUND"));
        if words.len() < 4 || !(sound || words[0].eq_ignore_ascii_case("SURFACE")) {
            continue;
        }
        let frames = parse_float(words[2]);
        let time = if frames.is_nan() || frames == 0.0 { 0.0 } else { frames } / 100.0 / 30.0;
        let what = if sound {
            AnimationCue::Sound(words[3].to_owned())
        } else {
            let bone = words.get(4).map_or_else(String::new, |&bone| bone.to_owned());
            AnimationCue::Surface { surface: words[3].to_owned(), bone }
        };
        events.entry(words[1].to_uppercase()).or_default().push(AnimationEvent { time, what });
    }
    events
}

/// The text with each comment taken out, from `<!--` to the first `-->` after it.
fn uncommented(source: &str) -> String {
    let mut kept = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(start) = rest.find("<!--") {
        let Some(length) = rest[start + 4..].find("-->") else { break };
        kept.push_str(&rest[..start]);
        rest = &rest[start + 4 + length + 3..];
    }
    kept.push_str(rest);
    kept
}

/// From a text's start, a run of at least one character that is not `stop`, and the text after the run, when `stop`
/// follows the run: a pattern's `([^stop]+)stop`.
fn run_until(text: &str, stop: char, allowed: impl Fn(char) -> bool) -> Option<(&str, &str)> {
    let length = text.find(|character: char| character == stop || !allowed(character)).unwrap_or(text.len());
    (length > 0 && text[length..].starts_with(stop)).then(|| (&text[..length], &text[length + stop.len_utf8()..]))
}

fn colour(text: &str) -> Vec<f64> {
    text.split(',').map(parse_float).map(|value| if value.is_nan() { 0.0 } else { value + 0.0 }).collect()
}

/// Every match of a pattern found by trying each place an opening text starts, as a global pattern finds them: after
/// a match from where it ends, after a failure from the next place.
fn each_match<'text, T>(
    text: &'text str,
    opening: &str,
    mut matched: impl FnMut(&'text str) -> Option<(T, &'text str)>,
) -> Vec<T> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(start) = text[from..].find(opening).map(|place| from + place) {
        match matched(&text[start + opening.len()..]) {
            Some((value, rest)) => {
                found.push(value);
                from = text.len() - rest.len();
            }
            None => from = start + 1,
        }
    }
    found
}

pub(crate) fn radar(source: &str) -> Radar {
    let source = uncommented(source);
    let mut radar = Radar::default();
    let close = "</Passability_Color_Settings>";
    let sets = each_match(&source, "<Passability_Color_Settings name=\"", |after| {
        let (name, rest) = run_until(after, '"', |_| true)?;
        let body = rest.strip_prefix('>')?;
        let end = body.find(close)?;
        Some(((name, &body[..end]), &body[end + close.len()..]))
    });
    for (name, body) in sets {
        let mut set = IndexMap::new();
        let colours = each_match(body, "<Color name=\"passability_", |after| {
            let (kind, rest) = run_until(after, '"', |character| character.is_ascii_lowercase())?;
            let (value, rest) = run_until(rest.strip_prefix('>')?, '<', |_| true)?;
            Some(((kind, value), rest))
        });
        for (kind, value) in colours {
            set.insert(kind.to_owned(), colour(value));
        }
        radar.sets.insert(name.to_uppercase(), set);
    }
    let fog = each_match(&source, "<Land_FOW_Color>", |after| run_until(after, '<', |_| true));
    if let Some(fog) = fog.first() {
        radar.fog = colour(fog);
    }
    radar
}
