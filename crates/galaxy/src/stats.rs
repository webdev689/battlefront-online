//! A planet's values as a campaign may override them (`planetstats.js`): its credit value, political control, largest
//! space station and ground structure slots, each the campaign's or story's where set, else its type's.

use xml::Database;

use crate::record::Planet;

fn type_number(database: &Database, planet: &Planet, key: &str, default: f64) -> f64 {
    database.types.at(planet.kind).and_then(|kind| kind.num(key)).unwrap_or(default)
}

/// `planetCreditValue`.
#[must_use]
pub fn planet_credit_value(database: &Database, planet: &Planet) -> f64 {
    planet.stat_credit_value.unwrap_or_else(|| type_number(database, planet, "Planet_Credit_Value", 0.0))
}

/// `planetPolitics`.
#[must_use]
pub fn planet_politics(database: &Database, planet: &Planet) -> f64 {
    planet.stat_political.unwrap_or_else(|| type_number(database, planet, "Political_Control", 0.0))
}

/// `planetMaxStarbase`, 5 where the type gives none unless another fallback is asked for.
#[must_use]
pub fn planet_max_starbase(database: &Database, planet: &Planet, fallback: f64) -> f64 {
    planet.stat_max_starbase.unwrap_or_else(|| type_number(database, planet, "Max_Space_Base", fallback))
}

/// `planetMaxGroundSlots`, 3 where the type gives none unless another fallback is asked for. A destroyed planet's
/// slots are set to 0.
#[must_use]
pub fn planet_max_ground_slots(database: &Database, planet: &Planet, fallback: f64) -> f64 {
    planet.structure_slots.unwrap_or_else(|| type_number(database, planet, "Special_Structures_Land", fallback))
}
