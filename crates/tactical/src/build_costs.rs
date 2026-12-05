//! What a battle charges for what is built in it, and the list of what may be built, by its rule mode
//! (`tacticalrules.js`).

use game::RuleMode;
use xml::{Database, Object};

const PAD_MULTIPLIERS: &str = "Corruption_Tactical_Build_Pad_Price_Multipliers";

/// The price of a type built in battle (`tacticalCost`): its multiplayer price, or by a campaign's rules its campaign
/// price where that is above 0.
#[must_use]
pub fn tactical_cost(mode: RuleMode, object: &Object<'_>) -> f64 {
    let multiplayer = object.num("Tactical_Build_Cost_Multiplayer").unwrap_or(0.0);
    if !mode.campaign_rules() {
        return multiplayer;
    }
    let campaign = object.num("Tactical_Build_Cost_Campaign").unwrap_or(0.0);
    if campaign > 0.0 { campaign } else { multiplayer }
}

/// The price of a type a faction builds on a build pad (`padCost`), in whole credits toward 0: by a campaign's rules
/// on a corrupted planet, times the second of the faction's corruption multipliers where that is a number.
#[must_use]
pub fn pad_cost(mode: RuleMode, database: &Database, object: &Object<'_>, faction: &str) -> f64 {
    let mut cost = tactical_cost(mode, object);
    if mode.campaign_rules() && mode.corrupted {
        let scale = database.faction(faction).and_then(|faction| faction.list(PAD_MULTIPLIERS).get(1).copied());
        if let Some(scale) = scale.map(js::parse_float).filter(|scale| scale.is_finite()) {
            cost *= scale;
        }
    }
    cost.trunc()
}

/// The tag of a type's list of what it may build in battle (`buildListTag`).
#[must_use]
pub const fn build_list_tag(mode: RuleMode) -> &'static str {
    if mode.campaign_rules() { "Tactical_Buildable_Objects_Campaign" } else { "Tactical_Buildable_Objects_Multiplayer" }
}
