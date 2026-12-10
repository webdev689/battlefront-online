//! Technology levels (`galacticproduction.js`'s `techAdvance`, `setTechLevel` and `unlockBelowTech`): a player's level
//! and the types it unlocks.

use xml::{Database, Object};

use crate::record::{Galaxy, Player};

/// How far building a type advances its owner's technology (`techAdvance`).
#[must_use]
pub fn tech_advance(object: &Object<'_>) -> f64 {
    object.num("Build_Advances_Tech_Level").unwrap_or(0.0)
}

/// Sets a faction's technology level, named in any case, as a whole number between 0 and its most
/// (`setTechLevel`); where `unlock`, the types below it unlock, else none are noted as unlocked. The level, where the
/// faction has a player.
pub fn set_tech_level(galaxy: &mut Galaxy, database: &Database, owner: &str, level: f64, unlock: bool) -> Option<f64> {
    let owner = owner.to_uppercase();
    let player = galaxy.players.iter_mut().find(|player| player.faction.to_uppercase() == owner)?;
    player.tech = js::max(0.0, js::min(player.max_tech, level.trunc()));
    player.tech_unlocked = if unlock { unlock_below_tech(database, player) } else { Vec::new() };
    Some(player.tech)
}

/// Unlocks for a player the types below its technology level that start locked, a slicer may unlock and its faction
/// may build, in the database's order (`unlockBelowTech`). The types unlocked.
pub fn unlock_below_tech(database: &Database, player: &mut Player) -> Vec<String> {
    let mut have: Vec<String> = player.unlocked_types.iter().map(|name| name.to_uppercase()).collect();
    let faction = player.faction.to_uppercase();
    let mut out = Vec::new();
    for object in database.types.iter() {
        let yes = |key: &str| object.bool(key) == Some(true);
        if !yes("Build_Initially_Locked") || !yes("Build_Can_Be_Unlocked_By_Slicer") {
            continue;
        }
        let name = object.name();
        let level = object.num("Tech_Level").unwrap_or(0.0);
        if player.tech.is_nan() || level >= player.tech || have.contains(&name.to_uppercase()) {
            continue;
        }
        if !object.list("Affiliation").iter().any(|named| named.to_uppercase() == faction) {
            continue;
        }
        player.unlocked_types.push(name.to_owned());
        have.push(name.to_uppercase());
        out.push(name.to_owned());
    }
    out
}
