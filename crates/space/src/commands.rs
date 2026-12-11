//! A player's commands in a space battle (`commands.js`'s `execute`): each acts only on what the player owns that
//! lives, named by number, its points held within the battle's space and its numbers taken as 0 where not finite, as
//! the reference takes what a client sends. Reading a command off the wire is the room's.

use tactical::beacon_type;
use xml::Database;

use crate::ability_refusals::Refusal;
use crate::build::Unbuildable;
use crate::events::Event;
use crate::formation::{MoveOptions, Mover};
use crate::orders::{Order, OrderKind};
use crate::reinforce::Barred;
use crate::status::definitions;
use crate::unit_parts::AbilityTarget;
use crate::world::World;

/// A player's command (`cmd`): units, squadrons and targets by number, 0 naming nothing as the reference's falsy
/// number does; numbers as sent.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Moves units and squadrons to a point (`move`): attacking on the way, added after moves under way, or fast,
    /// each at its top speed and, but for an attack, through fields.
    Move {
        units: Vec<u32>,
        x: f64,
        y: f64,
        attack: bool,
        waypoint: bool,
        fast: bool,
    },
    /// Turns ships to face a way and wait (`face`).
    Face {
        units: Vec<u32>,
        heading: f64,
    },
    /// Moves each to a point of its own (`formmove`), ships to face a way there.
    Placed {
        placed: Vec<(u32, f64, f64)>,
        heading: f64,
        attack: bool,
    },
    /// Sends them at an enemy unit or squadron (`attack`), at a hardpoint of it by its place where given.
    Attack {
        units: Vec<u32>,
        target: u32,
        hardpoint: Option<f64>,
    },
    /// Sets them to guard an ally, else a point (`guard`).
    Guard {
        units: Vec<u32>,
        target: u32,
        x: f64,
        y: f64,
    },
    Stop {
        units: Vec<u32>,
    },
    /// Pays to repair a hardpoint of an ally's station, by its place (`repair`).
    Repair {
        target: u32,
        hardpoint: f64,
    },
    /// Uses an ability of a kind, or stops it (`ability`): at a unit or squadron, else at a point where given one.
    Ability {
        units: Vec<u32>,
        kind: String,
        on: bool,
        target: u32,
        point: Option<[f64; 2]>,
    },
    /// Sets an ability of a kind to fire by itself, or not (`auto`).
    Auto {
        units: Vec<u32>,
        kind: String,
        on: bool,
    },
    Beacon {
        x: f64,
        y: f64,
        z: f64,
    },
    /// Sets every ability of all their units that may fire by itself to, or not (`autofire`).
    Autofire {
        on: bool,
    },
    /// Builds a type, by name, at a builder, so many times (`build`).
    Build {
        builder: u32,
        kind: String,
        count: f64,
    },
    /// Takes a type, by name, out of a builder's queue: at a place in it, else its last of that type (`cancel`).
    Cancel {
        builder: u32,
        queue: String,
        index: f64,
        kind: String,
    },
    /// Calls in a reinforcement of a type, by name, at a point, facing a way (`reinforce`).
    Reinforce {
        kind: String,
        x: f64,
        y: f64,
        heading: f64,
    },
    /// Fires their special weapon, else sets their station's hardpoint fired by hand, at a unit or squadron
    /// (`special`).
    Special {
        target: u32,
    },
    /// Asks to retreat (`retreat`): a campaign's battle's, which holds the retreat; the world does nothing.
    Retreat,
    /// They leave the battle (`left`).
    Left,
}

/// What a command answers (`execute`'s answer): nothing, that an ability was used (`ok`), or why not (`why`).
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    Nothing,
    Used,
    Refused(Why),
}

/// Why a command did not do what it asked, kept as what refused it for the client to word.
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    Ability(Refusal),
    Build(Unbuildable),
    Reinforce(Barred),
    /// What stops a special weapon firing, as the reference words it.
    Special(&'static str),
    NothingToRepair,
    NotAValidTarget,
}

/// A number as sent, 0 where not finite (`num`).
fn num(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

/// A place in a list by a number, as an array reads one: a whole number from 0.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a whole number from 0, held below 2^53")]
pub(crate) fn index_of(value: f64) -> Option<usize> {
    (value >= 0.0 && value.fract() == 0.0 && value < 9_007_199_254_740_992.0).then_some(value as usize)
}

impl World {
    /// Carries out a player's command (`execute`), as [`Command`]'s kinds say. Each acts only on those of the units and
    /// squadrons named that are the player's own and live; ordering any to move, turn, attack or guard first stops
    /// the hunt of those hunting. A move, an attack and a guard order those that move or are armed, and squadrons.
    pub fn execute(&mut self, database: &Database, player: i32, command: &Command) -> Answer {
        let x = |world: &Self, x: f64| js::max(world.min[0], js::min(world.max[0], num(x)));
        let y = |world: &Self, y: f64| js::max(world.min[1], js::min(world.max[1], num(y)));
        match command {
            Command::Move { units, x: to_x, y: to_y, attack, waypoint, fast } => {
                let mine = self.armed(player, units);
                self.end_hunt(database, &mine);
                if !mine.is_empty() {
                    let through = if *fast && !*attack { 28 } else { 0 };
                    let options =
                        MoveOptions { attack_move: *attack, waypoint: *waypoint, safe: false, through, rush: *fast };
                    let at = [x(self, *to_x), y(self, *to_y)];
                    self.order_move(database, &self.ids(&mine), at, options);
                }
            }
            Command::Face { units, heading } => self.face(database, player, units, num(*heading)),
            Command::Placed { placed, heading, attack } => {
                let placed: Vec<(Mover, [f64; 2])> = placed
                    .iter()
                    .filter_map(|&(id, to_x, to_y)| Some((self.find(id)?, [x(self, to_x), y(self, to_y)])))
                    .filter(|&(mover, _)| self.owner(mover) == player && self.moves(mover))
                    .collect();
                let movers: Vec<Mover> = placed.iter().map(|&(mover, _)| mover).collect();
                self.end_hunt(database, &movers);
                if !placed.is_empty() {
                    let placed: Vec<(u32, [f64; 2])> = placed.iter().map(|&(mover, at)| (self.id(mover), at)).collect();
                    self.order_placed(database, &placed, Some(num(*heading)), *attack);
                }
            }
            Command::Attack { units, target, hardpoint } => self.attack(database, player, units, *target, *hardpoint),
            Command::Guard { units, target, x: at_x, y: at_y } => {
                let mine = self.armed(player, units);
                let guarded = self.find(*target);
                let ally = guarded
                    .is_some_and(|guarded| self.team_of_player(self.owner(guarded)) == self.team_of_player(player));
                if mine.is_empty() || (*target != 0 && !ally) {
                    return Answer::Nothing;
                }
                self.end_hunt(database, &mine);
                let at = guarded.map_or_else(|| [x(self, *at_x), y(self, *at_y)], |guarded| self.position(guarded));
                self.order_guard(database, &self.ids(&mine), guarded.map(|guarded| self.id(guarded)), at, 0);
            }
            Command::Stop { units } => {
                let own = self.own(player, units);
                let layered = |world: &Self, mover: Mover| match mover {
                    Mover::Unit(place) => database
                        .types
                        .at(world.units[place].kind)
                        .is_some_and(|kind| !js::trim(kind.str("Space_Layer")).is_empty()),
                    Mover::Squad(_) => false,
                };
                let hunting: Vec<Mover> = own.iter().copied().filter(|&mover| layered(self, mover)).collect();
                self.end_hunt(database, &hunting);
                self.order_stop(&self.ids(&own));
            }
            Command::Repair { target, hardpoint } => {
                let Some(station) = self.find(*target) else { return Answer::Nothing };
                if self.team_of_player(self.owner(station)) != self.team_of_player(player) {
                    return Answer::Nothing;
                }
                let at = index_of(num(*hardpoint));
                let repaired = match (station, at) {
                    (Mover::Unit(place), Some(at)) => self.repair_hardpoint(player, self.units[place].id, at),
                    _ => false,
                };
                if !repaired {
                    return Answer::Refused(Why::NothingToRepair);
                }
            }
            Command::Ability { units, kind, on, target, point } => {
                let at = point.map(|[at_x, at_y]| AbilityTarget::Point { x: x(self, at_x), y: y(self, at_y) });
                return self.use_by_command(database, player, units, kind, *on, *target, at);
            }
            Command::Auto { units, kind, on } => {
                for mover in self.own(player, units) {
                    for place in self.members(mover) {
                        self.set_auto(database, place, Some(kind), *on);
                    }
                }
            }
            Command::Beacon { x: at_x, y: at_y, z } => {
                let faction = self.player(player).and_then(|owner| database.factions.at(owner.faction));
                let Some(kind) = faction.and_then(|faction| beacon_type(database, &faction)) else {
                    return Answer::Nothing;
                };
                let at = [x(self, *at_x), y(self, *at_y), num(*z)];
                if let Some(&beacon) = self.beacons.place(player, &kind, at, self.time) {
                    let tactical::Beacon { owner, kind, at, until } = beacon;
                    self.events.push(Event::Beacon { player: owner, kind, at, until });
                }
            }
            Command::Autofire { on } => {
                if let Some(owner) = self.player_mut(player) {
                    owner.autofire = Some(*on);
                }
                for place in 0..self.units.len() {
                    if self.units[place].player == player {
                        self.set_auto(database, place, None, *on);
                    }
                }
            }
            Command::Build { builder, kind, count } => {
                return self.build_by_command(database, player, *builder, kind, *count);
            }
            Command::Cancel { builder, queue, index, kind } => {
                self.cancel_by_command(database, player, *builder, queue, *index, kind);
            }
            Command::Reinforce { kind, x: at_x, y: at_y, heading } => {
                let named = |&waiting: &usize| database.types.at(waiting).is_some_and(|it| it.name() == kind);
                let waiting = self.player(player).and_then(|owner| owner.reinforcements.iter().copied().find(named));
                let Some(waiting) = waiting else { return Answer::Nothing };
                let at = [x(self, *at_x), y(self, *at_y)];
                if let Err(barred) = self.deploy_reinforcement(database, player, waiting, at, Some(num(*heading))) {
                    return Answer::Refused(Why::Reinforce(barred));
                }
            }
            Command::Special { target } => return self.special_by_command(database, player, *target),
            Command::Retreat => {}
            Command::Left => {
                if let Some(owner) = self.player_mut(player) {
                    owner.left = true;
                }
            }
        }
        Answer::Nothing
    }

    /// What a command names (`finder`): a live unit, fighter or squadron, by number; 0 names nothing.
    fn find(&self, id: u32) -> Option<Mover> {
        let mover = if id == 0 { None } else { self.mover(id) }?;
        let dead = match mover {
            Mover::Unit(place) => self.units[place].dead,
            Mover::Squad(place) => self.squads[place].dead,
        };
        (!dead).then_some(mover)
    }

    /// The number of a live unit, fighter or squadron, where it names one.
    pub(crate) fn find_live(&self, id: u32) -> Option<u32> {
        self.find(id).map(|_| id)
    }

    /// Those of the units and squadrons named that are the player's own and live (`own`), in the order named.
    fn own(&self, player: i32, ids: &[u32]) -> Vec<Mover> {
        ids.iter().filter_map(|&id| self.find(id)).filter(|&mover| self.owner(mover) == player).collect()
    }

    /// Those of a player's own that a move, attack or guard orders: squadrons, and units that move or are armed.
    fn armed(&self, player: i32, ids: &[u32]) -> Vec<Mover> {
        let armed = |mover: Mover| match mover {
            Mover::Unit(place) => self.units[place].is_mobile || self.units[place].has_weapons,
            Mover::Squad(_) => true,
        };
        self.own(player, ids).into_iter().filter(|&mover| armed(mover)).collect()
    }

    /// Whether a unit or squadron moves: a squadron, or a unit that does.
    fn moves(&self, mover: Mover) -> bool {
        match mover {
            Mover::Unit(place) => self.units[place].is_mobile,
            Mover::Squad(_) => true,
        }
    }

    pub(crate) fn owner(&self, mover: Mover) -> i32 {
        match mover {
            Mover::Unit(place) => self.units[place].player,
            Mover::Squad(place) => self.squads[place].player,
        }
    }

    fn id(&self, mover: Mover) -> u32 {
        match mover {
            Mover::Unit(place) => self.units[place].id,
            Mover::Squad(place) => self.squads[place].id,
        }
    }

    fn ids(&self, movers: &[Mover]) -> Vec<u32> {
        movers.iter().map(|&mover| self.id(mover)).collect()
    }

    fn position(&self, mover: Mover) -> [f64; 2] {
        match mover {
            Mover::Unit(place) => [self.units[place].x, self.units[place].y],
            Mover::Squad(place) => [self.squads[place].x, self.squads[place].y],
        }
    }

    /// The team of a player by number, where the world has them.
    pub(crate) fn team_of_player(&self, player: i32) -> Option<i32> {
        self.player(player).map(|owner| owner.team)
    }

    /// The units whose abilities a unit's or squadron's are, by place: the unit, or the squadron's fighters.
    fn members(&self, mover: Mover) -> Vec<usize> {
        match mover {
            Mover::Unit(place) => vec![place],
            Mover::Squad(place) => self.squads[place].fighters.iter().filter_map(|&id| self.place_of(id)).collect(),
        }
    }

    /// The unit that leads a unit's or squadron's abilities, by place: the unit, or the squadron's first fighter.
    fn lead(&self, mover: Mover) -> Option<usize> {
        match mover {
            Mover::Unit(place) => Some(place),
            Mover::Squad(place) => self.squads[place].fighters.first().and_then(|&id| self.place_of(id)),
        }
    }

    /// Stops the hunt of those of the units and squadrons hunting (`endHunt`), in turn.
    fn end_hunt(&mut self, database: &Database, movers: &[Mover]) {
        for &mover in movers {
            if self.lead(mover).is_some_and(|lead| self.is_active(database, lead, "HUNT")) {
                let _ = self.use_ability(database, self.id(mover), "HUNT", false, None);
            }
        }
    }

    /// Sets a unit's abilities that may fire by themselves to, or not: its first of a kind, where one is named, else
    /// every one.
    fn set_auto(&mut self, database: &Database, place: usize, kind: Option<&str>, on: bool) {
        let definitions = definitions(database, &self.units[place]);
        let count = self.units[place].abilities.len();
        let chosen: Vec<usize> = match kind {
            Some(kind) => definitions.iter().take(count).position(|it| it.kind == kind).into_iter().collect(),
            None => (0..count.min(definitions.len())).collect(),
        };
        for index in chosen {
            if definitions[index].autofire {
                self.units[place].abilities[index].auto = on;
            }
        }
    }

    /// Ships turned to face a way (`face`): their queues dropped, each waits facing it, the hunt of those hunting over.
    fn face(&mut self, database: &Database, player: i32, units: &[u32], heading: f64) {
        let ships: Vec<Mover> = self
            .own(player, units)
            .into_iter()
            .filter(|&mover| matches!(mover, Mover::Unit(place) if self.units[place].is_mobile && self.units[place].size_class != "STRUCTURE"))
            .collect();
        self.end_hunt(database, &ships);
        let face = libm::atan2(libm::sin(heading), libm::cos(heading));
        for ship in ships {
            if let Mover::Unit(place) = ship {
                self.units[place].queue.clear();
                self.set_order(place, Order { face: Some(face), ..Order::of(OrderKind::Idle) }, false);
            }
        }
    }

    /// Units and squadrons sent at a unit or squadron (`attack`): one of an enemy's, or of the map's that would come
    /// back, and no build pad; at the hardpoint of it at the place given, where it has one.
    fn attack(&mut self, database: &Database, player: i32, units: &[u32], target: u32, hardpoint: Option<f64>) {
        let mine = self.armed(player, units);
        let Some(aimed) = self.find(target) else { return };
        let (pad, razable, hardpoints) = match aimed {
            Mover::Unit(place) => {
                let unit = &self.units[place];
                (unit.is_pad, self.razable(database, place), unit.hardpoints.len())
            }
            Mover::Squad(_) => (false, false, 0),
        };
        let owner = self.owner(aimed);
        let ally = self.team_of_player(owner) == self.team_of_player(player);
        if mine.is_empty() || (owner < 0 && !razable) || ally || pad {
            return;
        }
        let hardpoint = hardpoint.and_then(index_of).filter(|&at| at < hardpoints);
        self.end_hunt(database, &mine);
        self.order_attack(database, &self.ids(&mine), self.id(aimed), hardpoint, 0);
    }

    /// An ability used, or stopped, by command (`ability`): by those of the player's own named that have one of the
    /// kind, at the unit or squadron named (none such is no valid target), else at the point. One used at a unit
    /// beyond reach closes on it first ([`World::use_ability_closing`]). Used where any did, else the first refusal.
    #[expect(clippy::too_many_arguments, reason = "the command's own parts")]
    fn use_by_command(
        &mut self,
        database: &Database,
        player: i32,
        units: &[u32],
        kind: &str,
        on: bool,
        target: u32,
        point: Option<AbilityTarget>,
    ) -> Answer {
        let has = |world: &Self, mover: Mover| {
            world.lead(mover).is_some_and(|lead| {
                let unit = &world.units[lead];
                definitions(database, unit).iter().take(unit.abilities.len()).any(|it| it.kind == kind)
            })
        };
        let users: Vec<Mover> = self.own(player, units).into_iter().filter(|&mover| has(self, mover)).collect();
        if users.is_empty() {
            return Answer::Nothing;
        }
        let target = if target == 0 {
            point
        } else {
            let Some(aimed) = self.find(target) else { return Answer::Refused(Why::NotAValidTarget) };
            Some(AbilityTarget::Unit(self.id(aimed)))
        };
        let (mut why, mut used) = (None, false);
        for user in users {
            let id = self.id(user);
            let answer = if on && target.is_some() {
                self.use_ability_closing(database, id, kind, target)
            } else {
                self.use_ability(database, id, kind, on, target)
            };
            match answer {
                Ok(()) => used = true,
                Err(refusal) => why = why.or(Some(refusal)),
            }
        }
        if used { Answer::Used } else { Answer::Refused(Why::Ability(why.unwrap_or(Refusal::NotReady))) }
    }

    /// A type, by name, built at a builder by command (`build`): one the player may build at, so many times (1 to 5,
    /// as a whole number from 32 bits), until one is refused; why where it was asked once.
    fn build_by_command(&mut self, database: &Database, player: i32, builder: u32, kind: &str, count: f64) -> Answer {
        let Some(Mover::Unit(place)) = self.find(builder) else { return Answer::Nothing };
        let Some(kind) = database.object_type(kind).map(|kind| kind.place()) else { return Answer::Nothing };
        if self.build_options(database, place, player).is_empty() {
            return Answer::Nothing;
        }
        let count = js::max(1.0, js::min(5.0, f64::from(js::to_int32(num(count)))));
        let mut why = None;
        let mut built = 0.0;
        while built < count && why.is_none() {
            why = self.start_build(database, place, kind, Some(player));
            built += 1.0;
        }
        match why {
            Some(why) if count == 1.0 => Answer::Refused(Why::Build(why)),
            _ => Answer::Nothing,
        }
    }

    /// A type, by name, taken out of a builder's queue of the player's by command (`cancel`): at the place given where
    /// that is of the type, else the last of the type.
    fn cancel_by_command(
        &mut self,
        database: &Database,
        player: i32,
        builder: u32,
        name: &str,
        index: f64,
        kind: &str,
    ) {
        let Some(Mover::Unit(place)) = self.find(builder) else { return };
        let holder = self.queue_holder(place);
        let Some(queue) = self.units[holder].building.queues.get(name) else { return };
        if !name.starts_with(&format!("{player}:")) {
            return;
        }
        let named = |at: &usize| database.types.at(queue[*at].kind).is_some_and(|it| it.name() == kind);
        let given = index_of(num(index)).filter(|&at| at < queue.len()).filter(named);
        if let Some(at) = given.or_else(|| (0..queue.len()).rev().find(named)) {
            self.cancel_build(database, place, name, at);
        }
    }
}
