//! The geometry (`reference/paths/geometry.mjs`): outlines meeting, the run onto the arrival circle, the time to
//! change speed, the search's budget and the route read back from its nodes.

use paths::{Arrival, Extent, Node, Step, Sweep, arrival_tangent, route_of, search_budget, speed_time, touch};
use serde_json::Value;

use crate::cases::{Tally, flag, list, number, numbers, whole};

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let values = || numbers(&case["values"]);
        match case["kind"].as_str() {
            Some("touch") => {
                let [mover, other] = [&case["mover"], &case["other"]].map(numbers);
                let values = values();
                let sweep = |size: &[f64], at: usize| Sweep {
                    extent: Extent { long: size[0], wide: size[1], radius: 0.0 },
                    facing: [values[at], values[at + 1]],
                    from: [values[at + 2], values[at + 3]],
                    to: [values[at + 4], values[at + 5]],
                };
                let hit = touch(&sweep(&mover, 0), &sweep(&other, 6));
                tally.text(index, "touch", &hit.to_string(), &flag(&case["hit"]).to_string());
            }
            Some("tangent") => {
                let values = values();
                let out = numbers(&case["out"]);
                let arrival = Arrival {
                    goal: [values[3], values[4]],
                    face: values[5],
                    turn_radius: values[6],
                    deceleration: 0.0,
                };
                let tangent = arrival_tangent([values[0], values[1]], values[2], &arrival, flag(&case["left"]));
                tally.number(index, "tangent x", tangent.point[0], out[0]);
                tally.number(index, "tangent y", tangent.point[1], out[1]);
                tally.number(index, "tangent turn", tangent.turn, out[2]);
            }
            Some("speed") => {
                let values = values();
                let time = speed_time(values[0], values[1], values[2], values[3], values[4]);
                tally.number(index, "speed time", time, number(&case["out"]));
            }
            Some("budget") => {
                let values = values();
                tally.number(index, "budget", search_budget(values[0], values[1], values[2]), number(&case["out"]));
            }
            Some("route") => route(index, case, tally),
            _ => panic!("case {index}: no kind of geometry case: {}", case["kind"]),
        }
    }
}

fn route(index: usize, case: &Value, tally: &mut Tally) {
    let node = |value: &Value| {
        let values = numbers(value);
        Node {
            x: values[0],
            y: values[1],
            heading: values[2],
            time: values[3],
            speed: values[4],
            step: step(values[5]),
            parent: values[6] as usize,
        }
    };
    let nodes: Vec<Node> = list(&case["nodes"]).iter().map(node).collect();
    let arrival = (!case["arrival"].is_null()).then(|| {
        let values = numbers(&case["arrival"]);
        Arrival { goal: [values[0], values[1]], face: values[2], turn_radius: values[3], deceleration: values[4] }
    });
    let route = route_of(&nodes, whole(&case["end"]), number(&case["now"]), arrival.as_ref());
    let expected = list(&case["route"]);
    tally.text(index, "route length", &route.len().to_string(), &expected.len().to_string());
    for (point, wanted) in route.iter().zip(expected) {
        let wanted = list(wanted);
        let values: Vec<f64> = wanted[..6].iter().map(number).collect();
        let ported = [point.x, point.y, point.speed, point.time, point.heading, point.close];
        for ((what, port), reference) in ["x", "y", "speed", "time", "heading", "close"].iter().zip(ported).zip(values)
        {
            tally.number(index, &format!("route {what}"), port, reference);
        }
        tally.text(index, "route turn", &point.turn.to_string(), &flag(&wanted[6]).to_string());
        tally.text(index, "route arc", &point.arc.to_string(), &flag(&wanted[7]).to_string());
    }
}

/// A node's step as the reference numbers its operators.
fn step(code: f64) -> Step {
    match code as i8 {
        -1 => Step::Start,
        0 => Step::Ahead,
        1 => Step::TurnToGoal,
        2 => Step::ArcLeft,
        3 => Step::ArcRight,
        4 => Step::ToGoal,
        5 => Step::SpeedUp,
        6 => Step::SlowDown,
        7 => Step::Wait,
        8 => Step::FirstTurnInPlace,
        9 => Step::SecondTurnInPlace,
        11 => Step::TowardLeftTangent,
        12 => Step::TowardRightTangent,
        15 => Step::ToLeftTangent,
        16 => Step::ToRightTangent,
        17 => Step::ArcToFacing,
        other => panic!("no step numbered {other}"),
    }
}
