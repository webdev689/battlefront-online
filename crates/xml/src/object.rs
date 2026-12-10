//! The game's objects (the reference's `ObjType` and `readObjects` in `gamedata.js`): each named element of a data
//! file, its values by tag, the elements it holds, and the object it is a variant of.

use crate::node::Node;
use indexmap::IndexMap;
use js::{finite, is_space, parse_float, trim};

/// One object as its file gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub tag: String,
    pub name: String,
    /// Each value of a tag holding text, trimmed, by the tag in small letters, in the order first written.
    values: IndexMap<String, Vec<String>>,
    /// Each element of a tag holding elements, by the tag in small letters.
    blocks: IndexMap<String, Vec<Node>>,
    /// The record whose values this one takes where it has none, by its place in the table.
    parent: Option<usize>,
}

impl Record {
    /// An element's values and blocks. A block that wraps a value list in one more copy of its own tag (as Thrawn's
    /// Revenge does for the Eclipse: `<HardPoints><HardPoints>HP_A, HP_B</HardPoints></HardPoints>`) gives the list
    /// as values too, as the game reads it.
    pub(crate) fn read(mut node: Node, name: String) -> Self {
        let mut record = Self::named(core::mem::take(&mut node.tag), name);
        for child in core::mem::take(&mut node.children) {
            let key = child.tag.to_lowercase();
            if child.children.is_empty() {
                record.values.entry(key).or_default().push(trim(&child.text).to_owned());
                continue;
            }
            for inner in child.all(&key).filter(|inner| inner.children.is_empty() && !trim(&inner.text).is_empty()) {
                record.values.entry(key.clone()).or_default().push(trim(&inner.text).to_owned());
            }
            record.blocks.entry(key).or_default().push(child);
        }
        record
    }

    pub(crate) fn named(tag: String, name: String) -> Self {
        Self { tag, name, values: IndexMap::new(), blocks: IndexMap::new(), parent: None }
    }

    pub(crate) fn push(&mut self, key: String, value: String) {
        self.values.entry(key).or_default().push(value);
    }

    pub(crate) fn push_block(&mut self, key: String, block: Node) {
        self.blocks.entry(key).or_default().push(block);
    }

    /// This record's own values of a tag, without its parent's.
    pub fn own(&self, key: &str) -> Option<&[String]> {
        self.values.get(&key.to_lowercase()).map(Vec::as_slice)
    }

    /// This record's own elements of a tag holding elements, without its parent's.
    pub fn own_blocks(&self, key: &str) -> &[Node] {
        self.blocks.get(&key.to_lowercase()).map_or(&[], Vec::as_slice)
    }

    /// This record's own values, by tag in small letters, in the order first written.
    pub fn own_values(&self) -> impl Iterator<Item = (&str, &[String])> {
        self.values.iter().map(|(key, values)| (key.as_str(), values.as_slice()))
    }
}

/// Objects by name in capitals, in the order their names were first read: a later object of a name replaces the
/// earlier in its place, as the reference's maps keep them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Table {
    records: IndexMap<String, Record>,
}

impl Table {
    /// Adds a record, replacing one of its name; its place.
    pub(crate) fn insert(&mut self, record: Record) -> usize {
        let key = record.name.to_uppercase();
        match self.records.get_index_of(&key) {
            Some(at) => {
                self.records[at] = record;
                at
            }
            None => self.records.insert_full(key, record).0,
        }
    }

    /// The place of a name, trimmed and in any case, as the reference looks names up.
    pub fn place(&self, name: &str) -> Option<usize> {
        self.records.get_index_of(&trim(name).to_uppercase())
    }

    /// An object by name, trimmed and in any case. An empty name finds none.
    pub fn get(&self, name: &str) -> Option<Object<'_>> {
        if name.is_empty() {
            return None;
        }
        self.place(name).map(|at| Object { table: self, at })
    }

    pub fn at(&self, at: usize) -> Option<Object<'_>> {
        (at < self.records.len()).then_some(Object { table: self, at })
    }

    pub fn iter(&self) -> impl Iterator<Item = Object<'_>> {
        (0..self.records.len()).map(|at| Object { table: self, at })
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Makes `parent` the record's parent, unless the record is among `parent`'s own parents.
    pub(crate) fn set_parent(&mut self, at: usize, parent: Option<usize>) {
        let mut chain = parent;
        while let Some(above) = chain {
            if above == at {
                self.records[at].parent = None;
                return;
            }
            chain = self.records[above].parent;
        }
        self.records[at].parent = parent;
    }
}

/// An object as the rules read it: its own values first, then those of the object it is a variant of, and on up.
#[derive(Debug, Clone, Copy)]
pub struct Object<'a> {
    table: &'a Table,
    at: usize,
}

impl PartialEq for Object<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.table, other.table) && self.at == other.at
    }
}

impl<'a> Object<'a> {
    pub fn record(&self) -> &'a Record {
        &self.table.records[self.at]
    }

    pub fn place(&self) -> usize {
        self.at
    }

    pub fn tag(&self) -> &'a str {
        &self.record().tag
    }

    pub fn name(&self) -> &'a str {
        &self.record().name
    }

    pub fn parent(&self) -> Option<Object<'a>> {
        self.record().parent.map(|at| Object { table: self.table, at })
    }

    /// Every value of a tag: this object's own, or else the nearest parent's.
    pub fn raw(&self, key: &str) -> Option<&'a [String]> {
        let key = key.to_lowercase();
        let mut object = Some(*self);
        while let Some(found) = object {
            if let Some(values) = found.record().values.get(&key) {
                return Some(values);
            }
            object = found.parent();
        }
        None
    }

    /// Whether a tag holds any value that is not empty.
    pub fn has(&self, key: &str) -> bool {
        self.raw(key).is_some_and(|values| values.iter().any(|value| !value.is_empty()))
    }

    /// The last value of a tag, or `""`.
    pub fn str(&self, key: &str) -> &'a str {
        self.raw(key).and_then(<[String]>::last).map_or("", String::as_str)
    }

    /// The number a tag's last value starts with, when finite. The two base levels a unit needs are read as the game
    /// reads them ([`Object::base_levels`]).
    pub fn num(&self, key: &str) -> Option<f64> {
        let number = match key {
            "Required_Ground_Base_Level" => self.base_levels().0,
            "Required_Star_Base_Level" => self.base_levels().1,
            _ => parse_float(self.str(key)),
        };
        finite(number)
    }

    /// A tag's last value as yes or no: `yes`, `true` or `1` in any case is yes; `None` when there is no value.
    pub fn bool(&self, key: &str) -> Option<bool> {
        let value = self.str(key).to_lowercase();
        (!value.is_empty()).then_some(matches!(value.as_str(), "yes" | "true" | "1"))
    }

    /// Every word of every value of a tag, split at white space, commas and bars.
    pub fn list(&self, key: &str) -> Vec<&'a str> {
        let split = |character: char| is_space(character) || matches!(character, ',' | '|');
        let values = self.raw(key).unwrap_or_default();
        values.iter().flat_map(|value| value.split(split)).filter(|word| !word.is_empty()).collect()
    }

    /// Each value of a tag that holds anything, split at commas, each part trimmed and the empty ones left out.
    pub fn tuples(&self, key: &str) -> Vec<Vec<&'a str>> {
        let values = self.raw(key).unwrap_or_default();
        let rows = values.iter().map(|value| value.split(',').map(trim).filter(|part| !part.is_empty()).collect());
        rows.filter(|row: &Vec<&str>| !row.is_empty()).collect()
    }

    /// The numbers of a tag's last value, split at white space and commas; `None` when there are none. A part that is
    /// no number is NaN, as the reference reads it.
    pub fn vec(&self, key: &str) -> Option<Vec<f64>> {
        let parts = self.str(key).split(|character: char| is_space(character) || character == ',');
        let numbers: Vec<f64> = parts.filter(|part| !part.is_empty()).map(parse_float).collect();
        (!numbers.is_empty()).then_some(numbers)
    }

    /// The elements of a tag that holds elements: this object's own, or else the nearest parent's.
    pub fn sub(&self, key: &str) -> &'a [Node] {
        let key = key.to_lowercase();
        let mut object = Some(*self);
        while let Some(found) = object {
            if let Some(blocks) = found.record().blocks.get(&key) {
                return blocks;
            }
            object = found.parent();
        }
        &[]
    }

    /// Its behaviours, land and space, in capitals, each once.
    pub fn behaviors(&self) -> Vec<String> {
        let words = self.list("Behavior").into_iter().chain(self.list("SpaceBehavior"));
        once_each(words.map(str::to_uppercase))
    }

    /// The categories its own CategoryMask names, in capitals, each once.
    pub fn own_categories(&self) -> Vec<String> {
        once_each(self.list("CategoryMask").into_iter().map(str::to_uppercase))
    }

    /// Whether its Property_Flags name a property, in any case.
    pub fn has_property(&self, name: &str) -> bool {
        let wanted = trim(name).to_uppercase();
        let flags = self.str("Property_Flags").split('|').map(|flag| trim(flag).to_uppercase());
        flags.filter(|flag| !flag.is_empty()).any(|flag| flag == wanted)
    }

    /// The ground and space base levels it needs to be built, as the game reads them: an object that can be bought,
    /// is no named hero and no ground structure, and gives no base level of its own, needs a ground base level of 1
    /// when it names neither, and no space level when it names a ground one. NaN where a level is not a number.
    pub fn base_levels(&self) -> (f64, f64) {
        let number = |key: &str| parse_float(self.str(key));
        let (mut ground, mut star) = (number("Required_Ground_Base_Level"), number("Required_Star_Base_Level"));
        let cost = number("Build_Cost_Credits");
        let behaviours = self.str("Behavior").split(|character: char| is_space(character) || character == ',');
        let structure = behaviours.map(str::to_uppercase).any(|word| word == "DUMMY_GROUND_STRUCTURE");
        let named = matches!(trim(self.str("Is_Named_Hero")).to_lowercase().as_str(), "yes" | "true" | "1");
        // NaN is not above 0, as in the reference.
        let above_zero = |number: f64| number > 0.0;
        if !above_zero(number("Base_Level")) && (cost > 0.0 || cost == -1.0) && !named && !structure {
            if !above_zero(ground) && !above_zero(star) {
                ground = 1.0;
            } else if above_zero(ground) {
                star = 0.0;
            }
        }
        (ground, star)
    }
}

/// Each word once, in the order first met.
fn once_each(words: impl Iterator<Item = String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for word in words {
        if !kept.contains(&word) {
            kept.push(word);
        }
    }
    kept
}
