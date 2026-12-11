//! Each faction's history for the galactic log's chart (`galacticlogdata.js`'s `sampleHistory` and `updateHistory`):
//! its credits, planets, technology and military, sampled as time passes. The log's messages and drawing are the
//! client's.

use indexmap::IndexMap;
use xml::Database;

use crate::economy::round_to_f32;
use crate::record::{GalacticUnit, Galaxy, HistoryRow, given};

/// A type's combat power (`combatPower`): its company's or squadron's members' together, else its AI_Combat_Power;
/// a type met again within its own members counts nothing. Each type's is kept once worked out, as the reference
/// keeps it, so what a loop gives depends on where it was first met.
fn combat_power(galaxy: &mut Galaxy, database: &Database, kind: usize, seen: &mut Vec<usize>) -> f64 {
    if let Some(&power) = galaxy.combat_powers.get(&kind) {
        return power;
    }
    if seen.contains(&kind) {
        return 0.0;
    }
    let Some(object) = database.types.at(kind) else { return 0.0 };
    seen.push(kind);
    let names = [object.list("Company_Units"), object.list("Squadron_Units")].concat();
    let members: Vec<usize> =
        names.into_iter().filter_map(|name| database.object_type(name)).map(|member| member.place()).collect();
    let value = if members.is_empty() {
        object.num("AI_Combat_Power").unwrap_or(0.0)
    } else {
        members.into_iter().fold(0.0, |sum, member| sum + combat_power(galaxy, database, member, seen))
    };
    seen.pop();
    galaxy.combat_powers.insert(kind, value);
    value
}

fn power(galaxy: &mut Galaxy, database: &Database, kind: usize) -> f64 {
    combat_power(galaxy, database, kind, &mut Vec::new())
}

/// What a unit on a planet counts (`own`): a transport and the company it carries, else twice its type.
fn own(galaxy: &mut Galaxy, database: &Database, unit: &GalacticUnit) -> f64 {
    match unit.carries {
        Some(carried) => power(galaxy, database, unit.kind) + power(galaxy, database, carried),
        None => 2.0 * power(galaxy, database, unit.kind),
    }
}

/// Samples each player's history at a frame (`sampleHistory`), once a frame: its credits, the planets it holds not
/// in the background, its technology and its military, which counts twice the power of its planets not in the
/// background, its stations, and its units on planets ([`own`]), and its fleets' units both by their types and
/// carried companies and again as on a planet. A history of 100 rows or more, even, is first halved, each two rows
/// averaged, the frame, planets and technology to whole numbers.
pub fn sample_history(galaxy: &mut Galaxy, database: &Database, frame: f64) {
    if galaxy.history_frame == Some(frame) {
        return;
    }
    galaxy.history_frame = Some(frame);
    let mut powers: IndexMap<String, f64> = galaxy.players.iter().map(|player| (player.faction.clone(), 0.0)).collect();
    let mut add = |owner: Option<&str>, value: f64| {
        if value != 0.0
            && !value.is_nan()
            && let Some(total) = owner.and_then(|owner| powers.get_mut(owner))
        {
            *total += value;
        }
    };
    for place in 0..galaxy.planets.len() {
        let planet = &galaxy.planets[place];
        if !planet.background && planet.owner.as_deref().is_some_and(|owner| !owner.is_empty()) {
            let (owner, kind) = (planet.owner.clone(), planet.kind);
            add(owner.as_deref(), 2.0 * power(galaxy, database, kind));
        }
        let planet = &galaxy.planets[place];
        if let Some(station) = planet.station {
            let owner = given(planet.station_owner.as_deref()).or(planet.owner.as_deref()).map(str::to_owned);
            add(owner.as_deref(), 2.0 * power(galaxy, database, station));
        }
        let planet = &galaxy.planets[place];
        let units: Vec<GalacticUnit> = planet
            .ground_structures
            .iter()
            .chain(&planet.orbital_structures)
            .chain(&planet.garrison)
            .cloned()
            .collect();
        for unit in &units {
            add(unit.owner.as_deref(), own(galaxy, database, unit));
        }
    }
    for place in 0..galaxy.fleets.len() {
        let owner = galaxy.fleets[place].owner.clone();
        for unit in galaxy.fleets[place].units.clone() {
            let own_type = power(galaxy, database, unit.kind);
            let carried = unit.carries.map_or(0.0, |carried| power(galaxy, database, carried));
            add(owner.as_deref(), own_type + carried);
            add(owner.as_deref(), own(galaxy, database, &unit));
        }
    }
    for place in 0..galaxy.players.len() {
        let player = &galaxy.players[place];
        let planets = galaxy
            .planets
            .iter()
            .filter(|planet| planet.owner.as_deref() == Some(player.faction.as_str()) && !planet.background)
            .count();
        let military = powers.get(&player.faction).copied().unwrap_or(0.0);
        let row = HistoryRow {
            frame,
            economy: round_to_f32(player.credits),
            planets: planets as f64,
            tech: player.tech,
            military: round_to_f32(military),
        };
        let rows = galaxy.history.entry(player.faction.clone()).or_default();
        if rows.len() >= 100 && rows.len().is_multiple_of(2) {
            let halved: Vec<HistoryRow> = rows
                .chunks_exact(2)
                .map(|pair| HistoryRow {
                    frame: ((pair[0].frame + pair[1].frame) / 2.0).trunc(),
                    economy: round_to_f32((pair[0].economy + pair[1].economy) / 2.0),
                    planets: ((pair[0].planets + pair[1].planets) / 2.0).trunc(),
                    tech: ((pair[0].tech + pair[1].tech) / 2.0).trunc(),
                    military: round_to_f32((pair[0].military + pair[1].military) / 2.0),
                })
                .collect();
            *rows = halved;
        }
        rows.push(row);
    }
}

/// Samples the history up to the galaxy's frame (`updateHistory`): frames 0, 1 and 2, then 30 and every 30th, from the
/// one after the last sampled.
pub fn update_history(galaxy: &mut Galaxy, database: &Database) {
    let frame = (galaxy.time * 30.0).trunc();
    let mut next = match galaxy.history_frame {
        None => 0.0,
        Some(last) if last < 2.0 => last + 1.0,
        Some(last) => js::max(30.0, last + 30.0),
    };
    while next <= frame {
        sample_history(galaxy, database, next);
        next = if next < 2.0 {
            next + 1.0
        } else if next < 30.0 {
            30.0
        } else {
            next + 30.0
        };
    }
}
