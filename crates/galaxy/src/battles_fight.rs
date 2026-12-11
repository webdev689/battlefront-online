//! Fighting the galaxy's battles out (`galacticbattles.js`'s `roster`, `resolve`, `space`, `invade`, `overrun`,
//! `resolveFor` and `testSpace`): each side's combatants, the battle auto-resolved, and its result applied. What the
//! story, the AI and victory are told comes back in order ([`Fought`]).

use xml::{CampaignData, Database};

use crate::autoresolve::{Combatant, CombatantOptions, Contrast, auto_combatant, land_bomber};
use crate::autoresolve_fight::{AutoBattle, AutoOptions, resolve_auto_battle};
use crate::battles::{Battles, defender_of, key};
use crate::bounty::galactic_bounty;
use crate::forces::OrbitEntry;
use crate::invasion::{Invaded, carried_company, invasion_forces};
use crate::movement::MoveHooks;
use crate::owner::ship_owner;
use crate::production::ground_level;
use crate::record::{GalacticUnit, Galaxy, UnitPlace, given};
use crate::relation::conflict_at;

/// A battle auto-resolved, as the battles keep it (`history`'s rows): when, where, who, in space or not, who won, and
/// how many each side brought and kept.
#[derive(Debug, Clone, PartialEq)]
pub struct BattleRow {
    pub time: f64,
    pub planet: usize,
    pub attacker: Option<String>,
    pub defender: Option<String>,
    pub space: bool,
    pub attacker_won: bool,
    pub before: [usize; 2],
    pub after: [usize; 2],
}

/// A battle's sides, its result and its row (`last`).
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub planet: usize,
    pub sides: [Vec<Combatant>; 2],
    pub result: AutoBattle,
    pub row: BattleRow,
}

/// What fighting a battle tells the story, the AI and victory, in order: the AI's conflict begun and ended, the story's
/// tactical scores reset, a station changed, a unit killed (and whether it died, where the story is told so), the
/// base cleaned up for a capture, what applying a landing did, the planet captured from its old owner, units entering
/// orbit, the battle finished (its winner), a superweapon destroyed (victory's condition 3 for the winner), and the AI's
/// plans and the client to refresh.
#[derive(Debug, Clone, PartialEq)]
pub enum Fought {
    Conflict { begin: bool },
    ResetTacticalStats,
    StationChanged { old: Option<usize>, new: Option<usize>, by: Option<String> },
    Bounty(f64),
    CombatDeath { unit: Box<GalacticUnit>, owner: Option<String>, killer: Option<String>, died: Option<bool> },
    CaptureBaseCleanup,
    Invaded(Invaded),
    PlanetCaptured { old: Option<String> },
    Orbit(OrbitEntry),
    Finished { winner: usize },
    SuperweaponDestroyed { winner: Option<String> },
    Changed,
}

/// What fighting reads: the data, the contrast table, whether a story runs (which a station's bounty waits on), the
/// bounties' switches (on, and in multiplayer), the hooks orders go through, and whether a faction is a human's.
#[derive(Clone, Copy)]
pub struct FightContext<'a> {
    pub data: (&'a Database, &'a CampaignData),
    pub contrast: &'a Contrast,
    pub story: bool,
    pub bounty: (bool, bool),
    pub hooks: &'a MoveHooks<'a>,
    pub is_human: &'a dyn Fn(Option<&str>) -> bool,
}

impl core::fmt::Debug for FightContext<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("FightContext")
            .field("story", &self.story)
            .field("bounty", &self.bounty)
            .finish_non_exhaustive()
    }
}

/// A side's combatants (`roster`): in space, its units alive in orbit, not in a jump, by their own owners else their
/// fleets', transports as such, and the planet's station where it holds it; on land, the companies given that are
/// alive, else its ground base where it holds the planet and has structures there (of no power, fighting as the
/// structures the last battle left it), then its garrison and ground structures alive.
#[must_use]
pub fn roster(
    galaxy: &Galaxy,
    database: &Database,
    (planet, owner, space): (usize, Option<&str>, bool),
    records: Option<&[UnitPlace]>,
) -> Vec<Combatant> {
    let cache = &galaxy.strategic;
    let tech =
        galaxy.players.iter().find(|player| key(Some(&player.faction)) == key(owner)).map_or(0.0, |player| player.tech);
    let tech = if tech.is_nan() { 0.0 } else { tech };
    let options = |record: Option<UnitPlace>| CombatantOptions { record, space, tech, ..CombatantOptions::default() };
    let mut rows = Vec::new();
    let at = &galaxy.planets[planet];
    if space {
        for (place, fleet) in galaxy.fleets.iter().enumerate() {
            if fleet.planet != planet as i64 || fleet.leg.is_some() {
                continue;
            }
            for (unit, record) in fleet.units.iter().enumerate() {
                if record.dead || key(ship_owner(record, fleet)) != key(owner) {
                    continue;
                }
                let transport = carried_company(database, record).is_some();
                let given = CombatantOptions { transport, ..options(Some(UnitPlace::Fleet { fleet: place, unit })) };
                rows.push(auto_combatant(database, cache, (record.carries.unwrap_or(record.kind), owner), given));
            }
        }
        if let Some(station) = at.station
            && key(given(at.station_owner.as_deref()).or(at.owner.as_deref())) == key(owner)
        {
            rows.push(auto_combatant(
                database,
                cache,
                (station, owner),
                CombatantOptions { station: true, ..options(None) },
            ));
        }
        return rows;
    }
    if let Some(records) = records {
        for &place in records {
            let record = galaxy.unit(place);
            if let Some(company) = carried_company(database, record).filter(|_| !record.dead) {
                rows.push(auto_combatant(database, cache, (company, owner), options(Some(place))));
            }
        }
        return rows;
    }
    if key(at.owner.as_deref()) == key(owner) && ground_level(at, owner) > 0.0 {
        let base_options = CombatantOptions { space: false, ..CombatantOptions::default() };
        let mut base = auto_combatant(database, cache, (at.kind, owner), base_options);
        base.ground_base = true;
        base.parts = at
            .tactical_structures
            .iter()
            .filter(|unit| key(unit.owner.as_deref()) == key(owner))
            .map(|unit| unit.kind)
            .collect();
        base.power = 0.0;
        rows.push(base);
    }
    let garrison = at.garrison.iter().enumerate().map(|(unit, record)| (UnitPlace::Garrison { planet, unit }, record));
    let structures = at
        .ground_structures
        .iter()
        .enumerate()
        .map(|(unit, record)| (UnitPlace::GroundStructure { planet, unit }, record));
    for (place, record) in garrison.chain(structures) {
        if !record.dead && key(record.owner.as_deref()) == key(owner) {
            rows.push(auto_combatant(database, cache, (record.kind, owner), options(Some(place))));
        }
    }
    rows
}

impl Battles {
    /// Auto-resolves a battle (`resolve`): the AI's conflict begins, the story's tactical scores reset; each side's
    /// roster fights, the attacker calling its land bomber on land; the planet, the defender and the attacker note
    /// when, and the battle is kept, the last 100.
    pub fn resolve(
        &mut self,
        galaxy: &mut Galaxy,
        context: &FightContext<'_>,
        (planet, attacker, defender, space): (usize, Option<&str>, Option<&str>, bool),
        records: Option<&[UnitPlace]>,
        events: &mut Vec<Fought>,
    ) -> Resolved {
        let database = context.data.0;
        events.push(Fought::Conflict { begin: true });
        events.push(Fought::ResetTacticalStats);
        let sides = [
            roster(galaxy, database, (planet, attacker, space), records),
            roster(galaxy, database, (planet, defender, space), None),
        ];
        let bombardment = if space { None } else { land_bomber(galaxy, database, planet, attacker) };
        let options = AutoOptions { space, bombardment, scale: 1.0 };
        let mut random = galaxy.random.clone();
        let result = resolve_auto_battle(
            (database, &galaxy.strategic),
            (&sides[0], &sides[1]),
            context.contrast,
            options,
            &mut || random.draw(),
        );
        galaxy.random = random;
        let time = galaxy.time;
        let at = &mut galaxy.planets[planet];
        if space {
            at.last_space_conflict = Some(time)
        } else {
            at.last_ground_conflict = Some(time)
        }
        if let Some(player) = galaxy.players.iter_mut().find(|player| key(Some(&player.faction)) == key(defender)) {
            if space { player.last_space_defense = Some(time) } else { player.last_ground_defense = Some(time) }
        }
        if let Some(player) = galaxy.players.iter_mut().find(|player| key(Some(&player.faction)) == key(attacker)) {
            if space { player.last_space_attack = Some(time) } else { player.last_ground_attack = Some(time) }
        }
        let row = BattleRow {
            time,
            planet,
            attacker: attacker.map(str::to_owned),
            defender: defender.map(str::to_owned),
            space,
            attacker_won: result.winner == 0,
            before: [sides[0].len(), sides[1].len()],
            after: [result.sides[0].alive.len(), result.sides[1].alive.len()],
        };
        self.history.push(row.clone());
        if self.history.len() > 100 {
            self.history.remove(0);
        }
        let resolved = Resolved { planet, sides, result, row };
        self.last = Some(resolved.clone());
        resolved
    }

    /// The battle's end told (`finish`): the story's, the AI's conflict ended, and a superweapon destroyed.
    pub(crate) fn finish(resolved: &Resolved, events: &mut Vec<Fought>) {
        events.push(Fought::Finished { winner: resolved.result.winner });
        events.push(Fought::Conflict { begin: false });
        if resolved.result.superweapon_destroyed == Some(true) {
            let winner = if resolved.result.winner == 0 { &resolved.row.attacker } else { &resolved.row.defender };
            events.push(Fought::SuperweaponDestroyed { winner: winner.clone() });
        }
    }

    /// Fights a space battle out (`space`): a station lost goes, with its orbital structures (its bounty paid where a
    /// story runs), one kept falls to the type it kept; each unit that did not live dies. The fleets there keep their
    /// living; those of the two sides stop; the loser retreats.
    pub fn space(
        &mut self,
        galaxy: &mut Galaxy,
        context: &FightContext<'_>,
        (planet, attacker, defender): (usize, Option<&str>, Option<&str>),
    ) -> (BattleRow, Vec<Fought>) {
        let database = context.data.0;
        let mut events = Vec::new();
        let resolved = self.resolve(galaxy, context, (planet, attacker, defender, true), None, &mut events);
        let sides = [attacker, defender];
        for side in [1, 0] {
            let enemy = sides[1 - side].map(str::to_owned);
            for (place, unit) in resolved.sides[side].iter().enumerate() {
                let survivors = &resolved.result.sides[side];
                if unit.station {
                    let kept = survivors.stations.iter().find(|(at, _)| *at == place).map(|&(_, kind)| kind);
                    let at = &galaxy.planets[planet];
                    if kept.is_none()
                        && context.story
                        && let Some(station) = at.station
                    {
                        let holder = given(at.station_owner.as_deref()).or(at.owner.as_deref()).map(str::to_owned);
                        let record = GalacticUnit { kind: station, ..GalacticUnit::default() };
                        let paid = galactic_bounty(
                            galaxy,
                            database,
                            (&record, Some(planet)),
                            (holder.as_deref(), enemy.as_deref()),
                            context.bounty,
                        );
                        events.push(Fought::Bounty(paid));
                    }
                    let at = &mut galaxy.planets[planet];
                    events.push(Fought::StationChanged { old: at.station, new: kept, by: enemy.clone() });
                    at.station = kept;
                    let level =
                        kept.and_then(|kind| database.types.at(kind)).and_then(|object| object.num("Base_Level"));
                    at.space_level = level.filter(|level| *level != 0.0).unwrap_or(0.0);
                    if kept.is_none() {
                        at.station_owner = None;
                        for record in &mut at.orbital_structures {
                            let owner = record.owner.clone();
                            events.push(death(record, owner, enemy.clone(), None));
                            record.dead = true;
                        }
                    }
                } else if !survivors.alive.contains(&place)
                    && let Some(record) = unit.record
                {
                    let record = galaxy.unit_mut(record);
                    events.push(death(record, unit.owner.clone(), enemy.clone(), None));
                    record.dead = true;
                }
            }
        }
        for fleet in &mut galaxy.fleets {
            if fleet.planet != planet as i64 || fleet.leg.is_some() {
                continue;
            }
            fleet.units.retain(|unit| !unit.dead);
            if fleet.units.is_empty() || !sides.contains(&fleet.owner.as_deref()) {
                continue;
            }
            fleet.path.clear();
            fleet.dest = -1;
        }
        galaxy.fleets.retain(|fleet| !fleet.units.is_empty());
        galaxy.planets[planet].orbital_structures.retain(|unit| !unit.dead);
        let loser = if resolved.result.winner == 0 { defender } else { attacker };
        Self::retreat(galaxy, context.data, planet, loser);
        events.push(Fought::Changed);
        Self::finish(&resolved, &mut events);
        (resolved.row, events)
    }
}

/// A unit killed in battle, for the story.
pub(crate) fn death(
    record: &GalacticUnit,
    owner: Option<String>,
    killer: Option<String>,
    died: Option<bool>,
) -> Fought {
    Fought::CombatDeath { unit: Box::new(record.clone()), owner, killer, died }
}

/// The first fleet of the attacker's, by its owner as written, in orbit at a planet, not in a jump, carrying a company
/// among those given.
pub(crate) fn landing_fleet(
    galaxy: &Galaxy,
    database: &Database,
    (planet, attacker): (usize, Option<&str>),
    records: &[UnitPlace],
) -> Option<usize> {
    (0..galaxy.fleets.len()).find(|&place| {
        let fleet = &galaxy.fleets[place];
        fleet.planet == planet as i64
            && fleet.leg.is_none()
            && fleet.owner.as_deref() == attacker
            && fleet.units.iter().enumerate().any(|(unit, record)| {
                records.contains(&UnitPlace::Fleet { fleet: place, unit })
                    && carried_company(database, record).is_some()
            })
    })
}

/// The companies a land battle's attacker sends that the planet allows, by their place in its fleets and their ids
/// (`invasionForces`' among those given), in its order.
pub(crate) fn participants(
    galaxy: &Galaxy,
    database: &Database,
    (planet, attacker): (usize, Option<&str>),
    records: &[UnitPlace],
) -> Vec<(UnitPlace, String)> {
    invasion_forces(galaxy, database, planet, attacker)
        .into_iter()
        .filter_map(|force| {
            let mut parts = force.gid.split(':').map(|part| part.parse::<usize>().ok());
            let (fleet, unit) = (parts.next()??, parts.next()??);
            let place = UnitPlace::Fleet { fleet, unit };
            records.contains(&place).then_some((place, force.gid))
        })
        .collect()
}

/// The faction an owner's first fleet with units in orbit at a planet would fight there, where it meets an enemy.
pub(crate) fn space_enemy(galaxy: &Galaxy, database: &Database, planet: usize, owner: Option<&str>) -> Option<String> {
    let here = planet as i64;
    let mine = galaxy.fleets.iter().position(|fleet| {
        fleet.planet == here && fleet.leg.is_none() && fleet.owner.as_deref() == owner && !fleet.units.is_empty()
    })?;
    if !conflict_at(galaxy, database, planet, owner, Some(mine)) {
        return None;
    }
    defender_of(galaxy, database, (planet, owner), &|_| false)
}
