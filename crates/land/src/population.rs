//! Population (`land.js`'s `popOf`, `popCap`, `popUsed` and `cantReinforce`): what a side's forces count for, the
//! most it may field, and whether it may bring a type in at a place.
//!
//! Battlefront's own counts (`shooter`) come with Battlefront; what a side has bought and not yet brought in
//! (`popPlanned`) with buying (slice 17).

use xml::Database;

use crate::types::{land_pop, member_pop_share};
use crate::world::LandWorld;

/// Why a side may not bring a type in at a place (`cantReinforce`'s answers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CantReinforce {
    /// The type is not in the database.
    UnknownUnit,
    /// The side would pass its population cap.
    PopulationLimit,
    /// No reinforcement point the side's team holds reaches the place.
    NotNearPoint,
    /// No open cell near enough.
    NoRoom,
    /// Within the reach an enemy structure keeps reinforcements from (`noReinforce`).
    NearEnemyBase,
}

/// The population caps worked out at one time, by side (`capMemo`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CapMemo {
    pub time: Option<f64>,
    pub by_side: std::collections::BTreeMap<i32, f64>,
}

impl LandWorld {
    /// What a type counts for (`popOf`).
    #[must_use]
    pub fn pop_of(database: &Database, object_type: usize) -> f64 {
        database.types.at(object_type).map_or(0.0, |kind| land_pop(&kind))
    }

    /// The most population a side may field (`popCap`): the battle's cap where it sets one; in a campaign, the
    /// planet's most (`Max_Ground_Forces_On_Planet`, 10) for the defender, and for the attacker its faction's base
    /// capacity with what its points and live units add, no more than that most; in a skirmish, the faction's base
    /// capacity with what its team's points and live units add, no more than its unit cap. A skirmish's caps are
    /// kept for the rest of the moment they were worked out at.
    #[must_use]
    pub fn pop_cap(&self, database: &Database, side: i32) -> f64 {
        if self.pop_override != 0.0 && !self.pop_override.is_nan() {
            return self.pop_override;
        }
        let most = || database.constants().num("Max_Ground_Forces_On_Planet").unwrap_or(10.0);
        let base = || {
            let faction = usize::try_from(side).ok().and_then(|side| self.factions.get(side));
            let base = faction.and_then(|faction| database.faction(faction)).and_then(|faction| {
                faction.num("Base_Population_Capacity").filter(|base| *base != 0.0 && !base.is_nan())
            });
            base.unwrap_or(0.0)
        };
        let adds = |unit_type: usize| {
            database.types.at(unit_type).and_then(|kind| kind.num("Additional_Population_Capacity")).unwrap_or(0.0)
        };
        if self.campaign && side != self.campaign_attacker {
            return most();
        }
        if self.campaign {
            let points =
                self.points.iter().fold(base(), |sum, point| sum + if point.side == side { point.cap } else { 0.0 });
            let units = self.units.iter().filter(|unit| !unit.dead && unit.side == side);
            return js::min(most(), units.fold(points, |sum, unit| sum + adds(unit.object_type)));
        }
        let mut memo = self.cap_memo.borrow_mut();
        if memo.time.is_none_or(|time| time != self.time) {
            (memo.time, memo.by_side) = (Some(self.time), std::collections::BTreeMap::new());
        }
        if let Some(&cap) = memo.by_side.get(&side) {
            return cap;
        }
        let mut capacity = base();
        for point in self.points.iter().filter(|point| point.side >= 0 && self.ally(point.side, side)) {
            capacity += point.cap;
        }
        for unit in self.units.iter().filter(|unit| !unit.dead && unit.side >= 0 && self.ally(unit.side, side)) {
            capacity += adds(unit.object_type);
        }
        let limit = usize::try_from(side).ok().and_then(|side| self.pop_limits.get(side)).copied().unwrap_or(10.0);
        let cap = js::min(limit, capacity);
        memo.by_side.insert(side, cap);
        cap
    }

    /// The population a side fields (`popUsed`): each of its squads' live members' shares, or the whole company's
    /// for a squad still arriving, leaving out structures, the map's own and companies not counted; rounded up only
    /// where the part past a whole is more than `Allow_Reinforcement_Percentage_Normalized`.
    #[must_use]
    pub fn pop_used(&self, database: &Database, side: i32) -> f64 {
        let mut total = 0.0;
        for squad in &self.squads {
            let uncounted = squad.company.is_some_and(|company| self.uncounted_companies.contains(&company));
            if squad.side != side || squad.structure || squad.native || uncounted {
                continue;
            }
            let Some(company) = database.types.at(squad.object_type) else { continue };
            if squad.arriving {
                total += land_pop(&company);
                continue;
            }
            for member in squad.members.iter().filter_map(|&id| self.unit(id)).filter(|member| !member.dead) {
                total += database.types.at(member.object_type).map_or(0.0, |kind| member_pop_share(&company, &kind));
            }
        }
        let whole = total.floor();
        let allowed = database.constants().num("Allow_Reinforcement_Percentage_Normalized").unwrap_or(0.0);
        if total - whole > allowed { whole + 1.0 } else { whole }
    }

    /// Why a side may not bring a type in at a place, with `extra` population on its way, or none
    /// (`cantReinforce`): past its cap; with no reinforcement point its team holds reaching the place; with no open
    /// cell near; or within an enemy structure's reach that keeps reinforcements out.
    #[must_use]
    pub fn cant_reinforce(
        &self,
        database: &Database,
        side: i32,
        type_name: &str,
        place: [f64; 2],
        extra: f64,
    ) -> Option<CantReinforce> {
        let Some(kind) = database.object_type(type_name) else { return Some(CantReinforce::UnknownUnit) };
        if self.pop_used(database, side) + extra + land_pop(&kind) > self.pop_cap(database, side) {
            return Some(CantReinforce::PopulationLimit);
        }
        let [x, y] = place;
        let reaches = |point: &crate::CapturePoint| {
            point.reinforce
                && point.side >= 0
                && self.ally(point.side, side)
                && js::hypot(&[point.x - x, point.y - y]) <= point.enable
        };
        if !self.points.iter().any(reaches) {
            return Some(CantReinforce::NotNearPoint);
        }
        if self.nearest_open(x, y, 1, None).is_none() {
            return Some(CantReinforce::NoRoom);
        }
        let keeps_out = |unit: &crate::LandUnit| {
            unit.structure
                && !unit.dead
                && !self.ally(unit.side, side)
                && unit.no_reinforce.is_some_and(|reach| reach > 0.0 && js::hypot(&[unit.x - x, unit.y - y]) <= reach)
        };
        self.units.iter().any(keeps_out).then_some(CantReinforce::NearEnemyBase)
    }
}
