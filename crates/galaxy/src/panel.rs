//! Whose panel a galactic ability's choice goes to (`panelside.js`), and the offers a human's panel made, so a pick
//! from the network can take only a row the game rolled.

use indexmap::IndexMap;

/// Where a choice goes: the AI, the local player's panel, or a remote player's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelSide {
    Ai,
    Local,
    Remote,
}

/// Whose panel an owner's choice goes to (`panelSide`): a human's, by the game's own test where it has one, else a
/// player with no AI or the game's own faction; the local faction's (the game's own where none is set) is local.
#[must_use]
pub fn panel_side(
    is_human: Option<bool>,
    (player_ai_none, owner): (bool, Option<&str>),
    (me, local): (Option<&str>, Option<&str>),
) -> PanelSide {
    let key = |name: Option<&str>| name.unwrap_or_default().to_uppercase();
    let human = is_human.unwrap_or_else(|| player_ai_none || key(owner) == key(me));
    if !human {
        PanelSide::Ai
    } else if key(owner) == key(local.or(me)) {
        PanelSide::Local
    } else {
        PanelSide::Remote
    }
}

/// What a panel offered for a unit: its kind of ability, planet, owner and the rows rolled.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelOffer<T> {
    pub kind: String,
    pub planet: usize,
    pub owner: Option<String>,
    pub offer: T,
}

/// The offers human panels made, by the unit offered for (`panelOffers`).
#[derive(Debug, Clone)]
pub struct PanelOffers<K, T> {
    offers: IndexMap<K, PanelOffer<T>>,
}

impl<K, T> Default for PanelOffers<K, T> {
    fn default() -> Self {
        Self { offers: IndexMap::new() }
    }
}

impl<K: core::hash::Hash + Eq, T> PanelOffers<K, T> {
    /// Records what a panel offered for a unit (`offerPanel`), in place of any before.
    pub fn offer(&mut self, record: K, offer: PanelOffer<T>) {
        self.offers.insert(record, offer);
    }

    /// The offer made for a unit, where it was of the kind and planet asked (`panelOffer`).
    #[must_use]
    pub fn get(&self, record: &K, kind: &str, planet: usize) -> Option<&PanelOffer<T>> {
        self.offers.get(record).filter(|offer| offer.kind == kind && offer.planet == planet)
    }

    /// The offers made, in the order first made.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &PanelOffer<T>)> {
        self.offers.iter()
    }

    /// Forgets the offer made for a unit (`closeOffer`).
    pub fn close(&mut self, record: &K) {
        self.offers.shift_remove(record);
    }
}
