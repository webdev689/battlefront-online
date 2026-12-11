//! `LandZonePaths` (`reference/paths/zones.mjs`): each case's zones, then routes and reaches asked of them, every
//! route's zones and cost and every zone reached compared.

use indexmap::IndexMap;
use maps::{Zone, ZoneLink};
use paths::{LandZonePaths, ZoneHint, ZoneRouteOptions};
use serde_json::Value;

use crate::cases::{Tally, list, number, numbers};

fn zone(index: usize, value: &Value) -> Zone {
    let props: IndexMap<String, i32> = list(&value["props"])
        .iter()
        .map(|pair| (pair[0].as_str().unwrap_or("").to_owned(), number(&pair[1]) as i32))
        .collect();
    let links = list(&value["links"])
        .iter()
        .map(|link| ZoneLink { to: number(&link[0]) as usize, flags: number(&link[1]) as u32 })
        .collect();
    Zone {
        index: index as i64,
        name: format!("Z{index}"),
        x: number(&value["x"]),
        y: number(&value["y"]),
        z: number(&value["z"]),
        cells: Vec::new(),
        props,
        links,
    }
}

fn optional(value: &Value) -> Option<f64> {
    (!value.is_null()).then(|| number(value))
}

fn place(value: &Value) -> usize {
    usize::try_from(number(value) as i64).unwrap_or(usize::MAX)
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let zones: Vec<Zone> = list(&case["zones"]).iter().enumerate().map(|(at, value)| zone(at, value)).collect();
        let paths = LandZonePaths::new(&zones);
        for ask in list(&case["asks"]) {
            let threats = (!ask["threats"].is_null()).then(|| numbers(&ask["threats"]));
            let threat_of = |zone: usize| threats.as_ref().map_or(0.0, |threats| threats[zone]);
            let threat: Option<&dyn Fn(usize) -> f64> = threats.as_ref().map(|_| &threat_of as &dyn Fn(usize) -> f64);
            let threshold = optional(&ask["threshold"]);
            if ask["kind"] == "route" {
                let options = ZoneRouteOptions {
                    threshold,
                    weight: optional(&ask["weight"]),
                    link_mask: optional(&ask["linkMask"]),
                    link_factors: list(&ask["linkFactors"])
                        .iter()
                        .map(|factor| (number(&factor[0]), number(&factor[1])))
                        .collect(),
                    hints: list(&ask["hints"])
                        .iter()
                        .map(|hint| ZoneHint {
                            name: hint[0].as_str().unwrap_or("").to_owned(),
                            base: number(&hint[1]),
                            weight: number(&hint[2]),
                        })
                        .collect(),
                    threat,
                };
                let route = paths.route(&zones, place(&ask["from"]), place(&ask["to"]), &options);
                tally.number(
                    index,
                    "route or none",
                    f64::from(u8::from(route.is_some())),
                    f64::from(u8::from(!ask["way"].is_null())),
                );
                if let (Some(route), false) = (route, ask["way"].is_null()) {
                    let way = numbers(&ask["way"]);
                    tally.number(index, "route's zones", route.zones.len() as f64, way.len() as f64);
                    for (port, reference) in route.zones.iter().zip(way) {
                        tally.number(index, "route's zone", *port as f64, reference);
                    }
                    tally.number(index, "route's cost", route.cost, number(&ask["cost"]));
                }
            } else {
                let reached = paths.reach(&zones, place(&ask["from"]), threshold, threat);
                let reference = numbers(&ask["reached"]);
                tally.number(index, "zones reached", reached.len() as f64, reference.len() as f64);
                for (port, reference) in reached.iter().zip(reference) {
                    tally.number(index, "zone reached", *port as f64, reference);
                }
            }
        }
    }
}
