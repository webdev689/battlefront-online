//! A space battle's world (`sim.js`'s `World`), so far its sides, units and squadrons: teams and players, the neutral
//! side, units and squadrons made from their types (`spawn`), each side's main station, tech level and population
//! (`recountPop`); damage and kills are in `damage` and `kill`, the bonuses units give each other in `bonuses`. The
//! reference holds its entities' numbers for the page; each world counts its own, from 1.

use game::{Random, RuleMode, UnitNames};
use indexmap::{IndexMap, IndexSet};
use tactical::{BattlePowers, Beacons, BountyBook, DiminishingFirepower, ProjectileMods, SPACE, bonus_sources};
use xml::{Database, Object, PrioritySets};

use crate::blast::Timer;
use crate::bonuses::BonusHolder;
use crate::construct::UpgradeObject;
use crate::events::{Event, Interdictor, Respawn, Reveal};
use crate::fighter_flight::ProbeGrid;
use crate::launch::Shot;
use crate::reinforce::Carried;
use crate::scan::ScanAhead;
use crate::shots::ShotStore;
use crate::sides::{Player, PlayerSetup, Team};
use crate::squad::Squad;
use crate::strike::HitTargets;
use crate::unit::{Making, Unit};
use crate::unit_grid::UnitGrid;
use crate::unit_type::{company_space_units, created_team, is_company_type, is_squadron_type, space_pop};

/// Why a world could not be made or a player added: the reference fails where a faction is unknown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The database has no faction of this name.
    UnknownFaction(String),
    /// No team has this number.
    UnknownTeam(i32),
    /// A player already has this number: the reference adds them, but finds only the first by it.
    DuplicatePlayer(i32),
}

/// A space battle's world.
#[derive(Debug, Clone)]
pub struct World {
    pub time: f64,
    /// Its units, in the order made, a squadron's fighters among them, and its squadrons.
    pub units: Vec<Unit>,
    pub squads: Vec<Squad>,
    /// Its teams, each at the place of its number, and its players, in the order added.
    pub teams: Vec<Team>,
    pub players: Vec<Player>,
    /// The side that owns what nobody does, of the neutral faction, on a team of its own numbered -1.
    pub neutral: Player,
    pub neutral_team: Team,
    /// The corners of the space it is fought in.
    pub min: [f64; 2],
    pub max: [f64; 2],
    pub random: Random,
    /// The number the next thing it makes takes (`nextId`).
    pub next_id: u32,
    pub rules: RuleMode,
    pub skirmish: bool,
    pub campaign: bool,
    pub fog: bool,
    /// Whether jumps in from hyperspace wait, as a campaign's opening scene holds them (`holdHyperspace`).
    pub hold_hyperspace: bool,
    /// Whether human players' abilities fire by themselves, where their own setting does not say.
    pub autofire: Option<bool>,
    /// How many times their size fighters and bombers are made (`craftScale`); 1 in this mode.
    pub craft_scale: f64,
    /// For each faction, the abilities its black market still holds back, in capitals: what a campaign has not
    /// bought of the items that sell them. None outside a campaign.
    pub held_back: IndexMap<String, Vec<String>>,
    /// The names dealt to its units, where the game gives any.
    pub names: Option<UnitNames>,
    /// The units that modify their side's income, by number (`incomeModUnits`).
    pub income_mod_units: Vec<u32>,
    /// What kills pay (`bounty`), the mods projectiles' hits put on units, and how a target's repeated normal hits
    /// diminish.
    pub bounty: BountyBook<i32>,
    pub projectile_mods: ProjectileMods<u32>,
    pub diminishing: DiminishingFirepower,
    /// When each team was last told its base is under attack, by team number (`lastBaseAlert`).
    pub base_alerts: Vec<(i32, f64)>,
    /// The map's objects waiting to come back, and the places of those gone (`respawns`, `mapGone`).
    pub respawns: Vec<Respawn>,
    pub map_gone: IndexSet<usize>,
    /// The holders of the bonus sources units and upgrades offer, in the order they came (`bonusHolders`), and the
    /// story powers switched in the battle (`powerOverrides`).
    pub bonus_holders: Vec<BonusHolder>,
    pub powers: BattlePowers,
    /// The places abilities show teams (`reveals`), and where units interdicted this step (`interdictors`).
    pub reveals: Vec<Reveal>,
    pub interdictors: Vec<Interdictor>,
    /// The bonuses companies left for their types to carry once those come in (`carried`).
    pub carried: Vec<Carried>,
    /// The live units filed by cell as the step began, none before the first step (`unitGrid`), and the enemies
    /// gathered then for the scans due (`ahead`).
    pub unit_grid: Option<UnitGrid>,
    pub scan_ahead: ScanAhead,
    /// The targeting priority sets its units pick targets by, as the room reads them for the battle.
    pub priority_sets: PrioritySets,
    /// The teams the fog is lifted for, as bits (`fogLifted`), and the seconds until sight is next worked out
    /// (`fogTimer`).
    pub fog_lifted: i32,
    pub sight_timer: f64,
    /// The teams whose units list no enemies and fire only where ordered (`calmTeams`), by number.
    pub calm_teams: Vec<i32>,
    /// The squadrons fighting in each dogfight cell (`dogs`).
    pub dog_cells: crate::dogfight::DogCells,
    /// The number of the last order given (each order is told apart by its own), the path finder, and the units that
    /// stand in ships' way as the step began (`solid`).
    pub next_order: u64,
    /// The wings squadrons moved together travel in (`wings`), and the number of the last made (`wingSeq`).
    pub wings: Vec<crate::wings::GroupWing>,
    pub wing_seq: u32,
    /// The forces sent at a target (`forces`), and the number of the last sent (`forceSeq`).
    pub forces: Vec<crate::attack::Force>,
    pub force_seq: u32,
    pub paths: paths::Pathfinder,
    pub solid: Vec<crate::world_paths::Standing>,
    /// The asteroid fields, nebulae and ion storms on its map, in the map's order (`fields`).
    pub fields: Vec<paths::Field>,
    /// The units fighters steer round, by place, as the step began (`obstacles`), filed by the map cells their reach
    /// touches (`obstacleGrid`); and the fighters that came to their steering decision in their turns this step, by
    /// place, in turn order (`fighterDecisions`).
    pub obstacles: Vec<usize>,
    pub probe_grid: ProbeGrid,
    pub deciding: Vec<usize>,
    /// The shots in flight, in the order fired (`projectiles`), the rows of the store that holds where each is
    /// (`shots`), and the number the next takes, from 1 in each world (the reference counts across worlds).
    pub projectiles: Vec<Shot>,
    pub shots: ShotStore<i32>,
    pub next_shot: u64,
    /// The units the step's shots can hit, filed (`makeHitGrid`), and what waits its time to happen (`timers`).
    pub hit: HitTargets,
    pub timers: Vec<Timer>,
    /// How many units bays launched this step (`launches`).
    pub launches: u32,
    /// The team that won, once one has.
    pub winner: Option<i32>,
    /// What has happened, in order, for the room to take.
    pub events: Vec<Event>,
    /// The units holding build queues, by number, in the order first kept (`queueHolders`), and finished upgrades'
    /// own objects (`upgradeObjects`).
    pub queue_holders: IndexSet<u32>,
    pub upgrade_objects: Vec<UpgradeObject>,
    /// The hardpoints being repaired, by their unit's number and their place on it, in the order first asked
    /// (`repairs`).
    pub repairs: IndexSet<(u32, usize)>,
    /// The seconds left before automatic abilities and those waiting next look (`autoTimer`), and before the losing
    /// sides are next paid (`bonusTimer`).
    pub auto_timer: f64,
    pub bonus_timer: f64,
    /// The steps ended (`overrunFrame`), and the two teams a campaign battle weighs for an overrun (`overrunSides`).
    pub overrun_frame: u64,
    pub overrun_sides: Vec<i32>,
    /// The seconds since the dead were last dropped (`_gc`).
    pub gc_timer: f64,
    /// The units let go whose hits did not diminish as they went (`mods.diminish`): a shot of theirs still flying
    /// strikes as the one the reference keeps, as it was.
    pub plain_hitters_gone: IndexSet<u32>,
    /// The special weapons fired from off the map, in the order placed (`specialWeapons`), and where the map has them
    /// fire from (`specialWeaponSource`), where it marks a place.
    pub special_weapons: Vec<crate::special_weapon::SpecialWeapon>,
    pub special_weapon_source: Option<[f64; 3]>,
    /// Its tactical superweapons, where it is a battle that has them (`tacticalSuperweapons`).
    pub tactical_superweapons: Option<crate::tactical_superweapon::TacticalSuperweapons>,
    /// The beacons players place, by player number (`beacons`).
    pub beacons: Beacons<i32>,
    /// In a campaign's battle, the ships that lead their side (`flagship`), the types of the companies riding aboard
    /// each that has any (`flagshipRiders`), and the way and place its sides retreat by (`retreatDir`,
    /// `retreatMarker`).
    pub flagships: IndexSet<u32>,
    pub flagship_riders: IndexMap<u32, Vec<usize>>,
    pub retreat_direction: Option<[f64; 3]>,
    pub retreat_marker: Option<[f64; 3]>,
    /// A campaign's retreat under way, from its countdown until its flight ends (`retreatState`): its player and what
    /// goes with them, units and squadrons by number.
    pub retreat_state: Option<tactical::RetreatState<i32, u32>>,
    /// What left the battle by retreating (`retreated`), by number, with a squadron's type and its count of members:
    /// kept once the dead are dropped, as the reference's book keeps the entity.
    pub retreated: IndexMap<u32, Option<(usize, usize)>>,
}

impl World {
    /// A world of a space and a seed, its neutral side of the database's neutral faction.
    pub fn new(database: &Database, min: [f64; 2], max: [f64; 2], seed: u32) -> Result<Self, Refused> {
        let mut neutral_team = Team::new(-1, "Neutral");
        let neutral = new_player(database, -1, &mut neutral_team, &PlayerSetup::default())?;
        Ok(Self {
            time: 0.0,
            units: Vec::new(),
            squads: Vec::new(),
            teams: Vec::new(),
            players: Vec::new(),
            neutral,
            neutral_team,
            min,
            max,
            random: Random::seeded(seed),
            next_id: 1,
            rules: RuleMode::default(),
            skirmish: false,
            campaign: false,
            fog: true,
            hold_hyperspace: false,
            autofire: None,
            craft_scale: 1.0,
            held_back: IndexMap::new(),
            names: None,
            income_mod_units: Vec::new(),
            bounty: BountyBook::new(),
            projectile_mods: ProjectileMods::new(),
            diminishing: DiminishingFirepower::new(&database.constants()),
            base_alerts: Vec::new(),
            respawns: Vec::new(),
            map_gone: IndexSet::new(),
            bonus_holders: Vec::new(),
            powers: BattlePowers::new(),
            reveals: Vec::new(),
            carried: Vec::new(),
            interdictors: Vec::new(),
            unit_grid: None,
            scan_ahead: ScanAhead::default(),
            priority_sets: PrioritySets::default(),
            fog_lifted: 0,
            sight_timer: 0.0,
            calm_teams: Vec::new(),
            dog_cells: crate::dogfight::DogCells::default(),
            next_order: 0,
            wings: Vec::new(),
            wing_seq: 0,
            forces: Vec::new(),
            force_seq: 0,
            paths: paths::Pathfinder::read(&database.constants()),
            solid: Vec::new(),
            fields: Vec::new(),
            obstacles: Vec::new(),
            probe_grid: ProbeGrid::new(),
            deciding: Vec::new(),
            projectiles: Vec::new(),
            shots: ShotStore::new(),
            next_shot: 1,
            hit: HitTargets::default(),
            timers: Vec::new(),
            launches: 0,
            winner: None,
            events: Vec::new(),
            queue_holders: IndexSet::new(),
            upgrade_objects: Vec::new(),
            repairs: IndexSet::new(),
            auto_timer: 0.5,
            bonus_timer: 0.5,
            overrun_frame: 0,
            overrun_sides: Vec::new(),
            gc_timer: 0.0,
            plain_hitters_gone: IndexSet::new(),
            special_weapons: Vec::new(),
            special_weapon_source: None,
            tactical_superweapons: None,
            beacons: Beacons::new(database),
            flagships: IndexSet::new(),
            flagship_riders: IndexMap::new(),
            retreat_direction: None,
            retreat_marker: None,
            retreat_state: None,
            retreated: IndexMap::new(),
        })
    }

    /// Adds a team of a faction, numbered by its place (`addTeam`).
    pub fn add_team(&mut self, faction_name: &str) -> i32 {
        let id = i32::try_from(self.teams.len()).unwrap_or(i32::MAX);
        self.teams.push(Team::new(id, faction_name));
        id
    }

    /// Adds a player to a team, of its faction (`new Player` and `addPlayer`).
    pub fn add_player(&mut self, database: &Database, id: i32, team: i32, setup: &PlayerSetup) -> Result<(), Refused> {
        if self.players.iter().any(|player| player.id == id) {
            return Err(Refused::DuplicatePlayer(id));
        }
        let found = usize::try_from(team).ok().and_then(|place| self.teams.get_mut(place));
        let team = found.ok_or(Refused::UnknownTeam(team))?;
        let player = new_player(database, id, team, setup)?;
        self.players.push(player);
        Ok(())
    }

    /// A player by their number, -1 or below being the neutral side (`byId` in setting up).
    #[must_use]
    pub fn player(&self, id: i32) -> Option<&Player> {
        if id < 0 { Some(&self.neutral) } else { self.players.iter().find(|player| player.id == id) }
    }

    pub fn player_mut(&mut self, id: i32) -> Option<&mut Player> {
        if id < 0 { Some(&mut self.neutral) } else { self.players.iter_mut().find(|player| player.id == id) }
    }

    /// A team by its number, -1 being the neutral side's.
    #[must_use]
    pub fn team(&self, id: i32) -> Option<&Team> {
        if id < 0 { Some(&self.neutral_team) } else { usize::try_from(id).ok().and_then(|id| self.teams.get(id)) }
    }

    pub fn team_mut(&mut self, id: i32) -> Option<&mut Team> {
        match usize::try_from(id) {
            Ok(id) => self.teams.get_mut(id),
            Err(_) => Some(&mut self.neutral_team),
        }
    }

    /// A unit by its number.
    #[must_use]
    pub fn unit(&self, id: u32) -> Option<&Unit> {
        self.units.iter().find(|unit| unit.id == id)
    }

    /// A unit's place among the world's units, by its number.
    #[must_use]
    pub fn place_of(&self, id: u32) -> Option<usize> {
        self.units.iter().position(|unit| unit.id == id)
    }

    /// A player's tech level (`techLevel`): what their campaign gives, else their team's live station's base level,
    /// else 1; and 1 more for each upgrade their team holds that raises it.
    #[must_use]
    pub fn tech_level(&self, database: &Database, player: &Player) -> f64 {
        let team = self.team(player.team);
        let station = team.and_then(|team| team.station).and_then(|id| self.unit(id)).filter(|unit| !unit.dead);
        let base = station.and_then(|station| database.types.at(station.kind));
        let mut level =
            player.campaign_tech.unwrap_or_else(|| base.map_or(1.0, |base| base.num("Base_Level").unwrap_or(1.0)));
        for name in team.map(|team| &team.upgrades).into_iter().flatten() {
            if database
                .object_type(name)
                .is_some_and(|upgrade| upgrade.bool("Tactical_Build_Increments_Tech_Level") == Some(true))
            {
                level += 1.0;
            }
        }
        level
    }

    /// Makes a unit or a squadron of a type for a player where they stand and face (`spawn`), its number returned.
    /// A company makes each of its space units in turn, the last of them carrying the bonuses of the company's types
    /// that it did not make, and stands for that last one; a type that leads a squadron's team makes the squadron.
    /// A squadron, or a lone fighter, is made as one, holding the bonus sources its type offers. A unit holds them
    /// and takes what every live holder gives; a station made for a team whose main station is gone or dead takes
    /// its place. Nothing for a player the world lacks.
    pub fn spawn(&mut self, database: &Database, kind: &Object<'_>, player: i32, place: [f64; 3]) -> Option<u32> {
        self.spawn_as(database, kind, player, place, false)
    }

    /// Makes a unit or a squadron as [`World::spawn`] does, jumping in from hyperspace to where it is made where it
    /// moves (`spawn`'s `hyperspace`): what cannot move is set down at once ([`World::start_hyperspace`]).
    pub fn spawn_from_hyperspace(
        &mut self,
        database: &Database,
        kind: &Object<'_>,
        player: i32,
        place: [f64; 3],
    ) -> Option<u32> {
        self.spawn_as(database, kind, player, place, true)
    }

    fn spawn_as(
        &mut self,
        database: &Database,
        kind: &Object<'_>,
        player: i32,
        place: [f64; 3],
        hyperspace: bool,
    ) -> Option<u32> {
        if is_company_type(kind) {
            let made = company_space_units(database, kind);
            let mut last = None;
            for unit_kind in &made {
                last = self.spawn_as(database, unit_kind, player, place, hyperspace);
            }
            if let Some(host) = last {
                self.carry_bonuses(database, kind, player, host, &made, &|_| true);
            }
            return last;
        }
        let kind = created_team(database, kind).unwrap_or(*kind);
        let behaviors = kind.behaviors();
        if is_squadron_type(&kind) || behaviors.iter().any(|behavior| behavior == "FIGHTER_LOCOMOTOR") {
            self.player(player)?;
            let squad = self.make_squad(database, &kind, player, place);
            let id = squad.id;
            self.squads.push(squad);
            if is_squadron_type(&kind) && !bonus_sources(&kind, SPACE).is_empty() {
                self.bonus_source(database, &kind, player, Some(id), false, false);
            }
            if hyperspace {
                self.start_hyperspace(database, id);
            }
            self.recount_pop(database);
            return Some(id);
        }
        let at = self.make_unit(database, &kind, player, place)?;
        let (id, is_station) = (self.units[at].id, self.units[at].is_station);
        if !bonus_sources(&kind, SPACE).is_empty() {
            self.bonus_source(database, &kind, player, Some(id), false, false);
        }
        self.take_bonuses(database, id);
        if is_station && player >= 0 {
            let team = self.player(player).map(|owner| owner.team);
            let current = team.and_then(|team| self.team(team)).and_then(|team| team.station);
            let gone = current.is_none_or(|station| self.unit(station).is_none_or(|station| station.dead));
            if gone && let Some(team) = team.and_then(|team| self.team_mut(team)) {
                team.station = Some(id);
            }
        }
        self.add_tactical_superweapon(database, id);
        if hyperspace && self.units[at].is_mobile && self.superweapon_at(id).is_none() {
            self.start_hyperspace(database, id);
        }
        self.recount_pop(database);
        Some(id)
    }

    /// Makes a unit of a type for a player (the `Unit` constructor) and adds it to the world's, its place returned;
    /// none for a player the world lacks.
    pub(crate) fn make_unit(
        &mut self,
        database: &Database,
        kind: &Object<'_>,
        player: i32,
        place: [f64; 3],
    ) -> Option<usize> {
        let tech_level = self.tech_level(database, self.player(player)?);
        let id = self.next_id;
        self.next_id += 1;
        let Self { players, neutral, held_back, random, names, rules, campaign, autofire, craft_scale, .. } = self;
        let owner = if player < 0 { &*neutral } else { players.iter().find(|owner| owner.id == player)? };
        let making = Making {
            id,
            player: owner,
            tech_level,
            rules: *rules,
            campaign: *campaign,
            held_back: held_back.get(&owner.faction_name).map_or(&[][..], Vec::as_slice),
            autofire: *autofire,
            craft_scale: *craft_scale,
            random,
            names: names.as_mut(),
        };
        let unit = Unit::new(database, kind, making, place);
        if unit.modifies_income {
            self.income_mod_units.push(id);
        }
        self.units.push(unit);
        Some(self.units.len() - 1)
    }

    /// Counts each player's population and its limit again (`recountPop`). The limit is the setup's fixed one where
    /// above 0, else their faction's where above 0, else the room their units give (a station's going to every player
    /// of its team). A fighter counts in its squadron, which counts last, where no unit launched it; outside a
    /// campaign, the reinforcements waiting count before.
    pub fn recount_pop(&mut self, database: &Database) {
        for player in &mut self.players {
            player.pop = 0.0;
            let faction = database.factions.at(player.faction);
            player.pop_cap = faction.map_or(0.0, |faction| faction.num("Space_Tactical_Unit_Cap").unwrap_or(0.0));
            player.pop_extra = 0.0;
        }
        for place in 0..self.units.len() {
            let unit = &self.units[place];
            if unit.dead || unit.player < 0 {
                continue;
            }
            let (owner, pop, is_station) = (unit.player, unit.pop, unit.is_station);
            let capacity = database
                .types
                .at(unit.kind)
                .map_or(0.0, |kind| kind.num("Additional_Population_Capacity").unwrap_or(0.0));
            let Some(team) = self.player(owner).map(|player| player.team) else { continue };
            if unit.wing.is_none()
                && let Some(player) = self.player_mut(owner)
            {
                player.pop += pop;
            }
            if capacity != 0.0 {
                for player in &mut self.players {
                    if (is_station && player.team == team) || player.id == owner {
                        player.pop_extra += capacity;
                    }
                }
            }
        }
        for player in &mut self.players {
            // NaN is not above 0, as in the reference.
            if player.pop_cap.is_nan() || player.pop_cap <= 0.0 {
                player.pop_cap = player.pop_extra;
            }
            if player.pop_cap_fixed > 0.0 {
                player.pop_cap = player.pop_cap_fixed;
            }
            if !self.campaign {
                for &reinforcement in &player.reinforcements {
                    player.pop += database.types.at(reinforcement).map_or(0.0, |kind| space_pop(&kind));
                }
            }
        }
        for place in 0..self.squads.len() {
            let squad = &self.squads[place];
            if squad.dead || squad.carrier.is_some() {
                continue;
            }
            let (owner, pop) = (squad.player, squad.pop);
            if let Some(player) = self.player_mut(owner) {
                player.pop += pop;
            }
        }
    }
}

/// A player of a team's faction, joined to the team (`Player`'s constructor).
fn new_player(database: &Database, id: i32, team: &mut Team, setup: &PlayerSetup) -> Result<Player, Refused> {
    let faction =
        database.faction(&team.faction_name).ok_or_else(|| Refused::UnknownFaction(team.faction_name.clone()))?;
    team.players.push(id);
    Ok(Player::new(id, team.id, faction.place(), faction.name(), setup))
}
