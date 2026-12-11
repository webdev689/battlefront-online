//! A battle waiting for its players (`reference/galaxy/pending.mjs`): battles begun, votes counted, answered, held
//! and left, auto-resolving barred, and whether a battle's auto-resolve is forbidden, on a random galaxy.

use galaxy::{
    BattleRequest, Choice, Decision, Fleet, GalacticUnit, Galaxy, Leg, Pending, PendingContext, Planet, Player, Seat,
    Vote, forbidden, is_human_faction, story_locked,
};
use serde_json::{Value, json};
use xml::{CampaignData, Database};

use super::{database, name, optional, owned, same, text};
use crate::cases::{Tally, flag, list, whole};

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let unit = |held: &Value, type_name: &str| GalacticUnit {
        kind: kind(database, type_name),
        carries: name(&held["carries"]).map(|carried| kind(database, carried)),
        owner: owned(&held["owner"]),
        dead: flag(&held["dead"]),
        ..GalacticUnit::default()
    };
    let planets = list(&held["planets"]).iter().map(|planet| {
        let index = whole(&planet["index"]);
        Planet {
            index,
            kind: kind(database, &format!("P{index}")),
            owner: owned(&planet["owner"]),
            station: flag(&planet["station"]).then(|| kind(database, "Station")),
            orbital_structures: list(&planet["orbital"]).iter().map(|each| unit(each, "Station")).collect(),
            ..Planet::default()
        }
    });
    let fleets = list(&held["fleets"]).iter().map(|fleet| {
        let planet = whole(&fleet["planet"]);
        Fleet {
            planet: planet as i64,
            owner: owned(&fleet["owner"]),
            leg: flag(&fleet["leg"]).then(|| Leg { a: planet, ..Leg::default() }),
            units: list(&fleet["units"]).iter().map(|each| unit(each, text(&each["type"]))).collect(),
            ..Fleet::default()
        }
    });
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        tutorial: flag(&player["tutorial"]),
        ..Player::default()
    });
    let humans = held["humans"].as_array().map(|humans| humans.iter().map(|human| text(human).to_owned()).collect());
    Galaxy {
        planets: planets.collect(),
        fleets: fleets.collect(),
        players: players.collect(),
        campaign: flag(&held["campaign"]).then_some(0),
        ground_auto_resolve: held["groundAuto"].as_bool(),
        humans,
        active: text(&held["active"]).to_owned(),
        ..Galaxy::default()
    }
}

fn request(held: &Value) -> BattleRequest {
    BattleRequest {
        planet: whole(&held["p"]),
        attacker: owned(&held["attacker"]),
        defender: owned(&held["defender"]),
        land: text(&held["mode"]) == "land",
        ..BattleRequest::default()
    }
}

fn choice(choice: Choice) -> Value {
    json!(if choice == Choice::Fight { "fight" } else { "resolve" })
}

fn vote(vote: Option<&Vote>) -> Value {
    vote.map_or(Value::Null, |vote| {
        let answers: Vec<Value> = vote.answers.iter().map(|(seat, given)| json!([seat, choice(*given)])).collect();
        json!([
            vote.id,
            vote.voters,
            vote.humans,
            vote.locked,
            answers,
            vote.steps,
            vote.timeout,
            choice(vote.fallback)
        ])
    })
}

fn call(decision: Option<Decision>) -> Vec<Value> {
    let mode = |request: &BattleRequest| if request.land { "land" } else { "space" };
    decision
        .map(|decision| match decision {
            Decision::Fight(request) => {
                json!(["fight", request.planet, request.attacker, request.defender, mode(&request)])
            }
            Decision::Resolve { request, held } => {
                json!(["resolve", request.planet, request.attacker, request.defender, mode(&request), held])
            }
        })
        .into_iter()
        .collect()
}

fn compare_case(index: usize, case: &Value, tally: &mut Tally) {
    let database = database(&case["texts"]);
    let texts = &case["texts"];
    let bytes = |text: &str| text.chars().map(|character| u8::try_from(character).expect("a byte")).collect();
    let campaigns = CampaignData::load(&|path| texts.get(path).map(|text| bytes(self::text(text))));
    let held = &case["galaxy"];
    let galaxy = galaxy(&database, held);
    let seats: Vec<Seat> = list(&held["seats"])
        .iter()
        .map(|seat| Seat {
            faction: name(&seat["faction"]).unwrap_or_default().to_owned(),
            human: flag(&seat["human"]),
            left: flag(&seat["left"]),
        })
        .collect();
    let context = PendingContext {
        galaxy: &galaxy,
        data: (&database, &campaigns),
        seats: &seats,
        me: text(&held["me"]),
        single_player_campaign: flag(&held["single"]),
        auto_resolve: optional(&held["autoResolve"]),
        linked_tactical: flag(&held["linked"]),
    };
    let is_human = |faction: &str| is_human_faction(&galaxy, faction);
    let mut pending = Pending::default();
    for step in list(&case["steps"]) {
        let op = text(&step["op"]);
        let decision = match op {
            "begin" => pending.net_begin(&context, request(&step["request"]), &is_human),
            "tick" => {
                let mut decision = None;
                for _ in 0..whole(&step["count"]) {
                    decision = decision.or(pending.tick(&context, flag(&step["held"])));
                }
                decision
            }
            "answer" => {
                let given = if text(&step["choice"]) == "fight" { Choice::Fight } else { Choice::Resolve };
                pending.answer(&context, (whole(&step["seat"]), whole(&step["id"]) as u32), given)
            }
            "left" => pending.left(&context, (whole(&step["seat"]), text(&step["faction"])), flag(&step["gone"])),
            "disable" => {
                pending.disable(whole(&step["p"]), flag(&step["on"]));
                None
            }
            "ask" => {
                let request = request(&step["request"]);
                let answer = json!([
                    forbidden(&galaxy, (&database, &campaigns), &request),
                    story_locked(&galaxy, &database, &request),
                    pending.allowed(&context, &request),
                    pending.single(&context, &request),
                    pending.ground_auto(&context, &request)
                ]);
                same(tally, index, "ask", &answer, &step["answer"]);
                None
            }
            _ => None,
        };
        same(tally, index, &format!("{op} calls"), &json!(call(decision)), &step["calls"]);
        same(tally, index, &format!("{op} vote"), &vote(pending.vote.as_ref()), &step["vote"]);
        same(tally, index, &format!("{op} disabled"), &json!(pending.disabled), &step["disabled"]);
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        compare_case(index, case, tally);
    }
}
