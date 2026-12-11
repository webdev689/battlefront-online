//! How the AI's fleets may move (`airoute.js`): the movement statuses a plan names, which planets a fleet in a status
//! may pass, enter or end at, whether it is held back from its first hop, and the planets reachable for a plan. The
//! galaxy's fleets reach the first two through its `AiRoutes` hook.

use galaxy::{ALLIED, AiRoutes, Galaxy, Planet, controller_of, enemy, given, hidden, relation};
use js::trim;
use xml::Database;

/// The movement statuses by name (`STATUS`).
pub const STATUSES: [(&str, i32); 11] = [
    ("FRIENDLY_ONLY", 0),
    ("FRIENDLY_IGNORE_THREAT", 1),
    ("ENEMY_DESTINATION", 2),
    ("ENEMY_UNDEFENDED", 3),
    ("SINGLE_HOP_DISCONNECTED", 4),
    ("ANY", 5),
    ("NO_THREAT", 6),
    ("LOW_THREAT", 7),
    ("MEDIUM_THREAT", 8),
    ("HIGH_THREAT", 9),
    ("ANY_THREAT", 10),
];

/// A status by its name in capitals, ENEMY_DESTINATION where none is named or the name is no status (`statusOf`).
#[must_use]
pub fn status_of(mode: Option<&str>) -> i32 {
    let name = given(mode).unwrap_or("ENEMY_DESTINATION").to_uppercase();
    STATUSES.iter().find(|(status, _)| *status == name).map_or(2, |&(_, status)| status)
}

/// The AI's routes for the galaxy's fleets, on a database.
#[derive(Debug, Clone, Copy)]
pub struct AiRoute<'a> {
    pub database: &'a Database,
}

fn faction_says(database: &Database, owner: Option<&str>, tag: &str) -> bool {
    given(owner).and_then(|owner| database.faction(owner)).and_then(|faction| faction.bool(tag)) == Some(true)
}

fn corrupted(planet: &Planet) -> bool {
    planet.current_corruption.unwrap_or(-1) != -1
}

/// Who holds a planet: its political holder where one is set, even empty, else its owner.
fn holder(planet: &Planet) -> Option<&str> {
    planet.political_owner.as_deref().or(planet.owner.as_deref())
}

/// How firmly a planet is held (`strength`): 0 for a neutral holder, else its political value (1 where none).
fn strength(database: &Database, planet: &Planet) -> f64 {
    if faction_says(database, holder(planet), "Is_Neutral") { 0.0 } else { planet.political_value.unwrap_or(1.0) }
}

/// Whether a planet's holder is allied with the mover and holds it with some strength (`ally`).
fn ally(galaxy: &Galaxy, database: &Database, mover: Option<&str>, planet: &Planet) -> bool {
    let Some(held) = given(holder(planet)) else { return false };
    relation(galaxy, database, mover, Some(held)) == Some(ALLIED) && strength(database, planet) > 0.0
}

/// Whether the AI knows a planet (`known`): planets reveal themselves, or it is revealed, humans play, or the fog has
/// discovered it.
fn known(galaxy: &Galaxy, planet: &Planet) -> bool {
    let discovered = galaxy
        .visibility
        .as_ref()
        .and_then(|seen| seen.planets.get(planet.index))
        .is_some_and(|intel| intel.as_ref().is_some_and(|intel| intel.discovered));
    galaxy.auto_reveal != Some(false) || planet.revealed || galaxy.humans.is_some() || discovered
}

/// Whether a planet is hostile to a mover (`hostilePlace`): where a station stands (space level above 0), unless it is
/// an ally's; else where an enemy fleet orbits, not in a jump, not hidden, with a unit alive.
#[must_use]
pub fn hostile_place(galaxy: &Galaxy, database: &Database, planet: usize, mover: Option<&str>) -> bool {
    let at = &galaxy.planets[planet];
    if at.space_level > 0.0 {
        return !ally(galaxy, database, mover, at);
    }
    galaxy.fleets.iter().any(|fleet| {
        fleet.planet == at.index as i64
            && fleet.leg.is_none()
            && fleet.units.iter().any(|unit| !unit.dead)
            && !hidden(galaxy, database, fleet)
            && enemy(galaxy, database, mover, fleet.owner.as_deref())
    })
}

impl AiRoutes for AiRoute<'_> {
    /// What entering a planet costs a fleet in a status (`aiRoute`): none past the background, destroyed or
    /// restricted planets, or those the AI does not know (or entered from one it does not); 0 at a target where the
    /// status seeks one; 0 where acceptable (an ally's, corrupted for a faction that benefits, or any planet in ANY)
    /// and in ANY or not hostile, or where not acceptable but passable (above ENEMY_DESTINATION) and not hostile; 100 for
    /// a corrupted planet otherwise; else none.
    fn penalty(&self, galaxy: &Galaxy, fleet: usize, status: i32, entering: (usize, bool, usize)) -> Option<f64> {
        let database = self.database;
        let (planet, target, from) = entering;
        let mover = galaxy.fleets[fleet].owner.as_deref();
        let at = &galaxy.planets[planet];
        let any = status == 5;
        if at.background || at.destroyed || at.restricted {
            return None;
        }
        if !known(galaxy, at) || !known(galaxy, &galaxy.planets[from]) {
            return None;
        }
        if status > 1 && target {
            return Some(0.0);
        }
        let corrupt = faction_says(database, mover, "Benefits_From_Corruption") && corrupted(at);
        let acceptable = ally(galaxy, database, mover, at) || corrupt || any;
        let hostile = hostile_place(galaxy, database, planet, mover);
        if !acceptable {
            if status <= 2 {
                return None;
            }
            if !hostile {
                return Some(0.0);
            }
        } else if any || !hostile {
            return Some(0.0);
        }
        corrupt.then_some(100.0)
    }

    /// Whether a fleet is held back from its first hop (`hopBlocked`): where another faction (by name trimmed, in
    /// capitals) controls it, unless it is not the destination and the fleet's faction benefits from corruption, in a
    /// status below ENEMY_DESTINATION.
    fn hop_blocked(&self, galaxy: &Galaxy, fleet: usize, hop: (usize, usize), status: i32) -> bool {
        let owner = galaxy.fleets[fleet].owner.as_deref();
        let Some(controller) = controller_of(galaxy, self.database, hop.0) else { return false };
        if given(Some(&controller)).is_none()
            || trim(&controller).to_uppercase() == trim(owner.unwrap_or("")).to_uppercase()
        {
            return false;
        }
        if hop.0 != hop.1 && faction_says(self.database, owner, "Benefits_From_Corruption") {
            return false;
        }
        status < 2
    }
}

/// The planets a plan may reach a target from (`reachList`): the mover's allies' planets found by spreading from the
/// target over the links, through planets it may use in the status. A planet may be used where it is not in the
/// background, destroyed, restricted or unknown, and is acceptable (an ally's, corrupted for a faction that benefits,
/// or any in ANY) and passable (in FRIENDLY_IGNORE_THREAT or ANY, corrupted, or not hostile), or not acceptable but
/// crossable (above ENEMY_DESTINATION) and not hostile. Where the target is an ally's and passable, the spread starts
/// there; else from each usable neighbour in turn, each a region, and all the regions are given in
/// SINGLE_HOP_DISCONNECTED, else the largest, the first of equals. In a status below ENEMY_DESTINATION, a target not
/// an ally's gives none.
#[must_use]
pub fn reach_list(galaxy: &Galaxy, database: &Database, mover: Option<&str>, target: usize, status: i32) -> Vec<usize> {
    let any = status == 5;
    let pass = status == 1 || status == 5;
    let benefit = faction_says(database, mover, "Benefits_From_Corruption");
    let ally = |planet: usize| ally(galaxy, database, mover, &galaxy.planets[planet]);
    let hostile = |planet: usize| hostile_place(galaxy, database, planet, mover);
    let usable = |planet: usize| {
        let at = &galaxy.planets[planet];
        if at.background || at.destroyed || at.restricted || !known(galaxy, at) {
            return false;
        }
        let corrupt = benefit && corrupted(at);
        if !(ally(planet) || corrupt || any) {
            return status > 2 && !hostile(planet);
        }
        pass || corrupt || !hostile(planet)
    };
    if status <= 1 && !ally(target) {
        return Vec::new();
    }
    let mut seen = vec![target];
    let flood = |start: usize, seen: &mut Vec<usize>| {
        let mut queue = vec![start];
        let mut found = Vec::new();
        seen.push(start);
        let mut next = 0;
        while let Some(&planet) = queue.get(next) {
            next += 1;
            if ally(planet) {
                found.push(planet);
            }
            for link in galaxy.links.get(planet).into_iter().flatten() {
                if !seen.contains(&link.to) && usable(link.to) {
                    seen.push(link.to);
                    queue.push(link.to);
                }
            }
        }
        found
    };
    if ally(target) && (pass || !hostile(target)) {
        return flood(target, &mut seen);
    }
    let mut regions: Vec<Vec<usize>> = Vec::new();
    for link in galaxy.links.get(target).into_iter().flatten() {
        if !seen.contains(&link.to) && usable(link.to) {
            regions.push(flood(link.to, &mut seen));
        }
    }
    if status == 4 {
        return regions.concat();
    }
    regions.into_iter().fold(Vec::new(), |best, region| if region.len() > best.len() { region } else { best })
}
