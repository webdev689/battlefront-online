//! What a conquest brings to its battles, which the galaxy and both battles read alike: what kind of force a type is
//! (`galaxy.js`'s `forceKind`), the transport a company crosses space in (`invasion.js`'s `companyTransport`), and the
//! upgrades a side is given free (`planetabilities.js`'s `giveFreeUpgrades`).

use js::trim;
use xml::{Database, Object};

/// What a type becomes when placed (`forceKind`), by the first of its behaviours in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForceKind {
    /// A ground base, which placing passes over.
    Skip,
    Station,
    GroundStructure,
    OrbitalStructure,
    Company,
    Squadron,
    Starship,
}

const FORCE_KINDS: [(&str, ForceKind); 7] = [
    ("DUMMY_GROUND_BASE", ForceKind::Skip),
    ("DUMMY_STAR_BASE", ForceKind::Station),
    ("DUMMY_GROUND_STRUCTURE", ForceKind::GroundStructure),
    ("DUMMY_ORBITAL_STRUCTURE", ForceKind::OrbitalStructure),
    ("DUMMY_GROUND_COMPANY", ForceKind::Company),
    ("DUMMY_SPACE_FIGHTER_SQUADRON", ForceKind::Squadron),
    ("DUMMY_STARSHIP", ForceKind::Starship),
];

/// What a type becomes when placed (`forceKind`): none where its Behavior names no kind.
#[must_use]
pub fn force_kind(object: &Object<'_>) -> Option<ForceKind> {
    let behaviours: Vec<String> = object.list("Behavior").into_iter().map(str::to_uppercase).collect();
    FORCE_KINDS.iter().find(|(flag, _)| behaviours.iter().any(|behaviour| behaviour == flag)).map(|(_, kind)| *kind)
}

/// The transport that carries a company in space: its first Company_Transport_Unit (`companyTransport`).
#[must_use]
pub fn company_transport(database: &Database, company: Option<usize>) -> Option<usize> {
    let kind = database.types.at(company?)?;
    let name = kind.list("Company_Transport_Unit").first().copied()?;
    database.object_type(name).map(|object| object.place())
}

/// The upgrades a faction may be owed for free (`giveFreeUpgrades`'s heads): each named type that is the first of its
/// line and the faction's own, with the types of its line in order, to the end or to one met before.
#[must_use]
pub fn free_upgrade_lines(database: &Database, names: &[&str], faction: &str) -> Vec<(usize, Vec<usize>)> {
    let key = |name: &str| trim(name).to_uppercase();
    let mut lines = Vec::new();
    for name in names {
        let Some(head) = database.object_type(name) else { continue };
        let ours = head.list("Affiliation").iter().any(|named| key(named) == key(faction));
        if !ours || !trim(head.str("Previous_Upgrade_Level_Type")).is_empty() {
            continue;
        }
        let mut line = Vec::new();
        let mut level = Some(head);
        while let Some(at) = level.filter(|at| !line.contains(&at.place())) {
            line.push(at.place());
            level = database.object_type(trim(at.str("Next_Upgrade_Level_Type")));
        }
        lines.push((head.place(), line));
    }
    lines
}

/// Gives a faction the upgrades it is owed for free (`giveFreeUpgrades`): each named type that is the first of its
/// line and the faction's own, unless it holds that type or any later in the line, asked as each is reached.
pub fn give_free_upgrades(
    database: &Database,
    names: &[&str],
    faction: &str,
    mut has: impl FnMut(usize) -> bool,
    mut give: impl FnMut(usize),
) {
    for (head, line) in free_upgrade_lines(database, names, faction) {
        if !line.into_iter().any(&mut has) {
            give(head);
        }
    }
}
