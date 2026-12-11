//! Detecting stealthed heroes (`galacticdetect.js`): units with a detection ability look at their planet now and then,
//! and send a hostile hero found there to respawn, or clear a siphon on their side's planet.

use xml::{Database, Node, Object};

use crate::corruption::clear_siphon;
use crate::hero_respawn::{ability_respawn_time, schedule_hero_respawn};
use crate::record::{GalacticUnit, Galaxy, UnitPlace};
use crate::stealth::strategic_stealth;

const DETECT: &str = "DETECT_HERO_ABILITY";
const ELIMINATE: &str = "ELIMINATE_HERO_ABILITY";

/// A name in capitals, none being empty (`key`).
fn key(name: Option<&str>) -> String {
    name.unwrap_or_default().to_uppercase()
}

/// Whether a value says yes: yes, true or 1, in any case, trimmed (`yes`).
fn yes(value: Option<&str>) -> bool {
    let value = js::trim(value.unwrap_or_default());
    ["yes", "true", "1"].iter().any(|word| value.eq_ignore_ascii_case(word))
}

/// Whether two owners are the same, none matching none, or the first counts the second among its Allies (`allied`).
fn allied(database: &Database, a: Option<&str>, b: Option<&str>) -> bool {
    key(a) == key(b)
        || a.and_then(|a| database.faction(a))
            .is_some_and(|faction| faction.list("Allies").iter().any(|name| key(Some(name)) == key(b)))
}

/// A type and the members of its company or squadron that are types (`membersOf`).
fn members_of(database: &Database, kind: usize) -> Vec<Object<'_>> {
    let Some(root) = database.types.at(kind) else { return Vec::new() };
    let names = [root.list("Company_Units"), root.list("Squadron_Units")].concat();
    let members = names.into_iter().filter_map(|name| database.object_type(name));
    core::iter::once(root).chain(members).collect()
}

/// A unit's type, or the company's it carries, and their members.
fn members<'a>(database: &'a Database, unit: &GalacticUnit) -> Vec<Object<'a>> {
    members_of(database, unit.carries.unwrap_or(unit.kind))
}

/// The first of a unit's types that is a hero, named or generic (`heroOf`).
fn hero_of<'a>(database: &'a Database, unit: &GalacticUnit) -> Option<Object<'a>> {
    members(database, unit)
        .into_iter()
        .find(|object| object.bool("Is_Named_Hero") == Some(true) || object.bool("Is_Generic_Hero") == Some(true))
}

/// A unit's abilities of a tag, enabled at first (by default), or all of them for `*` (`abilities`).
fn abilities<'a>(database: &'a Database, unit: &GalacticUnit, tag: &str) -> Vec<&'a Node> {
    let all = members(database, unit)
        .into_iter()
        .flat_map(|object| object.sub("Abilities").iter().flat_map(|block| &block.children));
    if tag == "*" {
        return all.collect();
    }
    let enabled = |ability: &Node| yes(Some(ability.val("Initially_Enabled").unwrap_or("Yes")));
    all.filter(|ability| key(Some(&ability.tag)) == tag && enabled(ability)).collect()
}

fn number(ability: &Node, tag: &str) -> f64 {
    ability.num(tag).unwrap_or(0.0)
}

/// A unit at a planet, alive: where it is and its owner (its own on the ground, its fleet's in orbit).
#[derive(Debug, Clone)]
struct Present {
    place: Option<UnitPlace>,
    owner: Option<String>,
}

/// The living units on a planet and in orbit there, not in a jump (`onPlanet`).
fn on_planet(galaxy: &Galaxy, planet: usize) -> Vec<Present> {
    let at = &galaxy.planets[planet];
    let ground = at.garrison.iter().enumerate().filter(|(_, unit)| !unit.dead).map(|(unit, record)| Present {
        place: Some(UnitPlace::Garrison { planet, unit }),
        owner: record.owner.clone(),
    });
    let orbit =
        galaxy.fleets.iter().enumerate().filter(|(_, fleet)| fleet.planet == planet as i64 && fleet.leg.is_none());
    let space = orbit.flat_map(|(index, fleet)| {
        fleet.units.iter().enumerate().filter(|(_, unit)| !unit.dead).map(move |(unit, _)| Present {
            place: Some(UnitPlace::Fleet { fleet: index, unit }),
            owner: fleet.owner.clone(),
        })
    });
    ground.chain(space).collect()
}

/// How likely the units hostile to a viewer at a planet are to see through stealth (`antiStealth`): one less the
/// chance each misses, by its best Detection_Chance kept between 0 and 1.
#[must_use]
pub fn anti_stealth(
    galaxy: &Galaxy,
    database: &Database,
    (planet, viewer): (usize, &str),
    hostile: &dyn Fn(Option<&str>, &str) -> bool,
) -> f64 {
    let mut keep = 1.0;
    for present in on_planet(galaxy, planet) {
        if !hostile(present.owner.as_deref(), viewer) {
            continue;
        }
        let unit = galaxy.unit(present.place.unwrap_or_else(|| unreachable!("a unit just found")));
        let best = abilities(database, unit, DETECT)
            .iter()
            .fold(0.0, |best, ability| js::max(best, number(ability, "Detection_Chance")));
        keep *= 1.0 - js::min(1.0, js::max(0.0, best));
    }
    1.0 - keep
}

/// The unit a present entry names, while it lives.
fn record<'g>(galaxy: &'g Galaxy, present: &Present) -> Option<&'g GalacticUnit> {
    present.place.map(|place| galaxy.unit(place)).filter(|unit| !unit.dead)
}

/// Where each of a list's entries goes once those not kept are dropped.
fn shifted(kept: impl Iterator<Item = bool>) -> Vec<Option<usize>> {
    let mut next = 0;
    kept.map(|kept| {
        let place = next;
        next += usize::from(kept);
        kept.then_some(place)
    })
    .collect()
}

/// Drops the dead from a planet's garrison and from every fleet, and the fleets left empty, naming the entries
/// present where they now are (none for the dead).
fn drop_dead(galaxy: &mut Galaxy, planet: usize, here: &mut [Present]) {
    let garrison = shifted(galaxy.planets[planet].garrison.iter().map(|unit| !unit.dead));
    let units: Vec<Vec<Option<usize>>> =
        galaxy.fleets.iter().map(|fleet| shifted(fleet.units.iter().map(|unit| !unit.dead))).collect();
    let fleets = shifted(units.iter().map(|places| places.iter().any(Option::is_some)));
    for present in here.iter_mut() {
        present.place = match present.place {
            Some(UnitPlace::Garrison { planet, unit }) => {
                garrison[unit].map(|unit| UnitPlace::Garrison { planet, unit })
            }
            Some(UnitPlace::Fleet { fleet, unit }) => {
                fleets[fleet].zip(units[fleet][unit]).map(|(fleet, unit)| UnitPlace::Fleet { fleet, unit })
            }
            other => other,
        };
    }
    galaxy.planets[planet].garrison.retain(|unit| !unit.dead);
    for fleet in &mut galaxy.fleets {
        fleet.units.retain(|unit| !unit.dead);
    }
    galaxy.fleets.retain(|fleet| !fleet.units.is_empty());
}

/// The detector's eliminating abilities used when it finds a hero (`eliminators`).
fn eliminators<'a>(database: &'a Database, unit: &GalacticUnit) -> Vec<&'a Node> {
    let style = |ability: &Node| key(Some(js::trim(ability.val("Activation_Style").unwrap_or_default())));
    abilities(database, unit, ELIMINATE).into_iter().filter(|ability| style(ability) == "HERO_DETECTED").collect()
}

/// The detector's eliminating ability despawns it too, where it says so, sending it to respawn after the ability's
/// time.
fn despawn_detector(
    galaxy: &mut Galaxy,
    database: &Database,
    (planet, detector): (usize, &Present),
    ability: &Node,
    despawned: &mut Vec<GalacticUnit>,
) {
    if !yes(ability.val("Causes_Despawn")) {
        return;
    }
    let unit = galaxy.unit(detector.place.unwrap_or_else(|| unreachable!("a living detector"))).clone();
    despawned.push(unit.clone());
    let time = ability_respawn_time(Some(ability), &mut || galaxy.random.draw());
    schedule_hero_respawn(galaxy, database, (&unit, planet), (detector.owner.as_deref(), None), (time, true));
}

/// Sends a hero found to respawn (`eliminateHero`), unless allied or a generic hero found by a named one; then drops
/// the dead. Whether it fired.
fn eliminate_hero(
    galaxy: &mut Galaxy,
    database: &Database,
    (planet, here): (usize, &mut [Present]),
    (detector, target): (usize, usize),
    despawned: &mut Vec<GalacticUnit>,
) -> bool {
    let (Some(by), Some(found)) = (record(galaxy, &here[detector]), record(galaxy, &here[target])) else {
        return false;
    };
    let (user, victim) = (hero_of(database, by), hero_of(database, found));
    let Some(victim) = victim else { return false };
    if allied(database, here[detector].owner.as_deref(), here[target].owner.as_deref()) {
        return false;
    }
    if user.is_some_and(|user| user.bool("Is_Named_Hero") == Some(true)) && victim.bool("Is_Generic_Hero") == Some(true)
    {
        return false;
    }
    let mut fired = false;
    for ability in eliminators(database, by) {
        let Some(place) = here[target].place.filter(|&place| !galaxy.unit(place).dead) else { break };
        let unit = galaxy.unit_mut(place);
        unit.dead = true;
        let unit = unit.clone();
        despawned.push(unit.clone());
        schedule_hero_respawn(galaxy, database, (&unit, planet), (here[target].owner.as_deref(), None), (0.0, true));
        despawn_detector(galaxy, database, (planet, &here[detector]), ability, despawned);
        fired = true;
    }
    if fired {
        drop_dead(galaxy, planet, here);
    }
    fired
}

/// Clears the siphon on a planet the detector's side holds (`eliminateSiphon`). Whether it fired.
fn eliminate_siphon(
    galaxy: &mut Galaxy,
    database: &Database,
    (planet, detector): (usize, &Present),
    despawned: &mut Vec<GalacticUnit>,
) -> bool {
    let by = galaxy.unit(detector.place.unwrap_or_else(|| unreachable!("a living detector"))).clone();
    let mut fired = false;
    for ability in eliminators(database, &by) {
        if galaxy.planets[planet].credit_siphon_owner.as_deref().is_none_or(str::is_empty) {
            break;
        }
        clear_siphon(&mut galaxy.planets[planet]);
        despawn_detector(galaxy, database, (planet, detector), ability, despawned);
        fired = true;
    }
    fired
}

/// What one detection ability of a detector does this step: each hostile hero stealthed there it finds, surely where
/// a generic hero finds a named one, else by its Detection_Chance against the hero's best Evade_Detection_Chance, is
/// sent to respawn; then, where it detects siphons, a siphon on its side's planet is found by its chance and cleared.
fn look(
    galaxy: &mut Galaxy,
    database: &Database,
    (planet, here): (usize, &mut [Present]),
    (detector, ability): (usize, &Node),
    despawned: &mut Vec<GalacticUnit>,
) {
    let chance = number(ability, "Detection_Chance");
    for target in 0..here.len() {
        let Some(by) = record(galaxy, &here[detector]) else { break };
        let user = hero_of(database, by);
        let Some(found) = record(galaxy, &here[target]) else { continue };
        if target == detector || allied(database, here[detector].owner.as_deref(), here[target].owner.as_deref()) {
            continue;
        }
        let Some(victim) = hero_of(database, found) else { continue };
        if !strategic_stealth(galaxy, database, found, found.owner.as_deref()) {
            continue;
        }
        let named = |object: &Object<'_>| object.bool("Is_Named_Hero") == Some(true);
        let generic = |object: &Object<'_>| object.bool("Is_Generic_Hero") == Some(true);
        if user.as_ref().is_some_and(named) && generic(&victim) {
            continue;
        }
        let sure = user.as_ref().is_some_and(generic) && named(&victim);
        let evade = abilities(database, found, "*")
            .iter()
            .fold(0.0, |best, each| js::max(best, number(each, "Evade_Detection_Chance")));
        if !sure && !(galaxy.random.draw() < chance && galaxy.random.draw() >= evade) {
            continue;
        }
        eliminate_hero(galaxy, database, (planet, here), (detector, target), despawned);
    }
    let Some(_) = record(galaxy, &here[detector]) else { return };
    let at = &galaxy.planets[planet];
    let holder = at.political_owner.as_deref().or(at.owner.as_deref());
    if yes(ability.val("Detect_Credit_Siphon_Effects"))
        && at.credit_siphon_owner.as_deref().is_some_and(|owner| !owner.is_empty())
        && allied(database, holder, here[detector].owner.as_deref())
        && galaxy.random.draw() < chance
    {
        galaxy.planets[planet].credit_siphon_found = true;
        eliminate_siphon(galaxy, database, (planet, &here[detector]), despawned);
    }
}

/// Steps detection (`stepDetection`): at each planet not in the background nor destroyed where a living unit can
/// detect, each detector's abilities with a Detect_Interval_In_Seconds above 0 look once that time has passed since
/// they last did (first after it), as [`look`] says. The units the story is to despawn, in order.
pub fn step_detection(galaxy: &mut Galaxy, database: &Database) -> Vec<GalacticUnit> {
    let now = galaxy.time;
    let mut despawned = Vec::new();
    let detects = |unit: &GalacticUnit| !unit.dead && !abilities(database, unit, DETECT).is_empty();
    for planet in 0..galaxy.planets.len() {
        let at = &galaxy.planets[planet];
        if at.background || at.destroyed {
            continue;
        }
        let orbit = galaxy.fleets.iter().filter(|fleet| fleet.planet == planet as i64 && fleet.leg.is_none());
        if !at.garrison.iter().any(detects) && !orbit.flat_map(|fleet| &fleet.units).any(detects) {
            continue;
        }
        let mut here = on_planet(galaxy, planet);
        for detector in 0..here.len() {
            let Some(by) = record(galaxy, &here[detector]) else { continue };
            for ability in abilities(database, by, DETECT) {
                let interval = number(ability, "Detect_Interval_In_Seconds");
                if interval <= 0.0 {
                    continue;
                }
                let Some(place) = here[detector].place.filter(|&place| !galaxy.unit(place).dead) else { continue };
                let marks = &mut galaxy.unit_mut(place).detect_next;
                let mark = marks.entry(key(ability.attr("Name"))).or_insert(now + interval);
                if now < *mark {
                    continue;
                }
                *mark = now + interval;
                look(galaxy, database, (planet, &mut here), (detector, ability), &mut despawned);
            }
        }
    }
    despawned
}
