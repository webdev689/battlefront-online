//! What the space world's comparison takes and compares of special weapons: where the map's objects have them fire
//! from, those placed outside a skirmish where the case asks, a weapon fired and a team given an upgrade; and after the
//! steps, each weapon and where they fire from.

use serde_json::Value;
use space::World;
use xml::Database;

use super::check::{Check, optional, type_name};
use super::{given, integer, text};
use crate::cases::{flag, list, number, whole};

/// Where the map's objects have special weapons fire from, of those named by type (a name the database lacks naming
/// none).
pub fn source(database: &Database, setup: &Value) -> Option<[f64; 3]> {
    let objects = given(&setup["sources"]).map(list).unwrap_or_default().iter().filter_map(|object| {
        let kind = database.object_type(text(&object["type"]))?;
        let z = given(&object["z"]).map_or(0.0, number);
        Some((kind.place(), [number(&object["x"]), number(&object["y"]), z]))
    });
    space::special_weapon_source(database, objects.collect::<Vec<_>>())
}

/// Places the special weapons outside a skirmish where the case asks, as a campaign's battle places its own: a skirmish
/// has placed them as it is set up.
pub fn place(database: &Database, world: &mut World, setup: &Value) {
    if !world.skirmish && given(&setup["placeSpecials"]).is_some_and(flag) {
        world.place_special_weapons(database);
    }
}

/// A step about special weapons: whether the step was one. A weapon fires, by its place among the world's counted
/// round, at a unit or squadron by its place among the world's, or at a live unit that is no pad, of another team than
/// its player's, by its place among them counted round (none where there is none), what it answers kept with the
/// uses'; or a team is given an upgrade by name, as buying one gives it.
pub fn take(database: &Database, world: &mut World, step: &Value, uses: &mut Vec<Option<String>>) -> bool {
    if let Some(at) = given(&step["special"]) {
        if world.special_weapons.is_empty() {
            return true;
        }
        let weapon = whole(at) % world.special_weapons.len();
        let team = |id: i32| world.player(id).map(|player| player.team);
        let mine = team(world.special_weapons[weapon].player);
        let mut others = world.units.iter().filter(|unit| !unit.dead && !unit.is_pad && team(unit.player) != mine);
        let target = if let Some(squad) = given(&step["squad"]) {
            world.squads.get(whole(squad)).map(|squad| squad.id)
        } else if let Some(enemy) = given(&step["enemy"]) {
            let count = others.clone().count();
            others.nth(whole(enemy) % count.max(1)).map(|unit| unit.id)
        } else {
            world.units.get(whole(&step["target"])).map(|unit| unit.id)
        };
        // A number no unit or squadron has, for none.
        uses.push(world.fire_special(database, weapon, target.unwrap_or(u32::MAX)).map(str::to_owned));
    } else if let Some(id) = given(&step["grant"]) {
        let team = world.player(integer(id)).map(|player| player.team);
        if let Some(team) = team.and_then(|team| world.team_mut(team)) {
            team.upgrades.insert(text(&step["upgrade"]).to_owned());
        }
    } else {
        return false;
    }
    true
}

/// Each special weapon and where they fire from, at the end.
pub fn check(check: &mut Check<'_>, database: &Database, world: &World, answer: &Value) {
    match (world.special_weapon_source, given(&answer["specialSource"])) {
        (Some(port), Some(reference)) => check.numbers("special source", &port, reference),
        (port, reference) => check.text(
            "special source",
            if port.is_some() { "given" } else { "null" },
            reference.unwrap_or(&Value::Null),
        ),
    }
    let specials = list(&answer["specials"]);
    check.number("specials", world.special_weapons.len() as f64, &Value::from(specials.len()));
    for (port, reference) in world.special_weapons.iter().zip(specials) {
        check.text("special type", &type_name(database, port.kind), &reference["type"]);
        check.number("special player", f64::from(port.player), &reference["player"]);
        let numbers = [
            port.x,
            port.y,
            port.z,
            port.heading,
            port.fired_at,
            port.ready_at,
            port.left,
            port.next_at,
            port.delay,
            port.index,
            port.action,
        ];
        check.numbers("special", &numbers, &reference["numbers"]);
        check.text("special target", &optional(port.target), &reference["target"]);
        let projectile = port.projectile.map(|projectile| type_name(database, projectile));
        check.text("special projectile", &optional(projectile), &reference["proj"]);
        check.texts("special valid", &port.valid, &reference["valid"]);
    }
}
