//! A campaign's space battle answering its retreat (`spacecampaign.js`'s `spaceRetreat`): what goes with a side, what
//! stops it, and what the world does as the retreat begins, is cancelled, flies out and ends; with the world's own
//! part (`sim.js`'s `pursuit`, and the retreat's hold on damage, turns and scans in `damage`, `turn` and `scan`). The
//! camera, the countdown's line and the sounds are told ([`CampaignTold`]) for the client.

use tactical::{Line, RetreatBattle, RetreatDisabled, RetreatState, TacticalVictory, has_retreat_prevention};
use xml::{Database, Object};

use crate::numbers::truthy;
use crate::orders::{Order, OrderKind};
use crate::tactical_superweapon::is_tactical_superweapon;
use crate::world::World;

/// What a campaign's space battle tells the client, in order (the reference's calls on its page: `audio.play`,
/// `retreatCameraStart`, `retreatCameraFrame`, `retreatCameraEnd`, `retreatLine`, and its story's `generic`).
#[derive(Debug, Clone, PartialEq)]
pub enum CampaignTold {
    /// A sound for a player alone, or for all where none is named, at a place where one is given.
    Sound {
        sound: String,
        player: Option<i32>,
        at: Option<[f64; 2]>,
    },
    /// The retreat's camera readied: the station blowing up, whether ships fly out, and the retreat's way and place.
    CameraStart {
        station: Option<u32>,
        flyers: bool,
        direction: Option<[f64; 3]>,
        marker: Option<[f64; 3]>,
    },
    CameraFrame(f64),
    CameraEnd,
    /// The countdown's line, or none to hide it.
    Line(Option<Line>),
    /// An event a story hears (`retreat_clicked`, `retreat_complete`).
    Generic(String),
}

/// The space battle as its retreat sees it (the reference's adapter): the world, the two sides' teams, the campaign's
/// rules for it, and where victory and what is told go.
pub(crate) struct Answering<'a> {
    pub(crate) world: &'a mut World,
    pub(crate) database: &'a Database,
    pub(crate) sides: [i32; 2],
    pub(crate) skirmish_rules: bool,
    pub(crate) disabled: &'a RetreatDisabled,
    pub(crate) victory: &'a mut TacticalVictory<i32>,
    pub(crate) told: &'a mut Vec<CampaignTold>,
}

impl World {
    /// The factor on a unit's top speed as it pursues a retreat (`pursuit`): its faction's, where a side retreats
    /// that is not its player's and it does not go with them; else 1.
    pub(crate) fn pursuit(&self, database: &Database, place: usize) -> f64 {
        let Some(state) = &self.retreat_state else { return 1.0 };
        let unit = &self.units[place];
        let squad = unit.wing.map(|wing| wing.squad);
        let going = state.list.contains(&unit.id) || squad.is_some_and(|squad| state.list.contains(&squad));
        if unit.player == state.player || unit.player < 0 || going {
            return 1.0;
        }
        state.pursuit(database, self.player(unit.player).map_or("", |player| &player.faction_name))
    }

    /// A unit's or squadron's player, by number.
    pub(crate) fn entity_player(&self, id: u32) -> Option<i32> {
        self.unit(id).map(|unit| unit.player).or_else(|| self.squad(id).map(|squad| squad.player))
    }

    /// Where an entity's sound plays: at a squadron's first fighter, else at it.
    pub(crate) fn sound_place(&self, id: u32) -> Option<[f64; 2]> {
        let first = self.squad(id).and_then(|squad| squad.fighters.first().copied()).unwrap_or(id);
        let unit = self.unit(first).map(|unit| [unit.x, unit.y]);
        unit.or_else(|| self.squad(id).map(|squad| [squad.x, squad.y]))
    }

    /// The sound a ship makes jumping out: its own, else its faction's.
    pub(crate) fn jump_sound(&self, database: &Database, id: u32) -> String {
        let kind = self.unit(id).map(|unit| unit.kind).or_else(|| self.squad(id).map(|squad| squad.kind));
        let own = kind.and_then(|kind| database.types.at(kind));
        let own = own.map(|kind| js::trim(kind.str("SFXEvent_Retreat_Engines_Jump")).to_owned()).unwrap_or_default();
        if !own.is_empty() {
            return own;
        }
        let faction = self.entity_player(id).and_then(|player| self.player(player));
        let faction = faction.and_then(|player| database.faction(&player.faction_name));
        faction.map(|faction| js::trim(faction.str("SFXEvent_Exit_Into_Hyperspace")).to_owned()).unwrap_or_default()
    }

    /// The units an entity is: a squadron's fighters, else itself (`e.fighters || [e]`).
    pub(crate) fn flown_by(&self, id: u32) -> Vec<u32> {
        self.squad(id).map_or_else(|| vec![id], |squad| squad.fighters.clone())
    }
}

/// Whether a type is marked to jump to hyperspace.
fn hyperspace(kind: Option<Object<'_>>) -> bool {
    kind.and_then(|kind| kind.bool("Hyperspace")) == Some(true)
}

impl Answering<'_> {
    /// What of a player's goes as they retreat (`going`): units and squadrons alive, not structures, pads, stations,
    /// under construction or jumping, that jump to hyperspace (a squadron with its fighters, a fighter with its
    /// squadron), and not a ship whose engines have all fallen.
    fn going(&self, player: i32) -> Vec<u32> {
        let (world, database) = (&*self.world, self.database);
        let kind = |place: usize| database.types.at(place);
        let units = world.units.iter().filter(|unit| {
            let squad = unit.wing.and_then(|wing| world.squad(wing.squad));
            unit.player == player
                && !unit.dead
                && !unit.is_structure
                && !unit.is_pad
                && !unit.is_station
                && !unit.under_construction
                && unit.hyper.is_none()
                && (hyperspace(kind(unit.kind)) || squad.is_some_and(|squad| hyperspace(kind(squad.kind))))
                && unit.engine_alive()
        });
        let squads = world.squads.iter().filter(|squad| {
            let flies =
                |&id: &u32| world.unit(id).is_some_and(|fighter| !fighter.dead && hyperspace(kind(fighter.kind)));
            squad.player == player
                && !squad.dead
                && !truthy(squad.hyper)
                && (hyperspace(kind(squad.kind)) || squad.fighters.iter().any(flies))
        });
        units.map(|unit| unit.id).chain(squads.map(|squad| squad.id)).collect()
    }

    /// The direction a retreat flies, west where the battle gives none.
    fn direction(&self) -> [f64; 3] {
        self.world.retreat_direction.unwrap_or([-1.0, 0.0, 0.0])
    }
}

impl RetreatBattle for Answering<'_> {
    type Player = i32;
    type Entity = u32;

    fn time(&self) -> f64 {
        self.world.time
    }

    fn players(&self) -> Vec<i32> {
        self.world.players.iter().filter(|player| player.id >= 0).map(|player| player.id).collect()
    }

    fn faction_of(&self, player: i32) -> String {
        self.world.player(player).map(|player| player.faction_name.clone()).unwrap_or_default()
    }

    fn team_of(&self, player: i32) -> usize {
        self.world.player(player).map_or(usize::MAX, |player| usize::try_from(player.team).unwrap_or(usize::MAX))
    }

    fn is_side(&self, player: i32) -> bool {
        let team = self.world.player(player).map(|player| player.team);
        player >= 0 && team.is_some_and(|team| self.sides.contains(&team))
    }

    fn is_local(&self, player: i32) -> bool {
        self.world.player(player).is_some_and(|player| player.human)
    }

    fn skirmish_rules(&self) -> bool {
        self.skirmish_rules
    }

    fn retreat_disabled(&self, faction: &str) -> bool {
        self.disabled.contains(faction)
    }

    fn blocker(&self, player: i32) -> u32 {
        let (world, database) = (&*self.world, self.database);
        let team = world.player(player).map(|player| player.team);
        let kinds = || {
            let own = world.units.iter().filter(move |unit| !unit.dead && unit.player == player);
            own.filter_map(|unit| database.types.at(unit.kind))
        };
        if world.interdictors.iter().any(|interdictor| Some(interdictor.team) != team) {
            3
        } else if kinds().any(|kind| has_retreat_prevention(database, &kind)) {
            4
        } else if kinds().any(|kind| is_tactical_superweapon(&kind)) {
            6
        } else {
            0
        }
    }

    fn units(&self, player: i32) -> Vec<u32> {
        self.going(player)
    }

    fn everything(&self, player: i32) -> Vec<u32> {
        let world = &*self.world;
        let units = world.units.iter().filter(|unit| unit.player == player && !unit.dead).map(|unit| unit.id);
        units
            .chain(world.squads.iter().filter(|squad| squad.player == player && !squad.dead).map(|squad| squad.id))
            .collect()
    }

    fn type_of<'d>(&self, database: &'d Database, entity: u32) -> Option<Object<'d>> {
        let world = &*self.world;
        let kind = world.unit(entity).map(|unit| unit.kind).or_else(|| world.squad(entity).map(|squad| squad.kind));
        kind.and_then(|kind| database.types.at(kind))
    }

    fn parts(&self, entity: u32) -> Vec<u32> {
        self.world.squad(entity).map(|squad| squad.fighters.clone()).unwrap_or_default()
    }

    fn dead(&self, entity: u32) -> bool {
        let world = &*self.world;
        world.unit(entity).map_or_else(|| world.squad(entity).is_none_or(|squad| squad.dead), |unit| unit.dead)
    }

    fn flies(&self) -> bool {
        true
    }

    fn draw(&mut self) -> f64 {
        self.world.random.draw()
    }

    /// The wait before the jump hangs on what is leaving alone: 450 frames with a station and ships, 150 with ships,
    /// 300 with a station, none with neither, when the camera is not readied.
    fn camera_start(&mut self, state: &RetreatState<i32, u32>, list: &[u32]) -> Option<f64> {
        let team = self.world.player(state.player).and_then(|player| self.world.team(player.team));
        let station =
            team.and_then(|team| team.station).filter(|&id| self.world.unit(id).is_some_and(|unit| !unit.dead));
        let flyers = !list.is_empty();
        if station.is_none() && !flyers {
            return Some(0.0);
        }
        let (direction, marker) = (self.world.retreat_direction, self.world.retreat_marker);
        self.told.push(CampaignTold::CameraStart { station, flyers, direction, marker });
        Some(match (flyers, station.is_some()) {
            (true, true) => 450.0,
            (true, false) => 150.0,
            (false, _) => 300.0,
        })
    }

    fn play(&mut self, sound: &str, player: i32) {
        if !sound.is_empty() {
            self.told.push(CampaignTold::Sound { sound: sound.to_owned(), player: Some(player), at: None });
        }
    }

    fn generic(&mut self, name: &str) {
        self.told.push(CampaignTold::Generic(name.to_owned()));
    }

    fn show(&mut self, line: Option<Line>) {
        self.told.push(CampaignTold::Line(line));
    }

    /// What goes holds its fire, cannot be targeted, and idles.
    fn begin(&mut self, state: &RetreatState<i32, u32>) {
        self.world.retreat_state = Some(state.clone());
        for &entity in &state.list {
            for id in self.world.flown_by(entity) {
                let Some(place) = self.world.place_of(id) else { continue };
                let unit = &mut self.world.units[place];
                unit.retreat_target.get_or_insert(unit.targetable_unit);
                unit.hold_fire = true;
                unit.targetable_unit = false;
                self.world.set_order(place, Order::of(OrderKind::Idle), false);
            }
        }
    }

    fn cancelled(&mut self, state: &RetreatState<i32, u32>) {
        for &entity in &state.list {
            for id in self.world.flown_by(entity) {
                let Some(place) = self.world.place_of(id) else { continue };
                let unit = &mut self.world.units[place];
                unit.hold_fire = false;
                unit.targetable_unit = unit.retreat_target.take().unwrap_or(unit.targetable_unit);
            }
        }
        self.world.retreat_state = None;
    }

    /// What flies out turns to the retreat's way.
    fn flight_start(&mut self, state: &RetreatState<i32, u32>, list: &[u32]) {
        self.world.retreat_state = Some(state.clone());
        let [x, y, _] = self.direction();
        let heading = libm::atan2(y, x);
        for &entity in list {
            for id in self.world.flown_by(entity) {
                let Some(place) = self.world.place_of(id) else { continue };
                self.world.units[place].retreat_flight = true;
                self.world.units[place].heading = heading;
            }
        }
    }

    fn camera_frame(&mut self, frame: f64) {
        self.told.push(CampaignTold::CameraFrame(frame));
    }

    fn camera_end(&mut self) {
        self.told.push(CampaignTold::CameraEnd);
    }

    /// The player's station blows itself up, with its type's blast where it names one.
    fn explode(&mut self, player: i32) {
        let team = self.world.player(player).and_then(|player| self.world.team(player.team));
        let Some(place) = team.and_then(|team| team.station).and_then(|id| self.world.place_of(id)) else { return };
        let station = &self.world.units[place];
        let Some(kind) = self.database.types.at(station.kind).filter(|_| !station.dead) else { return };
        let blast = self.database.object_type(js::trim(kind.str("Retreat_Self_Destruct_Explosion")));
        let height = kind.num("Ranged_Target_Z_Adjust").unwrap_or(0.0);
        let (id, at) = (station.id, [station.x, station.y, station.z + height]);
        if let Some(blast) = blast {
            self.world.detonate(self.database, &blast, Some(player), at, 1.0);
        }
        self.world.kill(self.database, id, None);
    }

    fn released(&mut self, entity: u32) {
        let at = self.world.sound_place(entity);
        let sound = self.world.jump_sound(self.database, entity);
        if !sound.is_empty() {
            self.told.push(CampaignTold::Sound { sound, player: None, at });
        }
    }

    /// A ship moves along the retreat's way; a squadron's fighters fly by themselves.
    fn move_by(&mut self, entity: u32, distance: f64) {
        let [x, y, _] = self.direction();
        let Some(place) = self.world.place_of(entity) else { return };
        self.world.units[place].x += x * distance;
        self.world.units[place].y += y * distance;
    }

    /// A finished retreat lets go of what holds victory back, and the first enemy side wins.
    fn end(&mut self, enemy: Option<i32>, _player: i32) {
        if let Some(manager) = &mut self.world.tactical_superweapons {
            manager.disable_depth = 0;
        }
        let Some(team) = enemy.and_then(|enemy| self.world.player(enemy)).map(|enemy| enemy.team) else { return };
        self.victory.request(team, 12, 210.0, false, false, |_| false);
    }

    fn remove(&mut self, entity: u32, lost: bool) {
        let squad = self.world.squads.iter_mut().find(|squad| squad.id == entity);
        let made = match squad {
            Some(squad) => {
                squad.dead = true;
                Some((squad.kind, squad.members.len()))
            }
            None => {
                let Some(place) = self.world.place_of(entity) else { return };
                self.world.units[place].dead = true;
                None
            }
        };
        if !lost {
            self.world.retreated.entry(entity).or_insert(made);
        }
    }

    fn flight_end(&mut self, _state: &RetreatState<i32, u32>) {
        self.world.retreat_state = None;
    }
}
