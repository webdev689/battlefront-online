//! Targeting priority sets (`loadPrioritySets` in `priorities.js`): for each named set, how much its units want each
//! target type, category and property, and what they never attack.

use std::collections::{BTreeMap, BTreeSet};

use js::{is_space, parse_float, trim};

use crate::node::Node;
use crate::parse::parse;

const FOLDER: &str = "Data/XML/";
const HARD_POINT: &str = "HARD_POINT_";

/// A targeting priority set. Names are in capitals, and hardpoints' without their `HARD_POINT_`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PrioritySet {
    /// Each type, category or property's rank: the lower, the sooner attacked.
    pub rank: BTreeMap<String, f64>,
    /// Types never attacked.
    pub never: BTreeSet<String>,
    pub no_categories: Vec<String>,
    pub no_properties: Vec<String>,
    /// Hardpoint kinds aimed at first, in order.
    pub hard_points: Vec<String>,
    pub no_hard_points: BTreeSet<String>,
}

/// Every priority set in the files TargetingPrioritySetFiles.xml names, by its name in capitals; a later set of a name
/// takes an earlier one's place.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PrioritySets(BTreeMap<String, PrioritySet>);

impl PrioritySets {
    /// The sets of the data folder; none from a file missing.
    pub fn load(read: &dyn Fn(&str) -> Option<Vec<u8>>) -> Self {
        let read_tree = |path: &str| read(&format!("{FOLDER}{path}")).map(|bytes| parse(&bytes)).unwrap_or_default();
        let mut files = Vec::new();
        list_files(&read_tree("TargetingPrioritySetFiles.xml"), &mut files);
        let mut sets = BTreeMap::new();
        for file in files {
            gather(&read_tree(&file), &mut sets);
        }
        Self(sets)
    }

    /// A set by its name, in any case, spacing around it aside (`namedSet`).
    #[must_use]
    pub fn named(&self, name: &str) -> Option<&PrioritySet> {
        self.0.get(&trim(name).to_uppercase())
    }
}

/// Each element of a tree, the reference's walk in its order: each before its children, with a stack of its own, as
/// a file can nest deeper than the stack goes.
fn each(root: &Node) -> impl Iterator<Item = &Node> {
    let mut pending = vec![root];
    core::iter::from_fn(move || {
        let node = pending.pop()?;
        pending.extend(node.children.iter().rev());
        Some(node)
    })
}

/// Each `File` element's text, at any depth, inside other `File` elements too.
fn list_files(node: &Node, files: &mut Vec<String>) {
    files.extend(each(node).filter(|node| node.tag.to_lowercase() == "file").map(|node| trim(&node.text).to_owned()));
}

/// Each `Priority_Set` element with a `Name`, at any depth, inside other sets too.
fn gather(node: &Node, sets: &mut BTreeMap<String, PrioritySet>) {
    for node in each(node).filter(|node| node.tag.to_lowercase() == "priority_set") {
        if let Some(name) = node.attr("Name").filter(|name| !name.is_empty()) {
            sets.insert(name.to_uppercase(), read_set(node));
        }
    }
}

fn read_set(node: &Node) -> PrioritySet {
    let words = |tag: &str, bars: bool| {
        let split = move |character: char| is_space(character) || character == ',' || (bars && character == '|');
        node.val(tag).unwrap_or("").split(split).filter(|word| !word.is_empty()).collect::<Vec<_>>()
    };
    let names = |tag: &str| words(tag, true).into_iter().map(str::to_uppercase).collect::<Vec<_>>();
    let hard_points = |tag: &str| {
        let names = names(tag).into_iter();
        names.map(|name| name.strip_prefix(HARD_POINT).map_or_else(|| name.clone(), str::to_owned))
    };
    let mut rank = BTreeMap::new();
    for pair in words("Attack_Priorities", false).chunks_exact(2) {
        let value = parse_float(pair[1]);
        if value.is_finite() {
            rank.insert(pair[0].to_uppercase(), value);
        }
    }
    PrioritySet {
        rank,
        never: names("Unit_Exclusions").into_iter().collect(),
        no_categories: names("Category_Exclusions"),
        no_properties: names("Property_Exclusions"),
        hard_points: hard_points("Hard_Point_Priorities").collect(),
        no_hard_points: hard_points("Hard_Point_Exclusions").collect(),
    }
}
