//! The galaxy's battles fought out (`reference/galaxy/fight.mjs`): rosters, space and land battles, overruns, battles
//! waiting auto-resolved and space battles tested for the AI, with what each tells and the galaxy after.

use galaxy::{
    BattleRequest, Battles, Combatant, ContrastList, FightContext, Fleet, Fought, GalacticUnit, Galaxy, Invaded, Leg,
    Link, MoveHooks, Planet, Player, SpaceTest, TacticalStructure, UnitPlace, roster,
};
use game::Random;
use serde_json::{Value, json};
use xml::{CampaignData, Database};

use super::{database, encoded, name, owned, same, text};
use crate::cases::{Tally, list, number, whole};

pub(super) fn given(value: &Value) -> bool {
    value.as_bool().unwrap_or(false)
}

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

pub(super) fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let planets = list(&held["planets"]).iter().map(|planet| {
        let index = whole(&planet["index"]);
        let owner = owned(&planet["owner"]);
        let own = |value: &Value| if value.as_str() == Some("own") { owner.clone() } else { owned(value) };
        let station = name(&planet["station"]).map(|station| kind(database, station));
        let level = station.and_then(|station| database.types.at(station)).and_then(|object| object.num("Base_Level"));
        Planet {
            index,
            kind: kind(database, text(&planet["type"])),
            pos: [index as f64 * 20.0, 0.0, 0.0],
            owner: owner.clone(),
            station,
            station_owner: owned(&planet["stationOwner"]),
            space_level: level.unwrap_or(0.0),
            orbital_structures: list(&planet["orbital"])
                .iter()
                .map(|owner| GalacticUnit {
                    kind: kind(database, "Guard"),
                    owner: owned(owner),
                    ..GalacticUnit::default()
                })
                .collect(),
            current_corruption: planet["corruption"].as_f64().map(|level| level as i32),
            garrison: list(&planet["garrison"])
                .iter()
                .map(|unit| GalacticUnit {
                    kind: kind(database, text(&unit["type"])),
                    owner: own(&unit["owner"]),
                    dead: given(&unit["dead"]),
                    ..GalacticUnit::default()
                })
                .collect(),
            ground_structures: list(&planet["ground"])
                .iter()
                .map(|unit| GalacticUnit {
                    kind: kind(database, "Turret"),
                    owner: own(&unit["owner"]),
                    ..GalacticUnit::default()
                })
                .collect(),
            tactical_structures: list(&planet["tactical"])
                .iter()
                .map(|owner| TacticalStructure {
                    kind: kind(database, "Turret"),
                    owner: owned(owner),
                    position: vec![0.0, 0.0],
                })
                .collect(),
            ..Planet::default()
        }
    });
    let link = |to: usize| Link { to, cost: 20.0, ..Link::default() };
    let fleets = list(&held["fleets"]).iter().map(|fleet| {
        let planet = whole(&fleet["planet"]);
        let leg = given(&fleet["leg"]).then(|| Leg {
            a: planet,
            b: (planet + 1) % 3,
            to: [1.0, 0.0, 0.0],
            dir: [1.0, 0.0, 0.0],
            speed: 1.0,
            t: Some(0.0),
            ..Leg::default()
        });
        let leaving = given(&fleet["leaving"]);
        Fleet {
            owner: owned(&fleet["owner"]),
            planet: if leg.is_some() { -1 } else { planet as i64 },
            path: if leaving { vec![(planet + 1) % 3] } else { Vec::new() },
            dest: if leaving { ((planet + 1) % 3) as i64 } else { -1 },
            leg,
            units: list(&fleet["units"])
                .iter()
                .map(|unit| GalacticUnit {
                    kind: kind(database, text(&unit["type"])),
                    carries: name(&unit["carries"]).map(|carried| kind(database, carried)),
                    owner: owned(&unit["owner"]),
                    raiding: given(&unit["raiding"]),
                    dead: given(&unit["dead"]),
                    ..GalacticUnit::default()
                })
                .collect(),
            ..Fleet::default()
        }
    });
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        tech: number(&player["tech"]),
        ..Player::default()
    });
    let humans = list(&held["humans"]).iter().map(|faction| text(faction).to_uppercase()).collect();
    Galaxy {
        planets: planets.collect(),
        links: vec![vec![link(1)], vec![link(0), link(2)], vec![link(1)]],
        fleets: fleets.collect(),
        players: players.collect(),
        time: 7.0,
        humans: Some(humans),
        random: Random::seeded(whole(&held["seed"]) as u32),
        ..Galaxy::default()
    }
}

pub(super) fn type_name(database: &Database, kind: Option<usize>) -> Value {
    kind.and_then(|kind| database.types.at(kind)).map_or(Value::Null, |object| json!(object.name()))
}

fn unit(database: &Database, unit: &GalacticUnit) -> Value {
    json!([
        type_name(database, Some(unit.kind)),
        type_name(database, unit.carries),
        unit.owner,
        unit.dead,
        unit.raiding
    ])
}

pub(super) fn dump(database: &Database, galaxy: &Galaxy, battles: &Battles) -> Value {
    let units = |units: &[GalacticUnit]| units.iter().map(|each| unit(database, each)).collect::<Vec<_>>();
    let planets: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|planet| {
            json!([
                planet.owner,
                type_name(database, planet.station),
                planet.station_owner,
                encoded(planet.space_level),
                units(&planet.orbital_structures),
                units(&planet.garrison),
                units(&planet.ground_structures),
                planet.last_space_conflict,
                planet.last_ground_conflict
            ])
        })
        .collect();
    let fleets: Vec<Value> = galaxy
        .fleets
        .iter()
        .map(|fleet| {
            let leg = fleet.leg.as_ref().map(|leg| json!([leg.a, leg.b]));
            json!([fleet.planet, fleet.owner, leg, fleet.dest, fleet.path, units(&fleet.units)])
        })
        .collect();
    let players: Vec<Value> = galaxy
        .players
        .iter()
        .map(|player| {
            json!([
                encoded(player.credits),
                player.last_space_defense,
                player.last_ground_defense,
                player.last_space_attack,
                player.last_ground_attack
            ])
        })
        .collect();
    let history: Vec<Value> = battles
        .history
        .iter()
        .map(|row| {
            json!([
                row.planet,
                row.attacker,
                row.defender,
                if row.space { "space" } else { "land" },
                if row.attacker_won { "attacker" } else { "defender" },
                row.before,
                row.after
            ])
        })
        .collect();
    let dirty: Vec<usize> = battles.dirty.iter().copied().collect();
    json!({ "planets": planets, "fleets": fleets, "players": players, "history": history, "dirty": dirty, "random": galaxy.random.state() })
}

fn combatant(database: &Database, unit: &Combatant) -> Value {
    let parts: Vec<Value> = unit.parts.iter().map(|&part| type_name(database, Some(part))).collect();
    json!([
        type_name(database, Some(unit.kind)),
        type_name(database, Some(unit.original)),
        unit.owner,
        unit.station,
        unit.transport,
        unit.ground_base,
        parts,
        encoded(unit.power)
    ])
}

/// The places the case names units by: `f:fleet:unit`, `g:planet:unit` or `s:planet:unit`.
fn places(ids: &Value) -> Vec<UnitPlace> {
    ids.as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(|id| {
            let parts: Vec<&str> = text(id).split(':').collect();
            let (first, second) = (parts[1].parse().ok()?, parts[2].parse().ok()?);
            Some(match parts[0] {
                "f" => UnitPlace::Fleet { fleet: first, unit: second },
                "g" => UnitPlace::Garrison { planet: first, unit: second },
                _ => UnitPlace::GroundStructure { planet: first, unit: second },
            })
        })
        .collect()
}

pub(super) fn calls(
    database: &Database,
    (planet, sides, story): (usize, [Option<&str>; 2], bool),
    events: &[Fought],
) -> Vec<Value> {
    let mut out = Vec::new();
    for event in events {
        match event {
            Fought::Conflict { begin } => {
                out.push(json!(["conflict", planet, sides[0], sides[1], true, begin]));
            }
            Fought::ResetTacticalStats if story => out.push(json!(["scoring", "Reset_Tactical_Stats"])),
            Fought::StationChanged { old, new, by } if story => {
                out.push(json!(["station", planet, type_name(database, *old), type_name(database, *new), by]));
            }
            Fought::CombatDeath { unit, owner, killer, died } if story => out.push(json!([
                "death",
                type_name(database, Some(unit.kind)),
                type_name(database, unit.carries),
                owner,
                killer,
                died
            ])),
            Fought::CaptureBaseCleanup if story => out.push(json!(["cleanup", planet, sides[0]])),
            Fought::Invaded(Invaded::Orbit(entry)) | Fought::Orbit(entry) => {
                let units: Vec<Value> = entry.units.iter().map(|unit| type_name(database, Some(unit.kind))).collect();
                let owner = (!entry.owner.is_empty()).then_some(entry.owner.as_str());
                out.push(json!(["orbit", entry.planet, owner, units]));
            }
            Fought::Invaded(Invaded::Landed(place)) => out.push(json!(["landed", planet, place])),
            Fought::PlanetCaptured { old } if story => out.push(json!(["captured", planet, old])),
            Fought::Finished { winner } if story => out.push(json!(["finished", planet, winner, true])),
            Fought::SuperweaponDestroyed { winner } => out.push(json!(["victory", 3, winner, 5])),
            Fought::Changed => {
                out.push(json!(["invalidate"]));
                out.push(json!(["changed"]));
            }
            _ => {}
        }
    }
    out
}

/// Marks the calls a land battle makes as of land, where the reference names the battle's kind.
pub(super) fn on_land(mut calls: Vec<Value>) -> Vec<Value> {
    for call in &mut calls {
        match call[0].as_str() {
            Some("conflict") => call[4] = json!(false),
            Some("finished") => call[3] = json!(false),
            _ => {}
        }
    }
    calls
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let campaign = CampaignData::load(&|_| None);
        let held = &case["galaxy"];
        let mut galaxy = galaxy(&database, held);
        let contrast: Vec<(String, ContrastList)> = list(&case["contrast"])
            .iter()
            .map(|entry| {
                let kinds = list(&entry[1]).iter().map(|pair| (text(&pair[0]).to_owned(), number(&pair[1]))).collect();
                (text(&entry[0]).to_owned(), ContrastList { types: Vec::new(), kinds })
            })
            .collect();
        let humans: Vec<String> = list(&held["humans"]).iter().map(|faction| text(faction).to_uppercase()).collect();
        let is_human = |faction: Option<&str>| humans.contains(&faction.unwrap_or_default().to_uppercase());
        let entry = |_: usize, _: usize| false;
        let hooks = MoveHooks { story_entry: &entry, ai: None };
        let story = given(&held["story"]);
        let context = FightContext {
            data: (&database, &campaign),
            contrast: &contrast,
            story,
            bounty: (!story || held["bountyOn"].as_bool() != Some(false), given(&held["net"])),
            hooks: &hooks,
            is_human: &is_human,
        };
        let mut battles = Battles::default();
        for step in list(&case["steps"]) {
            let op = text(&step["op"]);
            let planet = whole(&step["p"]);
            let (attacker, defender) = (owned(&step["attacker"]), owned(&step["defender"]));
            let sides = [attacker.as_deref(), defender.as_deref()];
            let records = places(&step["records"]);
            let request = |land: bool| BattleRequest {
                planet,
                attacker: attacker.clone(),
                defender: defender.clone(),
                land,
                ..BattleRequest::default()
            };
            let (answer, made) = match op {
                "roster" => {
                    let owner = owned(&step["owner"]);
                    let given_records = (!step["records"].is_null()).then_some(records.as_slice());
                    let rows =
                        roster(&galaxy, &database, (planet, owner.as_deref(), given(&step["space"])), given_records);
                    (json!(rows.iter().map(|row| combatant(&database, row)).collect::<Vec<_>>()), None)
                }
                "space" => {
                    let (row, events) = battles.space(&mut galaxy, &context, (planet, sides[0], sides[1]));
                    let winner = if row.attacker_won { "attacker" } else { "defender" };
                    (json!([winner, row.before, row.after]), Some(calls(&database, (planet, sides, story), &events)))
                }
                "invade" => {
                    let fought = battles.invade(
                        &mut galaxy,
                        &context,
                        (planet, sides[0], sides[1]),
                        (&records, given(&step["human"])),
                    );
                    match fought {
                        Some((row, events)) => {
                            let winner = if row.attacker_won { "attacker" } else { "defender" };
                            (
                                json!([winner, row.before, row.after]),
                                Some(on_land(calls(&database, (planet, sides, story), &events))),
                            )
                        }
                        None => (Value::Null, Some(Vec::new())),
                    }
                }
                "overrun" => {
                    let land = !given(&step["space"]);
                    (json!(Battles::overrun(&galaxy, &context, &request(land), Some(&records))), None)
                }
                "resolveFor" => {
                    let land = !given(&step["space"]);
                    let fought = battles.resolve_for(&mut galaxy, &context, &request(land), &records);
                    let (answer, events) = match fought {
                        Some((resolved, events)) => {
                            let winner = if resolved.row.attacker_won { "attacker" } else { "defender" };
                            (json!([winner, resolved.result.winner]), events)
                        }
                        None => (Value::Null, Vec::new()),
                    };
                    let made = calls(&database, (planet, sides, story), &events);
                    (answer, Some(if land { on_land(made) } else { made }))
                }
                _ => {
                    let owner = owned(&step["owner"]);
                    let mut begun = Vec::new();
                    let mut engage = |_: &mut Galaxy, from: Option<&str>, to: &str| {
                        begun.push(json!(["begin", planet, from, to, "space"]));
                        true
                    };
                    let test = battles.test_space(&mut galaxy, &context, (planet, owner.as_deref()), &mut engage);
                    let (answer, made) = match test {
                        None => (Value::Null, Vec::new()),
                        Some(SpaceTest::Engaged) => (json!("idle"), begun),
                        Some(SpaceTest::Fought(row, events)) => {
                            let enemy = row.defender.clone();
                            (
                                json!("true"),
                                calls(&database, (planet, [owner.as_deref(), enemy.as_deref()], story), &events),
                            )
                        }
                    };
                    (answer, Some(made))
                }
            };
            same(tally, index, op, &answer, &step["answer"]);
            if let Some(made) = made {
                same(tally, index, &format!("{op} calls"), &json!(made), &step["calls"]);
                same(tally, index, &format!("{op} after"), &dump(&database, &galaxy, &battles), &step["after"]);
            }
        }
    }
}
