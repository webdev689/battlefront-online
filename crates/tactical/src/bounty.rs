//! Bounties for kills (`bounty.js`): what killing a type is worth, and the share of it a player is paid for each
//! kill of a faction's units by the bounty abilities they and their allies hold.

use js::{is_space, trim};
use xml::{Database, Node, Object};

/// What killing a type is worth (`bountyValue`), in single player or multiplayer: its own Override_Bounty where not
/// below 0, else the most any of its categories is worth by the constants' Default_Bounty_By_Category, never below 0.
#[must_use]
pub fn bounty_value(database: &Database, object: &Object<'_>, multiplayer: bool) -> f64 {
    let (own, table) = if multiplayer {
        ("Override_Bounty_MP", "Default_Bounty_By_Category_MP")
    } else {
        ("Override_Bounty_SP", "Default_Bounty_By_Category_SP")
    };
    let mut value = object.num(own).unwrap_or(-1.0);
    if value >= 0.0 {
        return value;
    }
    // Each category named with a finite worth, in capitals; one named twice is worth its later number.
    let mut worth: Vec<(String, f64)> = Vec::new();
    for row in database.constants().tuples(table) {
        let number = js::parse_float(row.get(1).copied().unwrap_or(""));
        if !number.is_finite() {
            continue;
        }
        let category = row[0].to_uppercase();
        match worth.iter_mut().find(|(named, _)| *named == category) {
            Some(found) => found.1 = number,
            None => worth.push((category, number)),
        }
    }
    for category in database.categories(object) {
        if let Some(&(_, number)) = worth.iter().find(|(named, _)| *named == category)
            && number > value
        {
            value = number;
        }
    }
    if value > 0.0 { value } else { 0.0 }
}

/// A number rounded to the nearest whole one, halves away from zero (`roundAway`).
#[must_use]
pub fn round_away(number: f64) -> f64 {
    if number >= 0.0 { (number + 0.5).trunc() } else { (number - 0.5).trunc() }
}

/// The bounties of one stacking category against a faction: each source's share, in the order first given.
#[derive(Debug, Clone, PartialEq)]
struct Stack {
    category: f64,
    sources: Vec<(String, f64)>,
}

/// A player's bounties against one faction, by its name trimmed and in small letters.
#[derive(Debug, Clone, PartialEq)]
struct Target {
    faction: String,
    stacks: Vec<Stack>,
}

/// A battle's bounties (`BountyBook`): for each player, the shares of a kill's worth paid against each faction.
#[derive(Debug, Clone, PartialEq)]
pub struct BountyBook<P> {
    /// Whether kills pay at all.
    pub enabled: bool,
    rules: Vec<(P, Vec<Target>)>,
}

impl<P> Default for BountyBook<P> {
    fn default() -> Self {
        Self { enabled: true, rules: Vec::new() }
    }
}

/// The place of the first item that fits, a new one put last where none does.
fn place<T>(list: &mut Vec<T>, fits: impl Fn(&T) -> bool, new: impl FnOnce() -> T) -> usize {
    list.iter().position(fits).unwrap_or_else(|| {
        list.push(new());
        list.len() - 1
    })
}

fn faction_key(name: &str) -> String {
    trim(name).to_lowercase()
}

impl<P: Clone + PartialEq> BountyBook<P> {
    /// None yet, and paying.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An owner's Bounty_On_Faction_Ability from a source (`add`): its Bounty_Percentage_Amount (none below 0)
    /// against each faction its Target_Faction_Names names, in its Stacking_Category, for the owner, or for every
    /// ally given where it applies to all allies. A source given again takes the place of its earlier share.
    pub fn add(&mut self, owner: P, ability: &Node, source: &str, allies: &[P]) {
        let share = js::max(0.0, ability.num("Bounty_Percentage_Amount").unwrap_or(0.0));
        let category = js::parse_int(ability.val("Stacking_Category").unwrap_or(""));
        let category = if category.is_nan() || category == 0.0 { 0.0 } else { category };
        let names = ability.val("Target_Faction_Names").unwrap_or("");
        let factions: Vec<String> = names
            .split(|character: char| is_space(character) || character == ',')
            .filter(|name| !name.is_empty())
            .map(faction_key)
            .collect();
        let all = ability.val("Apply_To_All_Allies").unwrap_or("");
        let players = if ["yes", "true", "1"].iter().any(|word| all.eq_ignore_ascii_case(word)) {
            allies.to_vec()
        } else {
            vec![owner]
        };
        for player in players {
            let at = place(&mut self.rules, |(held, _)| *held == player, || (player.clone(), Vec::new()));
            let targets = &mut self.rules[at].1;
            for faction in &factions {
                let at = place(
                    targets,
                    |target| target.faction == *faction,
                    || Target { faction: faction.clone(), stacks: Vec::new() },
                );
                let stacks = &mut targets[at].stacks;
                let at = place(stacks, |stack| stack.category == category, || Stack { category, sources: Vec::new() });
                let stack = &mut stacks[at];
                match stack.sources.iter_mut().find(|(named, _)| named == source) {
                    Some(found) => found.1 = share,
                    None => stack.sources.push((source.to_owned(), share)),
                }
            }
        }
    }

    /// The share of a kill's worth a player is paid against a faction (`percent`): the largest of each stacking
    /// category, summed in the order the categories were first given.
    #[must_use]
    pub fn percent(&self, player: &P, faction: &str) -> f64 {
        let Some((_, targets)) = self.rules.iter().find(|(held, _)| held == player) else { return 0.0 };
        let faction = faction_key(faction);
        let Some(target) = targets.iter().find(|target| target.faction == faction) else { return 0.0 };
        let mut sum = 0.0;
        for stack in &target.stacks {
            let best = stack
                .sources
                .iter()
                .fold(f64::NEG_INFINITY, |best, &(_, share)| if share > best { share } else { best });
            if best > f64::NEG_INFINITY {
                sum += best;
            }
        }
        sum
    }

    /// What a kill pays (`payouts`), while bounties are on: each of the players allied with the killer that has a
    /// share against the victim's faction is paid that share of its worth, rounded, at least 1.
    #[must_use]
    pub fn payouts(
        &self,
        players: &[P],
        killer: Option<&P>,
        victim_faction: &str,
        worth: f64,
        allied: impl Fn(&P, &P) -> bool,
    ) -> Vec<(P, f64)> {
        let Some(killer) = killer.filter(|_| self.enabled && worth > 0.0) else { return Vec::new() };
        let mut paid = Vec::new();
        for player in players {
            if !allied(player, killer) {
                continue;
            }
            let share = self.percent(player, victim_faction);
            if share > 0.0 {
                paid.push((player.clone(), js::max(1.0, round_away(share * worth))));
            }
        }
        paid
    }
}
