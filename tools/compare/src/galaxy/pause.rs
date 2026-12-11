//! Counting the galaxy's pauses (`reference/galaxy/pause.mjs`): pauses asked for and let go, and the player pausing.

use galaxy::Pause;
use serde_json::{Value, json};

use super::same;
use crate::cases::{Tally, flag, list, whole};

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let start = &case["start"];
        let mut pause = Pause { count: whole(&start[0]) as u32, paused: flag(&start[1]), user_paused: flag(&start[2]) };
        for step in list(&case["steps"]) {
            let on = flag(&step["on"]);
            let mut calls = Vec::new();
            let started = if flag(&step["user"]) {
                let (changed, started) = pause.user_pause(on);
                if changed {
                    calls.push(json!(["ui", "player", on]));
                    calls.push(json!(["shell", on]));
                }
                started
            } else {
                pause.pause(on)
            };
            if started {
                calls.insert(0, json!("music"));
            }
            same(tally, index, "calls", &json!(calls), &step["calls"]);
            same(tally, index, "after", &json!([pause.count, pause.paused, pause.user_paused]), &step["after"]);
        }
    }
}
