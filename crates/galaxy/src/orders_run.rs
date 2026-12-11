//! A player's order run on the game (`galactic.js`'s `execute`, `galacticnet.js`'s `runCommand`): as the sender's
//! faction, each case's checks and effects in the reference's order, then the fleets merged, as `syncFleetViews`
//! merges them after every order.

use xml::{CampaignData, Database};

use crate::base_layout::{embark_layout_company, land_layout_company};
use crate::battles_fight::Fought;
use crate::fleet_management::transfer_fleet_units;
use crate::game::Game;
use crate::invasion::{Embark, Invaded, carried_company, embark_ground};
use crate::movement::{MoveHooks, Moved};
use crate::orders::{
    Answer, Order, fleet_of, in_fleet, in_garrison, lost_fleet, lost_records, owns_record, place, record_of, records_of,
};
use crate::queue::{cancel_production, queue_unit};
use crate::raid::is_raid_force;
use crate::record::{UnitPlace, key};
use crate::sell::sell_record;
use crate::settings::{SetupOptions, set_pop_caps};
use crate::turn::{Told, TurnHooks};
use crate::turn_fleets::merge_fleets;

type Data<'a> = (&'a Database, &'a CampaignData);

/// A path's planets, one that is no planet kept as none there is, so the path is refused as the reference's is.
fn path_of(path: Option<Vec<i64>>) -> Option<Vec<usize>> {
    path.map(|path| path.into_iter().map(|planet| place(planet).unwrap_or(usize::MAX)).collect())
}

impl Game {
    /// Runs a seat's order as its faction (`execute`): nothing for a seat with no faction. The fleets merge after.
    pub fn execute(&mut self, data: Data<'_>, hooks: &dyn TurnHooks, seat: usize, order: Order) -> Answer {
        let Some(faction) = self.setup.seats.get(seat).map(|seat| seat.faction.clone()).filter(|name| !name.is_empty())
        else {
            return Answer::Nothing;
        };
        let answer = self.as_faction(Some(&faction), |game| game.run_order(data, hooks, (seat, &faction), order));
        merge_fleets(&mut self.galaxy);
        answer
    }

    /// The planet at a place, where one is.
    pub(crate) fn planet_at(&self, planet: Option<i64>) -> Option<usize> {
        planet.and_then(place).filter(|&planet| planet < self.galaxy.planets.len())
    }

    fn owns_fleet(&self, fleet: usize, faction: &str) -> bool {
        key(self.galaxy.fleets[fleet].owner.as_deref()) == key(Some(faction))
    }

    /// Moves a fleet for the seat ordering it (`moveFleet`), the story told its side began a jump where the fleet is
    /// the seat's faction's. Whether it moved.
    pub(crate) fn order_move_for(
        &mut self,
        (data, hooks): (Data<'_>, &dyn TurnHooks),
        (seat, faction): (usize, &str),
        (fleet, to): (usize, usize),
        (slot, path): (Option<i64>, Option<Vec<usize>>),
    ) -> bool {
        let entry = |fleet: usize, planet: usize| hooks.entry_allowed(fleet, planet);
        let moves = MoveHooks { story_entry: &entry, ai: hooks.routes() };
        let slot = slot.and_then(|slot| u32::try_from(slot).ok());
        let moved = self.move_fleet(data, (fleet, to), (slot, path), &moves) == Moved::Moved;
        if moved && self.owns_fleet(fleet, faction) {
            hooks.told(Told::StartHyperspace { seat });
        }
        moved
    }

    fn run_order(
        &mut self,
        data: Data<'_>,
        hooks: &dyn TurnHooks,
        (seat, faction): (usize, &str),
        order: Order,
    ) -> Answer {
        let database = data.0;
        let me = self.me.clone();
        match order {
            Order::Move { fleet, to, slot, raid, ability, path } => {
                let fleet = fleet_of(&self.galaxy, fleet).filter(|&fleet| self.owns_fleet(fleet, faction));
                let (Some(fleet), Some(to), Some(path)) = (fleet, self.planet_at(to), path_of(path)) else {
                    return Answer::Nothing;
                };
                let hero = record_of(&self.galaxy, ability);
                if self.order_move_for((data, hooks), (seat, faction), (fleet, to), (slot, Some(path))) {
                    let mover = &mut self.galaxy.fleets[fleet];
                    if raid {
                        mover.raid = Some(to);
                    }
                    if let Some(UnitPlace::Fleet { fleet: held, unit }) = hero
                        && held == fleet
                    {
                        mover.units[unit].pending_ability = Some(to);
                    }
                }
                Answer::Nothing
            }
            Order::Transfer { fleet, slot, records, target } => {
                let (from, to) = (fleet_of(&self.galaxy, fleet), fleet_of(&self.galaxy, target));
                let Some(from) = from.filter(|&from| self.owns_fleet(from, faction)) else { return Answer::Nothing };
                if to.is_some_and(|to| !self.owns_fleet(to, faction))
                    || lost_fleet(&self.galaxy, target)
                    || lost_records(&self.galaxy, records.as_deref())
                {
                    return Answer::Nothing;
                }
                let chosen = records_of(&self.galaxy, records.as_deref()).map(|places| in_fleet(&places, from));
                let slot = slot.map_or(f64::NAN, |slot| slot as f64);
                if transfer_fleet_units(&mut self.galaxy, (from, me.as_deref()), slot, chosen.as_deref(), to).is_some()
                {
                    merge_fleets(&mut self.galaxy);
                }
                Answer::Nothing
            }
            Order::Embark { planet, records, target, slot, fresh, to, path, land_on } => {
                let into = fleet_of(&self.galaxy, target);
                if into.is_some_and(|into| !self.owns_fleet(into, faction))
                    || lost_fleet(&self.galaxy, target)
                    || lost_records(&self.galaxy, records.as_deref())
                {
                    return Answer::Nothing;
                }
                let to = self.planet_at(to);
                let path = path_of(path);
                if fresh && to.is_some() && path.is_none() {
                    return Answer::Nothing;
                }
                if !fresh && self.busy() {
                    return Answer::Nothing;
                }
                let Some(planet) = self.planet_at(planet) else { return Answer::Nothing };
                let chosen = records_of(&self.galaxy, records.as_deref()).map(|places| in_garrison(&places, planet));
                let embark = if fresh {
                    Embark { records: None, fleet: None, slot: slot.map(|slot| slot as f64), fresh: true }
                } else {
                    Embark { records: chosen.as_deref(), fleet: into, slot: slot.map(|slot| slot as f64), fresh: false }
                };
                let Some((fleet, entry)) = embark_ground(&mut self.galaxy, database, (planet, me.as_deref()), &embark)
                else {
                    return Answer::Nothing;
                };
                if let Some(entry) = entry {
                    hooks.told(Told::Orbited(entry));
                }
                if fresh
                    && let Some(to) = to
                    && self.order_move_for((data, hooks), (seat, faction), (fleet, to), (slot, path))
                    && land_on
                {
                    self.galaxy.fleets[fleet].land_on = Some(to);
                }
                Answer::Nothing
            }
            Order::Land { fleet, planet, records, raid } => {
                let fleet = fleet_of(&self.galaxy, fleet).filter(|&fleet| self.owns_fleet(fleet, faction));
                let (Some(fleet), Some(planet)) = (fleet, self.planet_at(planet)) else { return Answer::Nothing };
                if lost_records(&self.galaxy, records.as_deref()) {
                    return Answer::Nothing;
                }
                let chosen = records_of(&self.galaxy, records.as_deref()).map(|places| in_fleet(&places, fleet));
                let raid = raid && is_raid_force(database, &self.galaxy.fleets[fleet]);
                self.land(data, hooks, (fleet, planet), chosen.as_deref(), raid);
                Answer::Nothing
            }
            Order::Drop { source, target } => {
                if let (Some(source), Some(target)) = (source, target)
                    && self.drop_units(data, hooks, &source, &target)
                {
                    merge_fleets(&mut self.galaxy);
                }
                Answer::Nothing
            }
            Order::Build { planet, kind } => {
                let Some(kind) = database.types.get(&kind).map(|kind| kind.place()) else { return Answer::Nothing };
                let planet = planet.and_then(place).unwrap_or(usize::MAX);
                match queue_unit(&mut self.galaxy, database, planet, faction, kind) {
                    Some(why) => Answer::Refused(why),
                    None => Answer::Built(kind),
                }
            }
            Order::Cancel { planet, queue, at, kind } => {
                let (Some(planet), Some(queue), Some(at)) = (self.planet_at(planet), queue, at.and_then(place)) else {
                    return Answer::Nothing;
                };
                let production = &self.galaxy.planets[planet].production;
                let list = match queue {
                    crate::production::QueueKind::Space => &production.space,
                    crate::production::QueueKind::Ground => &production.ground,
                };
                let Some(item) = list.get(at).map(|item| item.kind) else { return Answer::Nothing };
                let named = database.types.at(item).is_some_and(|object| object.name() == kind);
                if named && cancel_production(&mut self.galaxy, database, planet, faction, (queue, at)) {
                    return Answer::Cancelled(item);
                }
                Answer::Nothing
            }
            Order::Slot { record, planet } => {
                let (Some(record), Some(planet)) = (record_of(&self.galaxy, record), self.planet_at(planet)) else {
                    return Answer::Nothing;
                };
                if owns_record(&self.galaxy, record, faction, None)
                    && hooks.activate_slot(self, record, planet, Some(faction))
                {
                    merge_fleets(&mut self.galaxy);
                }
                Answer::Nothing
            }
            Order::Marker { record, planet, id } => {
                let (Some(record), Some(planet)) = (record_of(&self.galaxy, record), self.planet_at(planet)) else {
                    return Answer::Nothing;
                };
                if key(self.galaxy.planets[planet].owner.as_deref()) != key(Some(faction))
                    || !owns_record(&self.galaxy, record, faction, Some(planet))
                {
                    return Answer::Nothing;
                }
                self.galaxy.unit_mut(record).marker_id = Some(id);
                Answer::Done
            }
            Order::LayoutEmbark { planet, record } => {
                let Some(planet) = self.planet_at(planet) else { return Answer::Nothing };
                let Some(UnitPlace::Garrison { planet: held, unit }) = record_of(&self.galaxy, record) else {
                    return Answer::Nothing;
                };
                let embarked =
                    held == planet && embark_layout_company(&mut self.galaxy, database, planet, Some(faction), unit);
                if embarked { Answer::Done } else { Answer::Nothing }
            }
            Order::LayoutLand { planet, fleet, unit, id, marker } => {
                let (Some(planet), Some(fleet)) = (self.planet_at(planet), fleet_of(&self.galaxy, fleet)) else {
                    return Answer::Nothing;
                };
                let Some(unit) = record_of(&self.galaxy, unit) else { return Answer::Nothing };
                if carried_company(database, self.galaxy.unit(unit)).is_none() {
                    return Answer::Nothing;
                }
                let UnitPlace::Fleet { fleet: held, unit } = unit else { return Answer::Nothing };
                let at = &self.galaxy.planets[planet];
                let record = at.garrison.iter().position(|company| company.marker_id == Some(id));
                let owner = at.owner.clone();
                if held != fleet {
                    return Answer::Nothing;
                }
                let lands = (planet, Some(faction));
                let Some(landed) =
                    land_layout_company(&mut self.galaxy, database, lands, (fleet, unit), (id, &marker, record))
                else {
                    return Answer::Nothing;
                };
                let events = vec![Fought::Invaded(Invaded::Landed(landed))];
                self.tell_at(data, hooks, (planet, (Some(faction.to_owned()), owner)), events);
                Answer::Done
            }
            Order::Sell { record } => {
                let Some(record) = record_of(&self.galaxy, record) else { return Answer::Nothing };
                let unit = self.galaxy.unit(record).clone();
                if sell_record(&mut self.galaxy, database, record, Some(faction)) == 0.0 {
                    return Answer::Nothing;
                }
                hooks.told(Told::Sold(Box::new(unit)));
                merge_fleets(&mut self.galaxy);
                Answer::Done
            }
            Order::Battle { id, choice } => {
                if let (Some(choice), Ok(id)) = (choice, u32::try_from(id)) {
                    self.answer(data, hooks, (seat, id), choice);
                }
                Answer::Nothing
            }
            Order::Panel { record, planet, pick } => self.panel((data, hooks), faction, (record, planet), pick),
            story @ (Order::Select { .. }
            | Order::Zoom { .. }
            | Order::Ui { .. }
            | Order::Dialog { .. }
            | Order::Choice { .. }) => {
                self.story_order(hooks, (seat, faction), story);
                Answer::Nothing
            }
            Order::Left => Answer::Nothing,
            Order::PopCaps { land, space } => {
                if self.setup.net && self.host != Some(seat) {
                    return Answer::Nothing;
                }
                let options = SetupOptions { land_pop_cap: land, space_pop_cap: space, ..SetupOptions::default() };
                set_pop_caps(&mut self.galaxy, &options);
                Answer::Done
            }
        }
    }
}
