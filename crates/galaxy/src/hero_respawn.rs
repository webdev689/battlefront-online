//! Heroes respawning (`galacticherorespawn.js`): a hero killed is due back after a delay, at its owner's nearest
//! planet, or the one holding the structure it is tied to.

use xml::{Database, Node, Object};

use crate::forces::{OrbitEntry, place_starting_force};
use crate::production::owned_types;
use crate::record::{GalacticUnit, Galaxy, KilledHero, UnitPlace};

fn key(name: Option<&str>) -> String {
    name.unwrap_or_default().to_uppercase()
}

/// The type a unit's company or squadron is led by: its first member, else itself (`member`).
fn member<'a>(database: &'a Database, object: &Object<'a>) -> Object<'a> {
    let companies = object.list("Company_Units");
    let first = companies.first().copied().or_else(|| object.list("Squadron_Units").first().copied());
    first.and_then(|name| database.object_type(name)).unwrap_or(*object)
}

fn named_hero(object: &Object<'_>) -> bool {
    object.bool("Is_Named_Hero") == Some(true)
}

/// How many of a faction's types are the structure a hero is tied to, and how many are led by the hero's type.
fn tied_counts(
    galaxy: &Galaxy,
    database: &Database,
    owner: Option<&str>,
    (tied, child): (&str, &str),
) -> (usize, usize) {
    let types: Vec<Object<'_>> =
        owned_types(galaxy, owner).into_iter().filter_map(|kind| database.types.at(kind)).collect();
    let quota = types.iter().filter(|object| key(Some(object.name())) == key(Some(tied))).count();
    let alive = types.iter().filter(|object| key(Some(member(database, object).name())) == key(Some(child))).count();
    (quota, alive)
}

/// Schedules a killed unit's respawn at a planet (`scheduleHeroRespawn`): a named hero (or one led by one), one tied
/// to a structure, or any where an ability respawns it; after the time given, else Default_Hero_Respawn_Time, unless
/// that is below 0; one tied to a structure only while the owner holds more of the structure than it has of the hero
/// besides; once for each type and owner at a planet. Whether it was scheduled.
pub fn schedule_hero_respawn(
    galaxy: &mut Galaxy,
    database: &Database,
    (unit, planet): (&GalacticUnit, usize),
    (owner, killer): (Option<&str>, Option<&str>),
    (time, ability): (f64, bool),
) -> bool {
    let Some(object) = database.types.at(unit.carries.unwrap_or(unit.kind)) else { return false };
    let child = member(database, &object);
    let tied = child.str("Respawn_Tied_To_Structure");
    if !ability && !named_hero(&child) && !named_hero(&object) && tied.is_empty() {
        return false;
    }
    let delay = if time > 0.0 { time } else { database.constants().num("Default_Hero_Respawn_Time").unwrap_or(-1.0) };
    if delay < 0.0 {
        return false;
    }
    if !tied.is_empty() {
        let (quota, alive) = tied_counts(galaxy, database, owner, (tied, child.name()));
        if quota <= alive.saturating_sub(1) {
            return false;
        }
    }
    let entries = &mut galaxy.planets[planet].killed_heroes;
    if entries
        .iter()
        .any(|entry| key(Some(&entry.kind)) == key(Some(object.name())) && key(entry.owner.as_deref()) == key(owner))
    {
        return false;
    }
    let start = (galaxy.time * 30.0).floor();
    let due = start + js::round(delay * 30.0);
    let killer = killer.filter(|name| !name.is_empty()).map(str::to_owned).or_else(|| unit.final_blow_owner.clone());
    entries.push(KilledHero { kind: object.name().to_owned(), owner: owner.map(str::to_owned), killer, start, due });
    galaxy.hero_respawn_next = Some(js::min(galaxy.hero_respawn_next.unwrap_or(f64::INFINITY), due));
    true
}

/// A hero that came back: where it was killed, where it came back, its owner and type, the fleets new in orbit (for
/// the battles' arrivals), where it is, and the fleets that entered orbit for the story.
#[derive(Debug, Clone, PartialEq)]
pub struct Respawned {
    pub from: usize,
    pub planet: usize,
    pub owner: Option<String>,
    pub kind: usize,
    pub fleets: Vec<usize>,
    pub place: UnitPlace,
    pub entered: Vec<OrbitEntry>,
}

/// Brings back the heroes due (`stepHeroRespawns`), unless none is due yet: each at the nearest planet of its owner
/// not in the background that takes it, or, tied to a structure the owner holds more of than of the hero, the nearest
/// it controls holding one. One with nowhere to go, or of a type there is not, is forgotten; one that found no place
/// tries again next frame. What came back, for the turn to tell the battles, the story, the AI and victory.
pub fn step_hero_respawns(galaxy: &mut Galaxy, database: &Database) -> Vec<Respawned> {
    let frame = (galaxy.time * 30.0).floor();
    if frame < galaxy.hero_respawn_next.unwrap_or(0.0) {
        return Vec::new();
    }
    let mut next = f64::INFINITY;
    let mut back = Vec::new();
    for from in 0..galaxy.planets.len() {
        let entries = galaxy.planets[from].killed_heroes.clone();
        for entry in entries {
            if entry.due > frame {
                next = js::min(next, entry.due);
                continue;
            }
            let found = respawn(galaxy, database, from, &entry);
            let (spawned, places) = match found {
                Some(Ok(respawned)) => {
                    back.push(respawned);
                    (true, true)
                }
                Some(Err(())) => (false, true),
                None => (false, false),
            };
            if spawned || !places || database.object_type(&entry.kind).is_none() {
                let list = &mut galaxy.planets[from].killed_heroes;
                if let Some(at) = list.iter().position(|held| *held == entry) {
                    list.remove(at);
                }
            } else {
                next = frame + 1.0;
            }
        }
    }
    galaxy.hero_respawn_next = Some(next);
    back
}

/// Places a hero due: none where there is no planet to try (or no type), an error where none took it.
fn respawn(galaxy: &mut Galaxy, database: &Database, from: usize, entry: &KilledHero) -> Option<Result<Respawned, ()>> {
    let owner = entry.owner.as_deref();
    let object = database.object_type(&entry.kind);
    let origin = galaxy.planets[from].pos;
    let distance =
        |pos: [f64; 3]| (0..3).fold(0.0, |sum, axis| sum + (pos[axis] - origin[axis]) * (pos[axis] - origin[axis]));
    let mut planets: Vec<usize> = (0..galaxy.planets.len())
        .filter(|&at| !galaxy.planets[at].background && key(galaxy.planets[at].owner.as_deref()) == key(owner))
        .collect();
    planets.sort_by(|&a, &b| distance(galaxy.planets[a].pos).total_cmp(&distance(galaxy.planets[b].pos)));
    let child = object.as_ref().map(|object| member(database, object));
    let tied = child.as_ref().map_or("", |child| child.str("Respawn_Tied_To_Structure"));
    if !tied.is_empty() {
        let child_name = child.as_ref().map_or("", Object::name);
        let (quota, alive) = tied_counts(galaxy, database, owner, (tied, child_name));
        planets = if quota > alive {
            let holds = |at: usize| {
                let planet = &galaxy.planets[at];
                let units = planet.ground_structures.iter().chain(&planet.orbital_structures).chain(&planet.garrison);
                key(planet.political_owner.as_deref().or(planet.owner.as_deref())) == key(owner)
                    && units.into_iter().any(|unit| {
                        key(unit.owner.as_deref()) == key(owner)
                            && database
                                .types
                                .at(unit.kind)
                                .is_some_and(|kind| key(Some(kind.name())) == key(Some(tied)))
                    })
            };
            planets.into_iter().filter(|&at| holds(at)).take(1).collect()
        } else {
            Vec::new()
        };
    }
    let object = object?;
    if planets.is_empty() {
        return None;
    }
    for planet in planets {
        let count = galaxy.fleets.len();
        let mut entered = Vec::new();
        let placed = place_starting_force(galaxy, database, (planet, owner, object.place()), &mut entered);
        let Some(place) = placed else { continue };
        let fleets = (count..galaxy.fleets.len()).collect();
        let owner = entry.owner.clone();
        return Some(Ok(Respawned { from, planet, owner, kind: object.place(), fleets, place, entered }));
    }
    Some(Err(()))
}

/// How long an ability's respawn takes (`abilityRespawnTime`): between its Min_Respawn_Time and Max_Respawn_Time, by
/// a draw.
pub fn ability_respawn_time(ability: Option<&Node>, draw: &mut dyn FnMut() -> f64) -> f64 {
    let number = |tag: &str| {
        ability.and_then(|ability| ability.num(tag)).filter(|value| *value != 0.0 && !value.is_nan()).unwrap_or(0.0)
    };
    let (a, b) = (number("Min_Respawn_Time"), number("Max_Respawn_Time"));
    js::min(a, b) + draw() * (b - a).abs()
}

/// Makes every killed hero of a type due now (`forceHeroRespawn`). Whether there was one.
pub fn force_hero_respawn(galaxy: &mut Galaxy, type_name: &str) -> bool {
    let frame = (galaxy.time * 30.0).floor();
    let mut any = false;
    for entry in galaxy.planets.iter_mut().flat_map(|planet| planet.killed_heroes.iter_mut()) {
        if key(Some(&entry.kind)) == key(Some(type_name)) {
            entry.due = frame;
            any = true;
        }
    }
    if any {
        galaxy.hero_respawn_next = Some(0.0);
    }
    any
}
