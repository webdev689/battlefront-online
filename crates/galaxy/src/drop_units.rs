//! Units dragged from one side of a planet's overview to the other (`fleetmanagement.js`'s `dropOverviewUnits`), as
//! the drop order runs it: companies sent up into a fleet, units moved between fleets in orbit (the pathfinder's cell
//! making one the leader), or a fleet's companies landed. The dragging is the client's; the drop is a rule.

use xml::{CampaignData, Database};

use crate::battles_fight::Fought;
use crate::fleet_management::{mark_pathfinder, orbital_fleet, transfer_fleet_units};
use crate::game::Game;
use crate::invasion::{Embark, Invaded, embark_ground, land_friendly};
use crate::orders::{Side, SideKind, fleet_of, in_fleet, in_garrison, lost_fleet, lost_records, place, records_of};
use crate::record::{GalacticUnit, UnitPlace};
use crate::turn::{Told, TurnHooks};

type Data<'a> = (&'a Database, &'a CampaignData);

/// A side as it is now (`sideOf`): its fleet and units found, or none where it named any that are gone.
struct Found {
    side: Side,
    fleet: Option<usize>,
    records: Option<Vec<UnitPlace>>,
}

/// Whether a unit is a superweapon in space (`spaceSuperweapon`): a SpaceBehavior of TACTICAL_SUPER_WEAPON of what it
/// carries, else of itself.
fn space_superweapon(database: &Database, unit: &GalacticUnit) -> bool {
    database.types.at(unit.carries.unwrap_or(unit.kind)).is_some_and(|kind| {
        kind.list("SpaceBehavior").iter().any(|behavior| behavior.to_uppercase() == "TACTICAL_SUPER_WEAPON")
    })
}

impl Game {
    fn found(&self, side: &Side) -> Option<Found> {
        if lost_fleet(&self.galaxy, side.fleet) || lost_records(&self.galaxy, side.records.as_deref()) {
            return None;
        }
        let fleet = fleet_of(&self.galaxy, side.fleet);
        let records = records_of(&self.galaxy, side.records.as_deref());
        Some(Found { side: side.clone(), fleet, records })
    }

    /// Drops units from one side onto another at the same planet (`dropOverviewUnits`), as the turn's faction, not while
    /// busy, the campaign over or the story's controls locked. Whether anything changed.
    pub(crate) fn drop_units(&mut self, data: Data<'_>, hooks: &dyn TurnHooks, source: &Side, target: &Side) -> bool {
        let (Some(source), Some(target)) = (self.found(source), self.found(target)) else { return false };
        if source.side.kind == SideKind::Fleet && source.fleet.is_none() {
            return false;
        }
        if self.busy() || self.over || hooks.controls_locked() {
            return false;
        }
        let Some(planet) = place(target.side.planet).filter(|&planet| planet < self.galaxy.planets.len()) else {
            return false;
        };
        if source.side.planet != target.side.planet {
            return false;
        }
        let records = source.records.as_deref();
        match (target.side.kind, source.side.kind) {
            (SideKind::Fleet, SideKind::Ground) => {
                let chosen = records.map(|places| in_garrison(places, planet));
                let slot = target.side.slot.map(|slot| slot as f64);
                let embark = Embark { records: chosen.as_deref(), fleet: target.fleet, slot, fresh: false };
                let owner = self.me.clone();
                let Some((_, entry)) = embark_ground(&mut self.galaxy, data.0, (planet, owner.as_deref()), &embark)
                else {
                    return false;
                };
                if let Some(entry) = entry {
                    hooks.told(Told::Orbited(entry));
                }
                true
            }
            (SideKind::Fleet, SideKind::Fleet) => self.drop_into_fleet(data.0, &source, &target),
            (SideKind::Ground, SideKind::Fleet) => {
                let Some(fleet) = source.fleet.filter(|&fleet| self.galaxy.fleets[fleet].owner == self.me) else {
                    return false;
                };
                let chosen = records.map(|places| in_fleet(places, fleet));
                if self.galaxy.planets[planet].owner != self.me {
                    return self.land(data, hooks, (fleet, planet), chosen.as_deref(), false);
                }
                let Some(landed) = land_friendly(&mut self.galaxy, data.0, (fleet, planet), chosen.as_deref(), false)
                else {
                    return false;
                };
                let owner = self.me.clone();
                let events = landed.into_iter().map(|place| Fought::Invaded(Invaded::Landed(place))).collect();
                self.tell_at(data, hooks, (planet, (owner.clone(), owner)), events);
                true
            }
            (SideKind::Ground, SideKind::Ground) => false,
        }
    }

    /// Units moved between fleets in orbit; into the pathfinder's cell, a superweapon is refused, and a lone unit
    /// leads its fleet; else the units moved lead no more.
    fn drop_into_fleet(&mut self, database: &Database, source: &Found, target: &Found) -> bool {
        let records = source.records.as_deref();
        let galaxy = &self.galaxy;
        if target.side.pathfinder
            && records.is_some_and(|places| places.iter().any(|&at| space_superweapon(database, galaxy.unit(at))))
        {
            return false;
        }
        let Some(from) = source.fleet else { return false };
        let slot = target.side.slot.map_or(f64::NAN, |slot| slot as f64);
        let leader = match records {
            Some([UnitPlace::Fleet { fleet, unit }]) if target.side.pathfinder && *fleet == from => Some(*unit),
            _ => None,
        };
        let lone = target.side.pathfinder && records.is_some_and(|places| places.len() == 1);
        // the target's own fleet is the source's where it moves nothing; else a lone unit is put last in it
        let stays = target.fleet.or_else(|| {
            let at = galaxy.fleets[from].planet;
            let slot = u32::try_from(slot as i64).ok()?;
            orbital_fleet(galaxy, usize::try_from(at).ok()?, self.me.as_deref(), slot)
        }) == Some(from);
        let cleared: Vec<(UnitPlace, bool)> = if lone {
            Vec::new()
        } else {
            records.unwrap_or_default().iter().map(|&at| (at, galaxy.unit(at).pathfinder)).collect()
        };
        for &(at, _) in &cleared {
            self.galaxy.unit_mut(at).pathfinder = false;
        }
        let chosen = records.map(|places| in_fleet(places, from));
        let owner = self.me.clone();
        let moved =
            transfer_fleet_units(&mut self.galaxy, (from, owner.as_deref()), slot, chosen.as_deref(), target.fleet);
        let Some(fleet) = moved else {
            for (at, was) in cleared {
                self.galaxy.unit_mut(at).pathfinder = was;
            }
            return false;
        };
        if lone {
            let units = &self.galaxy.fleets[fleet].units;
            let at = leader.map(|unit| if stays { unit } else { units.len() - 1 });
            mark_pathfinder(&mut self.galaxy.fleets[fleet], at);
        }
        true
    }
}
