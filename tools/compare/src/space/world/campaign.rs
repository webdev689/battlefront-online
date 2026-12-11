//! What the space world's comparison takes and compares of a campaign's battle (`reference/space/world-campaign.mjs`):
//! the battle the galaxy hands the world, set out as its page sets it out once the world is set up; and after the
//! steps, the book with what was built since, the flagships and their riders, the retreat's way and place, whether
//! hyperspace is held, each team's being beaten and the battle's result for the case's winner.

use serde_json::{Value, json};
use space::{CampaignBattle, CampaignBook, CampaignSide, Linked, MapPlace, Orbital, Roster, World};
use xml::Database;

use super::check::{Check, optional, type_name};
use super::{given, integer, text};
use crate::cases::{flag, list, number};

/// A battle set out: as the galaxy handed it, its book, the winner named, and how many events came before the steps.
pub struct Opened {
    battle: CampaignBattle,
    book: CampaignBook,
    winner: i32,
    from: usize,
}

/// A ship the galaxy sends, where the database has its type (the page drops the rest), with the company it names
/// where the database has that.
fn roster(database: &Database, value: &Value) -> Option<Roster> {
    let kind = database.object_type(text(&value["type"]))?.place();
    let company = given(&value["company"]).and_then(|name| database.object_type(text(name))).map(|kind| kind.place());
    Some(Roster {
        gid: text(&value["gid"]).to_owned(),
        kind,
        company,
        unit_name: given(&value["unitName"]).map(|name| text(name).to_owned()),
        pathfinder: flag(&value["pathfinder"]),
    })
}

/// An orbital structure, by its type's name alone or with the galaxy's name for it and its own.
fn orbital(value: &Value) -> Orbital {
    match value {
        Value::String(kind) => Orbital { kind: kind.clone(), gid: None, unit_name: None },
        _ => Orbital {
            kind: text(&value["type"]).to_owned(),
            gid: given(&value["gid"]).map(|gid| text(gid).to_owned()),
            unit_name: given(&value["unitName"]).map(|name| text(name).to_owned()),
        },
    }
}

fn side(database: &Database, value: &Value) -> CampaignSide {
    CampaignSide {
        team: integer(&value["team"]),
        units: list(&value["units"]).iter().filter_map(|unit| roster(database, unit)).collect(),
        station: given(&value["station"]).map(|name| text(name).to_owned()),
        orbital: given(&value["orbital"]).map(list).unwrap_or_default().iter().map(orbital).collect(),
    }
}

/// A number the map may leave out: not a number where it does.
fn place_number(values: &Value, at: usize) -> f64 {
    given(&values[at]).map_or(f64::NAN, number)
}

/// Sets the case's battle out where it has one.
pub fn open(database: &Database, world: &mut World, setup: &Value) -> Option<Opened> {
    let value = given(&setup["campaignBattle"])?;
    let upgrades = given(&value["upgrades"]).and_then(Value::as_object).map(|factions| {
        let names = |carried: &Value| {
            let space = given(&carried["space"]).map(list).unwrap_or_default();
            space.iter().map(|name| text(name).to_owned()).collect()
        };
        factions.iter().map(|(faction, carried)| (faction.clone(), names(carried))).collect()
    });
    let battle = CampaignBattle {
        planet: given(&value["planet"]).map(crate::cases::whole),
        attacker: side(database, &value["attacker"]),
        defender: side(database, &value["defender"]),
        linked: given(&value["linked"]).map(|linked| Linked {
            hero: text(&linked["hero"]).to_owned(),
            pathfinder: flag(&linked["pathfinder"]),
            cinematic: number(&linked["cinematic"]),
        }),
        upgrades: upgrades.unwrap_or_default(),
        planet_owner: given(&value["planetOwner"]).map(|owner| text(owner).to_owned()),
        planet_weapons: list(&value["planetWeapons"]).iter().map(|name| text(name).to_owned()).collect(),
    };
    let map: Vec<MapPlace> = list(&value["map"])
        .iter()
        .map(|place| MapPlace {
            kind: text(&place["type"]).to_owned(),
            position: [0, 1, 2].map(|at| place_number(&place["pos"], at)),
            rotation: [0, 1, 2].map(|at| place_number(&place["rot"], at)),
        })
        .collect();
    let book = world.open_campaign_battle(database, &battle, &map);
    Some(Opened { battle, book, winner: integer(&value["winner"]), from: world.events.len() })
}

/// Numbers the reference may leave none: "null" where either has none, else each compared.
fn numbers(check: &mut Check<'_>, what: &str, port: Option<&[f64]>, reference: &Value) {
    match port.filter(|_| !reference.is_null()) {
        Some(port) => check.numbers(what, port, reference),
        None => check.text(what, if port.is_some() { "some" } else { "null" }, reference),
    }
}

/// Compares the battle after the steps, with what was built since it was set out noted in its book.
pub fn check(check: &mut Check<'_>, database: &Database, world: &World, opened: Option<Opened>, answer: &Value) {
    let Some(Opened { battle, mut book, winner, from }) = opened else {
        check.text("campaign", "null", answer);
        return;
    };
    if answer.is_null() {
        check.text("campaign", "a battle", answer);
        return;
    }
    for event in &world.events[from..] {
        book.note_built(world, event);
    }
    let name = |kind: usize| type_name(database, kind);
    let entity: Vec<Value> = book.entity.iter().map(|(gid, id)| json!([gid, id])).collect();
    check.text("campaign entity", &Value::from(entity).to_string(), &answer["entity"]);
    let waiting = book
        .waiting
        .iter()
        .map(|waiting| json!([waiting.gid, name(waiting.kind), waiting.company.map(name), waiting.team]));
    check.text("campaign waiting", &Value::from(waiting.collect::<Vec<_>>()).to_string(), &answer["waiting"]);
    check.texts("campaign absent", &book.absent, &answer["absent"]);
    check.text("campaign station", &json!(book.station).to_string(), &answer["station"]);
    let orbital: Vec<Value> = book.orbital.iter().map(|(gid, made)| json!([gid, made])).collect();
    check.text("campaign orbital", &Value::from(orbital).to_string(), &answer["orbital"]);
    let called = book
        .called
        .iter()
        .map(|(team, made)| json!([team, made.iter().map(|&(id, kind)| json!([id, name(kind)])).collect::<Vec<_>>()]));
    check.text("campaign called", &Value::from(called.collect::<Vec<_>>()).to_string(), &answer["called"]);
    let standing = world.units.iter().map(|unit| unit.id).chain(world.squads.iter().map(|squad| squad.id));
    let flagships: Vec<u32> = standing.filter(|id| world.flagships.contains(id)).collect();
    check.text("campaign flagships", &json!(flagships).to_string(), &answer["flagships"]);
    let riders = world
        .flagship_riders
        .iter()
        .map(|(id, kinds)| json!([id, kinds.iter().map(|&kind| name(kind)).collect::<Vec<_>>()]));
    check.text("campaign riders", &Value::from(riders.collect::<Vec<_>>()).to_string(), &answer["riders"]);
    numbers(check, "campaign retreat", world.retreat_direction.as_ref().map(|way| &way[..]), &answer["retreat"]);
    numbers(check, "campaign marker", world.retreat_marker.as_ref().map(|at| &at[..]), &answer["marker"]);
    check.text("campaign hold", &world.hold_hyperspace.to_string(), &answer["hold"]);
    let beaten: Vec<bool> = world.teams.iter().map(|team| world.side_beaten(database, team.id)).collect();
    check.flags("campaign beaten", &beaten, &answer["beaten"]);
    let result = world.battle_result(database, &book, &battle, winner);
    let reference = &answer["result"];
    check.text("result planet", &json!(result.planet).to_string(), &reference["planet"]);
    check.texts("result alive", &result.alive, &reference["alive"]);
    check.text("result station", &result.station.to_string(), &reference["station"]);
    match result.station_level.filter(|_| !reference["stationLevel"].is_null()) {
        Some(level) => check.number("result station level", level, &reference["stationLevel"]),
        None => check.text("result station level", &optional(result.station_level), &reference["stationLevel"]),
    }
    check.text("result station fought", &optional(result.station_fought.as_ref()), &reference["stationFought"]);
    check.texts("result orbital fought", &result.orbital_fought, &reference["orbitalFought"]);
    let won = if result.attacker_won { "attacker" } else { "defender" };
    check.text("result winner", won, &reference["winner"]);
    let linked = &reference["linkedStation"];
    match &result.linked_station {
        None => check.text("result linked station", "none", linked),
        Some(None) => check.text("result linked station", "null", linked),
        Some(Some((kind, level))) => {
            check.text("result linked station", kind, &linked[0]);
            check.number("result linked station level", *level, &linked[1]);
        }
    }
}
