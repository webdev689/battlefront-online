//! Invasion (`reference/galaxy/invasion.mjs`): types asked, companies embarked, raised, landed and sent to invade,
//! land battles applied, raids, bounties, owners changed, corruption started, pathfinders and fleets managed.

use galaxy::{
    CorruptionWork, Embark, Fleet, GalacticUnit, Galaxy, Invaded, InvasionResult, Leg, Link, MoveHooks, OrbitEntry,
    Planet, Player, TacticalStructure, ai_pathfinder, apply_invasion_result, can_land, carried_company,
    company_space_form, company_transport, embark_ground, galactic_bounty, invasion_forces, is_raid_force,
    land_friendly, mark_pathfinder, orbital_fleet, owner_changed, pathfinder_auto, raid_capable, raise_ground,
    reachable_fleet_planets, space_battle_type, start_corruption, start_removal, tactical_transport_type,
    transfer_fleet_units,
};
use serde_json::{Value, json};
use xml::{CampaignData, Database};

use super::{database, encoded, name, optional, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn kind_of(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

fn unit(database: &Database, held: &Value) -> GalacticUnit {
    GalacticUnit {
        kind: kind_of(database, text(&held["type"])),
        carries: name(&held["carries"]).map(|carried| kind_of(database, carried)),
        owner: owned(&held["owner"]),
        dead: flag(&held["dead"]),
        pathfinder: flag(&held["pathfinder"]),
        raiding: flag(&held["raiding"]),
        unit_name: (!held["unitName"].is_null()).then(|| owned(&held["unitName"])),
        ..GalacticUnit::default()
    }
}

fn planet(database: &Database, held: &Value) -> Planet {
    let units = |value: &Value| list(value).iter().map(|each| unit(database, each)).collect::<Vec<_>>();
    let work = name(&held["work"]);
    let siphon = owned(&held["siphon"]);
    let index = whole(&held["index"]);
    Planet {
        index,
        kind: kind_of(database, text(&held["type"])),
        #[expect(clippy::cast_precision_loss, reason = "a planet's place")]
        pos: [index as f64 * 20.0, 0.0, 0.0],
        owner: owned(&held["owner"]),
        station: flag(&held["station"]).then(|| kind_of(database, "Cruiser")),
        station_owner: owned(&held["stationOwner"]),
        space_level: number(&held["spaceLevel"]),
        background: flag(&held["background"]),
        destroyed: flag(&held["destroyed"]),
        invasion_enabled: (!held["invasionEnabled"].is_null()).then(|| flag(&held["invasionEnabled"])),
        current_corruption: optional(&held["corruption"]).map(|value| value as i32),
        corruption_work: work
            .map(|work| if work == "corrupt" { CorruptionWork::Corrupt } else { CorruptionWork::Remove }),
        corruption_pending: work.map(|work| if work == "corrupt" { 2 } else { -1 }),
        corruption_start: if work.is_some() { 1.0 } else { 0.0 },
        corruption_end: if work.is_some() { 11.0 } else { 0.0 },
        credit_siphon_pct: siphon.as_ref().map(|_| 0.3),
        credit_siphon_end: if siphon.is_some() { 50.0 } else { 0.0 },
        credit_siphon_amount: if siphon.is_some() { 4.0 } else { 0.0 },
        credit_siphon_type: siphon.as_ref().map(|_| "X".to_owned()),
        credit_siphon_owner: siphon,
        political_owner: owned(&held["politicalOwner"]),
        garrison: units(&held["garrison"]),
        ground_structures: units(&held["ground"]),
        orbital_structures: units(&held["orbital"]),
        tactical_structures: list(&held["tactical"])
            .iter()
            .map(|each| TacticalStructure {
                kind: kind_of(database, text(&each["type"])),
                owner: owned(&each["owner"]),
                position: list(&each["position"]).iter().map(number).collect(),
            })
            .collect(),
        ..Planet::default()
    }
}

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let planets: Vec<Planet> = list(&held["planets"]).iter().map(|each| planet(database, each)).collect();
    let count = planets.len();
    let fleets = list(&held["fleets"]).iter().map(|fleet| {
        let at = number(&fleet["planet"]) as i64;
        let leg = flag(&fleet["leg"]).then(|| {
            let a = usize::try_from(at).expect("a planet");
            Leg {
                a,
                b: (a + 1) % count,
                to: [1.0, 0.0, 0.0],
                dir: [1.0, 0.0, 0.0],
                speed: 1.0,
                t: Some(0.0),
                ..Leg::default()
            }
        });
        Fleet {
            owner: owned(&fleet["owner"]),
            planet: if leg.is_some() { -1 } else { at },
            leg,
            dest: -1,
            slot: optional(&fleet["slot"]).map(|slot| slot as u32),
            units: list(&fleet["units"]).iter().map(|each| unit(database, each)).collect(),
            ..Fleet::default()
        }
    });
    let links = list(&held["links"]).iter().map(|links| {
        list(links)
            .iter()
            .map(|link| Link { to: whole(&link["to"]), route: None, cost: number(&link["cost"]) })
            .collect()
    });
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        bounty: number(&player["bounty"]),
        ..Player::default()
    });
    Galaxy {
        planets,
        links: links.collect(),
        fleets: fleets.collect(),
        players: players.collect(),
        humans: (!held["humans"].is_null())
            .then(|| list(&held["humans"]).iter().map(|each| text(each).to_owned()).collect()),
        active: text(&held["active"]).to_owned(),
        ai_pathfinders: flag(&held["aiPathfinders"]),
        time: number(&held["time"]),
        ..Galaxy::default()
    }
}

fn type_name(database: &Database, kind: Option<usize>) -> Value {
    kind.and_then(|kind| database.types.at(kind)).map_or(Value::Null, |object| json!(object.name()))
}

fn unit_value(database: &Database, unit: &GalacticUnit) -> Value {
    json!([
        type_name(database, Some(unit.kind)),
        type_name(database, unit.carries),
        unit.owner,
        unit.dead,
        unit.pathfinder,
        unit.raiding
    ])
}

fn dump(database: &Database, galaxy: &Galaxy) -> Value {
    let units = |units: &[GalacticUnit]| units.iter().map(|each| unit_value(database, each)).collect::<Vec<_>>();
    let fleets: Vec<Value> = galaxy
        .fleets
        .iter()
        .map(|fleet| {
            let leg = fleet.leg.as_ref().map(|leg| json!([leg.a, leg.b]));
            json!([
                fleet.owner,
                fleet.planet,
                fleet.slot,
                leg,
                fleet.path,
                fleet.dest,
                fleet.human_order,
                units(&fleet.units)
            ])
        })
        .collect();
    let planets: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|at| {
            let tactical: Vec<Value> = at
                .tactical_structures
                .iter()
                .map(|each| {
                    json!([
                        type_name(database, Some(each.kind)),
                        each.owner,
                        each.position.iter().copied().map(encoded).collect::<Vec<_>>()
                    ])
                })
                .collect();
            let work =
                at.corruption_work.map(|work| if work == CorruptionWork::Corrupt { "corrupt" } else { "remove" });
            json!([
                at.owner,
                type_name(database, at.station),
                at.station_owner,
                encoded(at.space_level),
                units(&at.garrison),
                units(&at.ground_structures),
                units(&at.orbital_structures),
                tactical,
                at.current_corruption,
                work,
                at.corruption_pending,
                encoded(at.corruption_start),
                encoded(at.corruption_end),
                at.credit_siphon_owner,
                at.credit_siphon_pct.map_or(Value::Null, encoded),
                at.political_owner
            ])
        })
        .collect();
    let players: Vec<Value> =
        galaxy.players.iter().map(|player| json!([encoded(player.credits), encoded(player.bounty)])).collect();
    json!({ "fleets": fleets, "planets": planets, "players": players })
}

fn orbit(database: &Database, entry: &OrbitEntry) -> Value {
    let owner = (!entry.owner.is_empty()).then_some(entry.owner.as_str());
    let units: Vec<Value> = entry.units.iter().map(|each| type_name(database, Some(each.kind))).collect();
    json!(["orbit", entry.planet, owner, units])
}

fn places(value: &Value) -> Option<Vec<usize>> {
    (!value.is_null()).then(|| list(value).iter().map(whole).collect())
}

/// Each step's answer and events, and the galaxy after.
struct Answer {
    answer: Value,
    events: Vec<Value>,
}

mod steps;

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let campaign = CampaignData::load(&|_| None);
        let mut galaxy = galaxy(&database, &case["galaxy"]);
        for each in list(&case["steps"]) {
            let op = text(&each["op"]);
            let Answer { answer, events } = steps::step(&mut galaxy, (&database, &campaign), each);
            same(tally, index, op, &answer, &each["answer"]);
            if !each["after"].is_null() {
                same(tally, index, &format!("{op} events"), &json!(events), &each["events"]);
                same(tally, index, &format!("{op} after"), &dump(&database, &galaxy), &each["after"]);
            }
        }
    }
}
