//! The search (`reference/paths/search.mjs`): what `engine_find` and `find` found, a detour's mark, the route to the
//! bit and the states spent. Where the reference's detour never ends, the port is to find nothing.

use paths::{Constants, Found, PathCore, RoutePoint, Searched};
use serde_json::Value;

use super::{scene, ship};
use crate::cases::{Tally, flag, list, number, numbers, pair};

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let mut core = PathCore::new(constants(&numbers(&case["constants"])), number(&case["ringStep"]));
        core.set_budget(number(&case["budget"]));
        core.set_scene(scene(&case["scene"]));
        let ship = ship(&case["ship"]);
        let goal = pair(&case["goal"]);
        let face = (!case["face"].is_null()).then(|| number(&case["face"]));
        let searched =
            if flag(&case["find"]) { core.find(&ship, goal, face) } else { core.engine_find(&ship, goal, face) };
        check(index, &searched, &case["answer"], tally);
    }
}

fn constants(values: &[f64]) -> Constants {
    Constants {
        max_expansions: values[0],
        coefficient: values[1],
        min_obstacle: values[2],
        expansion_distance: values[3],
        rotations: values[4],
        tries: values[5],
        expansion_growth: values[6],
        rotation_increment: values[7],
        forward_increment: values[8],
        occupation: values[9],
        static_bonus: values[10],
        wait_cost: values[11],
        wait_distance: values[12],
        slow: values[13],
        cutoff: values[14],
        off_map: values[15],
        horizon: values[16],
        align: values[17],
        match_face: values[18],
        penalty_180: values[19],
    }
}

fn check(index: usize, searched: &Searched, answer: &Value, tally: &mut Tally) {
    let (kind, route, detour) = match &searched.found {
        Found::Straight => ("straight", None, "none".to_owned()),
        Found::Nothing => ("nothing", None, "none".to_owned()),
        Found::Route(points) => ("route", Some(points), "none".to_owned()),
        Found::Detour { route, partial } => ("route", Some(route), format!("partial {partial}")),
    };
    if let Some(threw) = answer["threw"].as_str() {
        let reference = if threw.contains("detour way never ends") { "nothing" } else { threw };
        tally.text(
            index,
            "found where the reference never ends",
            &format!("{kind}, detour {detour}"),
            &format!("{reference}, detour none"),
        );
        return;
    }
    let points = (!answer["points"].is_null()).then(|| list(&answer["points"]));
    let reference_kind = match points {
        None => "straight",
        Some([]) => "nothing",
        Some(_) => "route",
    };
    tally.text(index, "found", kind, reference_kind);
    let reference_detour =
        if flag(&answer["detour"]) { format!("partial {}", flag(&answer["partial"])) } else { "none".to_owned() };
    tally.text(index, "detour", &detour, &reference_detour);
    tally.number(index, "states", searched.states, number(&answer["states"]));
    if let (Some(route), Some(points)) = (route, points) {
        tally.text(index, "route points", &route.len().to_string(), &points.len().to_string());
        for (point, reference) in route.iter().zip(points) {
            compare_point(index, point, &numbers(reference), tally);
        }
    }
}

fn compare_point(index: usize, point: &RoutePoint, reference: &[f64], tally: &mut Tally) {
    let port = [
        point.x,
        point.y,
        point.speed,
        point.time,
        point.heading,
        f64::from(u8::from(point.turn)),
        point.close,
        f64::from(u8::from(point.arc)),
    ];
    let names =
        ["route x", "route y", "route speed", "route time", "route heading", "route turn", "route close", "route arc"];
    for ((name, port), reference) in names.iter().zip(port).zip(reference) {
        tally.number(index, name, port, *reference);
    }
}
