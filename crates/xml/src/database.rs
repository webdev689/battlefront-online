//! The object database (the reference's `db` and `loadGameData` in `gamedata.js`): every object type, hardpoint,
//! sound event, faction and music event the game's data files name, its constants, its armour table and its object
//! categories, read in the reference's order.

use crate::node::Node;
use crate::object::{Object, Record, Table};
use crate::parse::parse;
use indexmap::IndexMap;
use js::{parse_big_int, parse_float, trim};
use std::collections::BTreeMap;

/// Where the data files lie.
pub(crate) const FOLDER: &str = "Data/XML/";
/// The faction files read when FactionFiles.xml names none.
const FACTION_FILES: [&str; 2] = ["Factions.xml", "Expansion_Factions.xml"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// GameConstants.xml is missing or holds no element: the game cannot run without its constants.
    NoConstants,
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Data/XML/GameConstants.xml is missing or holds no element")
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone)]
pub struct Database {
    pub types: Table,
    pub hardpoints: Table,
    pub sfx: Table,
    pub factions: Table,
    pub music: Table,
    /// GameConstants.xml, as the one object of its table.
    constants: Table,
    /// Damage against armour, by `DAMAGE|ARMOR` in capitals.
    armor: BTreeMap<String, f64>,
    /// Each object category's bits, by name in capitals, in the order the enumeration gives them.
    categories: IndexMap<String, i128>,
    /// Each type's place by the CRC-32 of its name in capitals, the last of a CRC kept.
    by_crc: BTreeMap<u32, usize>,
}

impl Database {
    /// Reads every data file through `read`, which gives a file's bytes by its path in the game's files, or `None`
    /// when there is no such file. A missing file is passed over, as the reference passes it, but for the constants.
    pub fn load(read: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Self, Error> {
        let text = |file: &str| read(&format!("{FOLDER}{file}")).map(|bytes| parse(&bytes));
        let mut db = Self {
            types: Table::default(),
            hardpoints: Table::default(),
            sfx: Table::default(),
            factions: Table::default(),
            music: Table::default(),
            constants: Table::default(),
            armor: BTreeMap::new(),
            categories: IndexMap::new(),
            by_crc: BTreeMap::new(),
        };

        let mut variants = Vec::new();
        for file in file_list(read, "GameObjectFiles.xml") {
            for record in text(&file).map(records).unwrap_or_default() {
                let variant = record.own("Variant_Of_Existing_Type").is_some();
                let at = db.types.insert(record);
                if variant {
                    variants.push((at, variants.len()));
                }
            }
        }
        // A record replaced after it was read is no longer the one at its place: only the last of a name is linked.
        link_variants(&mut db.types, &variants);
        db.by_crc = db.types.iter().map(|object| (crc32(&object.name().to_uppercase()), object.place())).collect();

        // Mods derive hardpoints with Variant_Of_Existing_Type too; unlinked, they would lose health, type and weapons.
        let mut variants = Vec::new();
        for file in file_list(read, "HardPointDataFiles.xml") {
            for record in text(&file).map(records).unwrap_or_default() {
                let variant = record.own("Variant_Of_Existing_Type").is_some();
                let at = db.hardpoints.insert(record);
                if variant {
                    variants.push((at, variants.len()));
                }
            }
        }
        link_variants(&mut db.hardpoints, &variants);

        for file in file_list(read, "SFXEventFiles.xml") {
            for record in text(&file).map(records).unwrap_or_default() {
                db.sfx.insert(record);
            }
        }
        for at in 0..db.sfx.len() {
            let preset = db.sfx.at(at).map(|event| event.str("Use_Preset").to_uppercase()).unwrap_or_default();
            let parent = db.sfx.get(&preset).map(|preset| preset.place());
            db.sfx.set_parent(at, parent);
        }

        let constants = text("GameConstants.xml").and_then(|mut root| children(&mut root).into_iter().next());
        let mut record = Record::named("GameConstants".to_owned(), "GameConstants".to_owned());
        for value in children(&mut constants.ok_or(Error::NoConstants)?) {
            record.push(value.tag.to_lowercase(), trim(&value.text).to_owned());
        }
        db.constants.insert(record);
        let rows = db.constants().tuples("Damage_To_Armor_Mod");
        let armor = rows.iter().filter_map(|row| match row.as_slice() {
            [damage, armor, rest @ ..] => {
                let factor = rest.first().map_or(f64::NAN, |factor| parse_float(factor));
                Some((format!("{damage}|{armor}").to_uppercase(), factor))
            }
            _ => None,
        });
        db.armor = armor.collect();

        let mut factions = file_list(read, "FactionFiles.xml");
        if factions.is_empty() {
            factions = FACTION_FILES.map(String::from).to_vec();
        }
        for file in factions {
            for record in text(&file).map(records).unwrap_or_default() {
                db.factions.insert(record);
            }
        }
        let categories =
            text("Enum/GameObjectCategoryType.xml").and_then(|mut root| children(&mut root).into_iter().next());
        for category in categories.map(|mut list| children(&mut list)).unwrap_or_default() {
            if let Some(bits) = parse_big_int(&category.text) {
                db.categories.insert(category.tag.to_uppercase(), bits);
            }
        }
        for record in text("MusicEvents.xml").map(records).unwrap_or_default() {
            db.music.insert(record);
        }
        Ok(db)
    }

    /// An object type by name, trimmed and in any case.
    pub fn object_type(&self, name: &str) -> Option<Object<'_>> {
        self.types.get(name)
    }

    /// An object type by the CRC-32 of its name in capitals, as saves and logs name them.
    pub fn type_by_crc(&self, crc: u32) -> Option<Object<'_>> {
        self.by_crc.get(&crc).and_then(|&at| self.types.at(at))
    }

    pub fn hardpoint(&self, name: &str) -> Option<Object<'_>> {
        self.hardpoints.get(name)
    }

    pub fn faction(&self, name: &str) -> Option<Object<'_>> {
        self.factions.get(name)
    }

    pub fn constants(&self) -> Object<'_> {
        self.constants.at(0).unwrap_or_else(|| unreachable!("a database is only made with its constants"))
    }

    /// How much of a damage type's damage an armour type takes: 1 unless the constants say otherwise.
    pub fn damage_mod(&self, damage: &str, armor: &str) -> f64 {
        self.armor.get(&format!("{damage}|{armor}").to_uppercase()).copied().unwrap_or(1.0)
    }

    /// Whether the categories' enumeration was read.
    pub fn has_categories(&self) -> bool {
        !self.categories.is_empty()
    }

    /// A category's bits, by name trimmed and in any case; 0 for no category.
    pub fn category_mask(&self, name: &str) -> i128 {
        self.categories.get(&trim(name).to_uppercase()).copied().unwrap_or(0)
    }

    /// Whether every name of a task force line is an object category, so the line names categories rather than
    /// types: the game reads it this way round, so a mod's object called Corvette does not hide the category.
    pub fn is_category_list(&self, names: &[&str]) -> bool {
        !self.categories.is_empty() && !names.is_empty() && names.iter().all(|name| self.category_mask(name) != 0)
    }

    /// An object's categories: those its CategoryMask names, then every category sharing a bit with them, in the
    /// enumeration's order.
    pub fn categories(&self, object: &Object<'_>) -> Vec<String> {
        let mut found = object.own_categories();
        let bits = found.iter().fold(0, |bits, name| bits | self.categories.get(name).copied().unwrap_or(0));
        if bits != 0 {
            for (name, &mask) in &self.categories {
                if mask & bits != 0 && !found.contains(name) {
                    found.push(name.clone());
                }
            }
        }
        found
    }
}

/// The files a list file of the data folder names (`loadFileList`): the text of each `File` element, at any depth.
pub fn file_list(read: &dyn Fn(&str) -> Option<Vec<u8>>, list: &str) -> Vec<String> {
    let mut files = Vec::new();
    let Some(bytes) = read(&format!("{FOLDER}{list}")) else { return files };
    let root = parse(&bytes);
    // The reference's walk, in its order, with a stack of its own: a file can nest deeper than the stack goes.
    let mut pending: Vec<&Node> = root.children.iter().rev().collect();
    while let Some(node) = pending.pop() {
        if node.tag.to_lowercase() == "file" {
            files.push(trim(&node.text).to_owned());
        } else {
            pending.extend(node.children.iter().rev());
        }
    }
    files
}

/// A node's children, taken from it.
fn children(node: &mut Node) -> Vec<Node> {
    core::mem::take(&mut node.children)
}

/// The objects of a data file: each element, inside each top-level element, that has a `Name`.
pub fn records(mut root: Node) -> Vec<Record> {
    let mut found = Vec::new();
    for mut group in children(&mut root) {
        for node in children(&mut group) {
            if let Some(name) = node.attr("Name").filter(|name| !name.is_empty()).map(str::to_owned) {
                found.push(Record::read(node, name));
            }
        }
    }
    found
}

/// Links each variant to the object it names, in the order read, refusing a link that would make a loop. `variants`
/// holds each variant's place and the order it was read; a place a later record took is linked for that record only.
fn link_variants(table: &mut Table, variants: &[(usize, usize)]) {
    let mut last = BTreeMap::new();
    for &(at, order) in variants {
        last.insert(at, order);
    }
    for &(at, order) in variants {
        if last.get(&at) != Some(&order) {
            continue;
        }
        // Its own value only: its parent is not yet linked.
        let named = table.at(at).map(|variant| variant.str("Variant_Of_Existing_Type").to_owned()).unwrap_or_default();
        let parent = table.get(&named).map(|parent| parent.place());
        table.set_parent(at, parent);
    }
}

/// The CRC-32 the reference names types by: of each UTF-16 unit's low byte.
pub fn crc32(text: &str) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for unit in text.encode_utf16() {
        let mut byte = (crc ^ u32::from(unit)) & 0xff;
        for _ in 0..8 {
            byte = if byte & 1 == 1 { (byte >> 1) ^ 0xedb8_8320 } else { byte >> 1 };
        }
        crc = (crc >> 8) ^ byte;
    }
    crc ^ 0xffff_ffff
}
