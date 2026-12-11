//! Data files in memory, read as the game's.

#![cfg(test)]

mod land_tables;
mod objects;
mod parse;
mod skirmish;

use std::collections::BTreeMap;
use xml::{Database, Error};

const CONSTANTS: (&str, &str) = ("GameConstants.xml", "<GameConstants><Max_Players>8</Max_Players></GameConstants>");

/// The database of data files given by their paths under Data/XML.
fn load(files: &[(&str, &str)]) -> Result<Database, Error> {
    let files: BTreeMap<String, Vec<u8>> =
        files.iter().map(|(path, text)| (format!("Data/XML/{path}"), text.as_bytes().to_vec())).collect();
    Database::load(&|path| files.get(path).cloned())
}

/// The database of one object file, `Units.xml`, with the constants and any other files.
fn units(objects: &str, more: &[(&str, &str)]) -> Database {
    let mut files =
        vec![CONSTANTS, ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"), ("Units.xml", objects)];
    files.extend(more);
    load(&files).unwrap()
}
