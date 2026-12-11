//! Swarms (`reference/space/world-swarms.mjs`): buzz droids used near an enemy, and what makes each unit a swarm.

use serde_json::Value;
use space::{AbilityTarget, Refusal, Unit, World, definitions};
use xml::Database;

use super::check::Check;
use crate::cases::{list, number, whole};

/// Buzz droids used, where the step is one, by a live unit that has them by its place among those, at one of its live
/// enemies by their place among them (none below 0), else at a point about it; the answer kept with the uses.
pub fn take(database: &Database, world: &mut World, step: &Value, uses: &mut Vec<Option<String>>) -> bool {
    if step["buzz"].is_null() {
        return false;
    }
    let has = |unit: &&Unit| {
        let kinds = definitions(database, unit);
        !unit.dead && kinds.iter().take(unit.abilities.len()).any(|ability| ability.kind == "BUZZ_DROIDS")
    };
    let able: Vec<&Unit> = world.units.iter().filter(has).collect();
    let Some(user) = able.get(whole(&step["buzz"]) % able.len().max(1)).copied() else { return true };
    let team = |unit: &Unit| world.player(unit.player).map(|player| player.team);
    let mut enemies = world.units.iter().filter(|other| !other.dead && other.player >= 0 && team(other) != team(user));
    let fit = (number(&step["fit"]) >= 0.0).then(|| whole(&step["fit"]));
    let off = list(&step["off"]);
    let target = fit
        .and_then(|fit| enemies.nth(fit))
        .map_or(AbilityTarget::Point { x: user.x + number(&off[0]), y: user.y + number(&off[1]) }, |enemy| {
            AbilityTarget::Unit(enemy.id)
        });
    let id = user.id;
    uses.push(world.use_ability(database, id, "BUZZ_DROIDS", true, Some(target)).err().map(Refusal::message));
    true
}

/// A unit's swarm: whether it is one, then its reach, damage radius, damages a second and speed.
pub fn unit(check: &mut Check<'_>, port: &Unit, reference: &Value) {
    check.text("swarm", &port.swarm.is_some().to_string(), &Value::from(!reference.is_null()));
    if let Some(swarm) = port.swarm.filter(|_| !reference.is_null()) {
        let numbers = [swarm.chase, swarm.reach, swarm.enemy_damage, swarm.own_damage, swarm.speed];
        check.numbers("swarm", &numbers, reference);
    }
}
