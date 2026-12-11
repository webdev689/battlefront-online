//! Whether a condition is met (`galacticvictory.js`'s `matches`).

use xml::Database;

use super::{Victory, VictoryRecord, allied, campaign_planet, current_owner, enemy, key, target_owner};
use crate::record::{Galaxy, KilledHero, Planet};

fn playable(database: &Database, name: Option<&str>) -> bool {
    name.and_then(|name| database.faction(name)).is_some_and(|faction| faction.bool("Is_Playable") == Some(true))
}

impl Victory {
    /// Whether a condition is met (`matches`): 0 every planet held by the player's side, the first not neutral; 1 no
    /// planet held by an opponent named (two AIs not playing are not opponents); 2 credits reaching the target; 4 the
    /// share of planets turning to the player reaching the target; 5 the primary enemy's home planet turning to the
    /// player and its leader's company killed; 8 an enemy's leader killed by the player; 9 each planet named the
    /// player's; 10 the cycles passing the limit. 0, 1, 2, 4, 5 and 8 only for a playable faction.
    pub(super) fn matches(&mut self, galaxy: &Galaxy, database: &Database, record: &VictoryRecord) -> bool {
        let owner = Some(record.player.as_str());
        let player = galaxy.players.iter().find(|player| key(Some(&player.faction)) == key(owner));
        let planets: Vec<&Planet> = galaxy.planets.iter().filter(|planet| campaign_planet(database, planet)).collect();
        if [0, 1, 2, 4, 5, 8].contains(&record.kind) && !playable(database, owner) {
            return false;
        }
        let ledger: Vec<&KilledHero> = planets.iter().flat_map(|planet| &planet.killed_heroes).collect();
        match record.kind {
            0 => {
                !planets.is_empty()
                    && current_owner(planets[0])
                        .and_then(|holder| database.faction(holder))
                        .is_none_or(|faction| faction.bool("Is_Neutral") != Some(true))
                    && planets.iter().all(|planet| allied(database, owner, current_owner(planet)))
            }
            1 => {
                let opponents: Vec<_> = galaxy
                    .players
                    .iter()
                    .filter(|other| {
                        enemy(database, owner, Some(&other.faction)) && playable(database, Some(&other.faction))
                    })
                    .collect();
                let active = Some(galaxy.active.as_str());
                let idle = |faction: &str| key(Some(faction)) != key(active);
                let both_ai = |other| {
                    self.has_ai(galaxy, database, player)
                        && idle(&record.player)
                        && self.has_ai(galaxy, database, Some(other))
                        && idle(&other.faction)
                };
                !planets.is_empty()
                    && !planets.iter().any(|planet| {
                        opponents.iter().any(|other| {
                            key(Some(&other.faction)) == key(current_owner(planet))
                                && (record.names.is_empty() || record.names.contains(&key(Some(&other.faction))))
                                && !both_ai(other)
                        })
                    })
            }
            2 => {
                let credits = player.map_or(0.0, |player| player.credits);
                let credits = if credits.is_nan() { 0.0 } else { credits };
                credits.trunc() >= record.value.trunc()
            }
            4 => {
                if planets.is_empty() {
                    return false;
                }
                let held = planets.iter().filter(|planet| key(target_owner(planet)) == key(owner)).count();
                #[expect(
                    clippy::cast_precision_loss,
                    clippy::cast_possible_truncation,
                    reason = "the reference's single"
                )]
                let share = f64::from((held as f64 / planets.len() as f64) as f32);
                #[expect(clippy::cast_possible_truncation, reason = "the reference's single")]
                let met = share >= f64::from(record.value as f32);
                if !met && self.announcing && key(owner) == key(self.me.as_deref()) {
                    self.percentage_notice = Some((share, record.value));
                }
                met
            }
            5 => {
                let primary =
                    owner.and_then(|owner| database.faction(owner)).map(|faction| faction.str("Primary_Enemy"));
                let faction = primary.and_then(|name| database.faction(name));
                let home_name = faction.as_ref().map(|faction| faction.str("Home_Planet"));
                let home = planets.iter().find(|planet| key(Some(&planet.name)) == key(home_name));
                let leader = faction.as_ref().map(|faction| faction.str("Faction_Leader_Company")).unwrap_or_default();
                home.is_some_and(|home| key(target_owner(home)) == key(owner))
                    && !leader.is_empty()
                    && ledger.iter().any(|entry| key(Some(&entry.kind)) == key(Some(leader)))
            }
            8 => galaxy.players.iter().filter(|other| enemy(database, owner, Some(&other.faction))).any(|other| {
                let company = database.faction(&other.faction).map(|faction| faction.str("Faction_Leader_Company"));
                let Some(leader) = company.and_then(|name| database.object_type(name)) else { return false };
                let first = leader.list("Company_Units").first().copied();
                (record.names.is_empty() || record.names.contains(&key(first)))
                    && (ledger.iter().any(|entry| {
                        key(Some(&entry.kind)) == key(Some(leader.name())) && key(entry.killer.as_deref()) == key(owner)
                    }) || self
                        .dead_leaders
                        .iter()
                        .any(|dead| key(Some(&dead.kind)) == key(first) && key(dead.killer.as_deref()) == key(owner)))
            }),
            9 => planets
                .iter()
                .filter(|planet| record.names.contains(&key(Some(&planet.name))))
                .all(|planet| key(planet.owner.as_deref()) == key(owner)),
            10 => f64::from(galaxy.fiscal.as_ref().map_or(0, |fiscal| fiscal.cycle)) > record.value.trunc(),
            _ => false,
        }
    }
}
