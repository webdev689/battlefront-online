//! Each rule through its public functions, on galaxies and databases built here; the expected values are the
//! reference's own.

#![cfg(test)]

mod brain;
mod budget;
mod equations;
mod forces;
mod network;
mod route;
mod space_mind;
mod type_list;

use std::collections::BTreeMap;

use xml::Database;

/// A database of factions, constants and one object file.
pub(crate) fn database(factions: &str, constants: &str, objects: &str) -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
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

/// A unit of a type, of an owner.
pub(crate) fn unit(kind: usize, owner: Option<&str>) -> galaxy::GalacticUnit {
    galaxy::GalacticUnit { kind, owner: owner.map(str::to_owned), ..galaxy::GalacticUnit::default() }
}
