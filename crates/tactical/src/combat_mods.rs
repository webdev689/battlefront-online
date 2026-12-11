//! The combat modifiers on a unit (`combatmods.js`'s `CombatMods`): bonuses to its damage, defense, health and the
//! rest, each from a source in a stacking category. In each category only the highest counts; the categories add up
//! in the order of their numbers, and each kind of sum is held to its limits.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// A kind of modifier, in the reference's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mod {
    Defense,
    Damage,
    Health,
    Shield,
    Energy,
    Speed,
    FireRate,
    Sight,
    Range,
    Recharge,
    Build,
}

const COUNT: usize = 11;
const LOW: [f64; COUNT] =
    [f64::NEG_INFINITY, -1.0, -0.99, -1.0, -1.0, -0.99, -0.99, f64::NEG_INFINITY, f64::NEG_INFINITY, -0.99, -0.99];
/// Only defense has a ceiling.
const HIGH: [f64; COUNT] = {
    let mut high = [f64::INFINITY; COUNT];
    high[Mod::Defense as usize] = 0.75;
    high
};
/// Kinds a side's modifiers never add to.
const OWN_ONLY: [bool; COUNT] = [false, false, false, false, false, true, false, false, false, true, true];

impl Mod {
    pub const ALL: [Self; COUNT] = [
        Self::Defense,
        Self::Damage,
        Self::Health,
        Self::Shield,
        Self::Energy,
        Self::Speed,
        Self::FireRate,
        Self::Sight,
        Self::Range,
        Self::Recharge,
        Self::Build,
    ];

    const fn index(self) -> usize {
        self as usize
    }
}

/// A stacking category's number, kept as a JavaScript `Map` keeps it: 0 for either zero, one NaN.
#[derive(Debug, Clone, Copy)]
struct Stack(f64);

impl Stack {
    fn new(key: f64) -> Self {
        Self(if key == 0.0 {
            0.0
        } else if key.is_nan() {
            f64::NAN
        } else {
            key
        })
    }
}

impl PartialEq for Stack {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Stack {}

impl PartialOrd for Stack {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Stack {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// The highest value of a category's list, as the reference finds it: a NaN first stays.
fn best<S>(list: &[(S, f64)]) -> f64 {
    let Some(((_, first), rest)) = list.split_first() else { return 0.0 };
    rest.iter().fold(*first, |best, &(_, value)| if value > best { value } else { best })
}

/// A unit's modifiers, or a side's, by kind, category and source. A source is whatever the room names its givers by.
#[derive(Debug, Clone, PartialEq)]
pub struct CombatMods<S> {
    lists: [BTreeMap<Stack, Vec<(S, f64)>>; COUNT],
    len: usize,
}

impl<S> Default for CombatMods<S> {
    fn default() -> Self {
        Self { lists: Default::default(), len: 0 }
    }
}

impl<S: Clone + PartialEq> CombatMods<S> {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many modifiers it holds (`size`).
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Sets a source's modifier in a category, or adds it (`set`): whether anything changed. A value equal to the
    /// one held (0 to -0 alike) changes nothing.
    pub fn set(&mut self, kind: Mod, key: f64, source: S, value: f64) -> bool {
        let list = self.lists[kind.index()].entry(Stack::new(key)).or_default();
        if let Some(held) = list.iter_mut().find(|(giver, _)| *giver == source) {
            if held.1 == value {
                return false;
            }
            held.1 = value;
            return true;
        }
        list.push((source, value));
        self.len += 1;
        true
    }

    /// Adds a source's modifier in a category beside any it holds there (`add`).
    pub fn add(&mut self, kind: Mod, key: f64, source: S, value: f64) {
        self.lists[kind.index()].entry(Stack::new(key)).or_default().push((source, value));
        self.len += 1;
    }

    /// Whether a source holds a modifier of a kind in a category at a value, 0 and -0 alike, a NaN never.
    #[must_use]
    pub fn holds(&self, kind: Mod, key: f64, source: S, value: f64) -> bool {
        let list = self.lists[kind.index()].get(&Stack::new(key));
        list.is_some_and(|list| list.iter().any(|(giver, held)| *giver == source && *held == value))
    }

    /// Takes away a source's modifiers of a kind in a category (`remove`): whether there were any.
    pub fn remove(&mut self, kind: Mod, key: f64, source: S) -> bool {
        let map = &mut self.lists[kind.index()];
        let key = Stack::new(key);
        let Some(list) = map.get_mut(&key) else { return false };
        let before = list.len();
        list.retain(|(giver, _)| *giver != source);
        let gone = before - list.len();
        if list.is_empty() {
            map.remove(&key);
        }
        self.len -= gone;
        gone > 0
    }

    /// Takes away every modifier of a source (`drop`): whether there were any.
    pub fn drop(&mut self, source: S) -> bool {
        let len = &mut self.len;
        let mut hit = false;
        for map in &mut self.lists {
            map.retain(|_, list| {
                let before = list.len();
                list.retain(|(giver, _)| *giver != source);
                *len -= before - list.len();
                hit |= list.len() < before;
                !list.is_empty()
            });
        }
        hit
    }

    /// The sum of a kind (`sum`), with the modifiers of the unit's side where the kind takes them: in each category
    /// the highest of the unit's and the side's, the categories in the order of their numbers, held to the kind's
    /// limits.
    #[must_use]
    pub fn sum(&self, kind: Mod, side: Option<&Self>) -> f64 {
        let index = kind.index();
        let mine = &self.lists[index];
        let other = side.filter(|_| !OWN_ONLY[index]).map(|side| &side.lists[index]).filter(|other| !other.is_empty());
        let total = match other {
            None => mine.values().map(|list| best(list)).fold(0.0, |sum, best| sum + best),
            Some(other) => {
                let keys: BTreeSet<&Stack> = mine.keys().chain(other.keys()).collect();
                keys.into_iter().fold(0.0, |sum, key| {
                    sum + match (mine.get(key), other.get(key)) {
                        (Some(own), Some(shared)) => js::max(best(own), best(shared)),
                        (Some(list), None) | (None, Some(list)) => best(list),
                        (None, None) => 0.0,
                    }
                })
            }
        };
        total.clamp(LOW[index], HIGH[index])
    }

    /// The defense factor, one less the defense sum, with one more defense modifier of `value` in category `key`
    /// (`sim.js`'s `arrivalDefense`): in each category the highest of the unit's, its side's where that holds any,
    /// and the one more where it is that category, a NaN never the highest; the sum held to the defense ceiling.
    #[must_use]
    pub fn defense_with(&self, key: f64, value: f64, side: Option<&Self>) -> f64 {
        let index = Mod::Defense.index();
        let mine = &self.lists[index];
        let other = side.filter(|side| !side.is_empty()).map(|side| &side.lists[index]);
        let key = Stack::new(key);
        let mut keys: BTreeSet<Stack> = mine.keys().copied().collect();
        keys.insert(key);
        keys.extend(other.into_iter().flat_map(BTreeMap::keys).copied());
        let sum = keys.into_iter().fold(0.0, |sum, category| {
            let start = if category == key { value } else { f64::NEG_INFINITY };
            let lists = [mine.get(&category), other.and_then(|other| other.get(&category))];
            let values = lists.into_iter().flatten().flatten().map(|&(_, value)| value);
            sum + values.fold(start, |best, value| if value > best { value } else { best })
        });
        1.0 - js::min(sum, HIGH[index])
    }

    /// One more than its sum (`factor`): what the kind multiplies by.
    #[must_use]
    pub fn factor(&self, kind: Mod, side: Option<&Self>) -> f64 {
        1.0 + self.sum(kind, side)
    }
}
