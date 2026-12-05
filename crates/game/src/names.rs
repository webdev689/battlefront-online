//! Names dealt to single units (`unitnames.js`). GameConstants.xml's ShipNameTextFiles pairs types with files of
//! names, and types naming one file share its list. Each list is shuffled once from the deal's seed, then dealt in
//! order; run out, it starts again, each further round's names carrying a Roman numeral ("Name II"). One deal runs
//! through a whole conquest and the battles fought in it; a battle of its own starts another.

use std::collections::BTreeMap;

use indexmap::IndexMap;

use crate::Random;

/// Mixed into the deal's seed for the shuffle's own generator, so that dealing never draws from the room's stream.
const SHUFFLE_SALT: u32 = 0x5bd1_e995;
const TWO_TO_THE_32: f64 = 4_294_967_296.0;
const ROMAN_NUMERALS: [(u32, &str); 13] = [
    (1000, "M"),
    (900, "CM"),
    (500, "D"),
    (400, "CD"),
    (100, "C"),
    (90, "XC"),
    (50, "L"),
    (40, "XL"),
    (10, "X"),
    (9, "IX"),
    (5, "V"),
    (4, "IV"),
    (1, "I"),
];
/// A numeral stops growing once this long (`romanNumeral`).
const LONGEST_NUMERAL: usize = 30;

/// A number in Roman numerals (`romanNumeral`), cut short past 30 letters.
#[must_use]
pub fn roman_numeral(mut value: u32) -> String {
    let mut text = String::new();
    for (step, letters) in ROMAN_NUMERALS {
        while value >= step && text.len() < LONGEST_NUMERAL {
            text.push_str(letters);
            value -= step;
        }
    }
    text
}

#[derive(Debug, Clone)]
struct NameList {
    /// The file as the first pair naming it gives it, with `/` for `\`.
    file: String,
    file_order: Vec<String>,
    /// The names in the order they are dealt.
    names: Vec<String>,
    next: usize,
    round: u32,
}

impl NameList {
    fn name_at(&self, place: usize, round: u32) -> String {
        let name = &self.names[place];
        if round > 0 { format!("{name} {}", roman_numeral(round)) } else { name.clone() }
    }
}

/// Where a deal stands, as a conquest's save keeps it (`unitNamesState`): the seed, then each list's file in capitals,
/// its next name and its round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DealState {
    pub seed: u32,
    pub lists: Vec<ListState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListState {
    pub file: String,
    pub next: i32,
    pub round: i32,
}

/// A part of what a battle made from a named unit's record (the unit, its squad's members, its fighters): its type's
/// name and the name it carries.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Named {
    pub type_name: Option<String>,
    pub name: Option<String>,
}

/// The name lists and the deal under way.
#[derive(Debug, Clone, Default)]
pub struct UnitNames {
    lists: Vec<NameList>,
    /// Each type's list by the type's name in capitals, in the order types were first named; a later pair for a type
    /// takes its place.
    by_type: IndexMap<String, usize>,
    seed: Option<u32>,
    /// When each name was dealt, so that names given back go back newest first.
    dealt_at: BTreeMap<String, u64>,
    deals: u64,
}

impl UnitNames {
    /// The lists of ShipNameTextFiles' values (each split at commas, as `tuples` gives them), with the names of each
    /// file (`loadUnitNames`); a file that cannot be read has none.
    pub fn new(tuples: &[Vec<&str>], mut names_of: impl FnMut(&str) -> Vec<String>) -> Self {
        let mut unit_names = Self::default();
        let mut by_file: BTreeMap<String, usize> = BTreeMap::new();
        for row in tuples {
            for pair in row.chunks_exact(2) {
                let file = pair[1].replace('\\', "/");
                let list = *by_file.entry(file.to_uppercase()).or_insert_with(|| {
                    let list = NameList { file, file_order: Vec::new(), names: Vec::new(), next: 0, round: 0 };
                    unit_names.lists.push(list);
                    unit_names.lists.len() - 1
                });
                unit_names.by_type.insert(pair[0].to_uppercase(), list);
            }
        }
        for list in &mut unit_names.lists {
            list.file_order = names_of(&list.file);
            list.names.clone_from(&list.file_order);
        }
        unit_names
    }

    /// The lists some type deals from, each once, in the order of the types naming them.
    fn dealt_lists(&self) -> Vec<usize> {
        let mut lists: Vec<usize> = Vec::new();
        for &list in self.by_type.values() {
            if !lists.contains(&list) {
                lists.push(list);
            }
        }
        lists
    }

    /// Starts a deal (`startUnitNames`): every list shuffled from its file's order with the seed.
    pub fn start(&mut self, seed: u32) {
        self.seed = Some(seed);
        self.dealt_at.clear();
        let mut shuffle = Shuffle::new(seed ^ SHUFFLE_SALT);
        for place in self.dealt_lists() {
            let list = &mut self.lists[place];
            list.names.clone_from(&list.file_order);
            for last in (1..list.names.len()).rev() {
                let other = (shuffle.draw() * (last + 1) as f64).floor() as usize;
                list.names.swap(last, other);
            }
            (list.next, list.round) = (0, 0);
        }
    }

    /// Where the deal stands, or none before one starts (`unitNamesState`).
    #[must_use]
    pub fn state(&self) -> Option<DealState> {
        let lists = self.dealt_lists().into_iter().map(|place| {
            let list = &self.lists[place];
            ListState { file: list.file.to_uppercase(), next: list.next as i32, round: list.round as i32 }
        });
        Some(DealState { seed: self.seed?, lists: lists.collect() })
    }

    /// Goes on with a deal a save kept (`restoreUnitNames`): its seed's shuffle, and each list it names at its place,
    /// held within the list.
    pub fn restore(&mut self, state: &DealState) {
        self.start(state.seed);
        for kept in &state.lists {
            let found =
                self.dealt_lists().into_iter().find(|&place| self.lists[place].file.to_uppercase() == kept.file);
            let Some(list) = found.map(|place| &mut self.lists[place]) else { continue };
            if list.names.is_empty() {
                continue;
            }
            list.next = (kept.next.max(0) as usize).min(list.names.len() - 1);
            list.round = kept.round.max(0) as u32;
        }
    }

    /// The next name of a type's list, or none for a type without one (`unitNameFor`). Dealing before a deal starts
    /// starts one with the room's seed.
    pub fn name_for(&mut self, type_name: &str, random: &Random) -> Option<String> {
        let place = *self.by_type.get(&type_name.to_uppercase())?;
        if self.lists[place].names.is_empty() {
            return None;
        }
        if self.seed.is_none() {
            self.start(random.seed());
        }
        let list = &mut self.lists[place];
        let name = list.name_at(list.next, list.round);
        self.deals += 1;
        self.dealt_at.insert(name.clone(), self.deals);
        list.next += 1;
        if list.next >= list.names.len() {
            (list.next, list.round) = (0, list.round + 1);
        }
        Some(name)
    }

    /// Puts back the name a type's list dealt last, where it is this name (`returnUnitName`).
    fn give_back(&mut self, type_name: Option<&str>, name: Option<&str>) {
        let Some(&place) = type_name.and_then(|type_name| self.by_type.get(&type_name.to_uppercase())) else {
            return;
        };
        let list = &mut self.lists[place];
        let Some(name) = name.filter(|name| !name.is_empty()) else { return };
        if list.names.is_empty() {
            return;
        }
        let (place, round) = match list.next.checked_sub(1) {
            Some(place) => (place, Some(list.round)),
            None => (list.names.len() - 1, list.round.checked_sub(1)),
        };
        if let Some(round) = round
            && list.name_at(place, round) == name
        {
            (list.next, list.round) = (place, round);
        }
    }

    /// Gives what a battle made from a named unit's record that name in place of its own (`takeUnitName`); the names
    /// its parts were dealt go back, newest first, so the deal keeps its order.
    pub fn take_name(&mut self, parts: &mut [Named], name: &str) {
        if name.is_empty() {
            return;
        }
        let dealt_at =
            |part: &Named| part.name.as_ref().and_then(|name| self.dealt_at.get(name)).map_or(0.0, |&at| at as f64);
        let mut order: Vec<usize> = (0..parts.len()).collect();
        js::sort_by(&mut order, |&first, &second| dealt_at(&parts[second]) - dealt_at(&parts[first]));
        for place in order {
            let part = &parts[place];
            if part.name.as_deref() != Some(name) {
                let (type_name, own) = (part.type_name.clone(), part.name.clone());
                self.give_back(type_name.as_deref(), own.as_deref());
            }
            parts[place].name = Some(name.into());
        }
    }
}

/// The shuffle's own generator (`nameShuffler`), Mulberry32, apart from the room's stream.
struct Shuffle(u32);

impl Shuffle {
    const fn new(seed: u32) -> Self {
        Self(if seed == 0 { 1 } else { seed })
    }

    fn draw(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 15)).wrapping_mul(mixed | 1);
        mixed ^= mixed.wrapping_add((mixed ^ (mixed >> 7)).wrapping_mul(mixed | 61));
        f64::from(mixed ^ (mixed >> 14)) / TWO_TO_THE_32
    }
}
