//! Production's queues (`galacticproduction.js`'s `queueUnit`, `queueAIProduction`, `cancelProduction` and
//! `stepProduction`): what is queued, paid for, built and placed.

use xml::Database;

use crate::economy::adjust_credits;
use crate::forces::{ForceKind, OrbitEntry, force_kind, place_starting_force};
use crate::prerequisites::{ai_production_block, enemy_in_orbit, pay_as_you_go, production_block};
use crate::production::{
    QueueKind, ground_level, has_behavior, kind_of, number_or, object, production_context, production_cost,
    production_time, strategic_production_kind,
};
use crate::record::{BaseLevels, Galaxy, ProductionItem, UnitPlace, given};
use crate::tech::{set_tech_level, tech_advance};

/// The AI's side of what it queued (`productionHooks`): it pays as the item is built, and hears when the item fails
/// or is done. The AI comes with its own slice.
pub trait ProductionAi {
    /// Pays `amount` towards an item; whether it could.
    fn pay(&mut self, item: &ProductionItem, amount: f64) -> bool;
    fn failed(&mut self, item: &ProductionItem);
    fn complete(&mut self, item: &ProductionItem, record: Option<UnitPlace>);
}

/// What production did in a step: each item built, and each station interrupted by an enemy in orbit.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Built {
    pub completed: Vec<Completed>,
    pub interrupted: Vec<(usize, Option<String>, usize)>,
    /// Fleets that entered orbit as what was built was placed.
    pub entered: Vec<OrbitEntry>,
}

/// An item built: where, what and whose, the unit placed, and the technology level it raised its owner to.
#[derive(Debug, Clone, PartialEq)]
pub struct Completed {
    pub planet: usize,
    pub kind: usize,
    pub owner: Option<String>,
    pub record: Option<UnitPlace>,
    pub tech: Option<Option<f64>>,
}

fn queue_mut(galaxy: &mut Galaxy, planet: usize, queue: QueueKind) -> &mut Vec<ProductionItem> {
    let production = &mut galaxy.planets[planet].production;
    match queue {
        QueueKind::Space => &mut production.space,
        QueueKind::Ground => &mut production.ground,
    }
}

/// Queues a type for a faction at a planet (`queueUnit`), paying for it up front unless it pays as it goes. Why not,
/// where refused.
pub fn queue_unit(
    galaxy: &mut Galaxy,
    database: &Database,
    planet: usize,
    owner: &str,
    kind: usize,
) -> Option<&'static str> {
    if planet >= galaxy.planets.len() {
        return Some(crate::prerequisites::NO_PLANET);
    }
    let context = production_context(galaxy, database, planet, Some(owner));
    if let Some(why) = production_block(galaxy, database, (planet, owner, kind), &context) {
        return Some(why);
    }
    let cost = production_cost(galaxy, database, planet, Some(owner), kind, &context);
    let total = production_time(galaxy, database, planet, Some(owner), kind, &context);
    let pay_as_you_go = pay_as_you_go(galaxy, database, owner);
    if !pay_as_you_go {
        adjust_credits(galaxy, database, owner, -cost);
    }
    let queue = kind_of(&object(database, kind)).unwrap_or(QueueKind::Ground);
    let paid = if pay_as_you_go { 0.0 } else { f64::NAN };
    let item = ProductionItem {
        kind,
        owner: Some(owner.to_owned()),
        cost,
        total,
        left: total,
        pay_as_you_go,
        paid,
        ..ProductionItem::default()
    };
    queue_mut(galaxy, planet, queue).push(item);
    None
}

/// Queues a type for the AI at a planet (`queueAIProduction`), its time times the AI's galactic build multiplier; the
/// AI pays as it is built. Where it is in its queue, where allowed.
pub fn queue_ai_production(
    galaxy: &mut Galaxy,
    database: &Database,
    (planet, owner, kind): (usize, &str, usize),
    multiplier: f64,
) -> Option<(QueueKind, usize)> {
    if ai_production_block(galaxy, database, (planet, owner, kind), None, None).is_some() {
        return None;
    }
    let context = production_context(galaxy, database, planet, Some(owner));
    let queue = strategic_production_kind(&object(database, kind))?;
    let time = production_time(galaxy, database, planet, Some(owner), kind, &context);
    let total = js::max(0.0, (time * multiplier * 30.0).trunc() / 30.0);
    let cost = production_cost(galaxy, database, planet, Some(owner), kind, &context);
    let item = ProductionItem {
        kind,
        owner: Some(owner.to_owned()),
        planet: Some(planet),
        cost,
        total,
        left: total,
        ai: true,
        ..ProductionItem::default()
    };
    let list = queue_mut(galaxy, planet, queue);
    list.push(item);
    Some((queue, list.len() - 1))
}

/// Takes an item of a faction's from a planet's queue, giving back what was paid (`cancelProduction`); whether it was.
pub fn cancel_production(
    galaxy: &mut Galaxy,
    database: &Database,
    planet: usize,
    owner: &str,
    (queue, at): (QueueKind, usize),
) -> bool {
    let Some(place) = galaxy.planets.get(planet) else { return false };
    if place.owner.as_deref() != Some(owner) {
        return false;
    }
    let list = queue_mut(galaxy, planet, queue);
    if list.get(at).is_none_or(|item| item.owner.as_deref() != Some(owner)) {
        return false;
    }
    let item = list.remove(at);
    let refund = if item.ai || item.pay_as_you_go { or_zero(item.paid) } else { item.cost };
    adjust_credits(galaxy, database, owner, refund);
    true
}

fn or_zero(value: f64) -> f64 {
    if value.is_nan() { 0.0 } else { value }
}

const PLACED_ELSEWHERE: [&str; 4] =
    ["DUMMY_STAR_BASE", "DUMMY_GROUND_BASE", "DUMMY_ORBITAL_STRUCTURE", "DUMMY_GROUND_STRUCTURE"];
const ORBITAL_PRODUCT: [&str; 4] =
    ["FLEET", "DUMMY_SPACE_FIGHTER_SQUADRON", "DUMMY_ORBITAL_STRUCTURE", "DUMMY_STARSHIP"];

/// Production's step (`stepProduction`), planet by planet. Items whose owner no longer holds the planet or has no
/// player go, as do those a fall in the owner's base levels since the last step bars. Then, unless the first of a
/// queue is a ship or orbital structure with no station of its owner's there, or a station an enemy in orbit
/// interrupts (outside a battle `in_battle` names), which halts the planet's production this step, the first item of
/// each queue is built for `seconds`, paid for as it goes where so; one done is placed (a station below level 2 clears
/// the orbital structures), counted, refunded where it placed nothing it should have, or raises its owner's
/// technology.
pub fn step_production(
    galaxy: &mut Galaxy,
    database: &Database,
    seconds: f64,
    mut ai: Option<&mut dyn ProductionAi>,
    in_battle: &dyn Fn(usize) -> bool,
) -> Built {
    let mut built = Built::default();
    for planet in 0..galaxy.planets.len() {
        let at = &galaxy.planets[planet];
        let station_owner =
            at.station.map(|_| given(at.station_owner.as_deref()).or(at.owner.as_deref()).map(str::to_owned));
        let own_station = at.station.is_some()
            && station_owner.as_ref().is_some_and(|holder| holder.as_deref() == at.owner.as_deref());
        let levels = BaseLevels {
            ground: ground_level(at, at.owner.as_deref()),
            space: if own_station { or_zero(at.space_level) } else { 0.0 },
        };
        let seen = galaxy.planets[planet].production_levels.replace(levels);
        for queue in [QueueKind::Space, QueueKind::Ground] {
            let changed = seen.is_some_and(|seen| match queue {
                QueueKind::Space => levels.space < seen.space,
                QueueKind::Ground => levels.ground < seen.ground,
            });
            let mut index = queue_mut(galaxy, planet, queue).len();
            while index > 0 {
                index -= 1;
                let item = queue_mut(galaxy, planet, queue)[index].clone();
                let at = &galaxy.planets[planet];
                let gone = at.owner != item.owner
                    || !galaxy.players.iter().any(|player| Some(&player.faction) == item.owner.as_ref())
                    || (changed && barred(galaxy, database, planet, &item, levels));
                if gone {
                    queue_mut(galaxy, planet, queue).remove(index);
                    if item.ai
                        && let Some(ai) = ai.as_deref_mut()
                    {
                        ai.failed(&item);
                    }
                }
            }
        }
        if halted(galaxy, database, planet, station_owner.as_ref(), (&mut ai, in_battle), &mut built) {
            continue;
        }
        for queue in [QueueKind::Space, QueueKind::Ground] {
            build_first(galaxy, database, (planet, queue), seconds, &mut ai, &mut built);
        }
    }
    built
}

/// Whether a fall in base levels bars an item: below its ground or star base level, or short of its structures or
/// orbiting units.
fn barred(galaxy: &Galaxy, database: &Database, planet: usize, item: &ProductionItem, levels: BaseLevels) -> bool {
    let object = object(database, item.kind);
    let owner = item.owner.as_deref();
    levels.ground < number_or(&object, "Required_Ground_Base_Level", 0.0)
        || levels.space < number_or(&object, "Required_Star_Base_Level", 0.0)
        || crate::prerequisites::prerequisite_structures_missing(galaxy, database, planet, owner, item.kind)
}

fn halted(
    galaxy: &mut Galaxy,
    database: &Database,
    planet: usize,
    station_owner: Option<&Option<String>>,
    (ai, in_battle): (&mut Option<&mut dyn ProductionAi>, &dyn Fn(usize) -> bool),
    built: &mut Built,
) -> bool {
    for queue in [QueueKind::Space, QueueKind::Ground] {
        let Some(item) = queue_mut(galaxy, planet, queue).first().cloned() else { continue };
        let object = object(database, item.kind);
        let station_holder = station_owner.cloned().flatten();
        if ORBITAL_PRODUCT.iter().any(|behaviour| has_behavior(&object, behaviour)) && station_holder != item.owner {
            queue_mut(galaxy, planet, queue).remove(0);
            if item.ai
                && let Some(ai) = ai.as_deref_mut()
            {
                ai.failed(&item);
            }
            return true;
        }
        let index = galaxy.planets[planet].index;
        if has_behavior(&object, "DUMMY_STAR_BASE")
            && !in_battle(index)
            && enemy_in_orbit(galaxy, database, &galaxy.planets[planet], item.owner.as_deref())
        {
            queue_mut(galaxy, planet, queue).remove(0);
            if item.ai
                && let Some(ai) = ai.as_deref_mut()
            {
                ai.failed(&item);
            }
            built.interrupted.push((planet, item.owner.clone(), item.kind));
            return true;
        }
    }
    false
}

fn build_first(
    galaxy: &mut Galaxy,
    database: &Database,
    (planet, queue): (usize, QueueKind),
    seconds: f64,
    ai: &mut Option<&mut dyn ProductionAi>,
    built: &mut Built,
) {
    let Some(mut item) = queue_mut(galaxy, planet, queue).first().cloned() else { return };
    let next = js::max(0.0, item.left - seconds);
    let share = |item: &ProductionItem| {
        if item.total > 0.0 { ((item.left - next) / item.total) * item.cost } else { item.cost - or_zero(item.paid) }
    };
    if item.pay_as_you_go {
        let owner = item.owner.clone().unwrap_or_default();
        let amount = share(&item);
        let credits = galaxy.players.iter().find(|player| player.faction == owner).map_or(0.0, |player| player.credits);
        if amount > credits {
            return;
        }
        adjust_credits(galaxy, database, &owner, -amount);
        item.paid = or_zero(item.paid) + amount;
        queue_mut(galaxy, planet, queue)[0].paid = item.paid;
    }
    if item.ai {
        let amount = share(&item);
        let Some(ai) = ai.as_deref_mut() else { return };
        if !ai.pay(&item, amount) {
            return;
        }
        item.paid = or_zero(item.paid) + amount;
        queue_mut(galaxy, planet, queue)[0].paid = item.paid;
    }
    queue_mut(galaxy, planet, queue)[0].left = next;
    if next > 1e-7 {
        return;
    }
    let item = queue_mut(galaxy, planet, queue).remove(0);
    complete(galaxy, database, planet, item, ai, built);
}

fn complete(
    galaxy: &mut Galaxy,
    database: &Database,
    planet: usize,
    item: ProductionItem,
    ai: &mut Option<&mut dyn ProductionAi>,
    built: &mut Built,
) {
    let object = object(database, item.kind);
    let advance = tech_advance(&object);
    let owner = item.owner.clone().unwrap_or_default();
    if force_kind(&object) == Some(ForceKind::Station) && number_or(&object, "Base_Level", 0.0) < 2.0 {
        galaxy.planets[planet].orbital_structures.clear();
        // What was built here earlier this step and is cleared is no longer held.
        for done in built.completed.iter_mut().filter(|done| done.planet == galaxy.planets[planet].index) {
            if matches!(done.record, Some(UnitPlace::OrbitalStructure { .. })) {
                done.record = None;
            }
        }
    }
    let record = if advance > 0.0 {
        None
    } else {
        place_starting_force(galaxy, database, (planet, Some(&owner), item.kind), &mut built.entered)
    };
    if advance <= 0.0 && record.is_none() && !PLACED_ELSEWHERE.iter().any(|behaviour| has_behavior(&object, behaviour))
    {
        let refund = if item.ai || item.pay_as_you_go { or_zero(item.paid) } else { item.cost };
        adjust_credits(galaxy, database, &owner, refund);
    }
    if let Some(player) = galaxy.players.iter_mut().find(|player| Some(&player.faction) == item.owner.as_ref()) {
        let count = player.built_counts.entry(object.name().to_owned()).or_insert(0.0);
        *count = or_zero(*count) + 1.0;
    }
    let tech = (advance > 0.0).then(|| set_tech_level(galaxy, database, &owner, advance, true));
    built.completed.push(Completed {
        planet: galaxy.planets[planet].index,
        kind: item.kind,
        owner: item.owner.clone(),
        record,
        tech,
    });
    if item.ai
        && let Some(ai) = ai.as_deref_mut()
    {
        ai.complete(&item, record);
    }
}
