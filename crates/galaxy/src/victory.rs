//! The parts of victory the abilities need before victory itself is ported (`galacticvictory.js`'s `allied`).

use xml::Database;

/// A name as victory compares it: in capitals, untrimmed (`key`).
fn key(name: Option<&str>) -> String {
    name.unwrap_or_default().to_uppercase()
}

/// Whether the second faction is the first's ally (`allied`): named, and the same as the first or among the first's
/// Allies.
#[must_use]
pub(crate) fn allied(database: &Database, a: Option<&str>, b: Option<&str>) -> bool {
    if b.is_none_or(str::is_empty) {
        return false;
    }
    key(a) == key(b)
        || a.filter(|a| !a.is_empty())
            .and_then(|a| database.faction(a))
            .is_some_and(|faction| faction.list("Allies").iter().any(|name| key(Some(name)) == key(b)))
}
