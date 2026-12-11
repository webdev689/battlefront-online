//! `LandPaths` (`reference/paths/land.mjs`): each case's ground filed, then its asks made in order, the ground
//! changing between them as the reference's did, and every answer compared: ways point by point, zones, rectangles,
//! goals, nearest cells and lines.

use paths::{Danger, LandGround, LandPaths, LandPoint};
use serde_json::Value;

use crate::cases::{Tally, flag, list, number, numbers, pair, whole};

/// The world's ground as a case holds it.
struct World {
    size: usize,
    version: u64,
    kinds: Vec<u16>,
    open: Vec<u8>,
    play_min: Option<[f64; 2]>,
    play_max: Option<[f64; 2]>,
}

impl World {
    fn ground(&self) -> LandGround<'_> {
        LandGround {
            size: self.size,
            version: self.version,
            kinds: &self.kinds,
            open: &self.open,
            play_min: self.play_min,
            play_max: self.play_max,
        }
    }
}

fn point(value: &Value) -> LandPoint {
    let [x, y] = pair(value);
    LandPoint::new(x, y)
}

fn compare_way(index: usize, what: &str, port: Option<&[LandPoint]>, reference: &Value, tally: &mut Tally) {
    tally.number(
        index,
        &format!("{what} or none"),
        f64::from(u8::from(port.is_some())),
        f64::from(u8::from(!reference.is_null())),
    );
    let (Some(port), false) = (port, reference.is_null()) else { return };
    let reference = list(reference);
    tally.number(index, &format!("{what}'s points"), port.len() as f64, reference.len() as f64);
    for (port, reference) in port.iter().zip(reference) {
        let [x, y] = pair(reference);
        tally.number(index, &format!("{what}'s x"), port.x, x);
        tally.number(index, &format!("{what}'s y"), port.y, y);
    }
}

fn compare_place(index: usize, what: &str, port: Option<LandPoint>, reference: &Value, tally: &mut Tally) {
    let reference = if reference.is_null() { Value::Null } else { Value::Array(vec![reference.clone()]) };
    compare_way(index, what, port.as_ref().map(core::slice::from_ref), &reference, tally);
}

/// The danger of a case's sources: each its level within its reach.
fn danger_at(sources: &[[f64; 4]], x: f64, y: f64) -> f64 {
    sources.iter().fold(0.0, |sum, &[centre_x, centre_y, reach, level]| {
        let inside = (x - centre_x) * (x - centre_x) + (y - centre_y) * (y - centre_y) < reach * reach;
        sum + if inside { level } else { 0.0 }
    })
}

fn sources(ask: &Value) -> Option<Vec<[f64; 4]>> {
    (!ask["sources"].is_null()).then(|| {
        list(&ask["sources"])
            .iter()
            .map(|source| numbers(source).try_into().expect("a source of four numbers"))
            .collect()
    })
}

#[allow(clippy::too_many_lines, reason = "each kind of ask, compared in turn")]
pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let ground = &case["ground"];
        let map = &ground["map"];
        let mut world = World {
            size: whole(&ground["n"]),
            version: 0,
            kinds: list(&ground["kind"]).iter().map(|kind| whole(kind) as u16).collect(),
            open: list(&ground["open"]).iter().map(|open| whole(open) as u8).collect(),
            play_min: map.get("playMin").map(pair),
            play_max: map.get("playMax").map(pair),
        };
        let mut paths = LandPaths::new();
        for ask in list(&case["asks"]) {
            let mask = number(&ask["mask"]) as i32;
            let (a, b) = (point(&ask["a"]), point(&ask["b"]));
            let found_sources = sources(ask);
            let at = |x: f64, y: f64| danger_at(found_sources.as_deref().unwrap_or(&[]), x, y);
            let danger = found_sources.as_ref().map(|_| Danger {
                at: &at,
                threshold: number(&ask["threshold"]),
                weight: number(&ask["weight"]),
            });
            match ask["kind"].as_str().unwrap_or("") {
                "route" => {
                    let way = paths.route(&world.ground(), mask, a, b, number(&ask["clearance"]), danger);
                    compare_way(index, "route", way.as_deref(), &ask["way"], tally);
                }
                "reaches" => {
                    let reached = paths.reaches(&world.ground(), mask, a, b, danger);
                    tally.number(
                        index,
                        "reaches",
                        f64::from(u8::from(reached)),
                        f64::from(u8::from(flag(&ask["reached"]))),
                    );
                }
                "goal" => {
                    let goal = paths.zone_goal(&world.ground(), mask, a, b);
                    compare_place(index, "zone goal", goal, &ask["goal"], tally);
                }
                "nearest" => {
                    paths.sync(&world.ground());
                    compare_place(index, "nearest cell", paths.nearest_cell(mask, a.x, a.y), &ask["near"], tally);
                }
                "line" => {
                    paths.sync(&world.ground());
                    let open = paths.line(mask, a, b);
                    tally.number(index, "line", f64::from(u8::from(open)), f64::from(u8::from(flag(&ask["open"]))));
                }
                "request" => {
                    paths.sync(&world.ground());
                    let placed = paths.rect_of(a.x, a.y) >= 0 && paths.rect_of(b.x, b.y) >= 0;
                    tally.number(
                        index,
                        "request placed",
                        f64::from(u8::from(placed)),
                        f64::from(u8::from(flag(&ask["placed"]))),
                    );
                    if placed && flag(&ask["placed"]) {
                        let way = paths.request(mask, a, b, 0.0, flag(&ask["smooth"]));
                        compare_way(index, "request", way.as_deref(), &ask["way"], tally);
                    }
                }
                "zones" => {
                    paths.sync(&world.ground());
                    let zones = paths.zones(mask).to_vec();
                    let reference = list(&ask["zones"]);
                    tally.number(index, "zones' rectangles", zones.len() as f64, reference.len() as f64);
                    for (port, reference) in zones.iter().zip(reference) {
                        tally.number(index, "zone", f64::from(*port), number(reference));
                    }
                    tally.number(index, "rectangle", f64::from(paths.rect_of(a.x, a.y)), number(&ask["rect"]));
                    let cell = |value: f64| ((value + 10.0) / 20.0).trunc();
                    tally.number(
                        index,
                        "zone at",
                        f64::from(paths.zone_at(cell(a.x), cell(a.y), mask)),
                        number(&ask["zone"]),
                    );
                }
                _ => {
                    for change in list(&ask["cells"]) {
                        let [cell, kind, open] = numbers(change)[..] else { panic!("not a change: {change}") };
                        world.kinds[cell as usize] = kind as u16;
                        world.open[cell as usize] = open as u8;
                    }
                    if flag(&ask["counted"]) {
                        world.version += 1;
                    }
                }
            }
        }
    }
}
