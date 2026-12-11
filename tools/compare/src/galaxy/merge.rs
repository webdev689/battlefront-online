//! The turn's tidying of fleets (`reference/galaxy/merge.mjs`): fleets merged and swept.

use galaxy::{Fleet, GalacticUnit, Galaxy, Leg, merge_fleets, sweep_empty_fleets};
use serde_json::{Value, json};

use super::{owned, same, text};
use crate::cases::{Tally, list, number, whole};

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let fleets = list(&case["fleets"]).iter().map(|fleet| Fleet {
            planet: number(&fleet["planet"]) as i64,
            owner: owned(&fleet["owner"]),
            slot: fleet["slot"].as_u64().map(|slot| slot as u32),
            leg: fleet["leg"].as_bool().unwrap_or(false).then(Leg::default),
            units: list(&fleet["units"])
                .iter()
                .map(|id| GalacticUnit { id: Some(whole(id) as u32), ..GalacticUnit::default() })
                .collect(),
            ..Fleet::default()
        });
        let mut galaxy = Galaxy { fleets: fleets.collect(), ..Galaxy::default() };
        for step in list(&case["steps"]) {
            if text(&step["op"]) == "merge" {
                merge_fleets(&mut galaxy);
            } else {
                sweep_empty_fleets(&mut galaxy);
            }
            let after: Vec<Value> = galaxy
                .fleets
                .iter()
                .map(|fleet| {
                    let units: Vec<Option<u32>> = fleet.units.iter().map(|unit| unit.id).collect();
                    json!([fleet.planet, fleet.owner, fleet.slot, fleet.leg.is_some(), units])
                })
                .collect();
            same(tally, index, text(&step["op"]), &json!(after), &step["after"]);
        }
    }
}
