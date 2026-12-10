//! Whether a galactic unit is stealthed (`galacticfog.js`'s `effects`, `cloaked` and `strategicStealth`), and the
//! spies a type keeps on planets around it, with what each sees (`galacticspy.js`'s `spyMask`).

use std::cell::RefCell;

use indexmap::IndexMap;
use js::trim;
use xml::{Database, Node};

use crate::overrides::{ability_enabled, yes_unless_no};
use crate::record::{GalacticUnit, Galaxy, given};

/// How deep a company's or squadron's members are followed.
const DEPTH: usize = 8;

/// What a type's abilities and members make it (`effects`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TypeEffects {
    /// Stealthed: a stealth company, a stealth ability on at the start, or members all stealthed.
    pub stealth: bool,
    /// A stealth company, which no story switch uncovers.
    pub company: bool,
    /// Its stealth abilities, by their place among the elements of its Abilities blocks.
    pub cloaks: Vec<usize>,
    /// Its companies' and squadrons' members' types, as their lists name them.
    pub members: Vec<usize>,
    /// The spies it and its members keep for good.
    pub spies: Vec<Spy>,
}

/// A spy a type keeps for good: what it sees and how far.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spy {
    pub mask: u32,
    pub range: f64,
}

/// Each type's effects once worked out, kept in the order first asked for, as the reference keeps them for the
/// database's life. A type is kept before its members are, so a type among its own members' members sees itself half
/// worked out, and which type was asked for first can change what another holds, as in the reference.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EffectsCache(RefCell<IndexMap<usize, TypeEffects>>);

const SEES: [(&str, u32); 16] = [
    ("See_Base_Levels", 0x6),
    ("See_Credit_Income", 0x8),
    ("See_Credit_Income_Breakdown", 0x8000),
    ("See_Num_Fleets", 0x30),
    ("See_Most_Powerful_Ship", 0x10000),
    ("See_Fleet_Contents", 0x40),
    ("See_Num_Ground_Companies", 0x80),
    ("See_Ground_Company_Contents", 0x100),
    ("See_Special_Structures", 0x200),
    ("See_Political_Control", 0x400),
    ("See_Political_Control_Breakdown", 0x800),
    ("See_Current_Production", 0x1000),
    ("See_Minor_Stealth_Heroes", 0x2000),
    ("See_Major_Stealth_Heroes", 0x4000),
    ("See_Force_Sensitive_Heroes", 0x20000),
    ("See_Super_Weapons", 0x40000),
];
/// What seeing one thing needs seen too.
const NEEDS: [(&str, &str); 5] = [
    ("See_Most_Powerful_Ship", "See_Num_Fleets"),
    ("See_Fleet_Contents", "See_Num_Fleets"),
    ("See_Ground_Company_Contents", "See_Num_Ground_Companies"),
    ("See_Political_Control_Breakdown", "See_Political_Control"),
    ("See_Credit_Income_Breakdown", "See_Credit_Income"),
];

/// Whether a value is `yes`, `true` or `1` in any case.
fn yes(value: Option<&str>) -> bool {
    let value = trim(value.unwrap_or(""));
    ["yes", "true", "1"].iter().any(|word| value.eq_ignore_ascii_case(word))
}

/// What a spy ability lets its owner see (`spyMask`).
#[must_use]
pub fn spy_mask(ability: &Node) -> u32 {
    let mut on: Vec<&str> = SEES.iter().map(|(tag, _)| *tag).filter(|tag| yes(ability.val(tag))).collect();
    for (tag, need) in NEEDS {
        if on.contains(&tag) && !on.contains(&need) {
            on.push(need);
        }
    }
    SEES.iter().filter(|(tag, _)| on.contains(tag)).fold(0, |mask, (_, bits)| mask | bits)
}

/// The elements of a type's Abilities blocks, in order.
#[must_use]
pub fn type_abilities(database: &Database, kind: usize) -> Vec<&Node> {
    let Some(object) = database.types.at(kind) else { return Vec::new() };
    object.sub("Abilities").iter().flat_map(|block| &block.children).collect()
}

impl EffectsCache {
    /// A type's effects, worked out the first time it is asked for (`effects`).
    #[must_use]
    pub fn effects(&self, database: &Database, kind: usize) -> TypeEffects {
        self.work_out(database, kind, 0);
        self.0.borrow()[&kind].clone()
    }

    fn work_out(&self, database: &Database, kind: usize, depth: usize) {
        if self.0.borrow().contains_key(&kind) {
            return;
        }
        let Some(object) = database.types.at(kind) else {
            self.0.borrow_mut().insert(kind, TypeEffects::default());
            return;
        };
        let company = object.bool("Is_Stealth_Company").unwrap_or(false);
        let mut effects = TypeEffects { stealth: company, company, ..TypeEffects::default() };
        for (place, ability) in type_abilities(database, kind).into_iter().enumerate() {
            let enabled = yes_unless_no(ability.val("Initially_Enabled"));
            if ability.tag.eq_ignore_ascii_case("Galactic_Stealth_Ability") {
                effects.cloaks.push(place);
                effects.stealth |= enabled;
            }
            let automatic = ability.val("Activation_Style").unwrap_or("").eq_ignore_ascii_case("Galactic_Automatic");
            let lasting = ability.num("Duration_In_Secs").unwrap_or(30.0) < 0.0;
            if enabled && automatic && ability.tag.eq_ignore_ascii_case("System_Spy_Ability") && lasting {
                let mask = spy_mask(ability);
                if mask != 0 {
                    effects.spies.push(Spy { mask, range: object.num("Galactic_Influence_Range").unwrap_or(0.0) });
                }
            }
        }
        self.0.borrow_mut().insert(kind, effects);
        if depth < DEPTH {
            let names = object.list("Company_Units").into_iter().chain(object.list("Squadron_Units"));
            for child in names.filter_map(|name| database.object_type(name)).map(|child| child.place()) {
                if child == kind {
                    continue;
                }
                self.work_out(database, child, depth + 1);
                let mut cache = self.0.borrow_mut();
                let spies = cache[&child].spies.clone();
                let effects = cache.get_mut(&kind).expect("kept above");
                effects.spies.extend(spies);
                effects.members.push(child);
            }
        }
        let mut cache = self.0.borrow_mut();
        let members = &cache[&kind].members;
        let all_stealthed = !members.is_empty() && members.iter().all(|member| cache[member].stealth);
        if all_stealthed {
            cache.get_mut(&kind).expect("kept above").stealth = true;
        }
    }
}

/// Whether a type is cloaked for a faction whose abilities a story may have switched (`cloaked`): a stealth company,
/// a stealth ability on for the faction, or members all cloaked.
fn cloaked(galaxy: &Galaxy, database: &Database, kind: usize, owner: Option<&str>, depth: usize) -> bool {
    let effects = galaxy.effects.effects(database, kind);
    if effects.company {
        return true;
    }
    let name = database.types.at(kind).map_or("", |object| object.name());
    let abilities = type_abilities(database, kind);
    if effects.cloaks.iter().any(|&place| ability_enabled(galaxy, owner, name, abilities[place])) {
        return true;
    }
    depth < DEPTH
        && !effects.members.is_empty()
        && effects.members.iter().all(|&member| cloaked(galaxy, database, member, owner, depth + 1))
}

/// Whether a unit is stealthed in the galaxy for an owner (`strategicStealth`): as set on it, else as its type, or
/// the company it carries, is; by the owner's switches where a story has switched abilities and there is an owner.
/// The reference's default owner is the unit's own, which callers pass.
#[must_use]
pub fn strategic_stealth(galaxy: &Galaxy, database: &Database, unit: &GalacticUnit, owner: Option<&str>) -> bool {
    if let Some(stealth) = unit.stealth {
        return stealth;
    }
    let kind = unit.carries.unwrap_or(unit.kind);
    if galaxy.ability_overridden
        && let Some(owner) = given(owner)
    {
        return cloaked(galaxy, database, kind, Some(owner), 0);
    }
    galaxy.effects.effects(database, kind).stealth
}
