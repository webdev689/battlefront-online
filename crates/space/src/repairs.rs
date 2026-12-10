//! Players paying to repair a station's hardpoints (`sim.js`'s `repairHardpoint` and `tickRepairs`).

use std::cmp::Ordering;

use xml::Database;

use crate::unit_type::number_or;
use crate::world::World;

impl World {
    /// A player asks to repair a station's hardpoint, by the station's number and the hardpoint's place on it
    /// (`repairHardpoint`): refused where the station is dead or none, or the hardpoint is lost, whole or already
    /// paid for by that player; else the player joins those paying for it.
    pub fn repair_hardpoint(&mut self, player: i32, unit: u32, index: usize) -> bool {
        let Some(place) = self.place_of(unit) else { return false };
        let station = &mut self.units[place];
        if station.dead || !station.is_station {
            return false;
        }
        let Some(hardpoint) = station.hardpoints.get_mut(index) else { return false };
        let paying = hardpoint.repairers.as_ref().is_some_and(|repairers| repairers.contains(&player));
        let worn = hardpoint.health.partial_cmp(&hardpoint.max_health) == Some(Ordering::Less);
        if !hardpoint.alive || !worn || paying {
            return false;
        }
        hardpoint.repairers.get_or_insert_with(Vec::new).push(player);
        self.repairs.insert((unit, index));
        true
    }

    /// The hardpoints being repaired take their step (`tickRepairs`): one whose station is dead or whose own life is
    /// gone is let be. Else each player paying, in turn, pays its cost a frame and mends it by its amount a frame (30
    /// frames a second), the station's hull raised to keep up with its hardpoints; a player who cannot pay stops. Once
    /// it is whole, or none pays, it is let be.
    pub fn tick_repairs(&mut self, database: &Database, dt: f64) {
        let frames = dt * 30.0;
        let repairs: Vec<(u32, usize)> = self.repairs.iter().copied().collect();
        for (unit, index) in repairs {
            let place = self.place_of(unit);
            let gone = place.is_none_or(|place| {
                let station = &self.units[place];
                let hardpoint = &station.hardpoints[index];
                station.dead || !hardpoint.alive || (hardpoint.destroyable && hardpoint.health <= 0.0)
            });
            let Some(place) = place.filter(|_| !gone) else {
                self.let_be(place, unit, index);
                continue;
            };
            let definition = database.hardpoints.at(self.units[place].hardpoints[index].definition);
            let per_frame = |key| definition.as_ref().map_or(0.0, |definition| number_or(definition, key, 0.0));
            let (cost, heal) =
                (per_frame("Repair_Cost_Per_Frame") * frames, per_frame("Repair_Amount_Per_Frame") * frames);
            let repairers = self.units[place].hardpoints[index].repairers.take().unwrap_or_default();
            let mut kept = Vec::new();
            for repairer in repairers {
                let Some(player) = self.player_mut(repairer).filter(|player| player.credits >= cost) else { continue };
                player.credits -= cost;
                let station = &mut self.units[place];
                let hardpoint = &mut station.hardpoints[index];
                hardpoint.health = js::min(hardpoint.max_health, hardpoint.health + heal);
                let most = station.max_health;
                if station.health > most {
                    station.health = most;
                }
                let (hull, share) = (station.health / most, station.hardpoint_share());
                if hull < share {
                    station.health = js::min(js::max(0.0, station.health * (share - hull + 1.0)), most);
                }
                kept.push(repairer);
            }
            let hardpoint = &mut self.units[place].hardpoints[index];
            if hardpoint.health >= hardpoint.max_health || kept.is_empty() {
                self.let_be(Some(place), unit, index);
            } else {
                hardpoint.repairers = Some(kept);
            }
        }
    }

    /// A hardpoint is no longer repaired: none pays for it.
    fn let_be(&mut self, place: Option<usize>, unit: u32, index: usize) {
        if let Some(hardpoint) = place.and_then(|place| self.units[place].hardpoints.get_mut(index)) {
            hardpoint.repairers = None;
        }
        self.repairs.shift_remove(&(unit, index));
    }
}
