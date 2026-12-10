//! The slicer's options, checks and roll (`galacticslicer.js`'s `options`, `respawnRoll`, `canSlice`,
//! `activateSlicer`, `vigilant` and `executeSlice`).

use xml::{Database, Node};

use super::{Curve, SliceRow, allied, base_level_of, engine_roll, main_side, pool, raise_tech, same};
use crate::economy::adjust_credits;
use crate::hero_respawn::schedule_hero_respawn;
use crate::panel::PanelSide;
use crate::record::{GalacticUnit, Galaxy, Player};

/// What a slice may unlock at a planet, each type's cost and chance (`options`): the cost by the planet's technology
/// rating and affinity, the chance by the base level, the planet's difficulty and affinity, within 0 and 1.
#[must_use]
pub fn slice_options(
    database: &Database,
    planet: &crate::record::Planet,
    ability: &Node,
    types: &[usize],
) -> Vec<SliceRow> {
    let Some(kind) = database.types.at(planet.kind) else { return Vec::new() };
    let affinity = kind.list("Planet_Slice_Affinity_Types");
    let flat = [(0.0, 0.0), (5.0, 0.0)];
    let cost_mult = Curve::read(ability.val("Cost_Multiplier_By_Planet_Tech_Availability"), &[(0.0, 1.0), (5.0, 1.0)]);
    let (base_mod, difficulty) = (
        Curve::read(ability.val("Chance_Modifier_By_Base_Level"), &flat),
        Curve::read(ability.val("Chance_Modifier_By_Planet_Difficulty"), &flat),
    );
    let number = |key: &str| ability.num(key).unwrap_or(0.0);
    let (cost_affinity, chance_affinity) = (number("Cost_Affinity_Modifier"), number("Chance_Affinity_Modifier"));
    let rating = |key: &str| kind.num(key).unwrap_or(0.0);
    types
        .iter()
        .filter_map(|&place| {
            let object = database.types.at(place)?;
            let liked = affinity.iter().any(|name| same(Some(name), Some(object.name())));
            let base = base_level_of(&object, planet);
            let multiplier =
                cost_mult.at(rating("Planet_Tech_Availability_Rating")) + if liked { cost_affinity } else { 0.0 };
            let cost = js::max(0.0, multiplier * object.num("Slice_Cost_Credits").unwrap_or(0.0));
            let chance = base.map_or(0.0, |base| base_mod.at(base))
                + 1.0
                + difficulty.at(rating("Planet_Slice_Difficulty_Rating"))
                + if liked { chance_affinity } else { 0.0 };
            Some(SliceRow { kind: place, cost, chance: js::max(0.0, js::min(1.0, chance)) })
        })
        .collect()
}

/// How long a slicer takes to respawn (`respawnRoll`): between its minimum and maximum for the player's technology
/// level, by a draw; 0 where none are given or the level is not 0 to 4.
pub fn respawn_roll(player: &Player, ability: &Node, draw: &mut dyn FnMut() -> f64) -> f64 {
    let list = |tag: &str| -> Vec<f64> {
        ability
            .val(tag)
            .unwrap_or_default()
            .split(|character: char| character == ',' || js::is_space(character))
            .filter(|part| !part.is_empty())
            .map(js::parse_float)
            .filter(|value| value.is_finite())
            .collect()
    };
    let (low, high) = (list("Min_Respawn_Time_Per_Tech_Level"), list("Max_Respawn_Time_Per_Tech_Level"));
    let level = player.tech;
    if low.is_empty() || !(0.0..=4.0).contains(&level) {
        return 0.0;
    }
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a level checked 0 to 4")]
    let at = |values: &[f64]| (level.fract() == 0.0).then(|| values.get(level as usize).copied()).flatten();
    let least = at(&low).unwrap_or(0.0);
    let most = at(&high).unwrap_or(least);
    least + (most - least) * draw()
}

/// Whether a hero may slice a planet (`canSlice`): its side a player, the planet controlled by a side not its ally,
/// not destroyed or in the background, and both sides among those that slice.
#[must_use]
pub fn can_slice(galaxy: &Galaxy, database: &Database, actor: Option<&str>, planet: usize) -> bool {
    let at = &galaxy.planets[planet];
    let owner = at.political_owner.as_deref().or(at.owner.as_deref()).filter(|owner| !owner.is_empty());
    galaxy.players.iter().any(|player| same(Some(&player.faction), actor))
        && owner.is_some()
        && !at.destroyed
        && !at.background
        && !allied(database, actor, owner)
        && main_side(owner)
        && main_side(actor)
}

/// Whether a planet's vigilance catches a slicer (`vigilant`): a vigilant planet, and a generic hero, or a company
/// with one.
#[must_use]
pub fn vigilant(database: &Database, planet: &crate::record::Planet, actor: usize) -> bool {
    let watched = database.types.at(planet.kind).is_some_and(|kind| kind.bool("Planet_Vigilance") == Some(true));
    let Some(object) = database.types.at(actor) else { return false };
    let generic = |object: &xml::Object<'_>| object.bool("Is_Generic_Hero") == Some(true);
    watched
        && (generic(&object)
            || object
                .list("Company_Units")
                .into_iter()
                .filter_map(|name| database.object_type(name))
                .any(|member| generic(&member)))
}

/// What a slice did: whether it unlocked its type; caught by vigilance; how it failed (1 captured, respawning twice as
/// long; 2 lost effort; 3 cheated, its cost paid); and the technology a sole type raised.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SliceOutcome {
    pub success: bool,
    pub vigilance: bool,
    pub failure: Option<u8>,
    pub tech: Option<f64>,
}

/// Slices a planet for a row (`executeSlice`), where the actor's side can pay and the actor lives: a vigilant planet
/// catches the slicer; else, by a draw below the chance, the type is unlocked for its cost (and, the only one, raises
/// technology), or it fails one of three ways. The slicer leaves to respawn, as an ability's.
pub fn execute_slice(
    galaxy: &mut Galaxy,
    database: &Database,
    (actor, owner, planet): (&GalacticUnit, Option<&str>, usize),
    row: &SliceRow,
    (only, respawn): (bool, f64),
) -> Option<SliceOutcome> {
    let player = galaxy.players.iter().position(|player| same(Some(&player.faction), owner))?;
    if actor.dead || row.cost > galaxy.players[player].credits {
        return None;
    }
    let faction = galaxy.players[player].faction.clone();
    let mut outcome = SliceOutcome::default();
    if vigilant(database, &galaxy.planets[planet], actor.kind) {
        schedule_hero_respawn(galaxy, database, (actor, planet), (owner, None), (0.0, true));
        outcome.vigilance = true;
        return Some(outcome);
    }
    outcome.success = galaxy.random.draw() * 0.999 < row.chance;
    let mut time = respawn;
    if outcome.success {
        adjust_credits(galaxy, database, &faction, -row.cost);
        let name = database.types.at(row.kind).map(|kind| kind.name().to_owned()).unwrap_or_default();
        let unlocked = &mut galaxy.players[player].unlocked_types;
        if !unlocked.iter().any(|held| same(Some(held), Some(&name))) {
            unlocked.push(name);
        }
        if only {
            let level = galaxy.players[player].tech + 1.0;
            outcome.tech = raise_tech(galaxy, database, &faction, level);
        }
    } else {
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "one of three")]
        let way = 1 + (galaxy.random.draw() * 3.0).floor() as u8;
        if way == 1 {
            time *= 2.0;
        } else if way == 3 {
            adjust_credits(galaxy, database, &faction, -row.cost);
        }
        outcome.failure = Some(way);
    }
    schedule_hero_respawn(galaxy, database, (actor, planet), (owner, None), (time, true));
    Some(outcome)
}

/// What activating a slicer did: refused (with the failure's sound where nothing is left to unlock at the highest
/// technology), offered rows to a human's panel, or sliced for the AI.
#[derive(Debug, Clone, PartialEq)]
pub enum SliceActivation {
    Refused { nothing_left: bool },
    Offered { rows: Vec<SliceRow>, respawn: f64, only: bool },
    Sliced(Option<SliceOutcome>),
}

/// Activates a slicer at a planet (`activateSlicer`) where it may slice: with nothing left to unlock, technology
/// rises and it tries again, unless at the highest; a human's panel is offered the rows; the AI slices a row it can
/// pay, by the engine's roll.
pub fn activate_slicer(
    galaxy: &mut Galaxy,
    database: &Database,
    (actor, owner, planet): (&GalacticUnit, Option<&str>, usize),
    ability: &Node,
    side: PanelSide,
) -> SliceActivation {
    if !can_slice(galaxy, database, owner, planet) {
        return SliceActivation::Refused { nothing_left: false };
    }
    let Some(player) = galaxy.players.iter().position(|player| same(Some(&player.faction), owner)) else {
        return SliceActivation::Refused { nothing_left: false };
    };
    let types = pool(database, &galaxy.players[player], true);
    if types.is_empty() {
        let at = &galaxy.players[player];
        if at.tech >= at.max_tech {
            return SliceActivation::Refused { nothing_left: true };
        }
        let (faction, level) = (at.faction.clone(), at.tech + 1.0);
        raise_tech(galaxy, database, &faction, level);
        return activate_slicer(galaxy, database, (actor, owner, planet), ability, side);
    }
    let rows = slice_options(database, &galaxy.planets[planet], ability, &types);
    let mut random = galaxy.random.clone();
    let respawn = respawn_roll(&galaxy.players[player], ability, &mut || random.draw());
    galaxy.random = random;
    let only = rows.len() == 1;
    if side != PanelSide::Ai {
        return SliceActivation::Offered { rows, respawn, only };
    }
    let credits = galaxy.players[player].credits;
    let can: Vec<&SliceRow> = rows.iter().filter(|row| row.cost <= credits).collect();
    if can.is_empty() {
        return SliceActivation::Sliced(None);
    }
    #[expect(clippy::cast_precision_loss, reason = "a few rows")]
    let roll = engine_roll(0.0, can.len() as f64, galaxy.random.draw());
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a row's place, clamped")]
    let pick = (js::max(0.0, roll.ceil() - 1.0) as usize).min(can.len() - 1);
    let row = can[pick].clone();
    SliceActivation::Sliced(execute_slice(galaxy, database, (actor, owner, planet), &row, (only, respawn)))
}
