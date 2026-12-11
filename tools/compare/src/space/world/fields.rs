//! Fields (`reference/space/world-fields.mjs`): the map's fields made as the page makes them, the world's fields, what
//! units' turns among them left on each unit, and whether one harms each unit and squadron and where each would stand
//! clear of them.

use serde_json::Value;
use space::{MoveOptions, Squad, Unit, World, field_of};
use xml::Database;

use super::check::Check;
use crate::cases::{list, number, whole};

/// A value the setup may leave out, as JSON leaves out a number that is not one.
fn given(value: &Value) -> Option<&Value> {
    (!value.is_null()).then_some(value)
}

/// The map's fields, made from the setup's types, places and scales as the page makes them (`addField`), those of a
/// type the database lacks left out.
pub fn setup(database: &Database, value: &Value) -> Vec<paths::Field> {
    let made = list(&value["fields"]).iter().filter_map(|field| {
        let kind = database.object_type(field["type"].as_str().unwrap_or(""))?;
        let scale = given(&field["scale"]).map_or(f64::NAN, number);
        field_of(&kind, number(&field["x"]), number(&field["y"]), scale)
    });
    made.collect()
}

/// A field set down over a unit, by its place or the first standing that asteroids harm (-1), and the unit sent off,
/// where the step is one. Whether it was.
pub fn take(database: &Database, world: &mut World, step: &Value) -> bool {
    let Some(at) = given(&step["fieldAt"]) else { return false };
    let unit = if number(at) < 0.0 {
        world.units.iter().find(|unit| !unit.dead && unit.asteroid_damage)
    } else {
        world.units.get(whole(at))
    };
    let kind = database.object_type(step["type"].as_str().unwrap_or(""));
    if let (Some(unit), Some(kind)) = (unit, kind)
        && let Some(field) = field_of(&kind, unit.x, unit.y, number(&step["scale"]))
    {
        world.fields.push(field);
    }
    if let (Some(unit), Some(go)) = (unit, given(&step["go"])) {
        let go = list(go);
        let (id, at) = (unit.id, [unit.x + number(&go[0]), unit.y + number(&go[1])]);
        world.order_move(database, &[id], at, MoveOptions::default());
    }
    true
}

/// The world's fields, against the reference's.
pub fn world(check: &mut Check<'_>, world: &World, reference: &Value) {
    let fields = list(reference);
    check.number("fields", world.fields.len() as f64, &Value::from(fields.len()));
    for (port, reference) in world.fields.iter().zip(fields) {
        let given = list(reference);
        check.numbers("field", &[port.x, port.y, port.radius], &Value::from(given[..3].to_vec()));
        check.flags("field kinds", &[port.asteroid, port.nebula, port.ion], &Value::from(given[3..].to_vec()));
    }
}

/// Where a unit or squadron would stand clear of the fields from a point, for each kind of field it may pass.
fn clear(check: &mut Check<'_>, world: &World, id: u32, at: [f64; 2], passes: &[u32], reference: &Value) {
    let points = list(reference);
    check.number("clear points", passes.len() as f64, &Value::from(points.len()));
    for (&through, reference) in passes.iter().zip(points) {
        check.numbers("clear of fields", &world.clear_of(id, at, through), reference);
    }
}

/// What a unit's turns among the fields left on it, whether one harms it where it stands, and where it would stand
/// clear of them from beside it.
pub fn unit(check: &mut Check<'_>, world: &World, port: &Unit, reference: &Value) {
    let fields = port.fields;
    let flags = [fields.asteroids, fields.nebula, fields.ion, world.in_hazard(port.id)];
    check.flags("unit in fields", &flags, &reference["flags"]);
    let numbers = [
        fields.timer.unwrap_or(f64::NAN),
        fields.ability_lock,
        fields.ion_storm_at,
        fields.shown_at.unwrap_or(f64::NAN),
    ];
    check.numbers("unit fields", &numbers, &reference["numbers"]);
    clear(check, world, port.id, [port.x + 120.0, port.y - 60.0], &[0, 4, 8, 28], &reference["clear"]);
}

/// Whether a field harms a squadron where it stands, and where it would stand clear of them from beside it.
pub fn squad(check: &mut Check<'_>, world: &World, port: &Squad, reference: &Value) {
    check.text("squad in hazard", &world.in_hazard(port.id).to_string(), &reference["hazard"]);
    clear(check, world, port.id, [port.x - 90.0, port.y + 40.0], &[0, 4], &reference["clear"]);
}
