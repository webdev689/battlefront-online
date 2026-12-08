//! The scene (`reference/paths/scene.mjs`): each ship's hazards, the fields it avoids, a free slot near a goal, and
//! steps swept plainly and against what a search gathers.

use paths::{Constants, Leg, PathCore, Scope, Ship};
use serde_json::Value;

use super::{scene, ship};
use crate::cases::{Tally, flag, list, number, numbers, pair, whole};

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let [horizon, static_bonus] = pair(&case["constants"]);
        let constants = Constants { horizon, static_bonus, ..Constants::default() };
        let mut core = PathCore::new(constants, number(&case["ringStep"]));
        core.set_scene(scene(&case["scene"]));
        let ships: Vec<Ship> = list(&case["ships"]).iter().map(ship).collect();
        for query in list(&case["queries"]) {
            answer(&core, &ships, query, index, tally);
        }
    }
}

fn answer(core: &PathCore, ships: &[Ship], query: &Value, index: usize, tally: &mut Tally) {
    let ship = &ships[whole(&query["ship"])];
    let goal = || pair(&query["goal"]);
    match query["kind"].as_str() {
        Some("hazards") => {
            tally.text(index, "hazards", &format!("{:?}", core.hazards_for(ship)), &indexes(&query["out"]));
        }
        Some("avoided") => {
            let avoided = core.fields_avoided_on(ship, goal());
            tally.text(index, "avoided", &format!("{avoided:?}"), &indexes(&query["out"]));
        }
        Some("slot") => {
            let port = core.slot(ship, goal());
            let reference = (!query["out"].is_null()).then(|| pair(&query["out"]));
            tally.text(index, "slot found", &port.is_some().to_string(), &reference.is_some().to_string());
            if let (Some(port), Some(reference)) = (port, reference) {
                tally.number(index, "slot x", port[0], reference[0]);
                tally.number(index, "slot y", port[1], reference[1]);
            }
        }
        Some("plain") => {
            let avoided: Option<Vec<usize>> = (!query["avoided"].is_null()).then(|| wholes(&query["avoided"]));
            let got = core.sweep(ship, &leg(&query["leg"]), flag(&query["still"]), Scope::Plain(avoided.as_deref()));
            tally.number(index, "plain sweep", f64::from(got), number(&query["out"]));
        }
        Some("gathered") => {
            let goal = goal();
            let avoided = core.fields_avoided_on(ship, goal);
            tally.text(index, "gathered avoided", &format!("{avoided:?}"), &indexes(&query["avoided"]));
            let gathered = core.gather(ship, goal, number(&query["loose"]), &avoided);
            for sweep in list(&query["sweeps"]) {
                let mover = &ships[whole(&sweep["ship"])];
                let got = core.sweep(mover, &leg(&sweep["leg"]), flag(&sweep["still"]), Scope::Gathered(&gathered));
                tally.number(index, "gathered sweep", f64::from(got), number(&sweep["out"]));
            }
        }
        _ => panic!("case {index}: no kind of scene query: {}", query["kind"]),
    }
}

fn leg(value: &Value) -> Leg {
    let values = numbers(value);
    Leg { from: [values[0], values[1]], to: [values[2], values[3]], start: values[4], end: values[5] }
}

fn wholes(value: &Value) -> Vec<usize> {
    list(value).iter().map(whole).collect()
}

fn indexes(value: &Value) -> String {
    format!("{:?}", wholes(value))
}
