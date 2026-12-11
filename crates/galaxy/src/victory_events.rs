//! What victory hears (`galacticvictory.js`'s `heroKilled`, `heroSpawned`, `tacticalDeaths`, `superweaponBattle` and
//! `update`).

use xml::{Database, Object};

use super::{DeadLeader, Victory, Winner, campaign_planet, current_owner, enemy, key};
use crate::hero_respawn::{Respawned, schedule_hero_respawn, step_hero_respawns};
use crate::record::{GalacticUnit, Galaxy};

/// A battle's result as victory reads it: its planet, the attacker's and defender's factions, whether the attacker
/// won, whether it was fought on land, the units alive after and those that fought (as `fleet:unit`, `g:garrison`
/// and `s:structure`), the superweapons in it (by unit and owner), and whether one was destroyed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BattleOutcome {
    pub planet: usize,
    pub sides: Option<[Option<String>; 2]>,
    pub attacker_won: bool,
    pub land: bool,
    pub alive: Vec<String>,
    pub participants: Vec<String>,
    pub superweapons: Vec<(String, Option<String>)>,
    pub superweapon_destroyed: bool,
}

impl BattleOutcome {
    fn side(&self, winner: bool) -> Option<&str> {
        let sides = self.sides.as_ref()?;
        sides[usize::from(self.attacker_won != winner)].as_deref()
    }
}

/// Whether a unit kills superweapons: its company's or squadron's members, else its own type, Is_Super_Weapon_Killer.
fn kills_superweapons(database: &Database, unit: &GalacticUnit) -> bool {
    let Some(object) = database.types.at(unit.carries.unwrap_or(unit.kind)) else { return false };
    let names = [object.list("Company_Units"), object.list("Squadron_Units")].concat();
    let children: Vec<Object<'_>> = names.into_iter().filter_map(|name| database.object_type(name)).collect();
    let killer = |object: &Object<'_>| object.bool("Is_Super_Weapon_Killer") == Some(true);
    if children.is_empty() { killer(&object) } else { children.iter().any(killer) }
}

impl Victory {
    /// A hero killed (`heroKilled`): it is to respawn; where it, or a member of its company, is its owner's
    /// Faction_Leader, the leader is counted dead and the owner's enemies' 5 and 8 are tested.
    pub fn hero_killed(
        &mut self,
        galaxy: &mut Galaxy,
        database: &Database,
        (unit, planet): (&GalacticUnit, usize),
        (owner, killer): (Option<&str>, Option<&str>),
    ) {
        schedule_hero_respawn(galaxy, database, (unit, planet), (owner, killer), (0.0, false));
        let carried = database.types.at(unit.carries.unwrap_or(unit.kind));
        let members = carried.map_or_else(Vec::new, |object| object.list("Company_Units"));
        let names: Vec<Option<&str>> = core::iter::once(database.types.at(unit.kind).map(|object| object.name()))
            .chain(members.into_iter().map(|name| database.object_type(name).map(|object| object.name())))
            .collect();
        let leader = owner.and_then(|owner| database.faction(owner)).map(|faction| faction.str("Faction_Leader"));
        if !names.iter().any(|name| name.is_some_and(|name| key(Some(name)) == key(leader))) {
            return;
        }
        let dead = DeadLeader {
            kind: leader.unwrap_or_default().to_owned(),
            owner: owner.map(str::to_owned),
            killer: killer.map(str::to_owned),
        };
        self.dead_leaders.push(dead);
        let enemies: Vec<String> = galaxy
            .players
            .iter()
            .filter(|player| enemy(database, Some(&player.faction), owner))
            .map(|player| player.faction.clone())
            .collect();
        for faction in enemies {
            for kind in [5, 8] {
                self.test(galaxy, database, kind, Some(&faction));
            }
        }
    }

    /// A hero came back (`heroSpawned`): its owner's leaders of its type or company are no longer dead.
    pub fn hero_spawned(&mut self, database: &Database, kind: usize, owner: Option<&str>) {
        let Some(object) = database.types.at(kind) else { return };
        let mut names = vec![object.name()];
        names.extend(object.list("Company_Units"));
        self.dead_leaders.retain(|dead| {
            key(dead.owner.as_deref()) != key(owner)
                || !names.iter().any(|name| key(Some(name)) == key(Some(&dead.kind)))
        });
    }

    /// The dead of a battle (`tacticalDeaths`): each unit of the sides' fleets in orbit not alive after (on land,
    /// only those that fought), and on land the garrison and ground structures not alive, killed by the winner; a
    /// superweapon destroyed wins its 3.
    pub fn tactical_deaths(&mut self, galaxy: &mut Galaxy, database: &Database, outcome: &BattleOutcome) {
        let Some(sides) = &outcome.sides else { return };
        if galaxy.planets.get(outcome.planet).is_none() {
            return;
        }
        let winner = outcome.side(true).map(str::to_owned);
        let alive = |id: &str| outcome.alive.iter().any(|one| one == id);
        let fought = |id: &str| outcome.participants.iter().any(|one| one == id);
        let mut killed: Vec<(GalacticUnit, Option<String>)> = Vec::new();
        for (index, fleet) in galaxy.fleets.iter().enumerate() {
            let here = usize::try_from(fleet.planet).is_ok_and(|at| at == outcome.planet);
            if !here || fleet.leg.is_some() || !sides.contains(&fleet.owner) {
                continue;
            }
            for (at, unit) in fleet.units.iter().enumerate() {
                let id = format!("{index}:{at}");
                if (!outcome.land || fought(&id)) && !alive(&id) {
                    killed.push((unit.clone(), fleet.owner.clone()));
                }
            }
        }
        if outcome.land {
            let at = &galaxy.planets[outcome.planet];
            for (prefix, rows) in [("g", &at.garrison), ("s", &at.ground_structures)] {
                for (index, unit) in rows.iter().enumerate() {
                    if !alive(&format!("{prefix}:{index}")) {
                        killed.push((unit.clone(), unit.owner.clone()));
                    }
                }
            }
        }
        for (unit, owner) in killed {
            self.hero_killed(galaxy, database, (&unit, outcome.planet), (owner.as_deref(), winner.as_deref()));
        }
        if outcome.superweapon_destroyed {
            self.declare_condition(3, winner.as_deref(), 5.0, false);
        }
    }

    /// The superweapons of a battle (`superweaponBattle`): one alive not the winner's, where the winner has a
    /// superweapon killer alive in orbit, is destroyed and the winner wins its 3; else, the loser playable, one whose
    /// owner plays to 6 wins it where its opponent holds no planet.
    pub fn superweapon_battle(&mut self, galaxy: &mut Galaxy, database: &Database, outcome: &mut BattleOutcome) {
        let (Some(winner), Some(loser)) =
            (outcome.side(true).map(str::to_owned), outcome.side(false).map(str::to_owned))
        else {
            return;
        };
        let killer = galaxy.fleets.iter().enumerate().any(|(index, fleet)| {
            usize::try_from(fleet.planet).is_ok_and(|at| at == outcome.planet)
                && fleet.leg.is_none()
                && key(fleet.owner.as_deref()) == key(Some(&winner))
                && fleet.units.iter().enumerate().any(|(at, unit)| {
                    outcome.alive.contains(&format!("{index}:{at}")) && kills_superweapons(database, unit)
                })
        });
        for (id, owner) in outcome.superweapons.clone() {
            if !outcome.alive.contains(&id) {
                continue;
            }
            if key(owner.as_deref()) != key(Some(&winner)) && killer {
                let mut parts = id.split(':').map(|part| part.parse::<usize>().ok());
                if let (Some(Some(fleet)), Some(Some(unit))) = (parts.next(), parts.next())
                    && let Some(record) = galaxy.fleets.get_mut(fleet).and_then(|fleet| fleet.units.get_mut(unit))
                {
                    record.dead = true;
                }
                outcome.alive.retain(|one| *one != id);
                outcome.superweapon_destroyed = true;
                self.declare_condition(3, Some(&winner), 5.0, false);
                continue;
            }
            if database.faction(&loser).is_none_or(|faction| faction.bool("Is_Playable") != Some(true)) {
                continue;
            }
            let opponent = if key(owner.as_deref()) == key(Some(&winner)) { &loser } else { &winner };
            let holds = galaxy.planets.iter().any(|planet| {
                campaign_planet(database, planet)
                    && !planet.destroyed
                    && key(current_owner(planet)) == key(Some(opponent))
            });
            if self.registered(6, owner.as_deref()).is_some() && !holds {
                self.declare_condition(6, owner.as_deref(), 30.0, false);
            }
        }
    }

    /// Victory's frame (`update`): heroes due come back; a player's credits changed tests its 2; each second, each
    /// player's 8 is tested; the winner's frames run down, and once out, with nothing holding tests back, the
    /// campaign ends. The heroes that came back, and the winner where the campaign ends now (`endCampaign`).
    pub fn update(&mut self, galaxy: &mut Galaxy, database: &Database) -> (Vec<Respawned>, Option<Winner>) {
        let frame = (galaxy.time * 30.0).floor();
        let delta = js::max(0.0, frame - self.last_frame);
        self.last_frame = frame;
        let respawned = step_hero_respawns(galaxy, database);
        for at in 0..galaxy.players.len() {
            let (faction, credits) = (galaxy.players[at].faction.clone(), galaxy.players[at].credits);
            let known = self.credits.iter_mut().find(|(name, _)| *name == faction);
            let changed = known.as_ref().is_none_or(|(_, held)| *held != credits);
            if changed {
                match known {
                    Some(entry) => entry.1 = credits,
                    None => self.credits.push((faction.clone(), credits)),
                }
                self.test(galaxy, database, 2, Some(&faction));
            }
        }
        if frame >= self.next_leader_frame {
            self.next_leader_frame = frame + 30.0;
            let factions: Vec<String> = galaxy.players.iter().map(|player| player.faction.clone()).collect();
            for faction in factions {
                self.test(galaxy, database, 8, Some(&faction));
            }
        }
        let mut ended = None;
        if let Some(winner) = &mut self.winner {
            winner.frames -= delta;
            if winner.frames <= 0.0 && self.disable_depth == 0 && !self.finished {
                self.finished = true;
                ended = Some(winner.clone());
            }
        }
        (respawned, ended)
    }
}
