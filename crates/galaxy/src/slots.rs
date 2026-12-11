//! The galactic ability slot a unit offers at a planet (`abilityslots.js`'s `SLOTS` and `slotFor`); activating it is
//! the story's (`activateSlot`), and whether a unit is a hero is [`crate::is_hero`].

use xml::{Database, Node};

use crate::market::{MarketItem, can_black_market, galactic_ability_locked};
use crate::overrides::ability_enabled;
use crate::panel::PanelSide;
use crate::planet_destruction::planet_destruction_allowed;
use crate::record::{GalacticUnit, Galaxy, Planet};
use crate::{can_corrupt, can_hack, can_remove, can_sabotage_with, can_slice, can_spy};

/// A name as the slots compare it: trimmed, in capitals (`key`).
fn key(name: Option<&str>) -> String {
    js::trim(name.unwrap_or_default()).to_uppercase()
}

/// A slot: its code, the text naming it, the constant listing the abilities it takes, and their tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub code: u8,
    pub text: &'static str,
    pub names: &'static str,
    pub tag: &'static str,
}

/// The slots, in the order a unit's are looked for (`SLOTS`).
pub const SLOTS: [Slot; 10] = [
    Slot {
        code: 6,
        text: "TEXT_TOOLTIP_ABILITY_DESTROY_PLANET_NAME",
        names: "Activated_Destroy_Planet_Ability_Names",
        tag: "PLANET_DESTRUCTION_ABILITY",
    },
    Slot { code: 1, text: "TEXT_ABILITY_SLOT_SLICE", names: "Activated_Slice_Ability_Names", tag: "SLICER_ABILITY" },
    Slot {
        code: 9,
        text: "TEXT_ABILITY_SLOT_BLACK_MARKET",
        names: "Activated_Black_Market_Ability_Names",
        tag: "BLACK_MARKET_ABILITY",
    },
    Slot {
        code: 2,
        text: "TEXT_ABILITY_SLOT_SABOTAGE",
        names: "Activated_Sabotage_Ability_Names",
        tag: "GALACTIC_SABOTAGE_ABILITY",
    },
    Slot {
        code: 3,
        text: "TEXT_ABILITY_SLOT_SPY",
        names: "Activated_System_Spy_Ability_Names",
        tag: "SYSTEM_SPY_ABILITY",
    },
    Slot {
        code: 4,
        text: "TEXT_ABILITY_SLOT_NEUTRALIZE_HERO",
        names: "Activated_Neutralize_Hero_Ability_Names",
        tag: "NEUTRALIZE_HERO_ABILITY",
    },
    Slot {
        code: 5,
        text: "TEXT_ABILITY_SLOT_SIPHON_CREDITS",
        names: "Activated_Siphon_Credits_Ability_Names",
        tag: "SIPHON_CREDITS_ABILITY",
    },
    Slot {
        code: 7,
        text: "TEXT_ABILITY_SLOT_CORRUPT_PLANET",
        names: "Activated_Corrupt_Planet_Ability_Names",
        tag: "CORRUPTION_ABILITY",
    },
    Slot {
        code: 8,
        text: "TEXT_ABILITY_SLOT_REMOVE_CORRUPTION",
        names: "Activated_Remove_Corruption_Ability_Names",
        tag: "REMOVE_CORRUPTION_ABILITY",
    },
    Slot {
        code: 10,
        text: "TEXT_ABILITY_SLOT_HACK_SUPER_WEAPON",
        names: "Activated_Hack_Super_Weapon_Ability_Names",
        tag: "HACK_SUPER_WEAPON_ABILITY",
    },
];

/// The names a constant lists, split at commas and spaces, trimmed and in capitals (`list`).
fn listed(database: &Database, tag: &str) -> Vec<String> {
    database
        .constants()
        .str(tag)
        .split(|character: char| character == ',' || js::is_space(character))
        .filter(|word| !word.is_empty())
        .map(|word| key(Some(word)))
        .collect()
}

/// Whether an owner may siphon a planet's credits (`canSiphon`): one held by another of the Rebels, Empire and
/// Underworld, not the owner's ally, not destroyed and not siphoned.
fn can_siphon(database: &Database, owner: Option<&str>, planet: &Planet) -> bool {
    let holder = planet.political_owner.as_deref().or(planet.owner.as_deref());
    let main = |faction: Option<&str>| ["REBEL", "EMPIRE", "UNDERWORLD"].contains(&key(faction).as_str());
    let ally = owner
        .and_then(|owner| database.faction(owner))
        .is_some_and(|faction| faction.list("Allies").iter().any(|name| key(Some(name)) == key(holder)));
    holder.is_some_and(|holder| !holder.is_empty())
        && main(holder)
        && main(owner)
        && key(holder) != key(owner)
        && !ally
        && !planet.destroyed
        && planet.credit_siphon_owner.as_deref().is_none_or(str::is_empty)
}

/// The abilities a unit holds: its type's, or the company's it carries, and its members' (`abilitiesOf`).
fn abilities_of<'a>(database: &'a Database, unit: &GalacticUnit) -> Vec<&'a Node> {
    let Some(root) = database.types.at(unit.carries.unwrap_or(unit.kind)) else { return Vec::new() };
    let members = [root.list("Company_Units"), root.list("Squadron_Units")].concat();
    let types = core::iter::once(root).chain(members.into_iter().filter_map(|name| database.object_type(name)));
    types.flat_map(|kind| kind.sub("Abilities").iter().flat_map(|block| &block.children)).collect()
}

/// What the turn gives the slots: the owner's panel side, the black market's items where loaded, and the story's
/// answer to whether the unit may neutralize a hero there, where it has one.
#[derive(Debug, Clone, Copy)]
pub struct SlotContext<'a> {
    pub side: PanelSide,
    pub items: Option<&'a [MarketItem]>,
    pub can_neutralize: Option<bool>,
}

/// Whether a slot's ability may be used at a planet (`can`).
fn slot_allows(
    galaxy: &Galaxy,
    database: &Database,
    (slot, ability): (&Slot, &Node),
    (unit, owner, planet): (&GalacticUnit, Option<&str>, usize),
    context: &SlotContext<'_>,
) -> bool {
    let at = &galaxy.planets[planet];
    match slot.code {
        6 => {
            let actor = GalacticUnit { dead: false, ..unit.clone() };
            planet_destruction_allowed(galaxy, database, (&actor, owner, planet))
        }
        1 => can_slice(galaxy, database, owner, planet),
        9 => !at.market_restricted && can_black_market(database, owner, at),
        2 => {
            !at.sabotage_restricted
                && !galaxy.sabotage_off
                && at.current_corruption.unwrap_or(-1) != -1
                && can_sabotage_with(database, owner, at, ability)
        }
        3 => can_spy(galaxy, database, owner, planet),
        4 => context.can_neutralize.unwrap_or(true),
        5 => can_siphon(database, owner, at),
        7 => can_corrupt(galaxy, database, owner, planet),
        8 => can_remove(galaxy, owner, planet),
        _ => can_hack(galaxy, database, (owner, planet), context.side),
    }
}

/// The slot a unit offers at a planet for an owner (`slotFor`): none where the planet bars the galactic abilities;
/// else the first slot, in order, not barred at the planet, with an ability of its tag whose Name the constants list
/// for it, enabled for the owner, not locked until bought, ground-activated (by default), and usable there.
#[must_use]
pub fn slot_for(
    galaxy: &Galaxy,
    database: &Database,
    (unit, owner, planet): (&GalacticUnit, Option<&str>, usize),
    context: &SlotContext<'_>,
) -> Option<Slot> {
    let at = galaxy.planets.get(planet)?;
    if at.abilities_restricted {
        return None;
    }
    let root = database.types.at(unit.carries.unwrap_or(unit.kind))?;
    let abilities: Vec<&Node> = abilities_of(database, unit)
        .into_iter()
        .filter(|ability| ability_enabled(galaxy, owner, root.name(), ability))
        .collect();
    let items = context.items.unwrap_or_default();
    for slot in &SLOTS {
        if slot.code == 9 && at.market_restricted {
            continue;
        }
        let names = listed(database, slot.names);
        for ability in &abilities {
            if ability.tag.to_uppercase() != slot.tag || !names.contains(&key(ability.attr("Name"))) {
                continue;
            }
            if galactic_ability_locked(galaxy, items, owner, ability) {
                continue;
            }
            let style = ability
                .child("Activation_Style")
                .map_or("Ground_Activated", |_| ability.val("Activation_Style").unwrap_or_default());
            if key(Some(style)) != "GROUND_ACTIVATED" {
                continue;
            }
            if slot_allows(galaxy, database, (slot, ability), (unit, owner, planet), context) {
                return Some(*slot);
            }
        }
    }
    None
}
