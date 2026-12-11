//! The economy (`land.js`'s `incomeMod`, `incomeShares`, `losingTeamBonus` and `updateEconomy`): what structures
//! earn and for whom, the bonus paid to the teams behind, and structures that heal.
//!
//! A structure's stream and heals are read from its type as it is built (`finishSite`), so they come over with build
//! sites (slice 17), as do the build queues and sites `updateEconomy` also counts down. Battlefront's income
//! (`shooter`) comes with Battlefront.

use tactical::{Earners, losing_side_bonus};
use xml::Database;

use crate::types::IncomeSplit;
use crate::unit::LandUnit;
use crate::world::LandWorld;

/// A structure's income stream (`income`): what it pays every so many seconds and the time toward the next, whether
/// it pays in skirmishes only, and how it is shared with allies (none where its ability does not say).
#[derive(Debug, Clone, PartialEq)]
pub struct Income {
    pub value: f64,
    pub every: f64,
    pub timer: f64,
    pub skirmish: bool,
    pub split: Option<IncomeSplit>,
}

/// A structure's healing (`heals`' entries): how far it reaches (itself alone where not above 0), what it gives each
/// time, flat and as a share of the most health, how often, the time toward the next; the categories and types it
/// heals (any where both are empty) and those it does not, in capitals; and the sound and effect shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Heal {
    pub range: f64,
    pub amount: f64,
    pub percent: f64,
    pub every: f64,
    pub timer: f64,
    pub categories: Vec<String>,
    pub types: Vec<String>,
    pub excluded: Vec<String>,
    pub sound: String,
    pub effect: String,
}

/// A unit a structure healed: the structure, the unit, and the sound and effect to show on it (`onSound`, `onFx`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Healed {
    pub healer: u32,
    pub unit: u32,
    pub sound: String,
    pub effect: String,
}

/// How often the losing teams' bonus is paid, in seconds.
const BONUS_EVERY: f64 = 0.5;

impl LandWorld {
    /// The sides on a side's team, in order (`teamSides`); none for a side out of the list.
    #[must_use]
    pub fn team_sides(&self, side: i32) -> Vec<i32> {
        let Some(team) = self.team_of(side) else { return Vec::new() };
        (0..self.team.len() as i32).filter(|&other| self.team_of(other) == Some(team)).collect()
    }

    /// What a side's team owns multiplies a structure's income by (`incomeMod`): of each `Income_Stream_Mod_Ability`
    /// aimed at the structure's type, the greatest multiplier of each stacking category, all of them multiplied.
    #[must_use]
    pub fn income_mod(&self, database: &Database, unit: &LandUnit, side: i32) -> f64 {
        let stream = database.types.at(unit.object_type).map(|kind| kind.name().to_uppercase()).unwrap_or_default();
        let mut best: Vec<(String, f64)> = Vec::new();
        let owned = usize::try_from(side).ok().and_then(|side| self.owned_by(side));
        for name in owned.into_iter().flatten() {
            let Some(kind) = database.object_type(name) else { continue };
            for ability in kind.sub("Abilities").iter().flat_map(|node| node.all("Income_Stream_Mod_Ability")) {
                if ability.val("Target_Stream_Source").unwrap_or("").to_uppercase() != stream {
                    continue;
                }
                let category = ability.val("Stacking_Category").unwrap_or("").to_owned();
                let multiplier = ability.num("Income_Multiplier").unwrap_or(1.0);
                match best.iter_mut().find(|(named, _)| *named == category) {
                    Some((_, most)) => {
                        if multiplier > *most {
                            *most = multiplier;
                        }
                    }
                    None => best.push((category, multiplier)),
                }
            }
        }
        best.iter().fold(1.0, |product, (_, multiplier)| product * multiplier)
    }

    /// Who a structure's income pays and what part of it (`incomeShares`): a stream that does not say, its owner, or
    /// its owner's team where it stands on a base's site; one that does not split, or of an owner with no allies, its
    /// owner; one paying everyone in full, each of the team; one not favouring its owner or giving no share, the
    /// team equally; else the owner its share, from 0 to 1, and its allies the rest equally.
    #[must_use]
    pub fn income_shares(&self, unit: &LandUnit, income: &Income) -> Vec<(i32, f64)> {
        let team = self.team_sides(unit.side);
        let Some(split) = income.split else {
            let paid = if unit.base_site { team } else { vec![unit.side] };
            return paid.into_iter().map(|side| (side, 1.0)).collect();
        };
        let allies = team.iter().filter(|&&side| side != unit.side).count();
        if !split.split || allies == 0 {
            return vec![(unit.side, 1.0)];
        }
        if split.full {
            return team.into_iter().map(|side| (side, 1.0)).collect();
        }
        let Some(share) = split.owner_share.filter(|_| split.favors) else {
            let each = 1.0 / team.len() as f64;
            return team.into_iter().map(|side| (side, each)).collect();
        };
        let mine = js::max(0.0, js::min(1.0, share));
        let theirs = (1.0 - mine) / allies as f64;
        team.into_iter().map(|side| (side, if side == unit.side { mine } else { theirs })).collect()
    }

    /// The bonus paid to the teams behind for `span` seconds (`losingTeamBonus`): where the constants give a share
    /// (`Multiplayer_Losing_Team_Bonus_Credit_Percentage`) and the players' playable factions make three teams, each
    /// team's rate of earning from its structures' streams is weighed, and those behind are paid
    /// ([`losing_side_bonus`]), times their difficulty's credit, but beaten teams.
    pub fn losing_team_bonus(&mut self, database: &Database, span: f64) {
        let share = database.constants().num("Multiplayer_Losing_Team_Bonus_Credit_Percentage").unwrap_or(0.0);
        if share.is_nan() || share <= 0.0 {
            return;
        }
        let players = self.player_sides.unwrap_or(self.factions.len()).min(self.factions.len());
        let mut teams: Vec<(i32, Vec<usize>)> = Vec::new();
        for side in 0..players {
            let playable = database.faction(&self.factions[side]).map_or("", |faction| faction.str("Is_Playable"));
            let playable = js::trim(playable);
            if !playable.eq_ignore_ascii_case("yes") && !playable.eq_ignore_ascii_case("true") {
                continue;
            }
            let team = self.team.get(side).copied().unwrap_or(side as i32);
            match teams.iter_mut().find(|(number, _)| *number == team) {
                Some((_, sides)) => sides.push(side),
                None => teams.push((team, vec![side])),
            }
        }
        if teams.len() != 3 {
            return;
        }
        let mut rate = vec![0.0; players];
        for unit in &self.units {
            let Some(income) = &unit.income else { continue };
            if !unit.structure || unit.dead || unit.side < 0 || (income.skirmish && self.campaign) {
                continue;
            }
            for (side, part) in self.income_shares(unit, income) {
                if let Some(earning) = usize::try_from(side).ok().and_then(|side| rate.get_mut(side)) {
                    let side_mod = self.income_mod(database, unit, side);
                    *earning += (income.value * part * side_mod) / js::max(1e-3, income.every);
                }
            }
        }
        let earners: Vec<Earners<usize>> = teams
            .iter()
            .map(|(_, sides)| Earners {
                players: sides.clone(),
                earn: sides.iter().fold(0.0, |sum, &side| sum + rate[side]),
                paid: true,
            })
            .collect();
        let beaten = |side: usize| self.team.get(side).is_some_and(|team| self.beaten.contains(team));
        for (side, bonus) in losing_side_bonus(&earners, |side| rate[side], share * span, beaten) {
            let given = bonus * self.mods[side].credit;
            self.credits[side] += given;
            self.earned[side] += given;
        }
    }

    /// The economy, `dt` seconds on (`updateEconomy`): out of a campaign, the losing teams' bonus every half second;
    /// each live structure of a side's, not the wild one's, paying its income each time its interval passes, to whom
    /// it shares with, times what they own and their difficulty's credit; and each healing, each time its interval
    /// passes unless the structure's force abilities are kept off, itself where it reaches nowhere, else its allies'
    /// unit within reach, not a structure, of the least health's share, of a category or type it heals.
    pub fn update_economy(&mut self, database: &Database, dt: f64) -> Vec<Healed> {
        if !self.campaign {
            self.bonus_timer = Some(self.bonus_timer.unwrap_or(BONUS_EVERY) - dt);
            if self.bonus_timer.is_some_and(|timer| timer <= 0.0) {
                self.bonus_timer = self.bonus_timer.map(|timer| timer + BONUS_EVERY);
                self.losing_team_bonus(database, BONUS_EVERY);
            }
        }
        let mut healed = Vec::new();
        for at in 0..self.units.len() {
            let unit = &self.units[at];
            if !unit.structure || unit.dead || unit.side < 0 {
                continue;
            }
            self.pay_income(database, at, dt);
            self.heal(database, at, dt, &mut healed);
        }
        healed
    }

    fn pay_income(&mut self, database: &Database, at: usize, dt: f64) {
        let (wild, campaign) = (self.wild, self.campaign);
        let unit = &mut self.units[at];
        let Some(income) = unit.income.as_mut().filter(|income| unit.side < wild && !(income.skirmish && campaign))
        else {
            return;
        };
        income.timer += dt;
        if income.timer < income.every || income.timer.is_nan() || income.every.is_nan() {
            return;
        }
        income.timer -= income.every;
        let (unit, income) = (&self.units[at], self.units[at].income.clone().expect("the stream just paid"));
        let paid: Vec<(usize, f64)> = self
            .income_shares(unit, &income)
            .into_iter()
            .map(|(side, part)| {
                let credit = self.mods[side as usize].credit;
                (side as usize, income.value * part * self.income_mod(database, unit, side) * credit)
            })
            .collect();
        for (side, given) in paid {
            self.credits[side] += given;
            self.earned[side] += given;
        }
    }

    fn heal(&mut self, database: &Database, at: usize, dt: f64, healed: &mut Vec<Healed>) {
        for index in 0..self.units[at].heals.len() {
            let (time, unit) = (self.time, &mut self.units[at]);
            let heal = &mut unit.heals[index];
            heal.timer += dt;
            if heal.timer < heal.every {
                continue;
            }
            if unit.no_force.is_some_and(|until| until > time) {
                heal.timer = heal.every;
                continue;
            }
            heal.timer -= heal.every;
            let heal = heal.clone();
            if heal.range.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
                if unit.health < unit.max_health {
                    unit.health = js::min(unit.max_health, unit.health + heal.amount + unit.max_health * heal.percent);
                }
                continue;
            }
            let Some(worst) = self.worst_hurt(database, at, &heal) else { continue };
            let (healer, target) = (self.units[at].id, &mut self.units[worst]);
            target.health = js::min(target.max_health, target.health + heal.amount + target.max_health * heal.percent);
            healed.push(Healed { healer, unit: target.id, sound: heal.sound, effect: heal.effect });
        }
    }

    /// The healer's allies' unit within reach, not a structure and short of health, of a category or type it heals,
    /// of the least share of health; the first of them where shares tie.
    fn worst_hurt(&self, database: &Database, at: usize, heal: &Heal) -> Option<usize> {
        let healer = &self.units[at];
        let (mut worst, mut least) = (None, 1.0);
        for (place, other) in self.units.iter().enumerate() {
            if other.dead || other.structure || !self.ally(other.side, healer.side) || other.health >= other.max_health
            {
                continue;
            }
            let (dx, dy) = (other.x - healer.x, other.y - healer.y);
            if dx * dx + dy * dy > heal.range * heal.range {
                continue;
            }
            let Some(kind) = database.types.at(other.object_type) else { continue };
            let name = kind.name().to_uppercase();
            let mask = kind.str("CategoryMask").to_uppercase();
            let mask: Vec<&str> =
                mask.split(|character: char| js::is_space(character) || matches!(character, '|' | ',')).collect();
            let listed =
                heal.categories.iter().any(|category| mask.contains(&category.as_str())) || heal.types.contains(&name);
            if heal.excluded.contains(&name) || ((!heal.categories.is_empty() || !heal.types.is_empty()) && !listed) {
                continue;
            }
            let share = other.health / other.max_health;
            if share < least {
                (least, worst) = (share, Some(place));
            }
        }
        worst
    }
}
