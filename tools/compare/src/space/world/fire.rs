//! What the space world's comparison compares of firing: units held from firing, each hardpoint's target and wait and
//! the own weapon's after each turn, how each unit aims at the end, and every shot launched.

use serde_json::Value;
use space::{Shot, ShotKind, Unit, World};
use xml::Database;

use super::check::{Check, optional};
use crate::cases::{flag, list, whole};

fn given(value: &Value) -> Option<&Value> {
    (!value.is_null()).then_some(value)
}

/// A unit held from firing, or let fire again: whether the step was one.
pub fn take(world: &mut World, step: &Value) -> bool {
    let Some(at) = given(&step["holdFire"]) else { return false };
    if let Some(unit) = world.units.get_mut(whole(at)) {
        unit.hold_fire = flag(&step["held"]);
    }
    true
}

/// A hardpoint's target and wait: its target's number, its cooldown, pulses left and pulse timer.
type Waiting = (Option<u32>, [f64; 3]);

/// Each unit's hardpoints' targets and waits, and its own weapon's, after a turn, with how many shots were launched.
pub struct Fired {
    step: usize,
    units: Vec<(u32, Vec<Waiting>, Option<[f64; 3]>)>,
    shots: usize,
}

/// After a turn.
pub fn record(world: &World, index: usize, step: &Value, fires: &mut Vec<Fired>) {
    if given(&step["turn"]).is_none() {
        return;
    }
    let units = world.units.iter().map(|unit| {
        let hardpoints = unit.hardpoints.iter();
        let waits = hardpoints.map(|hp| (hp.target, [hp.cooldown, hp.pulses_left, hp.pulse_timer])).collect();
        let weapon = unit.own_weapon().map(|weapon| [weapon.cooldown, weapon.pulses_left, weapon.pulse_timer]);
        (unit.id, waits, weapon)
    });
    fires.push(Fired { step: index, units: units.collect(), shots: world.projectiles.len() });
}

pub fn fires(check: &mut Check<'_>, port: &[Fired], reference: &Value) {
    let reference = list(reference);
    check.number("fire records", port.len() as f64, &Value::from(reference.len()));
    for (port, reference) in port.iter().zip(reference) {
        check.number("fire step", port.step as f64, &reference["step"]);
        check.number("fire shots", port.shots as f64, &reference["shots"]);
        let units = list(&reference["units"]);
        check.number("fire units", port.units.len() as f64, &Value::from(units.len()));
        for ((id, waits, weapon), reference) in port.units.iter().zip(units) {
            check.number("fire unit", f64::from(*id), &reference[0]);
            let hardpoints = list(&reference[1]);
            check.number("fire hardpoints", waits.len() as f64, &Value::from(hardpoints.len()));
            for ((target, wait), reference) in waits.iter().zip(hardpoints) {
                check.text("fire target", &optional(*target), &reference[0]);
                check.numbers("fire wait", wait, &Value::from(list(reference)[1..].to_vec()));
            }
            match weapon {
                Some(weapon) => check.numbers("fire weapon", weapon, &reference[2]),
                None => check.text("fire weapon", "null", &reference[2]),
            }
        }
    }
}

fn hardpoint_of(port: Option<(u32, usize)>) -> String {
    port.map_or_else(|| "null".to_owned(), |(unit, which)| format!("[{unit},{which}]"))
}

/// How a unit aims: where it stood as the last two steps began, its own weapon's aim, whether it holds its fire, the
/// hardpoint its attack aims at, and each hardpoint's target, the hardpoint of it, rules, next look and place.
pub fn unit(check: &mut Check<'_>, port: &Unit, reference: &Value) {
    let fire = &reference["fire"];
    match port.history {
        Some([last, before]) => {
            let history: Vec<f64> = last.into_iter().chain(before).collect();
            check.numbers("history", &history, &fire["history"]);
        }
        None => check.text("history", "null", &fire["history"]),
    }
    check.number("aim", port.aim.unwrap_or(f64::NAN), &fire["aim"]);
    check.text("hold fire", &port.hold_fire.to_string(), &fire["holdFire"]);
    check.text("order hardpoint", &hardpoint_of(port.order_hardpoint), &fire["orderHp"]);
    let hardpoints = list(&fire["hardpoints"]);
    check.number("aiming hardpoints", port.hardpoints.len() as f64, &Value::from(hardpoints.len()));
    for (port, reference) in port.hardpoints.iter().zip(hardpoints) {
        check.text("hardpoint target", &optional(port.target), &reference["target"]);
        check.text("hardpoint target hardpoint", &hardpoint_of(port.target_hardpoint), &reference["targetHp"]);
        match port.rules {
            Some(rules) => check.flags("hardpoint rules", &[rules.manual, rules.idle, rules.busy], &reference["rules"]),
            None => check.text("hardpoint rules", "null", &reference["rules"]),
        }
        check.number("hardpoint look at", port.look_at.unwrap_or(f64::NAN), &reference["lookAt"]);
        check.text("hardpoint manual", &optional(port.manual), &reference["manual"]);
        check.numbers("hardpoint local", &port.local, &reference["local"]);
    }
}

fn shot(check: &mut Check<'_>, database: &Database, world: &World, port: &Shot, reference: &Value) {
    let row = &world.shots[port.row];
    check.number("shot id", row.id as f64, &reference["id"]);
    let name = database.types.at(port.projectile).map_or("none", |kind| kind.name());
    check.text("shot projectile", name, &reference["def"]);
    check.number("shot category", f64::from(port.category as u8), &reference["cat"]);
    check.text("shot target", &port.target.to_string(), &reference["target"]);
    let aimed = port.target_hardpoint.map(|which| (port.target, which));
    check.text("shot target hardpoint", &hardpoint_of(aimed), &reference["targetHp"]);
    check.text("shot team", &port.team.to_string(), &reference["team"]);
    check.text("shot owner", &port.owner.to_string(), &reference["owner"]);
    check.text("shot from", &optional(port.from), &reference["from"]);
    check.text("shot damage type", &port.damage_type, &reference["damageType"]);
    let kind = match row.kind {
        ShotKind::Plain => "plain",
        ShotKind::General => "general",
    };
    let given = &reference["row"];
    check.text("shot kind", kind, &given["kind"]);
    check.text("shot row team", &optional(row.team), &given["team"]);
    check.flags("shot row flags", &[row.dead, row.hidden, row.homing()], &given["flags"]);
    let numbers = [row.x, row.y, row.z, row.vx, row.vy, row.vz, row.age, row.flown, row.speed, row.reach, row.life];
    check.numbers("shot row", &numbers, &given["numbers"]);
    check.flags("shot flags", &[port.shields, port.hull, port.homing], &reference["flags"]);
    let [offset_x, offset_y, offset_z] = port.offset;
    let [start_x, start_y, start_z] = port.start;
    let [aim_x, aim_y, aim_z] = port.aim;
    let numbers = [
        offset_x,
        offset_y,
        offset_z,
        start_x,
        start_y,
        start_z,
        aim_x,
        aim_y,
        aim_z,
        port.fall,
        port.damage,
        port.mult,
        port.blast_range,
        port.blast_damage,
        port.turn,
        port.scan,
    ];
    check.numbers("shot", &numbers, &reference["numbers"]);
    match &port.path {
        Some(path) => {
            let total = path.total();
            let (third, _) = path.at(total / 3.0);
            let (two_thirds, _) = path.at(total * 2.0 / 3.0);
            let numbers: Vec<f64> = std::iter::once(total).chain(third).chain(two_thirds).collect();
            check.numbers("shot path", &numbers, &reference["path"]);
        }
        None => check.text("shot path", "null", &reference["path"]),
    }
}

/// Every shot launched, in the order fired.
pub fn shots(check: &mut Check<'_>, database: &Database, world: &World, reference: &Value) {
    let reference = list(reference);
    check.number("shots", world.projectiles.len() as f64, &Value::from(reference.len()));
    for (port, reference) in world.projectiles.iter().zip(reference) {
        shot(check, database, world, port, reference);
    }
}
