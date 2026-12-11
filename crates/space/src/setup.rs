//! A space battle set up from what its host sends (`spacebattleworker.js`'s `setUp`), so far its sides, fields and the
//! units the map places: the teams and their players, a skirmish's special weapons, the map's fields, then each placed
//! object made for its owner, then each team's main station where the setup names one. A campaign's battle installs
//! its tactical superweapons (`install_tactical_superweapons`); map markers, a saved battle and units already jumping in
//! come with their slices. A player's colour is the client's.

use game::RuleMode;
use xml::Database;

use crate::sides::{Adjust, PlayerSetup};
use crate::world::{Refused, World};

/// What a battle's setup says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Setup {
    pub seed: u32,
    /// The corners of the space it is fought in.
    pub min: [f64; 2],
    pub max: [f64; 2],
    pub fog: bool,
    pub autofire: Option<bool>,
    pub skirmish: bool,
    pub campaign: bool,
    /// Its rule mode, where given; else a campaign's where it is one (`m.rules || { campaign }`).
    pub rules: Option<RuleMode>,
    pub teams: Vec<TeamSetup>,
    pub players: Vec<PlayerEntry>,
    pub map_objects: Vec<MapObject>,
    /// The map's asteroid fields, nebulae and ion storms, in its order (which the host makes with
    /// [`crate::field_of`]).
    pub fields: Vec<paths::Field>,
    /// Where the map has special weapons fire from, where it marks a place (`specialWeaponSource` of its objects,
    /// which the host finds with [`crate::special_weapon_source`]).
    pub special_weapon_source: Option<[f64; 3]>,
}

/// A team as the setup gives it, numbered by its place.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TeamSetup {
    pub faction: String,
    pub map_side: bool,
    pub spawn_points: Vec<[f64; 3]>,
    /// The map object that is its main station, by its place among the map's objects.
    pub station: Option<usize>,
}

/// A player as the setup gives them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerEntry {
    pub id: i32,
    pub team: i32,
    pub setup: PlayerSetup,
    pub adjust: Option<Adjust>,
    pub ai_player_type: Option<String>,
    pub campaign_tech: Option<f64>,
    /// The most credits they may hold, where finite.
    pub credit_cap: Option<f64>,
    pub autofire: Option<bool>,
    /// Where their AI gathers, where the setup says.
    pub spawn: Option<[f64; 2]>,
    /// The upgrades their team holds, by name.
    pub upgrades: Vec<String>,
}

/// An object the map places, and whose it is (-1 or below for the neutral side's).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapObject {
    /// Its type's name.
    pub kind: String,
    pub player: i32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub heading: f64,
    pub roll: f64,
    pub pitch: f64,
    /// Its place among the map's objects.
    pub map_index: usize,
}

impl World {
    /// A world as a setup makes it (`setUp`), its population counted. An object of an unknown type or owner is left
    /// out; a squadron is made, but takes no place among the map's objects.
    pub fn set_up(database: &Database, setup: &Setup) -> Result<Self, Refused> {
        let mut world = Self::new(database, setup.min, setup.max, setup.seed)?;
        world.fog = setup.fog;
        world.autofire = setup.autofire;
        world.skirmish = setup.skirmish;
        world.campaign = setup.campaign;
        world.rules = setup.rules.unwrap_or(RuleMode { campaign: setup.campaign, ..RuleMode::default() });
        for team in &setup.teams {
            let id = world.add_team(&team.faction);
            if let Some(added) = world.team_mut(id) {
                added.map_side = team.map_side;
                added.spawn_points.extend_from_slice(&team.spawn_points);
            }
        }
        for entry in &setup.players {
            world.add_player(database, entry.id, entry.team, &entry.setup)?;
            if let Some(player) = world.players.last_mut() {
                player.adjust = entry.adjust;
                player.ai_player_type.clone_from(&entry.ai_player_type);
                player.campaign_tech = entry.campaign_tech;
                if let Some(cap) = entry.credit_cap.filter(|cap| cap.is_finite()) {
                    player.credit_cap = cap;
                }
                player.autofire = entry.autofire;
                player.spawn = entry.spawn;
            }
            if let Some(team) = world.team_mut(entry.team) {
                team.upgrades.extend(entry.upgrades.iter().cloned());
            }
        }
        world.special_weapon_source = setup.special_weapon_source;
        if world.skirmish {
            world.place_special_weapons(database);
        }
        world.fields.extend_from_slice(&setup.fields);
        for object in &setup.map_objects {
            let Some(kind) = database.object_type(&object.kind) else { continue };
            if world.player(object.player).is_none() {
                continue;
            }
            let place = [object.x, object.y, object.heading];
            let Some(id) = world.spawn(database, &kind, object.player, place) else { continue };
            if let Some(unit) = world.units.iter_mut().find(|unit| unit.id == id) {
                unit.z = if crate::numbers::truthy(object.z) { object.z } else { 0.0 };
                unit.roll = object.roll;
                unit.pitch = object.pitch;
                unit.map_index = Some(object.map_index);
            }
        }
        for (place, team) in setup.teams.iter().enumerate() {
            let Some(station) = team.station else { continue };
            let found = world.units.iter().find(|unit| unit.map_index == Some(station)).map(|unit| unit.id);
            if let (Some(id), Some(team)) = (found, world.teams.get_mut(place)) {
                team.station = Some(id);
                team.first_station = Some(id);
            }
        }
        world.recount_pop(database);
        Ok(world)
    }
}
