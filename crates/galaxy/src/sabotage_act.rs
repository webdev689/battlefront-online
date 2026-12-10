//! Sabotage's effects and activation (`galacticsabotage.js`'s `reduceGround`, `reduceStation`, `cancelProduction`,
//! `haltIncome`, `structureOutcome`, `activateSabotage` and `sabotageReward`).

use xml::{Database, Node};

use super::{
    can_sabotage_with, drop_structure, ground_level, live, sabotage_options, sabotage_price, sabotage_structure, same,
    structures_of,
};
use crate::economy::adjust_credits;
use crate::hero_respawn::{ability_respawn_time, schedule_hero_respawn};
use crate::panel::PanelSide;
use crate::record::{GalacticUnit, Galaxy, UnitPlace};

/// Lowers the ground base a level (`reduceGround`): structures needing more go, then the last until it is there.
fn reduce_ground(galaxy: &mut Galaxy, database: &Database, planet: usize) {
    let target = ground_level(&galaxy.planets[planet]).saturating_sub(1);
    let needs = |kind: usize| {
        database.types.at(kind).and_then(|object| object.num("Required_Ground_Base_Level")).unwrap_or(0.0)
    };
    #[expect(clippy::cast_precision_loss, reason = "a level of 0 to 5")]
    let above = |kind: usize| needs(kind) > target as f64;
    let mut at = 0;
    while at < galaxy.planets[planet].ground_structures.len() {
        let unit = &galaxy.planets[planet].ground_structures[at];
        if !unit.dead && above(unit.kind) {
            drop_structure(galaxy, UnitPlace::GroundStructure { planet, unit: at });
        } else {
            at += 1;
        }
    }
    while ground_level(&galaxy.planets[planet]) > target && live(&galaxy.planets[planet].ground_structures) > 0 {
        let last = galaxy.planets[planet].ground_structures.iter().rposition(|unit| !unit.dead).expect("a live one");
        drop_structure(galaxy, UnitPlace::GroundStructure { planet, unit: last });
    }
}

/// Gives back the last upgrade to the station's next level queued (`refundUpgrade`): its cost, or what the AI paid.
fn refund_upgrade(galaxy: &mut Galaxy, database: &Database, planet: usize, old: usize) {
    let Some(next) =
        database.types.at(old).and_then(|object| database.object_type(object.str("Next_Level_Base").trim()))
    else {
        return;
    };
    let list = &mut galaxy.planets[planet].production.space;
    let Some(at) = list.iter().rposition(|item| item.kind == next.place()) else { return };
    let item = list.remove(at);
    let amount = if item.ai { if item.paid.is_nan() { 0.0 } else { item.paid } } else { item.cost };
    if let Some(owner) = item.owner.as_deref() {
        adjust_credits(galaxy, database, owner, amount);
    }
}

/// Lowers the starbase a level (`reduceStation`), giving back a queued upgrade; with none below, it goes.
fn reduce_station(galaxy: &mut Galaxy, database: &Database, planet: usize) -> bool {
    let Some(old) = galaxy.planets[planet].station else { return false };
    refund_upgrade(galaxy, database, planet, old);
    let next = database.types.at(old).and_then(|object| database.object_type(object.str("Prev_Level_Base").trim()));
    let at = &mut galaxy.planets[planet];
    at.station = next.as_ref().map(xml::Object::place);
    at.space_level = next.as_ref().map_or(0.0, |next| js::min(5.0, next.num("Base_Level").unwrap_or(0.0)));
    if next.is_none() {
        at.station_owner = None;
    }
    true
}

/// Cancels the first item queued, space before ground (`cancelProduction`).
fn cancel_production(galaxy: &mut Galaxy, planet: usize) -> bool {
    let production = &mut galaxy.planets[planet].production;
    for list in [&mut production.space, &mut production.ground] {
        if !list.is_empty() {
            list.remove(0);
            return true;
        }
    }
    false
}

/// Halts a planet's income for the ability's Duration_Of_Credit_Halt (10 seconds where none), from now or the halt's
/// end, whichever is later (`haltIncome`).
fn halt_income(galaxy: &mut Galaxy, planet: usize, ability: &Node) {
    let now = galaxy.time;
    let given = ability.num("Duration_Of_Credit_Halt").unwrap_or(0.0);
    let seconds = if given > 0.0 { given } else { 10.0 };
    let at = &mut galaxy.planets[planet];
    let until = if at.income_halt_until > now { at.income_halt_until } else { 0.0 };
    at.income_halt_until = js::max(until, now + seconds);
}

/// What a sabotage did: refused; caught by vigilance; offered a human's panel the structures and their prices; or
/// done (or not) by its code.
#[derive(Debug, Clone, PartialEq)]
pub enum Sabotaged {
    Refused,
    Vigilance,
    Offered(Vec<(UnitPlace, f64)>),
    Done { code: u8, done: bool },
}

/// Destroys a special structure (`structureOutcome`): a human's panel is offered those with a price; the AI destroys
/// one it can pay, by a draw.
fn structure_outcome(
    galaxy: &mut Galaxy,
    database: &Database,
    (owner, planet): (Option<&str>, usize),
    ability: &Node,
    side: PanelSide,
) -> Sabotaged {
    let player = galaxy.players.iter().find(|player| same(Some(&player.faction), owner));
    let structures = structures_of(&galaxy.planets[planet]);
    let price = |place: UnitPlace, tutorial: bool| {
        sabotage_price(database, ability, (&galaxy.planets[planet], galaxy.unit(place).kind), tutorial)
    };
    if side != PanelSide::Ai {
        let tutorial = player.is_some_and(|player| player.tutorial);
        let rows =
            structures.into_iter().map(|place| (place, price(place, tutorial))).filter(|row| row.1 >= 1.0).collect();
        return Sabotaged::Offered(rows);
    }
    let credits = player.map_or(f64::NAN, |player| player.credits);
    let can: Vec<UnitPlace> = structures.into_iter().filter(|&place| price(place, false) <= credits).collect();
    if can.is_empty() {
        return Sabotaged::Done { code: 3, done: false };
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "a pick among few"
    )]
    let pick = can[(galaxy.random.draw() * can.len() as f64).floor() as usize];
    drop_structure(galaxy, pick);
    galaxy.planets[planet].sabotage_count += 1.0;
    Sabotaged::Done { code: 3, done: true }
}

/// Sabotages a planet (`activateSabotage`) where the hero may: one of the things it may do, by a draw; a vigilant
/// planet catches a generic hero (or a company with one). Done, the hero leaves to respawn by the ability's time.
pub fn activate_sabotage(
    galaxy: &mut Galaxy,
    database: &Database,
    (actor, owner, planet): (&GalacticUnit, Option<&str>, usize),
    ability: &Node,
    side: PanelSide,
) -> Sabotaged {
    if !can_sabotage_with(database, owner, &galaxy.planets[planet], ability) {
        return Sabotaged::Refused;
    }
    let options = sabotage_options(ability, &galaxy.planets[planet], owner);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "a pick among few"
    )]
    let code = options[(galaxy.random.draw() * options.len() as f64).floor() as usize];
    let hero = database.types.at(actor.carries.unwrap_or(actor.kind));
    let generic = |object: &xml::Object<'_>| object.bool("Is_Generic_Hero") == Some(true);
    let members = hero.as_ref().map_or_else(Vec::new, |hero| {
        hero.list("Company_Units").into_iter().filter_map(|name| database.object_type(name)).collect()
    });
    let watched =
        database.types.at(galaxy.planets[planet].kind).is_some_and(|kind| kind.bool("Planet_Vigilance") == Some(true));
    if watched && (hero.as_ref().is_some_and(generic) || members.iter().any(generic)) {
        schedule_hero_respawn(galaxy, database, (actor, planet), (owner, None), (0.0, true));
        return Sabotaged::Vigilance;
    }
    let outcome = match code {
        0 => {
            reduce_ground(galaxy, database, planet);
            Sabotaged::Done { code, done: true }
        }
        1 => Sabotaged::Done { code, done: reduce_station(galaxy, database, planet) },
        2 => Sabotaged::Done { code, done: cancel_production(galaxy, planet) },
        3 => structure_outcome(galaxy, database, (owner, planet), ability, side),
        _ => {
            halt_income(galaxy, planet, ability);
            Sabotaged::Done { code, done: true }
        }
    };
    if let Sabotaged::Done { done: true, .. } = outcome {
        let mut random = galaxy.random.clone();
        let time = ability_respawn_time(Some(ability), &mut || random.draw());
        galaxy.random = random;
        schedule_hero_respawn(galaxy, database, (actor, planet), (owner, None), (time, true));
    }
    outcome
}

/// A story's sabotage of a ground structure by name, free (`sabotageReward`). Whether one went.
pub fn sabotage_reward(galaxy: &mut Galaxy, database: &Database, planet: usize, type_name: &str) -> bool {
    let found = galaxy.planets[planet].ground_structures.iter().position(|unit| {
        !unit.dead && database.types.at(unit.kind).is_some_and(|kind| same(Some(kind.name()), Some(type_name)))
    });
    found.is_some_and(|unit| {
        sabotage_structure(galaxy, database, (None, planet), (UnitPlace::GroundStructure { planet, unit }, 0.0, true))
    })
}
