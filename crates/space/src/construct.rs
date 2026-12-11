//! Building (`sim.js`'s `startBuild`, `raiseOnPad`, `scriptBuild`, `cancelBuild`, `completeBuild`, `arrive`,
//! `finishConstruction`, `upgradeObject` and `upgradeStation`, and `updateUnit`'s turn of a building rising and of
//! build queues): a player pays for a type and it waits in a queue, or rises on a pad; once built it comes in, waits
//! for them to call it in, or takes effect as an upgrade, which may raise a station. Where an AI's plans take what is
//! built into their pool comes with the AI; the sounds, the pad's look and what is selected are the client's.

use std::f64::consts::PI;

use tactical::Mod;
use xml::{Database, Object};

use crate::build::{Construction, Queued, Unbuildable, build_cost, build_time, is_upgrade_type};
use crate::events::Event;
use crate::numbers::or_zero;
use crate::unit_type::text_or;
use crate::world::World;

/// A finished upgrade's own object, which scripts reach (`upgradeObject`'s `TacticalMarker`): its number, type and
/// buyer, and where it stands and faces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UpgradeObject {
    pub id: u32,
    pub kind: usize,
    pub player: i32,
    pub place: [f64; 3],
    pub heading: f64,
}

impl World {
    /// A player starts building a type at a builder (`startBuild`), as [`World::cant_build`] lets them, why not where
    /// it does not: they pay for it and count it bought; a pad raises it at once ([`World::raise_on_pad`]); anything
    /// else queues it by its production queue, for its build time stretched by their adjustment and the builder's
    /// modifiers.
    pub fn start_build(
        &mut self,
        database: &Database,
        builder: usize,
        kind: usize,
        player: Option<i32>,
    ) -> Option<Unbuildable> {
        if let Some(why) = self.cant_build(database, builder, kind, player) {
            return Some(why);
        }
        let (player, object) = (self.builder_player(builder, player)?, database.types.at(kind)?);
        let rules = self.rules;
        let owner = self.player_mut(player)?;
        owner.credits -= build_cost(rules, database, &object, &owner.faction_name);
        *owner.ever_bought.entry(kind).or_insert(0.0) += 1.0;
        let adjust = owner.adjust.map_or(1.0, |adjust| adjust.build_space);
        if self.units[builder].is_pad {
            self.raise_on_pad(database, builder, &object, player);
            return None;
        }
        let unit = &mut self.units[builder];
        let name = format!("{player}:{}", text_or(&object, "Tactical_Production_Queue", "Tactical_Units"));
        let mods = if unit.combat_mods.is_empty() { 1.0 } else { unit.combat_mods.factor(Mod::Build, None) };
        let seconds = build_time(&object) * adjust * mods;
        let id = unit.id;
        let holder = self.queue_holder(builder);
        let queued = Queued { kind, total: seconds, left: seconds, player };
        self.units[holder].building.queues.entry(name).or_default().push(queued);
        self.hold_queues(id);
        None
    }

    /// Raises a type on a pad for a player (`raiseOnPad`): made where the pad stands and faces, it stands on the pad
    /// and, where it is a unit, rises for its build time by their adjustment into what its type names it becomes.
    /// What it makes, by number.
    pub(crate) fn raise_on_pad(
        &mut self,
        database: &Database,
        pad: usize,
        object: &Object<'_>,
        player: i32,
    ) -> Option<u32> {
        let (pad_id, x, y, heading) = {
            let pad = &self.units[pad];
            (pad.id, pad.x, pad.y, pad.heading)
        };
        let made = self.spawn(database, object, player, [x, y, heading])?;
        let adjust = self.player(player).and_then(|owner| owner.adjust).map_or(1.0, |adjust| adjust.build_space);
        let seconds = build_time(object) * adjust;
        let result = database.object_type(object.str("Tactical_Buildable_Constructed")).map(|kind| kind.place());
        if let Some(place) = self.place_of(made) {
            let building = &mut self.units[place].building;
            building.pad_of = Some(pad_id);
            building.construction = Some(Construction { left: seconds, total: seconds, result });
        }
        self.units[pad].building.pad_child = Some(made);
        Some(made)
    }

    /// Scripts raise a type on a pad for the player holding it (`scriptBuild`), free but counted bought, where nothing
    /// stands on the live pad and, if checked, it offers the type and [`World::cant_build`] lets them: whether it did.
    pub fn script_build(&mut self, database: &Database, pad: usize, kind: Option<usize>, check: bool) -> bool {
        let unit = &self.units[pad];
        let player = if unit.is_pad { unit.pad_owner } else { None };
        let (Some(player), Some(kind)) = (player, kind) else { return false };
        if unit.dead || unit.building.pad_child.is_some() {
            return false;
        }
        if check
            && (!self.build_options(database, pad, player).contains(&kind)
                || self.cant_build(database, pad, kind, Some(player)).is_some())
        {
            return false;
        }
        let (Some(owner), Some(object)) = (self.player_mut(player), database.types.at(kind)) else { return false };
        *owner.ever_bought.entry(kind).or_insert(0.0) += 1.0;
        self.raise_on_pad(database, pad, &object, player);
        true
    }

    /// Takes something out of a builder's queue by its place in it (`cancelBuild`): its player is paid back what it
    /// costs and counts it bought once less.
    pub fn cancel_build(&mut self, database: &Database, builder: usize, queue: &str, index: usize) {
        let holder = self.queue_holder(builder);
        let queue = self.units[holder].building.queues.get_mut(queue);
        let Some(queue) = queue.filter(|queue| index < queue.len()) else { return };
        let item = queue.remove(index);
        let rules = self.rules;
        let (Some(owner), Some(object)) = (self.player_mut(item.player), database.types.at(item.kind)) else { return };
        owner.credits += build_cost(rules, database, &object, &owner.faction_name);
        if let Some(bought) = owner.ever_bought.get_mut(&item.kind).filter(|bought| **bought > 0.0) {
            *bought -= 1.0;
        }
    }

    /// Something is built at a builder for a player, its own by default (`completeBuild`), who counts it built: an
    /// upgrade takes effect there ([`World::apply_upgrade`]) and the room is told; for a human, it waits to be called
    /// in and the room is told it is ready; else it comes in ([`World::arrive`]).
    pub fn complete_build(&mut self, database: &Database, builder: usize, kind: usize, player: Option<i32>) {
        let player = player.unwrap_or(self.units[builder].player);
        let (Some(owner), Some(object)) = (self.player_mut(player), database.types.at(kind)) else { return };
        owner.stats.built += 1.0;
        let human = owner.human;
        let at = self.units[builder].id;
        if is_upgrade_type(&object) {
            self.apply_upgrade(database, player, &object, Some(at));
            self.upgrade_object(player, &object, Some(at));
            self.events.push(Event::Upgrade { player, kind });
        } else if human {
            if let Some(owner) = self.player_mut(player) {
                owner.reinforcements.push(kind);
            }
            self.recount_pop(database);
            self.events.push(Event::ReinforcementReady { player, kind });
        } else {
            self.arrive(database, player, kind, at);
        }
    }

    /// What a player built at a unit comes in from hyperspace (`arrive`): at their team's spawn points in turn by how
    /// many they have built, facing each one's way (0 where it has none), else 400 beyond the unit; and each way up to
    /// 160 off. The room is told it was built. Its number where anything was made.
    pub fn arrive(&mut self, database: &Database, player: i32, kind: usize, builder: u32) -> Option<u32> {
        let owner = self.player(player)?;
        let team = self.team(owner.team)?;
        let builder = self.unit(builder);
        let [x, y, heading] = match team.spawn_points.len() {
            0 => builder.map_or([400.0, 0.0, 0.0], |builder| [builder.x + 400.0, builder.y, builder.heading]),
            count => {
                let [x, y, heading] = team.spawn_points[(owner.stats.built % count as f64) as usize];
                [x, y, if heading.is_nan() { 0.0 } else { heading }]
            }
        };
        let x = x + (self.random.draw() * 320.0 - 160.0);
        let y = y + (self.random.draw() * 320.0 - 160.0);
        let object = database.types.at(kind)?;
        let made = self.spawn_from_hyperspace(database, &object, player, [x, y, heading]);
        let unit_kind = self.made_kind(made);
        self.events.push(Event::Built { player, kind, unit: made, unit_kind, replaced: None });
        made
    }

    /// A unit's building and build queues take their turn (`updateUnit`'s): one rising counts down and, once risen,
    /// becomes what it rises into ([`World::finish_construction`]); whether it was rising. Else the first in each of
    /// its queues counts down, and is built once done ([`World::complete_build`]), the queues going on with the
    /// station that took them where an upgrade raised one in its place.
    pub(crate) fn update_building(&mut self, database: &Database, place: usize, dt: f64) -> bool {
        if let Some(construction) = &mut self.units[place].building.construction {
            construction.left -= dt;
            if construction.left <= 0.0 {
                self.finish_construction(database, place);
            }
            return true;
        }
        let (mut holder, mut index) = (place, 0);
        while let Some((_, queue)) = self.units[holder].building.queues.get_index_mut(index) {
            index += 1;
            let Some(first) = queue.first_mut() else { continue };
            first.left -= dt;
            if first.left > 0.0 || first.left.is_nan() {
                continue;
            }
            let item = queue.remove(0);
            self.complete_build(database, place, item.kind, Some(item.player));
            while let Some(next) = self.units[holder].building.replaced_by.and_then(|id| self.place_of(id)) {
                holder = next;
            }
        }
        false
    }

    /// A building done rising (`finishConstruction`) leaves the world, and what it rises into is made in its place
    /// for its player, on its pad, and the room is told it was built.
    pub(crate) fn finish_construction(&mut self, database: &Database, place: usize) {
        let unit = &mut self.units[place];
        let Some(construction) = unit.building.construction else { return };
        let (id, player, x, y, heading, pad) =
            (unit.id, unit.player, unit.x, unit.y, unit.heading, unit.building.pad_of);
        unit.dead = true;
        let Some(result) = construction.result.and_then(|result| database.types.at(result)) else { return };
        let made = self.spawn(database, &result, player, [x, y, heading]);
        if let Some(made) = made.and_then(|made| self.place_of(made)) {
            self.units[made].building.pad_of = pad;
        }
        if let Some(pad) = pad.and_then(|pad| self.place_of(pad)) {
            self.units[pad].building.pad_child = made;
        }
        let unit_kind = self.made_kind(made);
        self.events.push(Event::Built { player, kind: result.place(), unit: made, unit_kind, replaced: Some(id) });
    }

    /// Makes a finished upgrade's own object for scripts, where its type runs a script (`upgradeObject`): where the
    /// live unit it was built at stands, else the buyer's station, else at the map's centre.
    pub(crate) fn upgrade_object(&mut self, player: i32, object: &Object<'_>, at: Option<u32>) -> Option<u32> {
        if object.str("Lua_Script").trim().is_empty() {
            return None;
        }
        let station = self.player(player).and_then(|owner| self.team(owner.team)).and_then(|team| team.station);
        let live = at.and_then(|at| self.unit(at)).filter(|unit| !unit.dead);
        let host = live.or_else(|| station.and_then(|station| self.unit(station)));
        let place = host.map_or([0.0; 3], |host| [host.x, host.y, or_zero(host.z)]);
        let turned = host.map_or(0.0, |host| host.heading * 180.0 / PI);
        let id = self.next_id;
        self.next_id += 1;
        let heading = or_zero(turned) * PI / 180.0;
        self.upgrade_objects.push(UpgradeObject { id, kind: object.place(), player, place, heading });
        Some(id)
    }

    /// An upgrade raises a station to its next level (`upgradeStation`): the station it was built at, else the
    /// player's main one, where it stands live and names a next level. That leaves the world and the next is made for
    /// its player where it stood, on its pad, taking its queues, the squadrons and units it carried, each garrison of
    /// their type and the first the rest, and its share of health, at least half, for itself and its hardpoints. It
    /// becomes the main station where the old was, and the room is told. A next level that makes no unit stands where
    /// it is made and takes nothing, where the reference fails part way.
    pub fn upgrade_station(&mut self, database: &Database, player: i32, at: Option<u32>) {
        let given = at.and_then(|at| self.place_of(at)).filter(|&at| self.units[at].is_station);
        let main = self.player(player).and_then(|owner| self.team(owner.team)).and_then(|team| team.station);
        let Some(old) = given.or_else(|| main.and_then(|main| self.place_of(main))) else { return };
        let unit = &self.units[old];
        let next = database.types.at(unit.kind).and_then(|kind| database.object_type(kind.str("Next_Level_Base")));
        let Some(next) = next.filter(|_| !unit.dead) else { return };
        let (old_id, owner, x, y, heading) = (unit.id, unit.player, unit.x, unit.y, unit.heading);
        let (share, pad) = (js::max(unit.health_fraction(), 0.5), unit.building.pad_of);
        let pad_owner = pad.and_then(|pad| self.unit(pad)).and_then(|pad| pad.pad_owner);
        self.units[old].dead = true;
        let Some(made) = self.spawn(database, &next, owner, [x, y, heading]) else { return };
        if let Some(pad) = pad.and_then(|pad| self.place_of(pad)) {
            self.units[pad].building.pad_child = Some(made);
            self.units[pad].pad_owner = pad_owner;
        }
        let Some(station) = self.place_of(made) else { return };
        let carried: Vec<u32> = self.units[old].garrison.iter().flat_map(|kept| kept.live.clone()).collect();
        let carried: Vec<u32> = carried.into_iter().filter(|&id| !self.gone(id)).collect();
        self.units[old].building.replaced_by = Some(made);
        self.units[station].building.pad_of = pad;
        self.units[station].building.queues = std::mem::take(&mut self.units[old].building.queues);
        self.hold_queues(made);
        let mut kinds = Vec::with_capacity(carried.len());
        for &id in &carried {
            kinds.push(self.carry(id, made));
        }
        let station_unit = &mut self.units[station];
        for kept in &mut station_unit.garrison {
            kept.live =
                carried.iter().zip(&kinds).filter(|(_, kind)| **kind == Some(kept.kind)).map(|(id, _)| *id).collect();
            kept.spawned = js::min(kept.want, kept.live.len() as f64);
        }
        let held: Vec<u32> = station_unit.garrison.iter().flat_map(|kept| kept.live.clone()).collect();
        if let Some(first) = station_unit.garrison.first_mut() {
            first.live.extend(carried.iter().filter(|id| !held.contains(id)));
        }
        for hardpoint in &mut station_unit.hardpoints {
            hardpoint.health = hardpoint.max_health * share;
        }
        station_unit.health = station_unit.max_health * share;
        if main == Some(old_id)
            && let Some(team) = self.player(player).map(|owner| owner.team).and_then(|team| self.team_mut(team))
        {
            team.station = Some(made);
        }
        self.events.push(Event::StationUpgraded { player, station: made, old: old_id });
        self.recount_pop(database);
    }

    /// Sets a squadron or unit's carrier: its type's place, where it is either.
    fn carry(&mut self, id: u32, carrier: u32) -> Option<usize> {
        if let Some(squad) = self.squad_place(id) {
            self.squads[squad].carrier = Some(carrier);
            return Some(self.squads[squad].kind);
        }
        let unit = self.place_of(id)?;
        self.units[unit].carrier = Some(carrier);
        Some(self.units[unit].kind)
    }
}
