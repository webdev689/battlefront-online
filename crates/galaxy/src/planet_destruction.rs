//! Destroying planets (`planetdestruction.js`'s `destroyPlanet`); the ability that does it comes with victory.

use xml::Database;

use crate::corruption::clear_siphon;
use crate::hero_respawn::schedule_hero_respawn;
use crate::record::{GalacticUnit, Galaxy};

/// Destroys a planet (`destroyPlanet`), unless it is destroyed: its garrison, ground structures and structures left
/// from battles die, each hero among them to respawn; its ground base, structure slots, corruption and siphon are
/// gone. Whether it was destroyed. The turn tells the story first, then the battle, the battles, the AI and the
/// client; the reference's `corruptionOwner` of -1 is only saved, and is not kept.
pub fn destroy_planet(galaxy: &mut Galaxy, database: &Database, planet: usize) -> bool {
    if galaxy.planets.get(planet).is_none_or(|at| at.destroyed) {
        return false;
    }
    let at = &galaxy.planets[planet];
    let structures = at.tactical_structures.iter().map(|structure| GalacticUnit {
        kind: structure.kind,
        owner: structure.owner.clone(),
        ..GalacticUnit::default()
    });
    let records: Vec<GalacticUnit> =
        at.garrison.iter().chain(&at.ground_structures).cloned().chain(structures).collect();
    for record in &records {
        schedule_hero_respawn(galaxy, database, (record, planet), (record.owner.as_deref(), None), (0.0, false));
    }
    let at = &mut galaxy.planets[planet];
    at.garrison.clear();
    at.ground_structures.clear();
    at.tactical_structures.clear();
    at.ground_level = Some(0.0);
    at.structure_slots = Some(0.0);
    at.current_corruption = Some(-1);
    clear_siphon(at);
    at.destroyed = true;
    true
}
