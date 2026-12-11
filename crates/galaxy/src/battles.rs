//! The galaxy's battles found (`galacticbattles.js`'s `GalacticBattles`, its bookkeeping): which planets to look at,
//! who arrived where, which pairs of factions fight, battles waiting to begin and retreats. Fighting a battle is the
//! turn's: auto-resolving waits on `galacticautoresolve.js`, and a battle a human fights on the battle rooms.

use indexmap::{IndexMap, IndexSet};
use xml::{CampaignData, Database};

use crate::bribe::retreat_destination;
use crate::held::Held;
use crate::invasion::invasion_forces;
use crate::movement::retreat_fleet;
use crate::record::{Fleet, Galaxy, UnitPlace};
use crate::relation::{enemy, hidden};

pub(crate) fn key(name: Option<&str>) -> String {
    name.unwrap_or_default().to_uppercase()
}

/// Whether two factions fight a battle (`battleHostile`): enemies.
#[must_use]
pub fn battle_hostile(galaxy: &Galaxy, database: &Database, owner: Option<&str>, other: Option<&str>) -> bool {
    enemy(galaxy, database, owner, other)
}

/// A fleet all of whose units are raiding.
pub(crate) fn raiding(fleet: &Fleet) -> bool {
    !fleet.units.is_empty() && fleet.units.iter().all(|unit| unit.raiding)
}

/// The faction an attacker fights at a planet (`defenderOf`): the owner of the first fleet in orbit, with a unit
/// alive, not hidden, not skipped, of another faction and its enemy; else the holder of a station of a level above 0
/// that is another faction and its enemy.
#[must_use]
pub fn defender_of(
    galaxy: &Galaxy,
    database: &Database,
    (planet, attacker): (usize, Option<&str>),
    skip: &dyn Fn(&Fleet) -> bool,
) -> Option<String> {
    let here = i64::try_from(planet).ok()?;
    let other = galaxy.fleets.iter().find(|fleet| {
        fleet.planet == here
            && fleet.leg.is_none()
            && fleet.units.iter().any(|unit| !unit.dead)
            && !hidden(galaxy, database, fleet)
            && !skip(fleet)
            && key(fleet.owner.as_deref()) != key(attacker)
            && enemy(galaxy, database, attacker, fleet.owner.as_deref())
    });
    if let Some(other) = other {
        return other.owner.clone();
    }
    let at = &galaxy.planets[planet];
    let level = if at.space_level.is_nan() { 0.0 } else { at.space_level };
    let holder = (at.station.is_some() && level > 0.0)
        .then(|| at.station_owner.as_deref().filter(|name| !name.is_empty()).or(at.owner.as_deref()))
        .flatten()
        .filter(|name| !name.is_empty())?;
    (key(Some(holder)) != key(attacker) && enemy(galaxy, database, Some(holder), attacker)).then(|| holder.to_owned())
}

/// A battle to begin: its planet, sides, whether on land, a raid, and the companies leading and sent, held wherever
/// they move while it waits, or the ids (`gid`) of those sent where the records are yet to be found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Engagement {
    pub planet: usize,
    pub attacker: Option<String>,
    pub defender: Option<String>,
    pub land: bool,
    pub raid: bool,
    pub leads: Option<Vec<Held>>,
    pub records: Option<Vec<Held>>,
    pub invasion_ids: Option<Vec<String>>,
}

/// What the turn does for the battles: whether a faction is a human's, beginning a battle that waits for a player
/// (`pendingBattle.begin`), and fighting one out at once (`space`, which auto-resolves).
pub trait BattleTurn {
    /// The battles it steps and fights with.
    fn battles(&mut self) -> &mut Battles;
    fn is_human(&self, faction: Option<&str>) -> bool;
    fn begin(&mut self, galaxy: &mut Galaxy, engagement: Engagement) -> bool;
    fn space(&mut self, galaxy: &mut Galaxy, planet: usize, attacker: Option<&str>, defender: Option<&str>);
}

/// Where the turn stands: paused, with a battle under way, busy, and whether a battle may wait for a player.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TurnState {
    pub paused: bool,
    pub battle: bool,
    pub busy: bool,
    pub pending: bool,
}

/// A battle that was waiting for a player when the game was saved (`snapshot`'s `request`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BattleRequest {
    pub planet: usize,
    pub attacker: Option<String>,
    pub defender: Option<String>,
    pub land: bool,
    pub raid: bool,
    pub ids: Vec<String>,
}

/// The units the ids (`gid`, a fleet's place and a unit's) name, those there are (`landRecords`).
#[must_use]
pub fn land_records(galaxy: &Galaxy, ids: &[String]) -> Vec<UnitPlace> {
    ids.iter()
        .filter_map(|id| {
            let mut parts = id.split(':').map(js::number);
            let (fleet, unit) = (parts.next()?, parts.next().unwrap_or(f64::NAN));
            let whole = |number: f64| (number.fract() == 0.0 && number >= 0.0).then_some(number);
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a place checked whole")]
            let (fleet, unit) = (whole(fleet)? as usize, whole(unit)? as usize);
            galaxy.fleets.get(fleet)?.units.get(unit)?;
            Some(UnitPlace::Fleet { fleet, unit })
        })
        .collect()
}

/// The companies a landing sends (`landForces`): those that lead, then the rest the attacker could invade with.
#[must_use]
pub fn land_forces(
    galaxy: &Galaxy,
    database: &Database,
    (planet, attacker): (usize, Option<&str>),
    leads: &[UnitPlace],
) -> Vec<UnitPlace> {
    let ids: Vec<String> =
        invasion_forces(galaxy, database, planet, attacker).into_iter().map(|force| force.gid).collect();
    let orbit = land_records(galaxy, &ids);
    leads.iter().copied().chain(orbit.into_iter().filter(|place| !leads.contains(place))).collect()
}

/// The planets to look at for battles, the factions that arrived at each in order, and a battle a load waits to
/// begin again (`GalacticBattles`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Battles {
    pub dirty: IndexSet<usize>,
    pub attackers: IndexMap<usize, Vec<Option<String>>>,
    pub resume: Option<BattleRequest>,
    /// The last 100 battles auto-resolved, and the last one's sides and result (`history`, `last`).
    pub history: Vec<crate::battles_fight::BattleRow>,
    pub last: Option<crate::battles_fight::Resolved>,
}

impl Battles {
    /// Every planet to look at.
    #[must_use]
    pub fn new(galaxy: &Galaxy) -> Self {
        Self { dirty: (0..galaxy.planets.len()).collect(), ..Self::default() }
    }

    /// The factions that arrived at each planet, those with any (`snapshot`'s `attackers`).
    #[must_use]
    pub fn snapshot(&self) -> Vec<(usize, Vec<Option<String>>)> {
        self.attackers
            .iter()
            .filter(|(_, owners)| !owners.is_empty())
            .map(|(&at, owners)| (at, owners.clone()))
            .collect()
    }

    /// Takes up a saved state (`restore`): who arrived where, and a battle waiting at a planet there is, its attacker
    /// first among those that arrived where it is in space.
    pub fn restore(
        &mut self,
        galaxy: &Galaxy,
        attackers: &[(usize, Vec<Option<String>>)],
        request: Option<BattleRequest>,
    ) {
        for (at, owners) in attackers {
            self.attackers.insert(*at, owners.clone());
        }
        let Some(request) = request.filter(|request| request.planet < galaxy.planets.len()) else { return };
        if !request.land {
            let mut owners = vec![request.attacker.clone()];
            let before = self.attackers.get(&request.planet).cloned().unwrap_or_default();
            owners.extend(before.into_iter().filter(|owner| *owner != request.attacker));
            self.attackers.insert(request.planet, owners);
        }
        self.resume = Some(request);
    }

    /// A fleet arrived at a planet (`arrive`): with units, the planet is looked at and its owner arrived there.
    pub fn arrive(&mut self, fleet: &Fleet, planet: usize) {
        if !fleet.units.is_empty() {
            self.dirty.insert(planet);
            self.attackers.entry(planet).or_default().push(fleet.owner.clone());
        }
    }

    /// Sends a faction's fleets in orbit at a planet straight to where it would retreat (`retreat`).
    pub fn retreat(galaxy: &mut Galaxy, data: (&Database, &CampaignData), planet: usize, owner: Option<&str>) {
        let to = retreat_destination(galaxy, data.0, planet, owner, false, false);
        let here = i64::try_from(planet).unwrap_or(-1);
        for fleet in 0..galaxy.fleets.len() {
            let at = &galaxy.fleets[fleet];
            if at.planet == here && at.leg.is_none() && key(at.owner.as_deref()) == key(owner) {
                retreat_fleet(galaxy, data, fleet, to);
            }
        }
    }
}
