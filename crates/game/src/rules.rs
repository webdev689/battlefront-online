//! The rules a battle is played by (`tacticalrules.js`): a campaign's or a skirmish's, and whether the planet fought
//! over is corrupted. The reference holds one for the page; each room holds its own.

/// A battle's rule mode (`tacticalRules`). A campaign's battle may be played by a skirmish's rules.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RuleMode {
    pub campaign: bool,
    pub skirmish: bool,
    pub corrupted: bool,
}

impl RuleMode {
    /// Whether a campaign's prices and build lists apply (`campaignRules`): a campaign's battle not played as a
    /// skirmish.
    #[must_use]
    pub const fn campaign_rules(self) -> bool {
        self.campaign && !self.skirmish
    }
}
