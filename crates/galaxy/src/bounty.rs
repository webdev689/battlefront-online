//! Bounties for kills in the galaxy (`galacticbounty.js`).

use xml::Database;

use crate::economy::{adjust_credits, benefits};
use crate::record::{GalacticUnit, Galaxy};

fn key(name: Option<&str>) -> String {
    name.unwrap_or_default().to_uppercase()
}

/// Two factions alike in capitals, or the first's Allies naming the second.
fn friendly(database: &Database, a: Option<&str>, b: Option<&str>) -> bool {
    key(a) == key(b)
        || a.filter(|a| !a.is_empty())
            .and_then(|a| database.faction(a))
            .is_some_and(|faction| faction.list("Allies").iter().any(|name| key(Some(name)) == key(b)))
}

/// The bounty a player is paid for killing a unit at a planet (`galacticBounty`), unless the story has bounties off:
/// where the killer is a player not friendly to the unit's owner, and either the killer gains from corruption and the
/// planet's corruption is 3, or the owner does and the killer holds a NalHutta; the unit's (or the company it carries)
/// bounty value, in single player or multiplayer, rounded away from zero, added to its credits and its bounty. What
/// was paid.
pub fn galactic_bounty(
    galaxy: &mut Galaxy,
    database: &Database,
    (unit, planet): (&GalacticUnit, Option<usize>),
    (owner, killer): (Option<&str>, Option<&str>),
    (bounty_on, multiplayer): (bool, bool),
) -> f64 {
    if !bounty_on {
        return 0.0;
    }
    let player = killer
        .filter(|killer| !killer.is_empty())
        .and_then(|killer| galaxy.players.iter().position(|player| key(Some(&player.faction)) == key(Some(killer))));
    let (Some(player), Some(planet), Some(killer)) = (player, planet, killer) else { return 0.0 };
    if friendly(database, owner, Some(killer)) {
        return 0.0;
    }
    let paid = if benefits(database, Some(killer)) {
        galaxy.planets[planet].current_corruption.unwrap_or(-1) == 3
    } else if benefits(database, owner) {
        galaxy.planets.iter().any(|held| {
            let name = database.types.at(held.kind).map(|kind| kind.name().to_uppercase()).unwrap_or_default();
            (name == "NALHUTTA" || name == "NALHUTTA_STORY") && key(held.owner.as_deref()) == key(Some(killer))
        })
    } else {
        false
    };
    if !paid {
        return 0.0;
    }
    let Some(object) = database.types.at(unit.carries.unwrap_or(unit.kind)) else { return 0.0 };
    let amount = tactical::round_away(tactical::bounty_value(database, &object, multiplayer));
    if amount.is_nan() || amount <= 0.0 {
        return 0.0;
    }
    adjust_credits(galaxy, database, killer, amount);
    galaxy.players[player].bounty += amount;
    amount
}
