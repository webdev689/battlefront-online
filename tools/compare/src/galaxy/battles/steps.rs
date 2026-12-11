//! One step of a battles case, as the reference's script takes it.

use galaxy::{Battles, Engagement, Galaxy};
use serde_json::{Value, json};

use super::{Turn, hostile, places, records, request, state};
use crate::cases::{flag, list, whole};
use crate::galaxy::{owned, text};

pub(super) fn step(galaxy: &mut Galaxy, battles: &mut Battles, turn: &mut Turn<'_>, step: &Value) -> Value {
    let database = turn.data.0;
    let planet = || whole(&step["p"]);
    match text(&step["op"]) {
        "arrive" => {
            let fleet = galaxy.fleets[whole(&step["f"])].clone();
            battles.arrive(&fleet, planet());
            Value::Null
        }
        "update" => {
            turn.answers = list(&step["answers"]).iter().map(flag).collect();
            let state = state(step);
            core::mem::swap(&mut turn.battles, battles);
            Battles::update(galaxy, database, (&mut *turn, state));
            core::mem::swap(&mut turn.battles, battles);
            Value::Null
        }
        "engage" => {
            turn.answers = vec![flag(&step["begun"])];
            let ids = &step["ids"];
            let engagement = Engagement {
                planet: planet(),
                attacker: owned(&step["attacker"]),
                defender: owned(&step["defender"]),
                land: flag(&step["land"]),
                raid: flag(&step["raid"]),
                records: ids.is_null().then(|| galaxy.hold_all(&places(&step["records"]))),
                invasion_ids: (!ids.is_null()).then(|| list(ids).iter().map(|id| text(id).to_owned()).collect()),
                ..Engagement::default()
            };
            json!(Battles::engage(galaxy, database, (turn, state(step)), engagement))
        }
        "records" => records(galaxy, step),
        "retreat" => {
            let owner = owned(&step["owner"]);
            Battles::retreat(galaxy, turn.data, planet(), owner.as_deref());
            Value::Null
        }
        "hostile" => hostile(galaxy, database, step),
        _ => {
            let attackers: Vec<(usize, Vec<Option<String>>)> = list(&step["attackers"])
                .iter()
                .map(|entry| (whole(&entry[0]), list(&entry[1]).iter().map(owned).collect()))
                .collect();
            battles.restore(galaxy, &attackers, request(&step["request"]));
            json!(battles.snapshot())
        }
    }
}
