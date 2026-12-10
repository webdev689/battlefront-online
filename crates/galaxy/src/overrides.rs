//! Story switches of units' abilities for a player (`abilityoverride.js`): a story reward turns a type's ability off
//! or on for one faction, which then reads it so rather than by the ability's own Initially_Enabled.

use js::trim;
use xml::Node;

use crate::record::{Galaxy, key};

/// The key a switch is kept by: the type's and the ability's names in capitals, joined by `|`.
fn switch_key(type_name: &str, ability: &str) -> String {
    format!("{}|{}", key(Some(type_name)), key(Some(ability)))
}

/// Whether a value reads as yes: anything but `no`, `false` or `0` in any case, a value not given being yes.
#[must_use]
pub fn yes_unless_no(value: Option<&str>) -> bool {
    let value = trim(value.unwrap_or("Yes"));
    !["no", "false", "0"].iter().any(|no| value.eq_ignore_ascii_case(no))
}

/// Switches a type's ability off (`disabled`) or on for a player (`setAbilityOverride`), and marks the galaxy as one
/// whose abilities a story has switched. Whether that changed the player's switch; false where there is no player.
pub fn set_ability_override(
    galaxy: &mut Galaxy,
    player: Option<usize>,
    type_name: &str,
    ability: &str,
    disabled: bool,
) -> bool {
    let Some(player) = player else { return false };
    galaxy.ability_overridden = true;
    let switches = galaxy.players[player].ability_overrides.get_or_insert_with(Default::default);
    switches.insert(switch_key(type_name, ability), disabled) != Some(disabled)
}

/// An ability's name as the reference reads it: its `Name` attribute where not empty, else its `Name` element.
fn ability_name(ability: &Node) -> &str {
    match ability.attr("Name") {
        Some(name) if !name.is_empty() => name,
        _ => ability.val("Name").unwrap_or(""),
    }
}

/// Whether a type's ability is on for a faction (`abilityEnabled`): as its player's switch says where a story set
/// one, else by the ability's Initially_Enabled.
#[must_use]
pub fn ability_enabled(galaxy: &Galaxy, owner: Option<&str>, type_name: &str, ability: &Node) -> bool {
    let owner = key(owner);
    let player = galaxy.players.iter().find(|player| key(Some(&player.faction)) == owner);
    if let Some(switches) = player.and_then(|player| player.ability_overrides.as_ref())
        && !type_name.is_empty()
        && let Some(disabled) = switches.get(&switch_key(type_name, ability_name(ability)))
    {
        return !disabled;
    }
    yes_unless_no(Some(ability.val("Initially_Enabled").unwrap_or("Yes")))
}
