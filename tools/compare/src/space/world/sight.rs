//! What the space world's comparison takes and compares of sight, the scan and the unit grid: the steps that order,
//! hold, calm, look about, show a unit firing and look through the grid; each unit's sight and scan after each turn
//! and look about, and at the end; what the grid found; and the world's sight and grid.

use serde_json::Value;
use space::{Order, Unit, World};
use xml::Database;

use super::check::{Check, optional};
use super::text;
use crate::cases::{flag, list, number, whole};

/// Each unit's sight and scan after a step.
pub struct Scanned {
    step: usize,
    units: Vec<UnitScan>,
}

/// A unit's number, the teams that see it, its target, its enemies and when it may next pick.
struct UnitScan(u32, i32, Option<u32>, Vec<u32>, f64);

/// What the grid found about a point: near it, the nearest that passes, those about it that pass, and the enemy a
/// homing shot would seek.
pub struct Looked {
    near: Vec<u32>,
    nearest: Option<u32>,
    around: Vec<u32>,
    seek: Option<u32>,
}

fn given(value: &Value) -> Option<&Value> {
    (!value.is_null()).then_some(value)
}

/// A team by its place among the world's, where it has one.
fn team_at(world: &World, value: &Value) -> Option<i32> {
    given(value).map(whole).filter(|&team| team < world.teams.len()).and_then(|team| i32::try_from(team).ok())
}

/// Takes a step of sight, the scan or the grid, where it is one; whether it was.
pub fn take(database: &Database, world: &mut World, step: &Value, looks: &mut Vec<Looked>) -> bool {
    let at = |world: &World, key: &str| given(&step[key]).map(whole).filter(|&place| place < world.units.len());
    if given(&step["order"]).is_some() {
        let target = at(world, "target").map(|place| world.units[place].id);
        if let Some(place) = at(world, "order") {
            world.units[place].order = target.map_or(Order::Idle, Order::Attack);
        }
    } else if given(&step["opportunity"]).is_some() {
        if let Some(place) = at(world, "opportunity") {
            world.units[place].no_opportunity = flag(&step["held"]);
        }
    } else if given(&step["calm"]).is_some() {
        // Kept in the order first calmed, as a JavaScript set keeps them.
        if let Some(team) = team_at(world, &step["calm"]) {
            if !flag(&step["held"]) {
                world.calm_teams.retain(|&calm| calm != team);
            } else if !world.calm_teams.contains(&team) {
                world.calm_teams.push(team);
            }
        }
    } else if given(&step["sight"]).is_some() {
        world.update_sight(database);
    } else if given(&step["scan"]).is_some() {
        if let Some(place) = at(world, "scan") {
            world.scan(database, place);
        }
    } else if given(&step["fired"]).is_some() {
        if let (Some(fired), Some(target)) = (at(world, "fired"), at(world, "target")) {
            world.fired_on(database, fired, target);
        }
    } else if given(&step["look"]).is_some() {
        looks.push(look(database, world, step, at(world, "from")));
    } else {
        return false;
    }
    true
}

fn look(database: &Database, world: &World, step: &Value, from: Option<usize>) -> Looked {
    let team = team_at(world, &step["team"]);
    let accept = |unit: &Unit| match text(&step["accept"]) {
        "team" => team.is_some() && world.player(unit.player).map(|player| player.team) == team,
        "odd" => unit.id % 2 == 1,
        "armed" => unit.has_weapons,
        _ => true,
    };
    let (x, y) = (number(&step["x"]), number(&step["y"]));
    let range = number(&step["range"]);
    let ids = |places: Vec<usize>| places.into_iter().map(|place| world.units[place].id).collect();
    let (from_x, from_y) = from.map_or((x, y), |place| (world.units[place].x, world.units[place].y));
    let second =
        given(&step["second"]).map(|second| ([number(&second["x"]), number(&second["y"])], number(&second["range"])));
    let at = [x, y, number(&step["z"])];
    Looked {
        near: ids(world.near(x, y, range)),
        nearest: world.nearest_unit(from_x, from_y, from, accept).map(|place| world.units[place].id),
        around: ids(world.units_around(([x, y], range), second, accept)),
        seek: world.seek_target(database, at, number(&step["seek"]), team).map(|place| world.units[place].id),
    }
}

/// Each unit's sight and scan, after a turn or a look about.
pub fn record(world: &World, index: usize, step: &Value, scans: &mut Vec<Scanned>) {
    if ["turn", "sight", "scan"].iter().all(|key| given(&step[*key]).is_none()) {
        return;
    }
    let units = world.units.iter().map(|unit| {
        UnitScan(unit.id, unit.seen_by, unit.target, unit.enemies.clone(), unit.pick_at.unwrap_or(f64::NAN))
    });
    scans.push(Scanned { step: index, units: units.collect() });
}

fn ids(port: &[u32]) -> String {
    format!("{port:?}")
}

fn reference_ids(reference: &Value) -> String {
    let ids: Vec<u64> = list(reference).iter().map(|id| id.as_u64().unwrap_or(u64::MAX)).collect();
    format!("{ids:?}")
}

pub fn scans(check: &mut Check<'_>, port: &[Scanned], reference: &Value) {
    let reference = list(reference);
    check.number("scan records", port.len() as f64, &Value::from(reference.len()));
    for (port, reference) in port.iter().zip(reference) {
        check.number("scan step", port.step as f64, &reference["step"]);
        let units = list(&reference["units"]);
        check.number("scanned units", port.units.len() as f64, &Value::from(units.len()));
        for (UnitScan(id, seen, target, enemies, pick_at), reference) in port.units.iter().zip(units) {
            check.number("scanned unit", f64::from(*id), &reference[0]);
            check.number("scanned seen by", f64::from(*seen), &reference[1]);
            check.text("scanned target", &optional(*target), &reference[2]);
            check.tally.text(check.case, "scanned enemies", &ids(enemies), &reference_ids(&reference[3]));
            check.number("scanned pick at", *pick_at, &reference[4]);
        }
    }
}

pub fn looks(check: &mut Check<'_>, port: &[Looked], reference: &Value) {
    let reference = list(reference);
    check.number("looks", port.len() as f64, &Value::from(reference.len()));
    for (port, reference) in port.iter().zip(reference) {
        check.tally.text(check.case, "near", &ids(&port.near), &reference_ids(&reference["near"]));
        check.text("nearest", &optional(port.nearest), &reference["nearest"]);
        check.tally.text(check.case, "around", &ids(&port.around), &reference_ids(&reference["around"]));
        check.text("seek", &optional(port.seek), &reference["seek"]);
    }
}

pub fn unit(check: &mut Check<'_>, port: &Unit, reference: &Value) {
    let sight = &reference["sight"];
    check.number("seen by", f64::from(port.seen_by), &sight["seenBy"]);
    check.number("ever seen by", f64::from(port.ever_seen_by), &sight["everSeenBy"]);
    let last_seen: Vec<f64> =
        port.last_seen.iter().flat_map(|seen| [f64::from(seen.team), seen.cell, seen.at]).collect();
    let reference_seen: Vec<Value> = list(&sight["lastSeen"]).iter().flat_map(|row| list(row).to_vec()).collect();
    check.numbers("last seen", &last_seen, &Value::from(reference_seen));
    let spotted: Vec<f64> = port
        .spotted
        .iter()
        .flat_map(|spot| [f64::from(spot.team), spot.cell_x, spot.cell_y, spot.cells, spot.until])
        .collect();
    let reference_spotted: Vec<Value> = list(&sight["spotted"]).iter().flat_map(|row| list(row).to_vec()).collect();
    check.numbers("spotted", &spotted, &Value::from(reference_spotted));
    let scan = &reference["scan"];
    let order = match port.order {
        Order::Idle => None,
        Order::Attack(target) => Some(target),
    };
    check.text("order", &optional(order), &scan["order"]);
    check.tally.text(check.case, "enemies", &ids(&port.enemies), &reference_ids(&scan["enemies"]));
    check.number("pick at", port.pick_at.unwrap_or(f64::NAN), &scan["pickAt"]);
    check.flags("held from fire", &[port.no_opportunity], &Value::from(vec![scan["held"].clone()]));
}

pub fn world(check: &mut Check<'_>, port: &World, reference: &Value) {
    let sight = &reference["sight"];
    check.number("sight timer", port.sight_timer, &sight["timer"]);
    check.number("fog lifted", f64::from(port.fog_lifted), &sight["lifted"]);
    let calm: Vec<String> = port.calm_teams.iter().map(ToString::to_string).collect();
    let reference_calm: Vec<String> = list(&sight["calm"]).iter().map(ToString::to_string).collect();
    check.tally.text(check.case, "calm teams", &format!("{calm:?}"), &format!("{reference_calm:?}"));
    let grid = port.unit_grid.as_ref().map(|grid| {
        let [least_x, most_x, least_y, most_y] =
            grid.span().unwrap_or([f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY]);
        vec![grid.count as f64, grid.hit_reach, least_x, most_x, least_y, most_y]
    });
    match grid {
        Some(grid) => check.numbers("unit grid", &grid, &reference["grid"]),
        None => check.text("unit grid", "null", &reference["grid"]),
    }
}
