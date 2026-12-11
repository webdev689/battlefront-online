//! A campaign's custom settings (`campaignsettings.js`'s `techAdjust`, `campaignLimits`, `campaignDefaults`,
//! `creditSteps`, `creditsAt`, `techRange`, `applyGroundAutoResolve`, `setPopCaps` and `applyCampaignSettings`); its
//! dialog controls are the client's.

use xml::{Database, Object};

use crate::record::Galaxy;
use crate::tech::unlock_below_tech;

/// A name as the settings compare it: trimmed, in capitals (`key`).
fn key(name: &str) -> String {
    js::trim(name).to_uppercase()
}

/// How far a faction's displayed tech levels are from its own (`techAdjust`): its
/// Displayed_Tech_Level_Adjustment, else 0.
#[must_use]
pub fn tech_adjust(database: &Database, faction: &str) -> f64 {
    database
        .faction(faction)
        .and_then(|faction| faction.num("Displayed_Tech_Level_Adjustment"))
        .filter(|value| *value != 0.0)
        .unwrap_or(0.0)
}

/// A faction's value from a campaign's rows of a tag, as a number, 0 where not one; else the fallback
/// (`factionValue`).
fn faction_value(campaign: &Object<'_>, tag: &str, faction: &str, fallback: f64) -> f64 {
    let rows = campaign.tuples(tag);
    let Some(row) = rows.iter().find(|row| row.first().is_some_and(|name| key(name) == key(faction))) else {
        return fallback;
    };
    let value = row.get(1).map_or(f64::NAN, |value| js::number(value));
    if value.is_nan() { 0.0 } else { value }
}

/// What a campaign lets a player set: whether it may, and the tech levels and starting credits between which.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CampaignLimits {
    pub custom: bool,
    pub min_tech: f64,
    pub max_tech: f64,
    pub min_credits: f64,
    pub max_credits: f64,
}

/// A campaign's limits (`campaignLimits`): Supports_Custom_Settings (yes), the custom tech levels (1 to 5) and the
/// starting credits (0 to 10,000).
#[must_use]
pub fn campaign_limits(campaign: &Object<'_>) -> CampaignLimits {
    CampaignLimits {
        custom: campaign.bool("Supports_Custom_Settings").unwrap_or(true),
        min_tech: campaign.num("Min_Custom_Tech_Level").unwrap_or(1.0),
        max_tech: campaign.num("Max_Custom_Tech_Level").unwrap_or(5.0),
        min_credits: campaign.num("Min_Custom_Starting_Credits").unwrap_or(0.0),
        max_credits: campaign.num("Max_Custom_Starting_Credits").unwrap_or(10_000.0),
    }
}

/// The settings a player starts a campaign with: whether custom, credits, tech levels, auto-resolve, ground battles
/// auto-resolved, random events, and the land and space pop caps (0 for the game's own).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CampaignSettings {
    pub custom: bool,
    pub credits: f64,
    pub tech: f64,
    pub max_tech: f64,
    pub auto_resolve: f64,
    pub ground_auto_resolve: bool,
    pub random_events: bool,
    pub land_pop_cap: f64,
    pub space_pop_cap: f64,
}

/// A faction's settings by default (`campaignDefaults`): its Starting_Credits (0), Starting_Tech_Level (0) and
/// Max_Tech_Level (5) rows, auto-resolve 2, random events on.
#[must_use]
pub fn campaign_defaults(campaign: &Object<'_>, faction: &str) -> CampaignSettings {
    CampaignSettings {
        custom: false,
        credits: faction_value(campaign, "Starting_Credits", faction, 0.0),
        tech: faction_value(campaign, "Starting_Tech_Level", faction, 0.0),
        max_tech: faction_value(campaign, "Max_Tech_Level", faction, 5.0),
        auto_resolve: 2.0,
        ground_auto_resolve: false,
        random_events: true,
        land_pop_cap: 0.0,
        space_pop_cap: 0.0,
    }
}

/// How many steps of 1,000 the credits slider has (`creditSteps`).
#[must_use]
pub fn credit_steps(limits: &CampaignLimits) -> f64 {
    ((limits.max_credits - limits.min_credits) / 1000.0).floor() + 1.0
}

/// The credits at a place along the slider, 0 to 1, rounded up to a thousand (`creditsAt`).
#[must_use]
pub fn credits_at(limits: &CampaignLimits, position: f64) -> f64 {
    let span = limits.max_credits - limits.min_credits;
    (((span * position + 0.5).trunc() + 999.0) / 1000.0).trunc() * 1000.0 + limits.min_credits
}

/// The tech levels a faction may pick, as it sees them, and its adjustment (`techRange`).
#[must_use]
pub fn tech_range(database: &Database, limits: &CampaignLimits, faction: &str) -> (f64, f64, f64) {
    let adjust = tech_adjust(database, faction);
    (limits.min_tech - adjust, limits.max_tech - adjust, adjust)
}

/// The options a game's shared setup carries, each where given.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SetupOptions {
    pub ground_auto_resolve: Option<bool>,
    pub random_events: Option<bool>,
    pub land_pop_cap: Option<f64>,
    pub space_pop_cap: Option<f64>,
}

/// A pop cap as set: to the nearest step, between 0 and the most; 0 where not a number (`popValue`).
fn pop_value(value: f64, (step, most): (f64, f64)) -> f64 {
    let rounded = js::round(value / step) * step;
    if rounded.is_finite() { js::max(0.0, js::min(most, rounded)) } else { 0.0 }
}

/// Sets the pop caps a setup gives (`setPopCaps`): land to steps of 5 up to 1,000, space to steps of 50 up to 10,000.
pub fn set_pop_caps(galaxy: &mut Galaxy, options: &SetupOptions) {
    if let Some(land) = options.land_pop_cap {
        galaxy.land_pop_cap = pop_value(land, (5.0, 1000.0));
    }
    if let Some(space) = options.space_pop_cap {
        galaxy.space_pop_cap = pop_value(space, (50.0, 10_000.0));
    }
}

/// Sets what a shared setup gives (`applyGroundAutoResolve`): ground battles auto-resolved, random events and the pop
/// caps, each where given; a setup from before an option keeps the galaxy's.
pub fn apply_ground_auto_resolve(galaxy: &mut Galaxy, options: Option<&SetupOptions>) {
    let Some(options) = options else { return };
    if let Some(on) = options.ground_auto_resolve {
        galaxy.ground_auto_resolve = Some(on);
    }
    if let Some(on) = options.random_events {
        galaxy.random_events = Some(on);
    }
    set_pop_caps(galaxy, options);
}

/// Applies a human's custom settings to every player (`applyCampaignSettings`), unless not custom: their credits, and
/// the tech levels set, as the human sees them, a level lower for a faction that sees its levels shifted; types
/// below the tech are unlocked; the campaign's auto-resolve is set.
pub fn apply_campaign_settings(galaxy: &mut Galaxy, database: &Database, settings: &CampaignSettings, human: &str) {
    if !settings.custom {
        return;
    }
    let start = settings.tech + tech_adjust(database, human);
    let most = settings.max_tech + tech_adjust(database, human);
    for player in &mut galaxy.players {
        let shift = if tech_adjust(database, &player.faction) == 0.0 { 0.0 } else { -1.0 };
        player.credits = settings.credits;
        player.tech = start + shift;
        player.max_tech = most + shift;
        unlock_below_tech(database, player);
    }
    galaxy.campaign_auto_resolve = Some(settings.auto_resolve);
}
