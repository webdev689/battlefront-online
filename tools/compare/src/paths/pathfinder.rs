//! The battle's path finder (`reference/paths/pathfinder.mjs`): each battle replayed event by event, the port's
//! `Pathfinder` asked as the reference's was, and every answer compared to the bit.

use std::collections::BTreeMap;

use paths::{Battle, Constants, Extent, Field, Order, Pathfinder, Route, Ship, Solid, Solids, Steered, Waypoint};
use serde_json::Value;

use crate::cases::{Tally, list, number, numbers, pair};

/// The order a unit is under: which, how many it moves, the fields it lets the unit through, and its place.
#[derive(Clone, Copy)]
struct Ordered {
    id: u64,
    group: f64,
    through: u32,
    goal: Option<[f64; 2]>,
}

/// A unit as the battle keeps it: as a solid object, and what else a ship asking its way is read for.
struct Unit {
    solid: Solid,
    turn_rate: f64,
    acceleration: f64,
    radius: f64,
    asteroid_damage: bool,
    shielded: bool,
    order: Option<Ordered>,
}

/// The battle's solid objects: the units filed at the last step, each as it is now.
struct Members<'a> {
    units: &'a [Unit],
    filed: &'a [usize],
}

impl Solids for Members<'_> {
    fn count(&self) -> usize {
        self.filed.len()
    }

    fn solid(&self, index: usize) -> Solid {
        self.units[self.filed[index]].solid
    }
}

fn whole(value: &Value) -> u64 {
    value.as_u64().unwrap_or_else(|| panic!("not a whole number: {value}"))
}

fn yes(value: &Value) -> bool {
    value.as_bool().unwrap_or_else(|| panic!("not yes or no: {value}"))
}

fn extent(value: &Value) -> Extent {
    let values = numbers(value);
    Extent { long: values[0], wide: values[1], radius: values[2] }
}

fn ordered(value: &Value) -> Option<Ordered> {
    (!value.is_null()).then(|| Ordered {
        id: whole(&value["id"]),
        group: number(&value["group"]),
        through: whole(&value["through"]) as u32,
        goal: (!value["goal"].is_null()).then(|| pair(&value["goal"])),
    })
}

fn unit(value: &Value) -> Unit {
    let at = numbers(&value["at"]);
    let structure = yes(&value["structure"]);
    let order = ordered(&value["order"]);
    let solid = Solid {
        id: at[0] as u64,
        x: at[1],
        y: at[2],
        heading: at[3],
        speed: at[4],
        max_speed: at[5],
        extent: extent(&value["extent"]),
        layer: at[9] as u32,
        structure,
        offset: (!value["offset"].is_null()).then(|| pair(&value["offset"])),
        dead: false,
        hyper: yes(&value["hyper"]),
        order_goal: order.and_then(|order| order.goal),
    };
    let hazards = list(&value["hazards"]);
    Unit {
        solid,
        turn_rate: at[6],
        acceleration: at[7],
        radius: at[8],
        asteroid_damage: yes(&hazards[0]),
        shielded: yes(&hazards[1]),
        order,
    }
}

fn field(value: &Value) -> Field {
    let values = numbers(value);
    Field {
        x: values[0],
        y: values[1],
        radius: values[2],
        asteroid: values[3] != 0.0,
        ion: values[4] != 0.0,
        nebula: values[5] != 0.0,
    }
}

fn constants(value: &Value) -> Constants {
    let values = numbers(value);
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

fn steered(unit: &Unit) -> Steered {
    let solid = &unit.solid;
    let ship = Ship {
        id: solid.id,
        x: solid.x,
        y: solid.y,
        heading: solid.heading,
        speed: solid.speed,
        max_speed: solid.max_speed,
        turn_rate: unit.turn_rate,
        acceleration: unit.acceleration,
        radius: unit.radius,
        layer: solid.layer,
        extent: solid.extent,
        asteroid_damage: unit.asteroid_damage,
        shielded: unit.shielded,
        through: unit.order.map_or(0, |order| order.through),
    };
    Steered { ship, order: unit.order.map(|order| Order { id: order.id, group: order.group }) }
}

fn compare_waypoint(tally: &mut Tally, case: usize, port: Option<Waypoint>, reference: &Value) {
    tally.text(case, "waypoint given", &port.is_some().to_string(), &(!reference.is_null()).to_string());
    let Some(port) = port.filter(|_| !reference.is_null()) else { return };
    let values = list(reference);
    tally.number(case, "waypoint", port.x, number(&values[0]));
    tally.number(case, "waypoint", port.y, number(&values[1]));
    tally.text(case, "waypoint via", &port.via.to_string(), &yes(&values[2]).to_string());
    let speed = (!values[3].is_null()).then(|| number(&values[3]));
    tally.text(case, "waypoint speed given", &port.speed.is_some().to_string(), &speed.is_some().to_string());
    if let (Some(port), Some(reference)) = (port.speed, speed) {
        tally.number(case, "waypoint speed", port, reference);
    }
}

fn compare_route(tally: &mut Tally, case: usize, port: Option<&Route>, reference: &Value) {
    tally.text(case, "route given", &port.is_some().to_string(), &(!reference.is_null()).to_string());
    let Some(port) = port.filter(|_| !reference.is_null()) else { return };
    let goal = pair(&reference["goal"]);
    tally.number(case, "route goal", port.goal[0], goal[0]);
    tally.number(case, "route goal", port.goal[1], goal[1]);
    let face = (!reference["face"].is_null()).then(|| number(&reference["face"]));
    tally.text(case, "route face given", &port.face.is_some().to_string(), &face.is_some().to_string());
    if let (Some(port), Some(reference)) = (port.face, face) {
        tally.number(case, "route face", port, reference);
    }
    let points = port.points.as_ref().map_or(-1.0, |points| points.len() as f64);
    tally.number(case, "route points", points, number(&reference["points"]));
    tally.number(case, "route next", port.next as f64, number(&reference["next"]));
    tally.text(case, "route partial", &port.partial.to_string(), &yes(&reference["partial"]).to_string());
    let last = port.points.as_ref().and_then(|points| points.last());
    if let (Some(last), false) = (last, reference["last"].is_null()) {
        let values = numbers(&reference["last"]);
        for (port, reference) in [last.x, last.y, last.time, last.speed, last.heading].into_iter().zip(values) {
            tally.number(case, "route last point", port, reference);
        }
    }
    let times = numbers(&reference["times"]);
    tally.number(case, "route version", port.version as f64, times[0]);
    tally.number(case, "route check", port.check, times[1]);
    tally.number(case, "route again", port.again, times[2]);
    let order = (!reference["order"].is_null()).then(|| whole(&reference["order"]));
    tally.text(case, "route order", &format!("{:?}", port.order), &format!("{order:?}"));
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        replay(index, case, tally);
    }
}

fn replay(case_index: usize, case: &Value, tally: &mut Tally) {
    let mut finder = Pathfinder::new(constants(&case["constants"]), number(&case["ringStep"]));
    let (min, max) = (pair(&case["min"]), pair(&case["max"]));
    let mut fields: Vec<Field> = list(&case["fields"]).iter().map(field).collect();
    let mut units: Vec<Unit> = list(&case["units"]).iter().map(unit).collect();
    let places: BTreeMap<u64, usize> = units.iter().enumerate().map(|(at, unit)| (unit.solid.id, at)).collect();
    let place = |id: &Value| places[&whole(id)];
    let (mut time, mut filed) = (0.0, Vec::new());
    for event in list(&case["events"]) {
        let kind = event["event"].as_str().unwrap_or_default();
        match kind {
            "field" => fields.push(field(&event["field"])),
            "dead" => units[place(&event["id"])].solid.dead = true,
            "hyper" => units[place(&event["id"])].solid.hyper = yes(&event["on"]),
            "order" => {
                let unit = &mut units[place(&event["id"])];
                unit.order = ordered(&event["order"]);
                unit.solid.order_goal = unit.order.and_then(|order| order.goal);
            }
            "sync" => {
                time = number(&event["time"]);
                filed = (0..units.len()).filter(|&at| !units[at].solid.dead && !units[at].solid.hyper).collect();
                let solid = Members { units: &units, filed: &filed };
                finder.sync(&Battle { time, min, max, fields: &fields, solid: &solid });
                let out = numbers(&event["out"]);
                tally.number(case_index, "version", finder.version() as f64, out[0]);
                tally.number(case_index, "still", finder.core().scene().still.len() as f64, out[1]);
            }
            "track" => {
                let solid = Members { units: &units, filed: &filed };
                let battle = Battle { time, min, max, fields: &fields, solid: &solid };
                let track = finder.track_of(&battle, whole(&event["id"]));
                let out = &event["out"];
                tally.text(case_index, "track given", &track.is_some().to_string(), &(!out.is_null()).to_string());
                if let (Some(track), false) = (track, out.is_null()) {
                    let last = track.points[track.points.len() - 1];
                    tally.number(case_index, "track points", track.points.len() as f64, number(&out["points"]));
                    for (port, reference) in [last.time, last.x, last.y].into_iter().zip(numbers(&out["last"])) {
                        tally.number(case_index, "track last point", port, reference);
                    }
                    let corners = [track.low[0], track.low[1], track.high[0], track.high[1]];
                    for (port, reference) in corners.into_iter().zip(numbers(&out["box"])) {
                        tally.number(case_index, "track box", port, reference);
                    }
                }
            }
            "next" => {
                let at = place(&event["id"]);
                let asking = steered(&units[at]);
                let face = (!event["face"].is_null()).then(|| number(&event["face"]));
                let (goal, park, chase) = (pair(&event["goal"]), yes(&event["park"]), number(&event["chase"]));
                let solid = Members { units: &units, filed: &filed };
                let battle = Battle { time, min, max, fields: &fields, solid: &solid };
                let waypoint = finder.next(&battle, &asking, goal, park, face, chase);
                let out = &event["out"];
                compare_waypoint(tally, case_index, waypoint, &out["waypoint"]);
                compare_route(tally, case_index, finder.route(asking.ship.id), &out["route"]);
                let slot = finder.slot_of(asking.ship.id);
                tally.text(
                    case_index,
                    "slot given",
                    &slot.is_some().to_string(),
                    &(!out["slot"].is_null()).to_string(),
                );
                if let (Some(slot), false) = (slot, out["slot"].is_null()) {
                    let reference = pair(&out["slot"]);
                    tally.number(case_index, "slot", slot[0], reference[0]);
                    tally.number(case_index, "slot", slot[1], reference[1]);
                }
                let moved = numbers(&event["moved"]);
                let solid = &mut units[at].solid;
                (solid.x, solid.y, solid.heading, solid.speed) = (moved[0], moved[1], moved[2], moved[3]);
            }
            other => panic!("case {case_index}: no event {other}"),
        }
    }
}
