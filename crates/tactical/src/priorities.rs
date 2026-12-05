//! How much a unit wants each target (`priorities.js`): by the targeting priority set its type names.

use xml::{Database, Object, PrioritySet, PrioritySets};

/// The set a type targets by (`prioritySet`), as its Targeting_Priority_Set names it.
#[must_use]
pub fn priority_set<'a>(sets: &'a PrioritySets, object: &Object<'_>) -> Option<&'a PrioritySet> {
    sets.named(object.str("Targeting_Priority_Set"))
}

/// A target type's rank in a set (`priorityOf`), the lower the sooner attacked: -1 where the set excludes it by type,
/// category or property; else its type's rank, or the lowest of its categories', or of its properties'; infinite
/// where the set ranks none of them.
#[must_use]
pub fn priority_of(database: &Database, set: &PrioritySet, target: &Object<'_>) -> f64 {
    let name = target.name().to_uppercase();
    let categories = database.categories(target);
    let flags = target.str("Property_Flags").split('|');
    let properties: Vec<String> =
        flags.map(|flag| js::trim(flag).to_uppercase()).filter(|flag| !flag.is_empty()).collect();
    if set.never.contains(&name)
        || set.no_categories.iter().any(|category| categories.contains(category))
        || set.no_properties.iter().any(|property| properties.contains(property))
    {
        return -1.0;
    }
    if let Some(&rank) = set.rank.get(&name) {
        return rank;
    }
    // The first of equal ranks is kept, as the reference keeps it, so a rank of 0 and one of -0 fall as there.
    let lowest = |names: &[String]| {
        let ranks = names.iter().filter_map(|name| set.rank.get(name).copied());
        ranks.fold(f64::INFINITY, |lowest, rank| if rank < lowest { rank } else { lowest })
    };
    let by_category = lowest(&categories);
    if by_category < f64::INFINITY { by_category } else { lowest(&properties) }
}
