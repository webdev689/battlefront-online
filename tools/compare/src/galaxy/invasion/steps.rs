//! One step of an invasion case, as the reference's script takes it.

use super::{
    Answer, Embark, Galaxy, Invaded, InvasionResult, MoveHooks, ai_pathfinder, apply_invasion_result, can_land,
    carried_company, company_space_form, company_transport, embark_ground, galactic_bounty, invasion_forces,
    is_raid_force, land_friendly, mark_pathfinder, orbit, orbital_fleet, owner_changed, pathfinder_auto, places,
    raid_capable, raise_ground, reachable_fleet_planets, space_battle_type, start_corruption, start_removal,
    tactical_transport_type, transfer_fleet_units, type_name,
};
use crate::cases::{flag, list, number, whole};
use crate::galaxy::{encoded, name, optional, owned, text};
use serde_json::{Value, json};
use xml::{CampaignData, Database};

fn result(step: &Value) -> InvasionResult {
    let held = &step["result"];
    let sides = &held["sides"];
    let structures = &held["tacticalStructures"];
    InvasionResult {
        planet: whole(&held["planet"]),
        sides: (!sides.is_null()).then(|| (text(&sides[0]).to_owned(), owned(&sides[1]))),
        attacker_won: name(&held["winner"]) == Some("attacker"),
        participants: (!held["participants"].is_null())
            .then(|| list(&held["participants"]).iter().map(|id| text(id).to_owned()).collect()),
        alive: list(&held["alive"]).iter().map(|id| text(id).to_owned()).collect(),
        tactical_structures: (!structures.is_null()).then(|| {
            list(structures)
                .iter()
                .map(|each| {
                    let position = list(&each["position"]).iter().map(number).collect();
                    (text(&each["type"]).to_owned(), owned(&each["owner"]), position)
                })
                .collect()
        }),
    }
}

fn index(value: Option<usize>) -> Value {
    value.map_or(Value::Null, |value| json!(value))
}

pub(super) fn step(galaxy: &mut Galaxy, data: (&Database, &CampaignData), step: &Value) -> Answer {
    let database = data.0;
    let at = |key: &str| whole(&step[key]);
    let owner = owned(&step["owner"]);
    let owner = owner.as_deref();
    let mut events = Vec::new();
    let answer = match text(&step["op"]) {
        "types" => {
            let units: Vec<_> = galaxy
                .fleets
                .iter()
                .flat_map(|fleet| fleet.units.iter())
                .chain(galaxy.planets.iter().flat_map(|planet| planet.garrison.iter()))
                .collect();
            let unit = units[at("at")];
            let company = carried_company(database, unit);
            json!([
                type_name(database, company),
                type_name(database, company_transport(database, company)),
                type_name(database, Some(tactical_transport_type(database, unit))),
                type_name(database, company_space_form(database, company)),
                type_name(database, Some(space_battle_type(database, unit)))
            ])
        }
        "embark" => {
            let records = places(&step["records"]);
            let fleet = (!step["fleet"].is_null()).then(|| at("fleet"));
            let embark = Embark {
                records: records.as_deref(),
                fleet,
                slot: optional(&step["slot"]),
                fresh: flag(&step["fresh"]),
            };
            let out = embark_ground(galaxy, database, (at("p"), owner), &embark);
            if let Some((_, Some(entry))) = &out {
                events.push(orbit(database, entry));
            }
            index(out.map(|(fleet, _)| fleet))
        }
        "raise" => {
            let out = raise_ground(galaxy, database, at("p"), owner);
            if let Some((_, entry)) = &out {
                events.push(orbit(database, entry));
            }
            index(out.map(|(fleet, _)| fleet))
        }
        "canLand" => json!(can_land(galaxy, database, at("f"), at("p"), flag(&step["raid"]))),
        "land" => {
            let records = places(&step["records"]);
            let planet = at("p");
            let out = land_friendly(galaxy, database, (at("f"), planet), records.as_deref(), flag(&step["raid"]));
            for place in out.iter().flatten() {
                events.push(json!(["landed", planet, place]));
            }
            json!(out.is_some())
        }
        "forces" => {
            let forces: Vec<Value> = invasion_forces(galaxy, database, at("p"), owner)
                .into_iter()
                .map(|force| {
                    let mut out = json!({ "gid": force.gid, "type": force.kind });
                    if force.pathfinder {
                        out["pathfinder"] = json!(true);
                    }
                    if let Some(name) = force.unit_name {
                        out["unitName"] = json!(name);
                    }
                    out
                })
                .collect();
            json!(forces)
        }
        "apply" => {
            let held = result(step);
            let planet = held.planet;
            let entry = |_: usize, to: usize| to.is_multiple_of(2);
            let hooks = MoveHooks { story_entry: &entry, ai: None };
            for done in apply_invasion_result(galaxy, data, &held, &hooks) {
                match done {
                    Invaded::Orbit(entry) => events.push(orbit(database, &entry)),
                    Invaded::Landed(place) => events.push(json!(["landed", planet, place])),
                    Invaded::Captured(_) | Invaded::Evacuated(_) => {}
                }
            }
            Value::Null
        }
        "raid" => {
            json!([is_raid_force(database, &galaxy.fleets[at("f")]), raid_capable(galaxy, database, at("f"), at("p"))])
        }
        "bounty" => {
            let unit = galaxy.fleets[at("f")].units[at("unit")].clone();
            let planet = (!step["at"].is_null()).then(|| at("at"));
            let killer = owned(&step["killer"]);
            let paid = galactic_bounty(
                galaxy,
                database,
                (&unit, planet),
                (owner, killer.as_deref()),
                (flag(&step["bountyOn"]), flag(&step["net"])),
            );
            encoded(paid)
        }
        "owner" => {
            let (old, next) = (owned(&step["old"]), owned(&step["next"]));
            let time = galaxy.time;
            owner_changed(database, &mut galaxy.planets[at("p")], (old.as_deref(), next.as_deref()), time);
            Value::Null
        }
        "start" => {
            let (time, seconds) = (galaxy.time, number(&step["seconds"]));
            let planet = &mut galaxy.planets[at("p")];
            let kind = number(&step["kind"]) as i32;
            json!(if flag(&step["removal"]) {
                start_removal(planet, time, seconds)
            } else {
                start_corruption(planet, kind, time, seconds)
            })
        }
        "pathfinder" => {
            let fleet = at("f");
            let chosen = ai_pathfinder(galaxy, database, owner, &galaxy.fleets[fleet].units);
            mark_pathfinder(&mut galaxy.fleets[fleet], (!step["mark"].is_null()).then(|| at("mark")));
            json!([index(chosen), pathfinder_auto(database)])
        }
        "reach" => json!(reachable_fleet_planets(galaxy, at("p"))),
        "orbital" => {
            let slot = optional(&step["slot"]).map_or(0, |slot| slot as u32);
            index(orbital_fleet(galaxy, at("p"), owner, slot))
        }
        _ => {
            let records = places(&step["records"]);
            let target = (!step["target"].is_null()).then(|| at("target"));
            let out = transfer_fleet_units(galaxy, (at("f"), owner), number(&step["slot"]), records.as_deref(), target);
            index(out)
        }
    };
    Answer { answer, events }
}
