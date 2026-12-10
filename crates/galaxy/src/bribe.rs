//! Bribes (`galacticbribe.js`), human routes (`humanroute.js`) and where a beaten force withdraws to
//! (`fleetretreat.js`): what a faction that benefits from corruption pays to pass others' planets, which planets a
//! human's fleet may route through, and the nearest planet of the best kind to fall back on.

use js::trim;
use xml::Database;

use crate::economy::adjust_credits;
use crate::record::{Fleet, GalacticUnit, Galaxy, Intel, Planet, given};
use crate::stealth::strategic_stealth;

/// What the fog's bit for seeing fleets at a planet is (`VIS.FLEET_PRESENCE`).
pub const FLEET_PRESENCE: u32 = 16;

fn key(name: Option<&str>) -> String {
    trim(name.unwrap_or("")).to_uppercase()
}

fn same(a: Option<&str>, b: Option<&str>) -> bool {
    key(a) == key(b)
}

/// Whether a faction may bribe: it benefits from corruption (`canBribe`).
#[must_use]
pub fn can_bribe(database: &Database, faction: Option<&str>) -> bool {
    given(faction)
        .and_then(|faction| database.faction(faction))
        .is_some_and(|faction| faction.bool("Benefits_From_Corruption") == Some(true))
}

fn corrupted(planet: &Planet) -> bool {
    planet.current_corruption.unwrap_or(-1) != -1
}

/// A faction's credits, its player found trimmed in any case (`creditsOf`).
#[must_use]
pub fn credits_of(galaxy: &Galaxy, faction: Option<&str>) -> f64 {
    galaxy.players.iter().find(|player| same(Some(&player.faction), faction)).map_or(0.0, |player| player.credits)
}

/// Who controls a planet's space (`controllerOf`): its station's owner (or the planet's) where one stands; else the
/// owner of the first fleet in orbit not wholly stealthed, else of the first fleet in orbit.
#[must_use]
pub fn controller_of(galaxy: &Galaxy, database: &Database, index: usize) -> Option<String> {
    let planet = &galaxy.planets[index];
    if planet.station.is_some() && planet.space_level > 0.0 {
        return given(planet.station_owner.as_deref()).or(given(planet.owner.as_deref())).map(str::to_owned);
    }
    let here = i64::try_from(index).expect("few planets");
    let fleets: Vec<&Fleet> = galaxy
        .fleets
        .iter()
        .filter(|fleet| fleet.planet == here && fleet.leg.is_none() && !fleet.units.is_empty())
        .collect();
    let open = |fleet: &&&Fleet| {
        !fleet.units.iter().all(|unit| strategic_stealth(galaxy, database, unit, fleet.owner.as_deref()))
    };
    fleets.iter().find(open).or(fleets.first()).and_then(|fleet| fleet.owner.clone())
}

/// What a fleet's live units cost to bribe past a planet: each one's Cheap_Bribe_Cost where the planet's owner is
/// easily bribed, else its Expensive_Bribe_Cost.
fn ships_price(database: &Database, planet: &Planet, units: &[GalacticUnit]) -> f64 {
    let cheap = given(planet.owner.as_deref())
        .and_then(|owner| database.faction(owner))
        .is_some_and(|faction| faction.bool("Easily_Bribed") == Some(true));
    let tag = if cheap { "Cheap_Bribe_Cost" } else { "Expensive_Bribe_Cost" };
    let price = |unit: &GalacticUnit| {
        database.types.at(unit.carries.unwrap_or(unit.kind)).and_then(|kind| kind.num(tag)).unwrap_or(0.0)
    };
    units.iter().filter(|unit| !unit.dead).map(price).fold(0.0, |sum, price| sum + price)
}

fn multiplied(galaxy: &Galaxy, faction: Option<&str>, sum: f64) -> f64 {
    let player = galaxy.players.iter().find(|player| same(Some(&player.faction), faction));
    (sum * player.and_then(|player| player.bribe_multiplier).unwrap_or(1.0)).trunc()
}

/// What a fleet pays to pass a planet (`orderCost`): nothing for a faction that may not bribe, or past a planet it
/// controls; else its ships' price, times its player's multiplier for the AI.
#[must_use]
pub fn order_cost(galaxy: &Galaxy, database: &Database, fleet: &Fleet, index: usize, human: bool) -> f64 {
    let Some(planet) = galaxy.planets.get(index) else { return 0.0 };
    if !can_bribe(database, fleet.owner.as_deref()) {
        return 0.0;
    }
    let controller = controller_of(galaxy, database, index);
    if given(controller.as_deref()).is_some_and(|controller| same(Some(controller), fleet.owner.as_deref())) {
        return 0.0;
    }
    let sum = ships_price(database, planet, &fleet.units);
    if human { sum } else { multiplied(galaxy, fleet.owner.as_deref(), sum) }
}

/// The bribes along a path, each planet but the last that costs anything: its place, owner and cost, and the total
/// (`bribeRun`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BribeRun {
    pub nodes: Vec<(usize, Option<String>, f64)>,
    pub total: f64,
}

/// `bribeRun`.
#[must_use]
pub fn bribe_run(galaxy: &Galaxy, database: &Database, fleet: &Fleet, path: &[usize], human: bool) -> BribeRun {
    let mut run = BribeRun::default();
    for &index in path.iter().take(path.len().saturating_sub(1)) {
        let cost = order_cost(galaxy, database, fleet, index, human);
        if cost > 0.0 {
            run.nodes.push((index, galaxy.planets[index].owner.clone(), cost));
        }
    }
    run.total = run.nodes.iter().fold(0.0, |sum, node| sum + node.2);
    run
}

/// Pays a run's bribes, each to its planet's owner, where the fleet's owner can (`payBribes`); whether it could.
pub fn pay_bribes(galaxy: &mut Galaxy, database: &Database, owner: Option<&str>, run: &BribeRun) -> bool {
    if run.total.is_nan() || run.total <= 0.0 {
        return true;
    }
    if credits_of(galaxy, owner) < run.total {
        return false;
    }
    adjust_credits(galaxy, database, owner.unwrap_or(""), -run.total);
    for (_, node_owner, cost) in &run.nodes {
        if let Some(node_owner) = given(node_owner.as_deref()) {
            adjust_credits(galaxy, database, node_owner, *cost);
        }
    }
    true
}

/// What a path's bribes would cost a viewer, shown before an order (`hudQuote`): the ships' price at each corrupted
/// planet but the last controlled by another.
#[must_use]
pub fn hud_quote(galaxy: &Galaxy, database: &Database, fleet: &Fleet, path: &[usize], me: Option<&str>) -> f64 {
    if !can_bribe(database, me) {
        return 0.0;
    }
    let mut total = 0.0;
    for &index in path.iter().take(path.len().saturating_sub(1)) {
        let Some(planet) = galaxy.planets.get(index) else { continue };
        let controller = controller_of(galaxy, database, index);
        if given(controller.as_deref()).is_some_and(|controller| !same(Some(controller), me)) && corrupted(planet) {
            total += ships_price(database, planet, &fleet.units);
        }
    }
    total
}

/// Pays to pass a corrupted planet another controls without stopping, where the fleet's owner may bribe and can pay
/// (`passByBribe`); whether it did.
pub fn pass_by_bribe(galaxy: &mut Galaxy, database: &Database, fleet: usize, index: usize) -> bool {
    let Some(planet) = galaxy.planets.get(index) else { return false };
    let owner = galaxy.fleets[fleet].owner.clone();
    let controller = controller_of(galaxy, database, index);
    let theirs = given(controller.as_deref()).is_some_and(|controller| !same(Some(controller), owner.as_deref()));
    if !can_bribe(database, owner.as_deref()) || !corrupted(planet) || !theirs {
        return false;
    }
    let cost = multiplied(galaxy, owner.as_deref(), ships_price(database, planet, &galaxy.fleets[fleet].units));
    if cost > credits_of(galaxy, owner.as_deref()) {
        return false;
    }
    adjust_credits(galaxy, database, owner.as_deref().unwrap_or(""), -cost);
    true
}

/// Whether two factions are allied for routes: both named and the same, or the first naming the second among its
/// Allies (`allied`).
#[must_use]
pub fn allied(database: &Database, a: Option<&str>, b: Option<&str>) -> bool {
    let named_same = |a: Option<&str>, b: Option<&str>| given(a).is_some() && given(b).is_some() && same(a, b);
    named_same(a, b)
        || given(a)
            .and_then(|a| database.faction(a))
            .is_some_and(|faction| faction.list("Allies").iter().any(|name| named_same(Some(name), b)))
}

/// Whether a planet holds anything hostile to an owner, as it knows (`hostilePresence`): a station planet not held
/// firmly by an ally; else, where it sees fleets there or knows nothing of the planet, a fleet in orbit not its ally's.
#[must_use]
pub fn hostile_presence(
    galaxy: &Galaxy,
    database: &Database,
    planet: &Planet,
    owner: Option<&str>,
    intel: Option<&Intel>,
) -> bool {
    let holder = planet.political_owner.as_deref().or(planet.owner.as_deref());
    if planet.space_level > 0.0 {
        let neutral = holder
            .and_then(|holder| database.faction(holder))
            .is_some_and(|faction| faction.bool("Is_Neutral") == Some(true));
        let strength = if neutral { 0.0 } else { planet.political_value.unwrap_or(1.0) };
        return !(given(holder).is_some() && allied(database, owner, holder) && strength > 0.0);
    }
    if intel.is_some_and(|intel| intel.mask & FLEET_PRESENCE == 0) {
        return false;
    }
    let here = i64::try_from(planet.index).expect("few planets");
    galaxy.fleets.iter().any(|fleet| {
        fleet.planet == here
            && fleet.leg.is_none()
            && !fleet.units.is_empty()
            && !allied(database, owner, fleet.owner.as_deref())
    })
}

/// What a human's fleet pays to route through a planet, or none where it may not (`humanRoute`): unknown planets are
/// closed where the fog runs; the target, any planet for a fleet wholly stealthed, and a planet with nothing hostile
/// are free; a corrupted one costs 100 to a faction that benefits from corruption.
#[must_use]
pub fn human_penalty(
    galaxy: &Galaxy,
    database: &Database,
    fleet: &Fleet,
    planet: &Planet,
    is_target: bool,
) -> Option<f64> {
    let owner = fleet.owner.as_deref();
    let intel =
        galaxy.visibility.as_ref().map(|visibility| visibility.planets.get(planet.index).and_then(Option::as_ref));
    if let Some(intel) = intel
        && !intel.is_some_and(|intel| intel.discovered)
    {
        return None;
    }
    let stealthed =
        !fleet.units.is_empty() && fleet.units.iter().all(|unit| strategic_stealth(galaxy, database, unit, owner));
    if is_target || stealthed || !hostile_presence(galaxy, database, planet, owner, intel.flatten()) {
        return Some(0.0);
    }
    (can_bribe(database, owner) && corrupted(planet)).then_some(100.0)
}

/// The planets a human's fleet may reach from its planet along open routes (`humanReach`), its own last; a fleet at
/// no planet reaches only where it is.
#[must_use]
pub fn human_reach(galaxy: &Galaxy, database: &Database, fleet: &Fleet) -> Vec<i64> {
    let Some(start) = usize::try_from(fleet.planet).ok().filter(|&start| start < galaxy.planets.len()) else {
        return vec![fleet.planet];
    };
    let (mut seen, mut reach, mut queue) = (vec![start], Vec::new(), vec![start]);
    let mut at = 0;
    while at < queue.len() {
        for link in galaxy.links.get(queue[at]).map_or(&[][..], Vec::as_slice) {
            if seen.contains(&link.to) {
                continue;
            }
            let planet = &galaxy.planets[link.to];
            if human_penalty(galaxy, database, fleet, planet, true).is_none() {
                continue;
            }
            seen.push(link.to);
            reach.push(link.to);
            if human_penalty(galaxy, database, fleet, planet, false).is_some() {
                queue.push(link.to);
            }
        }
        at += 1;
    }
    reach.push(start);
    reach.into_iter().map(|planet| i64::try_from(planet).expect("few planets")).collect()
}

/// Where a beaten force of an owner withdraws to from a planet (`retreatDestination`): the nearest held planet, not
/// destroyed or in the background, of the first kind that has one: where the owner holds space, where it holds the
/// ground or the station, an unowned or neutral one, any. A force landing under force looks to the ground first; the
/// planet itself counts only for a landing, and never as any. Else it stays.
#[must_use]
pub fn retreat_destination(
    galaxy: &Galaxy,
    database: &Database,
    from: usize,
    owner: Option<&str>,
    land: bool,
    forced: bool,
) -> usize {
    let ours = |name: Option<&str>| name.unwrap_or("").to_uppercase() == owner.unwrap_or("").to_uppercase();
    let space_owner = |planet: &Planet| -> Option<String> {
        if planet.station.is_some() {
            return given(planet.station_owner.as_deref()).or(planet.owner.as_deref()).map(str::to_owned);
        }
        let here = i64::try_from(planet.index).expect("few planets");
        let live =
            |fleet: &&Fleet| fleet.planet == here && fleet.leg.is_none() && fleet.units.iter().any(|unit| !unit.dead);
        let fleets: Vec<&Fleet> = galaxy.fleets.iter().filter(live).collect();
        let open = |fleet: &&&Fleet| {
            fleet
                .units
                .iter()
                .any(|unit| !unit.dead && !strategic_stealth(galaxy, database, unit, fleet.owner.as_deref()))
        };
        fleets.iter().find(open).or(fleets.first()).and_then(|fleet| fleet.owner.clone())
    };
    let tier = |tier: usize, planet: &Planet| match tier {
        0 => ours(space_owner(planet).as_deref()),
        1 => {
            let held = !planet.garrison.is_empty() || !planet.ground_structures.is_empty();
            let ground = planet.ground_base_owner.clone().or_else(|| if held { planet.owner.clone() } else { None });
            ours(ground.as_deref()) || ours(planet.station_owner.as_deref())
        }
        2 => {
            let holder = planet.political_owner.as_deref().or(planet.owner.as_deref());
            given(planet.owner.as_deref()).is_none()
                || holder
                    .and_then(|holder| database.faction(holder))
                    .is_some_and(|faction| faction.bool("Is_Neutral") == Some(true))
        }
        _ => true,
    };
    let order = if land && forced { [1, 0, 2, 3] } else { [0, 1, 2, 3] };
    let origin = galaxy.planets[from].pos;
    for tier_index in order {
        let mut best = (f64::INFINITY, None);
        for (place, planet) in galaxy.planets.iter().enumerate() {
            let itself = place == from && (!land || tier_index == 3);
            if planet.destroyed
                || planet.background
                || given(planet.owner.as_deref()).is_none()
                || itself
                || !tier(tier_index, planet)
            {
                continue;
            }
            let distance = (0..3).fold(0.0, |sum, axis| {
                let offset = planet.pos[axis] - origin[axis];
                sum + offset * offset
            });
            if distance < best.0 {
                best = (distance, Some(place));
            }
        }
        if let Some(place) = best.1 {
            return place;
        }
    }
    from
}
