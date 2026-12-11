//! The galaxy's economy (`galacticeconomy.js`): what each planet earns its owner, what siphons and corruption take
//! and give, the fiscal cycle that pays it, and the credit cap. The calls the reference makes to victory and the story
//! as credits change come with them.

use indexmap::IndexMap;
use xml::{CampaignData, Database, Node, Object};

use crate::planet_abilities::step_gambling;
use crate::record::{Fiscal, Galaxy, Planet, given, text_or};
use crate::stats::planet_credit_value;

/// A part of a planet's income, by the text naming it, as the breakdowns show it.
#[derive(Debug, Clone, PartialEq)]
pub struct Term {
    pub label: String,
    pub value: f64,
}

/// What a player was paid at the end of a cycle.
#[derive(Debug, Clone, PartialEq)]
pub struct Payment {
    pub owner: String,
    pub amount: f64,
}

fn number_or(object: &Object<'_>, key: &str, default: f64) -> f64 {
    object.num(key).unwrap_or(default)
}

pub(crate) fn round_to_f32(value: f64) -> f64 {
    #[expect(clippy::cast_possible_truncation, reason = "Math.fround: to the nearest single, as JavaScript rounds")]
    let single = value as f32;
    f64::from(single)
}

pub(crate) fn neutral(database: &Database, faction: Option<&str>) -> bool {
    given(faction)
        .and_then(|faction| database.faction(faction))
        .is_some_and(|faction| faction.bool("Is_Neutral") == Some(true))
}

pub(crate) fn benefits(database: &Database, faction: Option<&str>) -> bool {
    given(faction)
        .and_then(|faction| database.faction(faction))
        .is_some_and(|faction| faction.bool("Benefits_From_Corruption") == Some(true))
}

/// How long a fiscal cycle lasts, in whole steps of 30 a second, at least one (`fiscalCycleSeconds`).
#[must_use]
pub fn fiscal_cycle_seconds(database: &Database) -> f64 {
    js::max(1.0, js::round(number_or(&database.constants(), "Fiscal_Cycle_Time_In_Secs", 45.0) * 30.0)) / 30.0
}

/// What political control makes of income (`politicalFactor`): the Political_Income_Curve's pairs of control and
/// factor, straight between them; not a number where the curve runs short.
fn political_factor(database: &Database, control: f64) -> f64 {
    let curve =
        database.constants().vec("Political_Income_Curve").unwrap_or_else(|| vec![0.0, 0.0, 1.0, 1.0, 5.0, 1.0]);
    let at = |index: usize| curve.get(index).copied().unwrap_or(f64::NAN);
    if control <= at(0) {
        return at(1);
    }
    let mut index = 2;
    while index + 1 < curve.len() {
        if control <= at(index) {
            let span = at(index) - at(index - 2);
            return if span > 0.0 {
                at(index - 1) + ((at(index + 1) - at(index - 1)) * (control - at(index - 2))) / span
            } else {
                at(index + 1)
            };
        }
        index += 2;
    }
    at(curve.len() - 1)
}

/// The fleets in orbit at each planet, in the fleets' order (`orbitFleets`).
#[must_use]
pub fn orbit_fleets(galaxy: &Galaxy) -> IndexMap<usize, Vec<usize>> {
    let mut by: IndexMap<usize, Vec<usize>> = IndexMap::new();
    for (place, fleet) in galaxy.fleets.iter().enumerate() {
        if let Ok(planet) = usize::try_from(fleet.planet)
            && fleet.leg.is_none()
        {
            by.entry(planet).or_default().push(place);
        }
    }
    by
}

/// A type's Planet Income Bonus abilities.
fn income_bonuses(database: &Database, kind: usize) -> Vec<&Node> {
    let Some(object) = database.types.at(kind) else { return Vec::new() };
    let blocks = object.sub("Abilities");
    blocks.iter().flat_map(|block| block.all("Planet_Income_Bonus_Ability")).collect()
}

/// What a planet earns a faction in a cycle (`planetIncome`), its parts given to `terms` where asked for: nothing for a
/// planet unowned or whose income is stopped; else its credit value, or its destroyed value, times this cycle's
/// multiplier, its gambling, its Force alignment, its political control, its trade routes to planets of its holder,
/// and the income bonuses of the faction's structures, garrison, station and ships there. To a single's precision.
#[must_use]
pub fn planet_income(
    galaxy: &Galaxy,
    data: (&Database, &CampaignData),
    planet: &Planet,
    owner: Option<&str>,
    orbit: Option<&IndexMap<usize, Vec<usize>>>,
    mut terms: Option<&mut Vec<Term>>,
) -> f64 {
    let (database, campaign) = data;
    let mut term = |label: &str, value: f64| {
        if let Some(terms) = terms.as_deref_mut()
            && value != 0.0
            && !value.is_nan()
        {
            terms.push(Term { label: label.to_owned(), value });
        }
        value
    };
    let halted = planet.income_halt_until != 0.0
        && !planet.income_halt_until.is_nan()
        && (planet.income_halt_until < 0.0 || planet.income_halt_until > or_zero(galaxy.time));
    if given(planet.owner.as_deref()).is_none() || planet.income_halted || halted {
        return 0.0;
    }
    let Some(kind) = database.types.at(planet.kind) else { return 0.0 };
    let value = if planet.destroyed {
        number_or(&kind, "Planet_Destroyed_Credit_Value", 0.0)
    } else {
        planet_credit_value(database, planet)
    };
    let base = value * planet.income_mult.unwrap_or(1.0);
    let gambling = planet.gambling.map_or(0.0, |gambling| gambling.modifier);
    let gambling = if gambling.is_nan() { 0.0 } else { gambling };
    let mut total = term("TEXT_ECONOMY_BASE_INCOME", base + base * gambling);
    let political_owner = given(planet.political_owner.as_deref()).or(planet.owner.as_deref());
    let faction = given(political_owner).and_then(|owner| database.faction(owner));
    let alignment = faction.map(|faction| text_or(&faction, "Force_Alignment", "Neutral").to_uppercase());
    let strength = number_or(&kind, "Force_Strength", 0.0);
    if let Some(alignment) = alignment.filter(|alignment| !alignment.is_empty() && alignment != "NEUTRAL")
        && strength > 0.0
    {
        let matches = alignment == text_or(&kind, "The_Force", "Neutral").to_uppercase();
        let (label, key, sign) = if matches {
            ("TEXT_INCOME_FORCE_ALIGNMENT", "MaxCreditIncomeAlignmentBonus", 1.0)
        } else {
            ("TEXT_INCOME_FORCE_OPPOSITION", "MaxCreditIncomeAlignmentPenalty", -1.0)
        };
        total += term(label, base * strength * number_or(&database.constants(), key, 0.5) * sign);
    }
    let factor = planet.political_value.map_or(1.0, |control| political_factor(database, control));
    let held_neutral = neutral(database, political_owner);
    if !held_neutral && factor > 0.0 {
        total += term("TEXT_INCOME_POLITICAL_CONTROL", base * (factor - 1.0));
    }
    for route in &galaxy.routes {
        if route.a != planet.index && route.b != planet.index {
            continue;
        }
        let other = &galaxy.planets[if route.a == planet.index { route.b } else { route.a }];
        let other_holder = given(other.political_owner.as_deref()).or(other.owner.as_deref());
        if other_holder == political_owner && !held_neutral {
            let gain = campaign.routes.at(route.kind).map_or(0.0, |kind| number_or(&kind, "Credit_Gain_Factor", 0.0));
            total += term("TEXT_ECONOMY_TRADE_ROUTES", base * js::max(0.0, gain));
        }
    }
    let mining = kind.bool("Planet_Is_Mining_Colony") == Some(true);
    let mut bonus = |kind: usize, by: Option<&str>| {
        if by != owner {
            return;
        }
        let Some(object) = database.types.at(kind) else { return };
        let label = match object.str("Text_ID") {
            "" => object.name(),
            text => text,
        };
        for ability in income_bonuses(database, kind) {
            let number = |tag: &str, default: f64| ability.num(tag).unwrap_or(default);
            let times = if mining { number("Additional_Multiplier_On_Mining_Colonies", 1.0) } else { 1.0 };
            let value =
                (base * number("Percentage_Income_Modifier", 0.0) + number("Absolute_Income_Modifier", 0.0)) * times;
            total += term(label, value);
        }
    };
    for unit in planet.ground_structures.iter().chain(&planet.orbital_structures).chain(&planet.garrison) {
        bonus(unit.kind, unit.owner.as_deref());
    }
    if let Some(station) = planet.station {
        bonus(station, given(planet.station_owner.as_deref()).or(planet.owner.as_deref()));
    }
    let here: Vec<usize> = match orbit {
        Some(orbit) => orbit.get(&planet.index).cloned().unwrap_or_default(),
        None => (0..galaxy.fleets.len()).collect(),
    };
    for fleet in here.into_iter().map(|place| &galaxy.fleets[place]) {
        if usize::try_from(fleet.planet) == Ok(planet.index) && fleet.leg.is_none() && fleet.owner.as_deref() == owner {
            for unit in &fleet.units {
                bonus(unit.carries.unwrap_or(unit.kind), fleet.owner.as_deref());
            }
        }
    }
    round_to_f32(total)
}

/// What a planet earns its owner once a siphon has taken its share (`netIncome`). A siphon whose time is up, on a
/// planet no longer corrupted, ends here.
pub fn net_income(
    galaxy: &mut Galaxy,
    data: (&Database, &CampaignData),
    planet: usize,
    owner: Option<&str>,
    orbit: Option<&IndexMap<usize, Vec<usize>>>,
) -> f64 {
    let gross = planet_income(galaxy, data, &galaxy.planets[planet], owner, orbit, None);
    let time = galaxy.time;
    let at = &mut galaxy.planets[planet];
    if given(at.credit_siphon_owner.as_deref()).is_none() {
        return gross;
    }
    let end = if at.credit_siphon_end.is_nan() { 0.0 } else { at.credit_siphon_end };
    if at.current_corruption.unwrap_or(-1) == -1 && end < time {
        at.credit_siphon_owner = None;
        at.credit_siphon_pct = Some(0.0);
        at.credit_siphon_amount = 0.0;
        at.credit_siphon_type = None;
        return gross;
    }
    let share = at.credit_siphon_pct.unwrap_or(0.0);
    at.credit_siphon_amount = if (0.0..=1.0).contains(&share) { round_to_f32(gross * share) } else { 0.0 };
    round_to_f32(gross - at.credit_siphon_amount)
}

/// The share of a corrupted planet's income its kind of corruption gives the faction that benefits.
fn corruption_share(database: &Database, corruption: i32) -> f64 {
    let Ok(place) = usize::try_from(corruption) else { return 0.0 };
    if place >= 8 {
        return 0.0;
    }
    let shares = database.constants().vec("Corruption_Choice_Income_Percentage").unwrap_or_default();
    shares.get(place).copied().filter(|share| !share.is_nan()).unwrap_or(0.0)
}

/// What a faction earns in a cycle (`playerIncome`): its planets' net incomes; where it benefits from corruption, its
/// share of others' corrupted planets and the credits pirates took for it, taken from them when `commit`; and what it
/// siphons from others' planets. Summed at a single's precision.
pub fn player_income(galaxy: &mut Galaxy, data: (&Database, &CampaignData), owner: &str, commit: bool) -> f64 {
    let database = data.0;
    let mut total = 0.0;
    let benefit = benefits(database, Some(owner));
    let orbit = orbit_fleets(galaxy);
    for planet in 0..galaxy.planets.len() {
        let planet_owner = galaxy.planets[planet].owner.clone();
        let corruption = galaxy.planets[planet].current_corruption.unwrap_or(-1);
        if planet_owner.as_deref() == Some(owner) {
            total = round_to_f32(total + net_income(galaxy, data, planet, Some(owner), Some(&orbit)));
        } else if benefit && given(planet_owner.as_deref()).is_some() && corruption != -1 {
            let share = corruption_share(database, corruption);
            let income =
                planet_income(galaxy, data, &galaxy.planets[planet], planet_owner.as_deref(), Some(&orbit), None);
            let gain = round_to_f32(income * share);
            if share > 0.0 && gain > 0.0 {
                total = round_to_f32(total + gain);
            }
        }
        if galaxy.planets[planet].credit_siphon_owner.as_deref() == Some(owner)
            && planet_owner.as_deref() != Some(owner)
        {
            net_income(galaxy, data, planet, planet_owner.as_deref(), Some(&orbit));
            let at = &galaxy.planets[planet];
            if at.credit_siphon_owner.as_deref() == Some(owner) {
                let amount = if at.credit_siphon_amount.is_nan() { 0.0 } else { at.credit_siphon_amount };
                total = round_to_f32(total + amount);
            }
        }
        let piracy = galaxy.planets[planet].piracy;
        if benefit && piracy > 0.0 {
            total = round_to_f32(total + piracy);
            if commit {
                galaxy.planets[planet].piracy = 0.0;
            }
        }
    }
    total
}

/// What a faction earns, by the texts naming each part, and its share of corruption where it benefits from it
/// (`incomeBreakdown`).
pub fn income_breakdown(
    galaxy: &mut Galaxy,
    data: (&Database, &CampaignData),
    owner: &str,
) -> (Vec<Term>, Option<f64>) {
    let database = data.0;
    let mut sums: Vec<Term> = Vec::new();
    let mut add = |label: &str, value: f64| {
        if value == 0.0 || value.is_nan() {
            return;
        }
        match sums.iter_mut().find(|sum| sum.label == label) {
            Some(sum) => sum.value = or_zero(sum.value) + value,
            None => sums.push(Term { label: label.to_owned(), value }),
        }
    };
    let orbit = orbit_fleets(galaxy);
    let benefit = benefits(database, Some(owner));
    let mut corruption = 0.0;
    for planet in 0..galaxy.planets.len() {
        let planet_owner = galaxy.planets[planet].owner.clone();
        let kind = galaxy.planets[planet].current_corruption.unwrap_or(-1);
        if planet_owner.as_deref() == Some(owner) {
            let mut terms = Vec::new();
            let _ = planet_income(galaxy, data, &galaxy.planets[planet], Some(owner), Some(&orbit), Some(&mut terms));
            for term in terms {
                add(&term.label, term.value);
            }
            net_income(galaxy, data, planet, Some(owner), Some(&orbit));
            let at = &galaxy.planets[planet];
            if given(at.credit_siphon_owner.as_deref()).is_some() {
                add("TEXT_ECONOMY_SMUGGLING", -or_zero(at.credit_siphon_amount));
            }
        } else if benefit
            && given(planet_owner.as_deref()).is_some()
            && !benefits(database, planet_owner.as_deref())
            && kind != -1
        {
            let share = corruption_share(database, kind);
            if share > 0.0 {
                corruption +=
                    planet_income(galaxy, data, &galaxy.planets[planet], planet_owner.as_deref(), Some(&orbit), None)
                        * share;
            }
        }
        if galaxy.planets[planet].credit_siphon_owner.as_deref() == Some(owner)
            && planet_owner.as_deref() != Some(owner)
        {
            net_income(galaxy, data, planet, planet_owner.as_deref(), Some(&orbit));
            add("TEXT_INCOME_SMUGGLER", or_zero(galaxy.planets[planet].credit_siphon_amount));
        }
    }
    (sums, benefit.then_some(corruption))
}

/// A number, or 0 where it is not one (`x || 0`).
fn or_zero(value: f64) -> f64 {
    if value.is_nan() { 0.0 } else { value }
}

/// What a planet earns its owner, by the texts naming each part, as a viewer is shown it (`planetBreakdown`): with
/// what corruption and pirates give a viewer that benefits from corruption, and what a siphon takes. Each part comes
/// with whether it takes the viewer's tint.
pub fn planet_breakdown(
    galaxy: &mut Galaxy,
    data: (&Database, &CampaignData),
    planet: usize,
    viewer: Option<&str>,
) -> Vec<(Term, bool)> {
    let database = data.0;
    let orbit = orbit_fleets(galaxy);
    let owner = galaxy.planets[planet].owner.clone();
    let mut terms = Vec::new();
    let _ = planet_income(galaxy, data, &galaxy.planets[planet], owner.as_deref(), Some(&orbit), Some(&mut terms));
    let mut rows: Vec<(Term, bool)> = terms.into_iter().map(|term| (term, false)).collect();
    let benefit = benefits(database, viewer);
    let kind = galaxy.planets[planet].current_corruption.unwrap_or(-1);
    if benefit && owner.as_deref() != viewer && kind != -1 {
        let income = planet_income(galaxy, data, &galaxy.planets[planet], owner.as_deref(), Some(&orbit), None);
        let gain = income * corruption_share(database, kind);
        if gain > 0.0 {
            rows.push((Term { label: "TEXT_ENCYCLOPEDIA_PLANET_CORRUPTION_INCOME".to_owned(), value: gain }, true));
        }
    }
    let piracy = galaxy.planets[planet].piracy;
    if benefit && piracy > 0.0 {
        rows.push((Term { label: "TEXT_INCOME_PIRACY".to_owned(), value: piracy }, true));
    }
    net_income(galaxy, data, planet, owner.as_deref(), Some(&orbit));
    let at = &galaxy.planets[planet];
    if given(at.credit_siphon_owner.as_deref()).is_some()
        && at.credit_siphon_amount != 0.0
        && !at.credit_siphon_amount.is_nan()
    {
        rows.push((Term { label: "TEXT_INCOME_SMUGGLER".to_owned(), value: -at.credit_siphon_amount }, false));
    }
    rows
}

/// The most credits a faction may hold (`creditCap`): the campaign's, where it sets one; else Credit_Cap_Per_Planet for
/// each of its planets not in the background, at least one, or no cap where that is below 0.
#[must_use]
pub fn credit_cap(galaxy: &Galaxy, database: &Database, owner: &str) -> f64 {
    if galaxy.credit_cap_override != 0.0 && !galaxy.credit_cap_override.is_nan() {
        return galaxy.credit_cap_override;
    }
    let per_planet = number_or(&database.constants(), "Credit_Cap_Per_Planet", 40_000.0);
    if per_planet < 0.0 {
        return f64::INFINITY;
    }
    let held =
        galaxy.planets.iter().filter(|planet| planet.owner.as_deref() == Some(owner) && !planet.background).count();
    #[expect(clippy::cast_precision_loss, reason = "a galaxy's planets are far fewer than 2^52")]
    let held = held as f64;
    js::max(1.0, held) * per_planet
}

/// Changes a faction's credits (`adjustCredits`): a gain times its player's multiplier, the total held between 0 and
/// its cap, at a single's precision. The credits held after, where the faction has a player; the turn tells victory
/// and the story of the change.
pub fn adjust_credits(galaxy: &mut Galaxy, database: &Database, owner: &str, amount: f64) -> Option<f64> {
    let cap = credit_cap(galaxy, database, owner);
    let player = galaxy.players.iter_mut().find(|player| player.faction == owner)?;
    let amount = if amount > 0.0 { amount * player.credit_multiplier.unwrap_or(1.0) } else { amount };
    player.credits = js::max(0.0, js::min(cap, round_to_f32(player.credits + amount)));
    Some(player.credits)
}

/// The fiscal cycle under way, counted from 1 (`cycleNumber`).
#[must_use]
pub fn cycle_number(galaxy: &Galaxy) -> u32 {
    galaxy.fiscal.map_or(0, |fiscal| fiscal.cycle) + 1
}

/// Income's step (`stepIncome`): time passes, the gambling arenas play, every player's credits are held to their cap;
/// and where a cycle ends, each player is paid what they earn, each planet's black market sets its next multiplier,
/// and the next cycle begins. The payments made, in the players' order; the turn tells victory that a cycle ended.
pub fn step_income(galaxy: &mut Galaxy, data: (&Database, &CampaignData), seconds: f64) -> Vec<Payment> {
    let database = data.0;
    let interval = fiscal_cycle_seconds(database);
    let fiscal = *galaxy.fiscal.get_or_insert(Fiscal { cycle: 0, previous: 0.0, next: interval });
    galaxy.time = or_zero(galaxy.time) + seconds;
    step_gambling(galaxy, database, galaxy.time);
    for at in 0..galaxy.players.len() {
        let cap = credit_cap(galaxy, database, &galaxy.players[at].faction);
        galaxy.players[at].credits = js::min(galaxy.players[at].credits, cap);
    }
    if galaxy.time + 1e-7 < fiscal.next {
        return Vec::new();
    }
    let mut payments = Vec::new();
    for at in 0..galaxy.players.len() {
        let owner = galaxy.players[at].faction.clone();
        let amount = player_income(galaxy, data, &owner, true);
        adjust_credits(galaxy, database, &owner, amount);
        payments.push(Payment { owner, amount });
    }
    let constants = database.constants();
    let (least, most) = (
        number_or(&constants, "Black_Market_Income_Mult_Min", 1.0),
        number_or(&constants, "Black_Market_Income_Mult_Max", 1.0),
    );
    for at in 0..galaxy.planets.len() {
        let planet = &galaxy.planets[at];
        let influenced = database
            .types
            .at(planet.kind)
            .is_some_and(|kind| kind.bool("Planet_Black_Market_Influences") == Some(true));
        let multiplier =
            if influenced && !planet.destroyed { least + galaxy.random.draw() * (most - least) } else { 1.0 };
        galaxy.planets[at].income_mult = Some(multiplier);
    }
    galaxy.fiscal = Some(Fiscal { cycle: fiscal.cycle + 1, previous: fiscal.next, next: fiscal.next + interval });
    payments
}
