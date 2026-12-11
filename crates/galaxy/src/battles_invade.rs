//! Fighting land battles out, and the rules around fighting (`galacticbattles.js`'s `invade`, `overrun`,
//! `resolveFor` and `testSpace`).

use crate::autoresolve_fight::overrun_side;
use crate::battles::{BattleRequest, Battles};
use crate::battles_fight::{
    BattleRow, FightContext, Fought, Resolved, death, landing_fleet, participants, roster, space_enemy,
};
use crate::forces::OrbitEntry;
use crate::invasion::{InvasionResult, can_land, carried_company, company_transport};
use crate::invasion_result::apply_invasion_result;
use crate::record::{Fleet, Galaxy, UnitPlace};

/// How the turn begins a battle waiting for a player, between an owner and its enemy: whether it began.
pub type Engage<'e> = dyn FnMut(&mut Galaxy, Option<&str>, &str) -> bool + 'e;

/// What testing a space battle for the AI came to (`testSpace`): one waiting for a player begun, or fought at once.
#[derive(Debug, Clone, PartialEq)]
pub enum SpaceTest {
    Engaged,
    Fought(BattleRow, Vec<Fought>),
}

impl Battles {
    /// Fights a land battle out (`invade`), unless the attacker has no fleet there carrying a company given that may
    /// land (a raid where every company given raids), or a side is human and it was not asked for by a player. The
    /// companies given that the planet allows fight. Where the attacker won, the defender's companies that lived and
    /// have a transport escape: they leave the garrison before the result is applied, then go up into a fleet of their
    /// own that retreats. Each unit that did not live, and each of the defender's that neither lived nor escaped where
    /// it lost, is told killed. A loser that attacked retreats.
    pub fn invade(
        &mut self,
        galaxy: &mut Galaxy,
        context: &FightContext<'_>,
        (planet, attacker, defender): (usize, Option<&str>, Option<&str>),
        (records, human): (&[UnitPlace], bool),
    ) -> Option<(BattleRow, Vec<Fought>)> {
        let database = context.data.0;
        let raid = !records.is_empty() && records.iter().all(|&place| galaxy.unit(place).raiding);
        let fleet = landing_fleet(galaxy, database, (planet, attacker), records)?;
        if !can_land(galaxy, database, fleet, planet, raid)
            || (!human && ((context.is_human)(attacker) || (context.is_human)(defender)))
        {
            return None;
        }
        let sent = participants(galaxy, database, (planet, attacker), records);
        let places: Vec<UnitPlace> = sent.iter().map(|(place, _)| *place).collect();
        let mut events = Vec::new();
        let resolved = self.resolve(galaxy, context, (planet, attacker, defender, false), Some(&places), &mut events);
        let Resolved { sides, result, row, .. } = &resolved;
        let mut alive = Vec::new();
        for (side, roster) in sides.iter().enumerate() {
            for (place, unit) in roster.iter().enumerate() {
                if unit.ground_base || !result.sides[side].alive.contains(&place) {
                    continue;
                }
                let id = match unit.record {
                    Some(record) if side == 0 => {
                        sent.iter().find(|(sent, _)| *sent == record).map(|(_, id)| id.clone())
                    }
                    Some(UnitPlace::Garrison { unit, .. }) => Some(format!("g:{unit}")),
                    Some(UnitPlace::GroundStructure { unit, .. }) => Some(format!("s:{unit}")),
                    _ => Some("s:-1".to_owned()),
                };
                alive.extend(id);
            }
        }
        let escaping: Vec<UnitPlace> = if result.winner == 0 {
            (0..sides[1].len())
                .filter(|&place| !sides[1][place].ground_base && result.sides[1].alive.contains(&place))
                .filter_map(|place| sides[1][place].record)
                .filter(|&record| {
                    let unit = galaxy.unit(record);
                    carried_company(database, unit).is_some() && company_transport(database, Some(unit.kind)).is_some()
                })
                .collect()
        } else {
            Vec::new()
        };
        let enemies = [attacker, defender];
        for side in [1, 0] {
            for (place, unit) in sides[side].iter().enumerate() {
                let lived = result.sides[side].alive.contains(&place);
                let fled = unit.record.is_some_and(|record| escaping.contains(&record));
                if unit.ground_base || (lived && !(side == 1 && result.winner == 0 && !fled)) {
                    continue;
                }
                if let Some(record) = unit.record {
                    let killer = enemies[1 - side].map(str::to_owned);
                    events.push(death(galaxy.unit(record), unit.owner.clone(), killer, Some(!lived)));
                }
            }
        }
        let fleeing: Vec<_> = escaping.iter().map(|&place| galaxy.unit(place).clone()).collect();
        let garrison = &mut galaxy.planets[planet].garrison;
        let mut index = 0;
        garrison.retain(|_| {
            let kept = !escaping.contains(&UnitPlace::Garrison { planet, unit: index });
            index += 1;
            kept
        });
        let old = galaxy.planets[planet].owner.clone();
        if result.winner == 0 {
            events.push(Fought::CaptureBaseCleanup);
        }
        let applied = InvasionResult {
            planet,
            sides: attacker.map(|attacker| (attacker.to_owned(), defender.map(str::to_owned))),
            attacker_won: result.winner == 0,
            participants: Some(sent.iter().map(|(_, id)| id.clone()).collect()),
            alive,
            tactical_structures: None,
        };
        events.extend(
            apply_invasion_result(galaxy, context.data, &applied, context.hooks).into_iter().map(Fought::Invaded),
        );
        events.push(Fought::PlanetCaptured { old });
        if !fleeing.is_empty() {
            let units: Vec<_> = fleeing
                .into_iter()
                .map(|mut unit| {
                    unit.carries = Some(unit.kind);
                    unit.kind = company_transport(database, Some(unit.kind)).unwrap_or(unit.kind);
                    unit
                })
                .collect();
            let owner = defender.map(str::to_owned);
            galaxy.fleets.push(Fleet {
                owner: owner.clone(),
                units: units.clone(),
                planet: planet as i64,
                dest: -1,
                ..Fleet::default()
            });
            events.push(Fought::Orbit(OrbitEntry { planet, owner: owner.unwrap_or_default(), units }));
            Self::retreat(galaxy, context.data, planet, defender);
        }
        if result.winner != 0 {
            Self::retreat(galaxy, context.data, planet, attacker);
        }
        events.push(Fought::Changed);
        self.dirty.insert(planet);
        Self::finish(&resolved, &mut events);
        Some((row.clone(), events))
    }

    /// Whether a battle waiting would be an overrun (`overrun`): its sides' rosters, the attacker's on land the
    /// companies it sends.
    #[must_use]
    pub fn overrun(
        galaxy: &Galaxy,
        context: &FightContext<'_>,
        request: &BattleRequest,
        records: Option<&[UnitPlace]>,
    ) -> bool {
        let database = context.data.0;
        let space = !request.land;
        let (planet, attacker, defender) = (request.planet, request.attacker.as_deref(), request.defender.as_deref());
        let attackers = roster(galaxy, database, (planet, attacker, space), if space { None } else { records });
        let defenders = roster(galaxy, database, (planet, defender, space), None);
        overrun_side((database, &galaxy.strategic), (&attackers, &defenders), context.contrast).is_some()
    }

    /// Auto-resolves a battle waiting (`resolveFor`): in space at once, on land with the companies it sends, asked for
    /// by a player. The battle fought and what it told, where one was.
    pub fn resolve_for(
        &mut self,
        galaxy: &mut Galaxy,
        context: &FightContext<'_>,
        request: &BattleRequest,
        records: &[UnitPlace],
    ) -> Option<(Resolved, Vec<Fought>)> {
        self.last = None;
        let sides = (request.planet, request.attacker.as_deref(), request.defender.as_deref());
        let events = if request.land {
            self.invade(galaxy, context, sides, (records, true)).map(|(_, events)| events)
        } else {
            Some(self.space(galaxy, context, sides).1)
        };
        Some((self.last.clone()?, events.unwrap_or_default()))
    }

    /// Tests a space battle for the AI (`testSpace`): none where the owner has no fleet with units in orbit there, or
    /// it meets no enemy; one waiting begun where either side is human; else fought at once.
    pub fn test_space(
        &mut self,
        galaxy: &mut Galaxy,
        context: &FightContext<'_>,
        (planet, owner): (usize, Option<&str>),
        engage: &mut Engage<'_>,
    ) -> Option<SpaceTest> {
        galaxy.planets.get(planet)?;
        let enemy = space_enemy(galaxy, context.data.0, planet, owner)?;
        if (context.is_human)(owner) || (context.is_human)(Some(&enemy)) {
            engage(galaxy, owner, &enemy);
            return Some(SpaceTest::Engaged);
        }
        let (row, events) = self.space(galaxy, context, (planet, owner, Some(&enemy)));
        Some(SpaceTest::Fought(row, events))
    }
}
