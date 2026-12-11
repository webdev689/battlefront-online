//! Corruption (`galacticcorruption.js`): its kinds and each planet's choices of them, work starting and stopping, and
//! what changes as a planet changes hands; the step, activation, removal and siphons are in their own files.

use xml::{Database, Object};

use crate::economy::benefits;
use crate::politics::retains_residual_influence;
use crate::record::{CorruptionWork, Galaxy, Planet};

/// The kinds of corruption, by number (`CORRUPTION_TYPES`).
pub const CORRUPTION_TYPES: [&str; 8] = [
    "INTIMIDATION",
    "PIRACY",
    "KIDNAPPING",
    "RACKETEERING",
    "CORRUPT_MILITIA",
    "BRIBERY",
    "BLACK_MARKET",
    "BONDED_CITIZENS",
];

pub(crate) fn key(name: Option<&str>) -> String {
    name.unwrap_or_default().trim().to_uppercase()
}

pub(crate) fn same(a: Option<&str>, b: Option<&str>) -> bool {
    key(a) == key(b)
}

pub(crate) fn allied(database: &Database, a: Option<&str>, b: Option<&str>) -> bool {
    same(a, b)
        || a.filter(|a| !a.is_empty())
            .and_then(|a| database.faction(a))
            .is_some_and(|faction| faction.list("Allies").iter().any(|name| same(Some(name), b)))
}

/// A kind of corruption by its name, with or without CORRUPTION_, in any case; -1 where none (`typeNamed`).
#[must_use]
pub fn type_named(name: &str) -> i32 {
    let upper = key(Some(name));
    let bare = upper.strip_prefix("CORRUPTION_").unwrap_or(&upper);
    CORRUPTION_TYPES.iter().position(|kind| *kind == bare).and_then(|at| i32::try_from(at).ok()).unwrap_or(-1)
}

/// A way to corrupt a planet, one of its type's three (`choicesOf`'s rows): the kind, its cost, the units, missions
/// and planets it needs, its tactical mission's map, script and mode, its speeches and holograms, the bonus it pays
/// and the unit it unlocks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CorruptionChoice {
    pub slot: u8,
    pub kind: i32,
    pub cost: f64,
    pub units: Vec<usize>,
    pub unit_count: f64,
    pub mission_kind: i32,
    pub mission_count: f64,
    pub planets: Vec<String>,
    pub map: String,
    pub script: String,
    pub land: Option<bool>,
    pub success_speech: String,
    pub success_hologram: String,
    pub failure_speech: String,
    pub failure_hologram: String,
    pub briefing: String,
    pub commencing: String,
    pub bonus: f64,
    pub unlock: String,
}

/// The ways to corrupt a planet of a type (`choicesOf`): each of Corruption_1 to 3 naming a kind.
#[must_use]
pub fn choices_of(database: &Database, planet_type: &Object<'_>) -> Vec<CorruptionChoice> {
    let mut out = Vec::new();
    for slot in 1..=3_u8 {
        let tag = |name: &str| format!("Corruption_{slot}_{name}");
        let text = |name: &str| planet_type.str(&tag(name)).trim().to_owned();
        let number = |name: &str| planet_type.num(&tag(name)).unwrap_or(0.0);
        let kind = type_named(planet_type.str(&tag("Type")));
        if kind < 0 {
            continue;
        }
        let mode = key(Some(planet_type.str(&tag("Tactical_Game_Mode"))));
        let (mission_kind, mission_count) =
            (type_named(planet_type.str(&tag("Required_Mission_Type"))), number("Required_Mission_Count"));
        let mission = mission_kind >= 0 && mission_count > 0.0;
        out.push(CorruptionChoice {
            slot,
            kind,
            cost: number("Credit_Cost"),
            units: planet_type
                .list(&tag("Required_Unit_Type"))
                .into_iter()
                .filter_map(|name| database.object_type(name))
                .map(|object| object.place())
                .collect(),
            unit_count: number("Required_Unit_Count"),
            mission_kind: if mission { mission_kind } else { -1 },
            mission_count: if mission { mission_count } else { 0.0 },
            planets: planet_type
                .list(&tag("Required_Planets"))
                .into_iter()
                .filter(|name| database.object_type(name).is_some())
                .map(str::to_owned)
                .collect(),
            map: text("Tactical_Map_Name"),
            script: text("Tactical_Script_Name"),
            land: match mode.as_str() {
                "LAND" => Some(true),
                "SPACE" => Some(false),
                _ => None,
            },
            success_speech: text("Success_Speech_Event"),
            success_hologram: text("Success_Bink_Hologram_Name"),
            failure_speech: text("Failure_Speech_Event"),
            failure_hologram: text("Failure_Bink_Hologram_Name"),
            briefing: text("Mission_Briefing"),
            commencing: text("Mission_Commencing_Speech_Event"),
            bonus: number("Success_Credit_Bonus"),
            unlock: text("Success_Unlock_Unit_Type"),
        });
    }
    out
}

/// The way to corrupt a planet of a type with a kind (`choiceOfType`).
#[must_use]
pub fn choice_of_type(database: &Database, planet_type: &Object<'_>, kind: i32) -> Option<CorruptionChoice> {
    choices_of(database, planet_type).into_iter().find(|choice| choice.kind == kind)
}

/// The first player that gains from corruption (`beneficiary`).
#[must_use]
pub fn beneficiary(galaxy: &Galaxy, database: &Database) -> Option<usize> {
    galaxy.players.iter().position(|player| benefits(database, Some(&player.faction)))
}

/// Whether a hero may corrupt a planet (`canCorrupt`): one controlled by a side not neutral and not its ally, open to
/// corruption, not destroyed or in the background, whose type keeps residual influence and offers a way, and on which
/// no corruption stands or is under way.
#[must_use]
pub fn can_corrupt(galaxy: &Galaxy, database: &Database, actor: Option<&str>, planet: usize) -> bool {
    let at = &galaxy.planets[planet];
    let owner = at.political_owner.as_deref().or(at.owner.as_deref()).filter(|owner| !owner.is_empty());
    let Some(kind) = database.types.at(at.kind) else { return false };
    let neutral =
        owner.and_then(|owner| database.faction(owner)).is_some_and(|faction| faction.bool("Is_Neutral") == Some(true));
    owner.is_some()
        && !at.corruption_restricted
        && !at.destroyed
        && !at.background
        && retains_residual_influence(&kind)
        && !neutral
        && !allied(database, actor, owner)
        && corruption_of(at) == -1
        && at.corruption_work.is_none()
        && !choices_of(database, &kind).is_empty()
}

/// The corruption a planet holds: -1 where none (`corruptionOf`).
pub(crate) fn corruption_of(planet: &Planet) -> i32 {
    planet.current_corruption.unwrap_or(-1)
}

fn work(planet: &mut Planet, kind: CorruptionWork, pending: i32, (time, seconds): (f64, f64)) {
    planet.corruption_work = Some(kind);
    planet.corruption_pending = Some(pending);
    planet.corruption_start = time;
    planet.corruption_end = time + if seconds > 0.0 { seconds } else { 0.1 };
}

/// Starts corrupting a planet with a kind of corruption, 0 to 7, over some seconds (at least a tenth), unless work is
/// under way or it is corrupted (`startCorruption`). Whether it started.
pub fn start_corruption(planet: &mut Planet, kind: i32, time: f64, seconds: f64) -> bool {
    if planet.corruption_work.is_some() || corruption_of(planet) != -1 || !(0..=7).contains(&kind) {
        return false;
    }
    work(planet, CorruptionWork::Corrupt, kind, (time, seconds));
    true
}

/// Starts removing a planet's corruption over some seconds (at least a tenth), unless work is under way or it is not
/// corrupted (`startRemoval`). Whether it started.
pub fn start_removal(planet: &mut Planet, time: f64, seconds: f64) -> bool {
    if planet.corruption_work.is_some() || corruption_of(planet) == -1 {
        return false;
    }
    work(planet, CorruptionWork::Remove, -1, (time, seconds));
    true
}

/// Stops the work under way (`abort`).
pub(crate) fn abort(planet: &mut Planet) {
    planet.corruption_work = None;
    planet.corruption_pending = Some(-1);
    planet.corruption_end = 0.0;
}

/// Clears what is siphoned from a planet (`clearSiphon`); the reference's owner of -1 is none.
pub fn clear_siphon(planet: &mut Planet) {
    planet.credit_siphon_owner = None;
    planet.credit_siphon_pct = Some(0.0);
    planet.credit_siphon_end = 0.0;
    planet.credit_siphon_amount = 0.0;
    planet.credit_siphon_found = false;
    planet.credit_siphon_type = None;
}

/// A planet changed hands (`ownerChanged`): one that gains from corruption starts corrupting it with racketeering
/// (3) over 10 seconds unless that is under way, ending other work; one that loses by taking it from such a side ends
/// the work and starts removing its corruption over 10 seconds. A siphon the new owner held ends.
pub fn owner_changed(database: &Database, planet: &mut Planet, (old, new): (Option<&str>, Option<&str>), time: f64) {
    let (gain, loss) = (benefits(database, new), benefits(database, old));
    if gain && !loss {
        if planet.corruption_work == Some(CorruptionWork::Corrupt) {
            return;
        }
        abort(planet);
        if corruption_of(planet) == -1 {
            start_corruption(planet, 3, time, 10.0);
        }
    } else if !gain && loss {
        abort(planet);
        if corruption_of(planet) != -1 {
            start_removal(planet, time, 10.0);
        }
    }
    if planet.credit_siphon_owner.as_deref().is_some_and(|owner| !owner.is_empty() && key(Some(owner)) == key(new)) {
        clear_siphon(planet);
    }
}
