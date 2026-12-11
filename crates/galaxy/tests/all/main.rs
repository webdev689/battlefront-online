//! Each rule through its public functions, on galaxies and databases built here; the expected values are the
//! reference's own.

#![cfg(test)]

mod autoresolve;
mod battles;
mod corruption;
mod destruction;
mod detect;
mod economy;
mod fight;
mod fleets;
mod fog;
mod game;
mod hack;
mod history;
mod invasion;
mod land_setup;
mod landing;
mod layout;
mod leaves;
mod market;
mod merge;
mod obliterate;
mod orbit;
mod orders;
mod orders_story;
mod pending;
mod politics;
mod production;
mod respawn;
mod result;
mod sabotage;
mod sell;
mod settings;
mod setup;
mod simulate;
mod slicer;
mod slots;
mod start;
mod stealth;
mod strategic;
mod victory;

use std::collections::BTreeMap;

use xml::Database;

/// A database of factions and one object file.
pub(crate) fn database(factions: &str, objects: &str) -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", "<GameConstants/>".to_owned()),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("Factions.xml", format!("<Factions>{factions}</Factions>")),
        ("Units.xml", format!("<Units>{objects}</Units>")),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// A type's place among the database's types.
pub(crate) fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap().place()
}
