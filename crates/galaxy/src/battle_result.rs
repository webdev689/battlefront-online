//! A fought space battle's result applied to the galaxy (`galactic.js`'s `applyResult`, its space part, with
//! `applyTacticalCredits`, `battleTally` and `battlepowers.js`'s `takeBattlePowers`): powers and upgrades kept, credits
//! paid, victory told, the ships lost taken out, the station lowered or lost with its orbital structures, the planet
//! destroyed where it was, and the story, the AI and the log told. The story's own parts (`globalValues`,
//! `galaxyRewards`, `storyDelayed`, `battleContext`) wait on the story; a land battle's waits on the battle rooms.

use indexmap::IndexMap;
use xml::Database;

use crate::battles::Battles;
use crate::battles_fight::Fought;
use crate::owner::ship_owner;
use crate::planet_destruction::{destroy_planet, planet_records};
use crate::record::{Galaxy, key};
use crate::relation::{ALLIED, relation};
use crate::turn::{Sides, Told, TurnHooks};
use crate::victory::BattleOutcome;

type Data<'a> = (&'a Database, &'a xml::CampaignData);

/// A faction's credits after a battle (`credits`' entry): what it holds, whether the computer plays it, and for its
/// budget the parts spent by category and the change.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BattleCredits {
    pub credits: f64,
    pub ai: bool,
    pub parts: Vec<(String, f64)>,
    pub delta: f64,
}

/// A space battle's result as the battle room hands it back (`battleResult`'s): the planet, the sides, the winner (0
/// the attacker, 1 the defender, none for neither), the ids alive after (`fleet:unit`, `o:structure`), how it was won,
/// the station after (whether it stands, its level and the type that fought, where given), the orbital structures that
/// fought, whether the planet was destroyed, credits by faction id, story powers by faction id, the upgrades built
/// (type and owner) and the superweapons in it (id and owner).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpaceResult {
    pub planet: usize,
    pub sides: Option<[Option<String>; 2]>,
    pub winner: Option<usize>,
    pub alive: Vec<String>,
    pub victory_type: Option<f64>,
    pub station: bool,
    pub station_level: Option<f64>,
    pub station_fought: Option<String>,
    pub orbital_fought: Vec<String>,
    pub planet_destroyed: bool,
    pub credits: IndexMap<String, BattleCredits>,
    pub powers: IndexMap<String, IndexMap<String, bool>>,
    pub upgrades_built: Vec<(String, Option<String>)>,
    pub superweapons: Vec<(String, Option<String>)>,
}

impl SpaceResult {
    fn in_sides(&self, owner: Option<&str>) -> bool {
        self.sides.as_ref().is_none_or(|sides| sides.iter().any(|side| side.as_deref() == owner))
    }

    /// The first side that is not the owner given.
    fn other_than(&self, owner: Option<&str>) -> Option<Option<String>> {
        self.sides.as_ref()?.iter().find(|side| side.as_deref() != owner).cloned()
    }
}

/// A fought battle's losses as a seat sees them (`battleTally`): its side (the seat's where it fought, else the
/// attacker), the ships it lost and the other sides lost, the defenders counted, and whether it won.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BattleTally {
    pub planet: usize,
    pub side: Option<String>,
    pub mine: u32,
    pub theirs: u32,
    pub defenders: u32,
    pub won: bool,
}

/// The losses of a space battle as a faction sees it (`battleTally`), counted before the result is applied; none where
/// the planet is not in the galaxy, or the result has no sides or no winner.
#[must_use]
pub fn battle_tally(
    galaxy: &Galaxy,
    database: &Database,
    result: &SpaceResult,
    local: Option<&str>,
) -> Option<BattleTally> {
    galaxy.planets.get(result.planet)?;
    let (sides, winner) = (result.sides.as_ref()?, result.winner?);
    let side = if sides.iter().any(|side| key(side.as_deref()) == key(local)) { local } else { sides[0].as_deref() };
    let mut tally =
        BattleTally { planet: result.planet, side: side.map(str::to_owned), defenders: 1, ..BattleTally::default() };
    let here = i64::try_from(result.planet).unwrap_or(-1);
    for (at, fleet) in galaxy.fleets.iter().enumerate() {
        if fleet.planet != here || fleet.leg.is_some() {
            continue;
        }
        for (index, unit) in fleet.units.iter().enumerate() {
            let owner = ship_owner(unit, fleet);
            if !result.in_sides(owner) || result.alive.contains(&format!("{at}:{index}")) {
                continue;
            }
            if key(owner) == key(side) { tally.mine += 1 } else { tally.theirs += 1 }
        }
    }
    let won_by = sides[usize::from(winner != 0)].as_deref();
    tally.won = key(won_by) == key(side) || relation(galaxy, database, won_by, side) == Some(ALLIED);
    Some(tally)
}

/// Takes a battle's story powers back onto the players (`takeBattlePowers`): each player's switches by its faction's
/// id, trimmed in capitals, each set, the galaxy then marked as having switches.
pub fn take_battle_powers(galaxy: &mut Galaxy, powers: &IndexMap<String, IndexMap<String, bool>>) {
    for player in &mut galaxy.players {
        let Some(map) = powers.get(&player.faction.trim().to_uppercase()) else { continue };
        let own = player.ability_overrides.get_or_insert_default();
        for (entry, &disabled) in map {
            own.insert(entry.clone(), disabled);
            galaxy.ability_overridden = true;
        }
    }
}

/// The station after a battle that fought it, and its level: lost where the result has none standing or a level of 0
/// or less; else lowered, a level at a time by its Prev_Level_Base, to the level the result gives below its own.
fn station_after(database: &Database, result: &SpaceResult, (station, level): (usize, f64)) -> (Option<usize>, f64) {
    if !result.station || result.station_level.is_some_and(|given| given <= 0.0) {
        return (None, level);
    }
    let Some(lower) = result.station_level.filter(|&given| given < level) else { return (Some(station), level) };
    let (mut next, mut seen) = (station, Vec::new());
    while let Some(kind) = database.types.at(next) {
        if kind.num("Base_Level").unwrap_or(0.0) <= lower || seen.contains(&next) {
            break;
        }
        seen.push(next);
        let Some(previous) = database.object_type(kind.str("Prev_Level_Base").trim()) else { break };
        next = previous.place();
    }
    (Some(next), lower)
}

impl crate::game::Game {
    /// Applies a fought space battle's result (`applyResult`): see the module.
    pub fn apply_space_result(&mut self, data: Data<'_>, hooks: &dyn TurnHooks, result: &SpaceResult) {
        let database = data.0;
        take_battle_powers(&mut self.galaxy, &result.powers);
        if let Some(host) = self.galaxy.planets.get_mut(result.planet) {
            for (kind, owner) in &result.upgrades_built {
                if !host.upgrades.iter().any(|(had, by)| had == kind && by == owner) {
                    host.upgrades.push((kind.clone(), owner.clone()));
                }
            }
        }
        self.apply_battle_credits(hooks, &result.credits);
        let mut outcome = BattleOutcome {
            planet: result.planet,
            sides: result.sides.clone(),
            attacker_won: result.winner == Some(0),
            land: false,
            alive: result.alive.clone(),
            participants: Vec::new(),
            superweapons: result.superweapons.clone(),
            superweapon_destroyed: false,
        };
        self.victory.superweapon_battle(&mut self.galaxy, database, &mut outcome);
        if self.galaxy.planets.get(result.planet).is_some() {
            self.victory.tactical_deaths(&mut self.galaxy, database, &outcome);
        }
        let result = &SpaceResult { alive: outcome.alive, ..result.clone() };
        let tally = battle_tally(&self.galaxy, database, result, self.me.as_deref());
        if self.galaxy.planets.get(result.planet).is_none() {
            return;
        }
        let mut dead = self.take_out_lost(result);
        if matches!(result.victory_type, Some(11.0 | 12.0))
            && let Some(sides) = &result.sides
        {
            let loser = sides[usize::from(result.winner == Some(0))].as_deref();
            Battles::retreat(&mut self.galaxy, data, result.planet, loser);
        }
        let sides = result.sides.clone().map_or((None, None), |[attacker, defender]| (attacker, defender));
        let (changed, wrecked) = self.station_and_orbitals(database, result);
        if let Some(changed) = changed {
            self.tell_space(data, hooks, (result.planet, sides.clone()), vec![changed]);
        }
        dead.extend(wrecked);
        if result.planet_destroyed {
            let records = planet_records(&self.galaxy, result.planet);
            if destroy_planet(&mut self.galaxy, database, result.planet) {
                self.planet_destroyed(hooks, result.planet, (records, false));
            }
        }
        let mut events = Vec::new();
        if result.sides.is_some() {
            events.push(Fought::Conflict { begin: false });
        }
        events.extend(dead);
        if result.sides.is_some() {
            events.push(Fought::Finished { winner: usize::from(result.winner != Some(0)) });
        }
        self.tell_space(data, hooks, (result.planet, sides), events);
        if let Some(tally) = tally {
            hooks.told(Told::Logged(tally));
        }
    }

    fn tell_space(
        &mut self,
        data: Data<'_>,
        hooks: &dyn TurnHooks,
        (planet, sides): (usize, Sides),
        events: Vec<Fought>,
    ) {
        let (galaxy, mut turn) = self.turn(data, hooks);
        turn.tell(galaxy, (planet, sides, true), events);
    }

    /// Pays the credits a battle hands back (`applyTacticalCredits`): each player of a faction with an entry, by its
    /// id in capitals, holds what it gives, never below 0; a computer's budget is told the parts it spent.
    fn apply_battle_credits(&mut self, hooks: &dyn TurnHooks, credits: &IndexMap<String, BattleCredits>) {
        for (id, given) in credits {
            let Some(player) = self.galaxy.players.iter_mut().find(|player| player.faction.to_uppercase() == *id)
            else {
                continue;
            };
            player.credits = js::max(0.0, given.credits);
            if given.ai {
                hooks.told(Told::Budget { faction: id.clone(), parts: given.parts.clone(), delta: given.delta });
            }
        }
    }

    /// Takes the ships a battle lost out of the fleets in orbit (those of the sides not alive after), then every fleet
    /// left empty; the deaths, for the story, of the ships lost of fleets of the sides, where the result has sides.
    fn take_out_lost(&mut self, result: &SpaceResult) -> Vec<Fought> {
        let here = i64::try_from(result.planet).unwrap_or(-1);
        let mut dead = Vec::new();
        for (at, fleet) in self.galaxy.fleets.iter_mut().enumerate() {
            if fleet.planet != here || fleet.leg.is_some() {
                continue;
            }
            let fleet_in = result.in_sides(fleet.owner.as_deref());
            let mut index = 0;
            let owner_of_fleet = fleet.owner.clone();
            fleet.units.retain(|unit| {
                let id = format!("{at}:{index}");
                index += 1;
                let owner = crate::record::given(unit.owner.as_deref()).or(owner_of_fleet.as_deref());
                let lost = result.in_sides(owner) && !result.alive.contains(&id);
                if lost
                    && fleet_in
                    && let Some(sides) = result.sides.as_ref()
                {
                    let killer = result.other_than(owner).flatten().or_else(|| sides[1].clone());
                    dead.push(Fought::CombatDeath {
                        unit: Box::new(unit.clone()),
                        owner: owner.map(str::to_owned),
                        killer,
                        died: Some(false),
                    });
                }
                !lost
            });
        }
        self.galaxy.fleets.retain(|fleet| !fleet.units.is_empty());
        dead
    }

    /// The station after a battle and the orbital structures wrecked (`applyResult`'s): only the defender's station
    /// fought, and only the type that fought where the result names one; it is lost or lowered as the result says, its
    /// level kept, and its owner forgotten where lost. The orbital structures go down with it, else those that fought
    /// and are not alive. The station's change, for the story, and the deaths of the structures wrecked.
    fn station_and_orbitals(&mut self, database: &Database, result: &SpaceResult) -> (Option<Fought>, Vec<Fought>) {
        let at = &mut self.galaxy.planets[result.planet];
        let station_owner = at.station_owner.clone().filter(|owner| !owner.is_empty()).or_else(|| at.owner.clone());
        let killer = result.other_than(station_owner.as_deref()).flatten();
        let fought = at.station.is_some_and(|station| {
            result.sides.as_ref().is_none_or(|sides| station_owner == sides[1])
                && result
                    .station_fought
                    .as_ref()
                    .is_none_or(|name| database.types.at(station).is_some_and(|kind| kind.name() == name))
        });
        let level = if at.space_level.is_nan() { 0.0 } else { at.space_level };
        let (next, level) = match at.station.filter(|_| fought) {
            Some(station) => station_after(database, result, (station, level)),
            None => (at.station, level),
        };
        let mut changed = None;
        if next != at.station {
            changed = Some(Fought::StationChanged { old: at.station, new: next, by: killer.clone() });
            at.station = next;
        }
        let lost = fought && next.is_none();
        if fought {
            at.space_level = if next.is_some() { level } else { 0.0 };
        }
        if lost {
            at.station_owner = None;
        }
        let mut wrecked = Vec::new();
        let mut index = 0;
        at.orbital_structures.retain(|unit| {
            let id = format!("o:{index}");
            index += 1;
            let down = lost || (result.orbital_fought.contains(&id) && !result.alive.contains(&id));
            if down {
                let by = result.other_than(unit.owner.as_deref()).flatten().or_else(|| killer.clone());
                wrecked.push(Fought::CombatDeath {
                    unit: Box::new(unit.clone()),
                    owner: unit.owner.clone(),
                    killer: by,
                    died: Some(false),
                });
            }
            !down
        });
        (changed, wrecked)
    }
}
