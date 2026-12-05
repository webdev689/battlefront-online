//! Story powers in battle (`battlepowers.js`): a story's NEW_POWER_FOR_ALL and REMOVE_POWER_FROM_ALL switch a
//! faction's ability of one unit type on or off over its Initially_Enabled.

use std::collections::BTreeMap;

/// The trimmed name in capitals, as the switches are kept.
fn key(name: &str) -> String {
    js::trim(name).to_uppercase()
}

/// A switch's key: its type and ability, as the reference joins them.
fn entry(kind: &str, ability: &str) -> String {
    format!("{}|{}", key(kind), key(ability))
}

/// A battle's switches (`powerOverrides`): by faction, then by type and ability, whether switched off.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BattlePowers(BTreeMap<String, BTreeMap<String, bool>>);

impl BattlePowers {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a faction's ability of a type off or on (`setBattlePower`): whether that changed it. Nothing, and no change,
    /// where a name is empty.
    pub fn set(&mut self, faction: &str, kind: &str, ability: &str, disabled: bool) -> bool {
        if faction.is_empty() || kind.is_empty() || ability.is_empty() {
            return false;
        }
        let switches = self.0.entry(key(faction)).or_default();
        switches.insert(entry(kind, ability), disabled) != Some(disabled)
    }

    /// Whether a faction's ability of a type is on (`powerOn`): its switch where a story set one, else `initially`.
    #[must_use]
    pub fn on(&self, faction: &str, kind: &str, ability: &str, initially: bool) -> bool {
        let switch = self.0.get(&key(faction)).and_then(|switches| switches.get(&entry(kind, ability)));
        switch.map_or(initially, |&disabled| !disabled)
    }

    /// Whether a story switched off a faction's activated ability of a type, by the ability's interface name
    /// (`powerSwitchedOff`); never for an ability without one.
    #[must_use]
    pub fn switched_off(&self, faction: &str, kind: &str, name: &str) -> bool {
        !name.is_empty() && !self.on(faction, kind, name, true)
    }
}
