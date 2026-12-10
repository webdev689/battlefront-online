//! What units earn their side (`sim.js`'s `updateUnit` on a unit's income), with the modifiers upgrades give a team
//! (`applyUpgrade`) and those units give their side (`incomeModDefs`, `incomeModOn`).

use indexmap::IndexMap;
use xml::{Database, Node, Object};

use crate::unit::Unit;
use crate::world::World;

/// Whether a value reads as yes (`isYes`): `yes` or `true` in any letter case.
pub(crate) fn yes(value: Option<&str>) -> bool {
    let value = js::trim(value.unwrap_or(""));
    value.eq_ignore_ascii_case("yes") || value.eq_ignore_ascii_case("true")
}

/// What an upgrade does to its team's income (`incomeMods`' rows): a multiplier and an addition, kept apart where it
/// names a stacking category, for the earners whose type names its source names, or every earner where it names
/// none.
#[derive(Debug, Clone, PartialEq)]
pub struct IncomeMod {
    pub multiplier: f64,
    pub add: f64,
    pub stack: String,
    /// The earners' type names, in capitals.
    pub source: String,
}

impl IncomeMod {
    #[must_use]
    pub fn new(ability: &Node) -> Self {
        Self {
            multiplier: ability.num("Income_Multiplier").unwrap_or(1.0),
            add: ability.num("Income_Additive_Value").unwrap_or(0.0),
            stack: js::trim(ability.val("Stacking_Category").unwrap_or("")).to_owned(),
            source: ability.val("Target_Stream_Source").unwrap_or("").to_uppercase(),
        }
    }
}

/// What a unit does to its side's income (`incomeModDefs`' rows), for earners of the one type its source names: as
/// an upgrade's, and stretching the earners' interval. It gives where it starts switched on, or once a hardpoint
/// that enables a special ability of its name stands; the other way about where its logic is reversed. It gives its
/// own player's earners, or its allies' too where it says.
#[derive(Debug, Clone, PartialEq)]
pub struct IncomeModAbility {
    /// Its name, in capitals.
    pub name: String,
    pub multiplier: f64,
    pub add: f64,
    pub every: f64,
    pub stack: String,
    pub source: String,
    pub on: bool,
    pub allied: bool,
    pub reverse: bool,
}

impl IncomeModAbility {
    #[must_use]
    pub fn new(ability: &Node) -> Self {
        Self {
            name: ability.attr("Name").unwrap_or("").to_uppercase(),
            multiplier: ability.num("Income_Multiplier").unwrap_or(1.0),
            add: ability.num("Income_Additive_Value").unwrap_or(0.0),
            every: ability.num("Interval_Multiplier").unwrap_or(1.0),
            stack: js::trim(ability.val("Stacking_Category").unwrap_or("")).to_owned(),
            source: js::trim(ability.val("Target_Stream_Source").unwrap_or("")).to_uppercase(),
            on: yes(ability.val("Initially_Enabled")),
            allied: yes(ability.val("Affects_All_Allied_Sources")),
            reverse: yes(ability.val("Reverse_Application_Logic")),
        }
    }

    /// Whether it gives now (`incomeModOn`).
    #[must_use]
    pub fn gives(&self, database: &Database, unit: &Unit) -> bool {
        let enables = |hardpoint: &crate::Hardpoint| {
            hardpoint.alive
                && hardpoint.kind == "HARD_POINT_ENABLE_SPECIAL_ABILITY"
                && database.hardpoints.at(hardpoint.definition).is_some_and(|definition| {
                    js::trim(definition.str("Special_Ability_Name")).to_uppercase() == self.name
                })
        };
        let on = self.on || unit.hardpoints.iter().any(enables);
        on != self.reverse
    }
}

/// The largest of each stacking category, in the order the categories came (`Math.max` keeps a value not a number).
fn keep_largest(stacks: &mut IndexMap<String, f64>, stack: &str, value: f64) {
    let largest = stacks.get(stack).map_or(value, |&held| js::max(held, value));
    stacks.insert(stack.to_owned(), largest);
}

impl World {
    /// A player's upgrade of a type takes effect (`applyUpgrade`), built at a unit where one is given: their team holds
    /// it by name, but one that raises a station; it offers its bonus sources as an alias; and in the order of its
    /// abilities it raises a station ([`World::upgrade_station`]) and gives the team income modifiers and bounties.
    /// False for a player the world lacks.
    pub fn apply_upgrade(&mut self, database: &Database, player: i32, kind: &Object<'_>, at: Option<u32>) -> bool {
        let blocks = kind.sub("Abilities");
        let abilities = || blocks.iter().flat_map(|block| block.children.iter());
        let raises = abilities().any(|ability| ability.tag.to_lowercase() == "starbase_upgrade_ability");
        let Some(team) = self.player(player).map(|owner| owner.team) else { return false };
        let name = kind.name().to_uppercase();
        let allies: Vec<i32> =
            self.players.iter().filter(|other| other.id >= 0 && other.team == team).map(|other| other.id).collect();
        if !raises && let Some(team) = self.team_mut(team) {
            team.upgrades.insert(name.clone());
        }
        self.bonus_source(database, kind, player, None, true, false);
        for ability in abilities() {
            if ability.tag.to_lowercase() == "starbase_upgrade_ability" {
                self.upgrade_station(database, player, at);
            } else if ability.tag.to_lowercase() == "income_stream_mod_ability" {
                if let Some(team) = self.team_mut(team) {
                    team.income_mods.push(IncomeMod::new(ability));
                }
            } else if ability.tag.to_lowercase() == "bounty_on_faction_ability" {
                self.bounty.add(player, ability, &name, &allies);
            }
        }
        true
    }

    /// A unit earns its team's players their share of a turn's income (`updateUnit`): its value times its side's
    /// multipliers, plus their additions, over its interval stretched by the largest of each category of its side's
    /// units' modifiers. Each player takes it by their credit adjustment, up to their limit, and counts it earned. A
    /// neutral unit earns nothing, nor one that pays only in a skirmish in a campaign.
    pub(crate) fn earn(&mut self, database: &Database, place: usize, dt: f64) {
        let unit = &self.units[place];
        let Some(income) = unit.income else { return };
        if unit.player < 0 || (income.skirmish && self.campaign) {
            return;
        }
        let source = database.types.at(unit.kind).map_or_else(String::new, |kind| kind.name().to_uppercase());
        let Some(team) = self.player(unit.player).map(|owner| owner.team) else { return };
        let (mut multiplier, mut add) = (1.0, 0.0);
        let (mut multipliers, mut adds, mut stretches) = (IndexMap::new(), IndexMap::new(), IndexMap::new());
        for upgrade in self.team(team).map(|team| team.income_mods.as_slice()).unwrap_or_default() {
            if !upgrade.source.is_empty() && !upgrade.source.contains(&source) {
                continue;
            }
            if upgrade.stack.is_empty() {
                multiplier *= upgrade.multiplier;
                add += upgrade.add;
                continue;
            }
            keep_largest(&mut multipliers, &upgrade.stack, upgrade.multiplier);
            keep_largest(&mut adds, &upgrade.stack, upgrade.add);
        }
        for &id in &self.income_mod_units {
            let Some(giver) = self.unit(id).filter(|giver| !giver.dead) else { continue };
            if self.player(giver.player).is_none_or(|owner| owner.team != team) {
                continue;
            }
            for ability in &giver.income_mod_abilities {
                let own = ability.allied || giver.player == unit.player;
                if ability.source != source || !own || !ability.gives(database, giver) {
                    continue;
                }
                keep_largest(&mut multipliers, &ability.stack, ability.multiplier);
                keep_largest(&mut adds, &ability.stack, ability.add);
                #[expect(clippy::float_cmp, reason = "the reference asks for exactly 1")]
                let plain = ability.every == 1.0;
                if !plain {
                    keep_largest(&mut stretches, &ability.stack, ability.every - 1.0);
                }
            }
        }
        let every = stretches.values().fold(0.0, |sum, stretch| sum + stretch);
        if !multipliers.is_empty() {
            multiplier = multipliers.values().fold(multiplier, |product, value| product * value);
            add = adds.values().fold(add, |sum, value| sum + value);
        }
        let value = income.value * multiplier + add;
        let rate = value / js::max(1.0, (every + 1.0) * income.interval);
        let step = rate * dt;
        let players = self.team(team).map(|team| team.players.clone()).unwrap_or_default();
        for id in players {
            if let Some(player) = self.player_mut(id) {
                let credit = player.adjust.map_or(1.0, |adjust| adjust.credit);
                let earned = player.add_credits(step * credit);
                player.stats.earned += earned;
            }
        }
        if let Some(income) = &mut self.units[place].income {
            income.rate = Some(rate);
            income.timer += dt;
            if income.timer >= income.interval {
                income.timer -= income.interval;
            }
        }
    }
}
