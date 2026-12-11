//! The galaxy's battles found (`reference/galaxy/battles.mjs`): fleets arriving, the battles stepped, battles engaged,
//! records found, retreats and saved states, on a random galaxy.

use galaxy::{
    BattleRequest, BattleTurn, Battles, Engagement, Fleet, GalacticUnit, Galaxy, Leg, Link, Planet, TurnState,
    UnitPlace, battle_hostile, land_records,
};
use serde_json::{Value, json};
use xml::{CampaignData, Database};

use super::{database, name, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let kind = |name: &str| database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place();
    let planets: Vec<Planet> = list(&held["planets"])
        .iter()
        .map(|planet| {
            let index = whole(&planet["index"]);
            #[expect(clippy::cast_precision_loss, reason = "a planet's place")]
            let pos = [index as f64 * 20.0, (index % 2) as f64 * 7.0, 0.0];
            Planet {
                index,
                kind: kind("Moon"),
                pos,
                owner: owned(&planet["owner"]),
                station: flag(&planet["station"]).then(|| kind("Station")),
                station_owner: owned(&planet["stationOwner"]),
                space_level: number(&planet["spaceLevel"]),
                garrison: list(&planet["garrison"])
                    .iter()
                    .map(|owner| GalacticUnit {
                        kind: kind("Troopers"),
                        owner: owned(owner),
                        ..GalacticUnit::default()
                    })
                    .collect(),
                ..Planet::default()
            }
        })
        .collect();
    let count = planets.len();
    let fleets = list(&held["fleets"]).iter().map(|fleet| {
        let at = whole(&fleet["planet"]);
        let leg = flag(&fleet["leg"]).then(|| Leg {
            a: at,
            b: (at + 1) % count,
            to: [1.0, 0.0, 0.0],
            dir: [1.0, 0.0, 0.0],
            speed: 1.0,
            t: Some(0.0),
            ..Leg::default()
        });
        let units = list(&fleet["units"]).iter().map(|unit| GalacticUnit {
            kind: kind(text(&unit["type"])),
            carries: name(&unit["carries"]).map(kind),
            raiding: flag(&unit["raiding"]),
            dead: flag(&unit["dead"]),
            ..GalacticUnit::default()
        });
        Fleet {
            owner: owned(&fleet["owner"]),
            planet: if leg.is_some() { -1 } else { i64::try_from(at).expect("a planet") },
            leg,
            dest: -1,
            units: units.collect(),
            ..Fleet::default()
        }
    });
    let links = list(&held["links"]).iter().map(|links| {
        list(links)
            .iter()
            .map(|link| Link { to: whole(&link["to"]), route: None, cost: number(&link["cost"]) })
            .collect()
    });
    Galaxy { planets, links: links.collect(), fleets: fleets.collect(), ..Galaxy::default() }
}

fn gids(places: Option<&Vec<UnitPlace>>) -> Value {
    places.map_or(Value::Null, |places| {
        json!(
            places
                .iter()
                .map(|place| match place {
                    UnitPlace::Fleet { fleet, unit } => json!(format!("{fleet}:{unit}")),
                    _ => Value::Null,
                })
                .collect::<Vec<_>>()
        )
    })
}

fn places(value: &Value) -> Vec<UnitPlace> {
    list(value)
        .iter()
        .map(|gid| {
            let (fleet, unit) = text(gid).split_once(':').expect("a gid");
            UnitPlace::Fleet { fleet: fleet.parse().expect("a fleet"), unit: unit.parse().expect("a unit") }
        })
        .collect()
}

/// The stand-in game: its humans, the answers its battles waiting for a player give, and the calls it heard.
struct Turn<'a> {
    battles: Battles,
    data: (&'a Database, &'a CampaignData),
    humans: Vec<String>,
    answers: Vec<bool>,
    calls: Vec<Value>,
}

impl BattleTurn for Turn<'_> {
    fn battles(&mut self) -> &mut Battles {
        &mut self.battles
    }

    fn is_human(&self, faction: Option<&str>) -> bool {
        self.humans.contains(&faction.unwrap_or_default().to_uppercase())
    }

    fn begin(&mut self, galaxy: &mut Galaxy, engagement: Engagement) -> bool {
        let held = |held: Option<&Vec<galaxy::Held>>| held.map(|held| galaxy.held_places(held));
        let answer = self.answers[self.calls.len().min(self.answers.len() - 1)];
        self.calls.push(json!([
            "begin",
            engagement.planet,
            engagement.attacker,
            engagement.defender,
            if engagement.land { "land" } else { "space" },
            engagement.raid,
            gids(held(engagement.leads.as_ref()).as_ref()),
            gids(held(engagement.records.as_ref()).as_ref()),
            engagement.invasion_ids,
            answer
        ]));
        answer
    }

    fn space(&mut self, galaxy: &mut Galaxy, planet: usize, attacker: Option<&str>, defender: Option<&str>) {
        self.calls.push(json!(["space", planet, attacker, defender]));
        Battles::retreat(galaxy, self.data, planet, defender);
    }
}

fn dump(galaxy: &Galaxy, battles: &Battles) -> Value {
    let resume = battles.resume.as_ref().map(|request| {
        json!([
            request.planet,
            request.attacker,
            request.defender,
            if request.land { "land" } else { "space" },
            request.raid,
            request.ids
        ])
    });
    let fleets: Vec<Value> = galaxy
        .fleets
        .iter()
        .map(|fleet| {
            let leg = fleet.leg.as_ref().map(|leg| json!([leg.a, leg.b]));
            let raiding: Vec<bool> = fleet.units.iter().map(|unit| unit.raiding).collect();
            json!([fleet.planet, leg, fleet.dest, fleet.path, raiding])
        })
        .collect();
    let attackers: Vec<Value> = battles.attackers.iter().map(|(at, owners)| json!([at, owners])).collect();
    json!({ "dirty": battles.dirty.iter().collect::<Vec<_>>(), "attackers": attackers, "resume": resume, "fleets": fleets })
}

mod steps;

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let campaign = CampaignData::default();
        let held = &case["galaxy"];
        let mut galaxy = galaxy(&database, held);
        let mut battles = Battles::new(&galaxy);
        let humans: Vec<String> = list(&held["humans"]).iter().map(|faction| text(faction).to_uppercase()).collect();
        for each in list(&case["steps"]) {
            let mut turn = Turn {
                battles: Battles::default(),
                data: (&database, &campaign),
                humans: humans.clone(),
                answers: vec![false],
                calls: Vec::new(),
            };
            let answer = steps::step(&mut galaxy, &mut battles, &mut turn, each);
            let op = text(&each["op"]);
            same(tally, index, op, &answer, &each["answer"]);
            if !each["after"].is_null() {
                same(tally, index, &format!("{op} calls"), &json!(turn.calls), &each["calls"]);
                same(tally, index, &format!("{op} after"), &dump(&galaxy, &battles), &each["after"]);
            }
        }
    }
}

fn request(held: &Value) -> Option<BattleRequest> {
    (!held.is_null()).then(|| BattleRequest {
        planet: whole(&held["p"]),
        attacker: owned(&held["attacker"]),
        defender: owned(&held["defender"]),
        land: text(&held["mode"]) == "land",
        raid: held["raid"].as_bool().unwrap_or(false),
        ids: held["ids"].as_array().map_or_else(Vec::new, |ids| ids.iter().map(|id| text(id).to_owned()).collect()),
    })
}

fn state(step: &Value) -> TurnState {
    let given = |key: &str| step[key].as_bool().unwrap_or(false);
    TurnState { paused: given("paused"), battle: given("battle"), busy: given("busy"), pending: given("pending") }
}

fn hostile(galaxy: &Galaxy, database: &Database, step: &Value) -> Value {
    let (a, b) = (owned(&step["a"]), owned(&step["b"]));
    json!(battle_hostile(galaxy, database, a.as_deref(), b.as_deref()))
}

fn records(galaxy: &Galaxy, step: &Value) -> Value {
    let ids: Vec<String> = list(&step["ids"]).iter().map(|id| text(id).to_owned()).collect();
    gids(Some(&land_records(galaxy, &ids)))
}
