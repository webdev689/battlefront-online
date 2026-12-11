//! The AI players and difficulty adjustments (`landbrain.js`'s `aiSets`, `extension`, `adjustmentKey`,
//! `difficultyAdjustment` and `aiFreeStore`), read by the reference's patterns.

use indexmap::IndexMap;

use crate::brain_text::{Found, Text, strip, words};

/// An AI player from the Players folder: its goal sets, free store scripts, templates, goal set extension and
/// difficulty adjustments' names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AiPlayer {
    pub name: String,
    pub sets: Option<Vec<String>>,
    pub space: String,
    pub land: String,
    pub galactic: String,
    pub land_templates: Vec<String>,
    pub space_templates: Vec<String>,
    pub galactic_templates: Vec<String>,
    pub extension: f64,
    pub easy: String,
    pub normal: String,
    pub hard: String,
}

impl AiPlayer {
    /// Its difficulty adjustment's name for a level, where given.
    fn adjust(&self, level: &str) -> &str {
        match level {
            "easy" => &self.easy,
            "hard" => &self.hard,
            _ => &self.normal,
        }
    }
}

/// A difficulty adjustment: each multiplier 1 and each sleep 0 where not given.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Adjustment {
    pub credit: f64,
    pub damage: f64,
    pub health: f64,
    pub shield: f64,
    pub bribe: f64,
    pub galactic_sleep: f64,
    pub galactic_contrast: f64,
    pub space_sleep: f64,
    pub land_sleep: f64,
    pub space_contrast: f64,
    pub land_contrast: f64,
    pub space_build: f64,
    pub land_build: f64,
    pub galactic_build: f64,
}

/// A goal set extension's size (`extension`): 2 where none is given, else its whole number (0 where none), at most 5,
/// a negative one 5.
#[must_use]
pub fn extension(text: Option<&str>) -> f64 {
    let trimmed = js::trim(text.unwrap_or_default());
    if trimmed.is_empty() {
        return 2.0;
    }
    let whole = js::parse_int(trimmed);
    let whole = if whole.is_nan() { 0.0 } else { whole + 0.0 };
    if f64::from(js::to_int32(whole) as u32) < 5.0 { whole } else { 5.0 }
}

/// A difficulty's level (`level`): easy, normal (for medium) or hard; normal otherwise.
#[must_use]
pub fn level(difficulty: Option<&str>) -> &'static str {
    match difficulty.filter(|text| !text.is_empty()).unwrap_or("normal").to_lowercase().as_str() {
        "easy" => "easy",
        "hard" => "hard",
        _ => "normal",
    }
}

/// The key a brain's difficulty adjusts by (`adjustmentKey`): its player's adjustment for the level, else the level,
/// without `_Default`, in lower case.
#[must_use]
pub fn adjustment_key(player: Option<&AiPlayer>, difficulty: Option<&str>) -> String {
    let level = level(difficulty);
    let named = player.map(|player| player.adjust(level)).filter(|name| !name.is_empty()).unwrap_or(level);
    let cut = named.len().checked_sub(8).filter(|&at| named.is_char_boundary(at));
    let stripped = cut.filter(|&at| named[at..].eq_ignore_ascii_case("_default")).map_or(named, |at| &named[..at]);
    stripped.to_lowercase()
}

/// `<k>\s*([^<]*?)\s*</k>` (case blind) in a text, or empty (`tag`).
fn tag(text: &Text, name: &str) -> String {
    crate::brain_text::one(text, name)
}

/// The words of the first `<k>…</k>` after a section's start, case blind (`tpl`, `adj`).
fn in_section(text: &Text, section: &str, name: &str) -> Option<String> {
    let start = text.find(&format!("<{section}>"), 0, true)?;
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let mut at = start + section.chars().count() + 2;
    while let Some(found) = text.find(&open, at, true) {
        let inner = found + open.chars().count();
        if let Some(stop) = (inner..text.len()).find(|&index| text.slice(index, index + 1) == "<")
            && text.literal(stop, &close, true)
        {
            return Some(text.slice(inner, stop));
        }
        at = found + 1;
    }
    None
}

/// The AI players (`PLAYERS`): each file of the Players folder, by its name in capitals, a later file's in an earlier's
/// place.
pub fn read_players(keys: &[String], read: &dyn Fn(&str) -> String) -> IndexMap<String, AiPlayer> {
    let mut players = IndexMap::new();
    for key in keys {
        let file = key.rsplit('\\').next().unwrap_or_default();
        let text = Text::new(&strip(&read(&format!("Data/XML/AI/Players/{file}"))));
        let Some(name) = text.first(|text, at| crate::brain_text::element(text, at, "Name", false)) else { continue };
        let name = name.captures[0].clone();
        let sets = text.first(|text, at| {
            let open = "<GoalProposalFunctionSets>";
            if !text.literal(at, open, false) {
                return None;
            }
            let inner = at + open.len();
            let stop = (inner..text.len()).find(|&index| text.slice(index, index + 1) == "<")?;
            text.literal(stop, "</GoalProposalFunctionSets>", false).then(|| Found {
                start: at,
                end: stop,
                captures: vec![text.slice(inner, stop)],
            })
        });
        let templates =
            |kind: &str| in_section(&text, "Templates", kind).map(|found| words(&found)).unwrap_or_default();
        let adjust = |difficulty: &str| {
            in_section(&text, "Difficulty_Adjustments", difficulty)
                .map(|found| js::trim(&found).to_owned())
                .unwrap_or_default()
        };
        let player = AiPlayer {
            name: name.clone(),
            sets: sets.map(|found| words(&found.captures[0])),
            space: tag(&text, "SpaceFreeStoreScript"),
            land: tag(&text, "LandFreeStoreScript"),
            galactic: tag(&text, "GalacticFreeStoreScript"),
            land_templates: templates("Land"),
            space_templates: templates("Space"),
            galactic_templates: templates("Galactic"),
            extension: extension(Some(&tag(&text, "GoalSetExtensionSize"))),
            easy: adjust("Easy"),
            normal: adjust("Normal"),
            hard: adjust("Hard"),
        };
        players.insert(name.to_uppercase(), player);
    }
    players
}

/// The difficulty adjustments (`ADJUST`) of DifficultyAdjustments.xml, by name in capitals.
#[must_use]
pub fn read_adjustments(source: &str) -> IndexMap<String, Adjustment> {
    let text = Text::new(&strip(source));
    let mut out = IndexMap::new();
    let found = text.every(|text, at| {
        let open = "<Difficulty_Adjustment";
        if !text.literal(at, open, true) {
            return None;
        }
        let mut index = at + open.len();
        let spaced = text.spaces(index);
        if spaced == index || !text.literal(spaced, "Name", true) {
            return None;
        }
        index = text.spaces(spaced + 4);
        if !text.literal(index, "=", false) {
            return None;
        }
        index = text.spaces(index + 1);
        if !text.literal(index, "\"", false) {
            return None;
        }
        let close = (index + 1..text.len()).find(|&place| text.literal(place, "\"", false))?;
        if close == index + 1 {
            return None;
        }
        let name = text.slice(index + 1, close);
        let end = (close + 1..text.len()).find(|&place| text.literal(place, ">", false))?;
        let shut = text.find("</Difficulty_Adjustment>", end + 1, true)?;
        Some(Found { start: at, end: shut + 24, captures: vec![name, text.slice(end + 1, shut)] })
    });
    for adjustment in found {
        let body = Text::new(&adjustment.captures[1]);
        let value = |name: &str, default: f64| {
            let open = format!("<{name}>");
            let mut at = 0;
            while let Some(found) = body.find(&open, at, true) {
                let start = body.spaces(found + open.chars().count());
                let mut end = start;
                while body
                    .slice(end, end + 1)
                    .chars()
                    .next()
                    .is_some_and(|character| character.is_ascii_digit() || character == '-' || character == '.')
                {
                    end += 1;
                }
                if end > start {
                    return js::number(&body.slice(start, end));
                }
                at = found + 1;
            }
            default
        };
        let adjustment_of = Adjustment {
            credit: value("Credit_Multiplier", 1.0),
            damage: value("Damage_Multiplier", 1.0),
            health: value("Health_Multiplier", 1.0),
            shield: value("Shield_Multiplier", 1.0),
            bribe: value("Bribe_Cost_Multiplier", 1.0),
            galactic_sleep: value("Galactic_AI_Goal_Cycle_Sleep_Duration", 1.0),
            galactic_contrast: value("Galactic_AI_Contrast_Multiplier", 1.0),
            space_sleep: value("Space_AI_Goal_Cycle_Sleep_Duration", 0.0),
            land_sleep: value("Land_AI_Goal_Cycle_Sleep_Duration", 0.0),
            space_contrast: value("Space_AI_Contrast_Multiplier", 1.0),
            land_contrast: value("Land_AI_Contrast_Multiplier", 1.0),
            space_build: value("Space_Build_Time_Multiplier", 1.0),
            land_build: value("Land_Build_Time_Multiplier", 1.0),
            galactic_build: value("Galactic_Build_Time_Multiplier", 1.0),
        };
        out.insert(adjustment.captures[0].to_uppercase(), adjustment_of);
    }
    out
}

/// A side's difficulty adjustment (`difficultyAdjustment`): its player's for the level, else the level's `_Default`;
/// none where a player handed over has none for the level.
#[must_use]
pub fn difficulty_adjustment<'a>(
    adjustments: &'a IndexMap<String, Adjustment>,
    player: Option<&AiPlayer>,
    handed_over: bool,
    difficulty: Option<&str>,
) -> Option<&'a Adjustment> {
    let level = level(difficulty);
    let named = player.map(|player| player.adjust(level)).filter(|name| !name.is_empty());
    if handed_over && named.is_none() {
        return None;
    }
    let name = named.map_or_else(|| format!("{level}_Default"), str::to_owned);
    adjustments.get(&name.to_uppercase())
}
