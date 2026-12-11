//! Reinforcements called in (`sim.js`'s `deployReinforcement`, `cantReinforce`, `laneFor`, `laneHits`, `popRoom`,
//! `insidePrevention`, `startFacing`, `carryOnArrival` and `bonusArrival`): a player brings a type waiting among their
//! reinforcements in from hyperspace where their side sees, no enemy keeps them out, and the lane it arrives along is
//! clear. The AI's own call-ins (`reinforceStep`) come with the AI; the sounds are the client's.

use xml::{Database, Object};

use crate::events::Event;
use crate::garrison::box_half;
use crate::numbers::{STEPS_PER_SECOND, clamp, or_zero};
use crate::unit::Unit;
use crate::unit_type::{number_or, space_pop};
use crate::world::World;

/// The layers an arrival lane tells apart, by name, as bits (`LANE_LAYERS`).
const LANE_LAYERS: [(&str, u32); 5] =
    [("CAPITAL", 1), ("FRIGATE", 2), ("CORVETTE", 4), ("STATICOBJECT", 8), ("SUPERCAPITAL", 32)];
const CORVETTE: u32 = 4;
const STATIC: u32 = 8;
/// The frames ahead a moving unit is reckoned to stand in a lane (`LANE_FRAMES`).
const LANE_FRAMES: f64 = 115.0;
/// The share of a unit's population a reinforcement counts, rounded (`reinforcePop`).
fn reinforce_pop(kind: &Object<'_>) -> f64 {
    (space_pop(kind) + 0.5).trunc()
}

/// Why a reinforcement cannot come in, as the reference words it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Barred {
    NotAvailable,
    PopulationCap,
    OutsideTheBattle,
    IonStorm,
    Nebula,
    AsteroidField,
    InTheWay,
    GravityWell,
    NearEnemyStructure,
    NotSeen,
}

impl Barred {
    /// The reference's words for it.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::NotAvailable => "Not available",
            Self::PopulationCap => "Population cap reached",
            Self::OutsideTheBattle => "Outside the battle area",
            Self::IonStorm => "Inside an ion storm",
            Self::Nebula => "Inside a nebula",
            Self::AsteroidField => "Inside an asteroid field",
            Self::InTheWay => "Something is in the way of the arrival",
            Self::GravityWell => "An enemy gravity well blocks hyperspace here",
            Self::NearEnemyStructure => "Too close to an enemy structure",
            Self::NotSeen => "No line of sight to that area",
        }
    }
}

/// A type's arrival layers as bits (`laneLayers`): each name its Space_Layer gives, in any case, between bars, commas
/// and white space; none where it names none.
fn lane_layers(kind: &Object<'_>) -> u32 {
    let names = kind.str("Space_Layer").to_uppercase();
    let words = names.split(|character: char| matches!(character, '|' | ',') || js::is_space(character));
    let bit = |word: &str| LANE_LAYERS.iter().find(|(name, _)| *name == word).map_or(0, |&(_, bit)| bit);
    words.fold(0, |mask, word| mask | bit(word))
}

/// The circle an obstacle keeps clear (`obstacleCircleOf`): its soft footprint radius, else its obstacle radius, where
/// above 0, else 0 until models; scaled by its scale factor (1 where none), and set off its centre by the first two
/// numbers of its obstacle offset, each 0 where none.
fn obstacle_circle(kind: &Object<'_>) -> (f64, [f64; 2]) {
    let soft = number_or(kind, "Custom_Soft_Footprint_Radius", 0.0);
    let radius = if soft > 0.0 { soft } else { number_or(kind, "Space_Obstacle_Radius", 0.0) };
    let radius = if radius > 0.0 { radius } else { 0.0 };
    let offset: Vec<f64> = kind.list("Space_Obstacle_Offset").into_iter().map(js::number).collect();
    let part = |at: usize| or_zero(offset.get(at).copied().unwrap_or(0.0));
    let scale = number_or(kind, "Scale_Factor", 1.0);
    (radius * if crate::numbers::truthy(scale) { scale } else { 1.0 }, [part(0), part(1)])
}

/// How far a type reaches along and across as it arrives (`laneExtentsOf`): a squadron's its members' hard extents,
/// each out by its offset; any other its own hard extents.
fn lane_extents(database: &Database, kind: &Object<'_>) -> [f64; 2] {
    let members = kind.list("Squadron_Units");
    if members.is_empty() {
        return box_half(kind);
    }
    let rows = kind.tuples("Squadron_Offsets");
    let mut reach = [0.0; 2];
    for (at, name) in members.into_iter().enumerate() {
        let extents = database.object_type(name).map_or([0.0; 2], |member| box_half(&member));
        let row = rows.get(at);
        let part = |which: usize| or_zero(js::parse_float(row.and_then(|row| row.get(which)).map_or("", |part| part)));
        reach = [js::max(reach[0], extents[0] + part(0).abs()), js::max(reach[1], extents[1] + part(1).abs())];
    }
    reach
}

/// The square of the least distance between two segments on the plane (`segSeg2`), each a point where its ends meet:
/// the closest points' shares along each, the second's worked from the first's and held to its ends.
fn segment_gap(from: [f64; 2], to: [f64; 2], other_from: [f64; 2], other_to: [f64; 2]) -> f64 {
    let [ux, uy] = [to[0] - from[0], to[1] - from[1]];
    let [vx, vy] = [other_to[0] - other_from[0], other_to[1] - other_from[1]];
    let [wx, wy] = [from[0] - other_from[0], from[1] - other_from[1]];
    let (uu, uv, vv) = (ux * ux + uy * uy, ux * vx + uy * vy, vx * vx + vy * vy);
    let (uw, vw) = (ux * wx + uy * wy, vx * wx + vy * wy);
    let denominator = uu * vv - uv * uv;
    let (mut first, mut second) = (0.0, 0.0);
    if uu <= 1e-9 && vv <= 1e-9 {
        return wx * wx + wy * wy;
    }
    if uu <= 1e-9 {
        second = clamp(vw / vv, 0.0, 1.0);
    } else if vv <= 1e-9 {
        first = clamp(-uw / uu, 0.0, 1.0);
    } else {
        first = if denominator > 1e-9 { clamp((uv * vw - vv * uw) / denominator, 0.0, 1.0) } else { 0.0 };
        second = (uv * first + vw) / vv;
        if second < 0.0 {
            second = 0.0;
            first = clamp(-uw / uu, 0.0, 1.0);
        } else if second > 1.0 {
            second = 1.0;
            first = clamp((uv - uw) / uu, 0.0, 1.0);
        }
    }
    let (px, py) = (wx + first * ux - second * vx, wy + first * uy - second * vy);
    px * px + py * py
}

/// The lane a type arrives along (`laneFor`): from its collision check distance behind where it comes in to its
/// length past its breadth ahead, as wide as its breadth, on its own layers, a squadron's on the corvettes'.
struct Lane {
    layer: u32,
    squad: bool,
    reach: f64,
    from: [f64; 2],
    to: [f64; 2],
}

impl Lane {
    fn of(database: &Database, kind: &Object<'_>, [x, y]: [f64; 2], heading: f64) -> Option<Self> {
        let own = lane_layers(kind);
        let squad = own == 0 && kind.has("Squadron_Units");
        if own == 0 && !squad {
            return None;
        }
        let [along, across] = lane_extents(database, kind);
        let check = number_or(&database.constants(), "Space_Reinforcement_Collision_Check_Distance", 200.0);
        let (cos, sin) = (libm::cos(heading), libm::sin(heading));
        let front = js::max(0.0, along - across);
        let back = check + front;
        let layer = if squad { CORVETTE } else { own };
        Some(Self {
            layer,
            squad,
            reach: across,
            from: [x - cos * back, y - sin * back],
            to: [x + cos * front, y + sin * front],
        })
    }

    /// Whether a unit stands in the lane (`laneHits`): no fighter; on the static layer, or on one of the lane's but a
    /// corvette in a squadron's; an obstacle by the circle it keeps clear, any other by its hard extents, reckoned on
    /// along its heading for 115 frames where it moves and is not static.
    fn hits(&self, database: &Database, unit: &Unit) -> bool {
        let Some(kind) = database.types.at(unit.kind).filter(|_| !unit.is_fighter) else { return false };
        let bits = lane_layers(&kind);
        if bits & STATIC == 0 && (bits & self.layer == 0 || (self.squad && bits == CORVETTE)) {
            return false;
        }
        let heading = or_zero(unit.heading);
        let (cos, sin) = (libm::cos(heading), libm::sin(heading));
        if kind.behaviors().iter().any(|behavior| behavior == "SPACE_OBSTACLE") {
            let (radius, [along, across]) = obstacle_circle(&kind);
            let centre = [unit.x + cos * along - sin * across, unit.y + sin * along + cos * across];
            let reach = self.reach + radius;
            return segment_gap(self.from, self.to, centre, centre) < reach * reach;
        }
        let extents = box_half(&kind);
        let reach = self.reach + js::max(extents[0], extents[1]);
        let moving = bits & STATIC == 0 && unit.speed > 0.5;
        let ahead = if moving { (unit.speed * LANE_FRAMES) / STEPS_PER_SECOND } else { 0.0 };
        let end = [unit.x + cos * ahead, unit.y + sin * ahead];
        segment_gap(self.from, self.to, [unit.x, unit.y], end) < reach * reach
    }
}

impl World {
    /// The population a player may still bring in (`popRoom`): their cap less what they field, which out of a
    /// campaign counts the reinforcements they wait on.
    #[must_use]
    pub fn pop_room(&self, database: &Database, player: i32) -> f64 {
        let Some(owner) = self.player(player) else { return 0.0 };
        let mut fielded = owner.pop;
        if !self.campaign {
            for kind in owner.reinforcements.iter().filter_map(|&kind| database.types.at(kind)) {
                fielded -= space_pop(&kind);
            }
        }
        owner.pop_cap - fielded
    }

    /// Whether a point stands within the reinforcement prevention radius of a live unit of another team than a
    /// player's (`insidePrevention`).
    #[must_use]
    pub fn inside_prevention(&self, database: &Database, player: i32, [x, y]: [f64; 2]) -> bool {
        let team = self.player(player).map(|owner| owner.team);
        self.units.iter().filter(|unit| !unit.dead && self.team_of(unit) != team).any(|unit| {
            let reach = database
                .types
                .at(unit.kind)
                .map_or(0.0, |kind| number_or(&kind, "Reinforcement_Prevention_Radius", 0.0));
            reach > 0.0 && (unit.x - x) * (unit.x - x) + (unit.y - y) * (unit.y - y) < reach * reach
        })
    }

    /// The way a player's reinforcements face (`startFacing`): their team's first spawn point's, where finite; else 0.
    #[must_use]
    pub fn start_facing(&self, player: i32) -> f64 {
        let team = self.player(player).and_then(|owner| self.team(owner.team));
        let heading = team.and_then(|team| team.spawn_points.first()).map_or(f64::NAN, |point| point[2]);
        if heading.is_finite() { heading } else { 0.0 }
    }

    /// Why a player cannot bring a type in at a point, facing a way (`cantReinforce`); none where they can. It must be
    /// within the battle's bounds; no live unit out of hyperspace may stand in the lane it arrives along, nor an enemy
    /// keep it out within its reinforcement prevention radius; and the player's side must see it: where the battle
    /// has fog, within the reveal range of one of their team's live units, those jumping in too, or of a place shown
    /// to their team. Without a type there is no lane; without a way, it faces as [`World::start_facing`].
    #[must_use]
    pub fn cant_reinforce(
        &self,
        database: &Database,
        player: i32,
        [x, y]: [f64; 2],
        kind: Option<&Object<'_>>,
        heading: Option<f64>,
    ) -> Option<Barred> {
        if x < self.min[0] || x > self.max[0] || y < self.min[1] || y > self.max[1] {
            return Some(Barred::OutsideTheBattle);
        }
        let team = self.player(player).map(|owner| owner.team);
        let mut seen = !self.fog;
        let facing = heading.unwrap_or_else(|| self.start_facing(player));
        let lane = kind.and_then(|kind| Lane::of(database, kind, [x, y], facing));
        for unit in self.units.iter().filter(|unit| !unit.dead) {
            let distance = (unit.x - x) * (unit.x - x) + (unit.y - y) * (unit.y - y);
            let sees = distance <= unit.reveal_range * unit.reveal_range;
            if unit.hyper.is_some() {
                seen |= self.team_of(unit) == team && sees;
                continue;
            }
            let unit_kind = database.types.at(unit.kind);
            if let Some(unit_kind) = &unit_kind
                && lane.as_ref().is_some_and(|lane| lane.hits(database, unit))
            {
                let says = |key: &str| unit_kind.bool(key).unwrap_or(false);
                return Some(if says("Is_Ion_Storm") {
                    Barred::IonStorm
                } else if says("Is_Nebula") {
                    Barred::Nebula
                } else if says("Is_Asteroid_Field") {
                    Barred::AsteroidField
                } else {
                    Barred::InTheWay
                });
            }
            if self.team_of(unit) == team {
                seen |= sees;
                continue;
            }
            let Some(unit_kind) = unit_kind else { continue };
            let reach = number_or(&unit_kind, "Reinforcement_Prevention_Radius", 0.0);
            if reach > 0.0 && distance < reach * reach {
                let interdictor = unit_kind.bool("Is_Interdictor").unwrap_or(false);
                return Some(if interdictor { Barred::GravityWell } else { Barred::NearEnemyStructure });
            }
        }
        for reveal in self.reveals.iter().filter(|reveal| Some(reveal.team) == team) {
            let (dx, dy) = (reveal.x - x, reveal.y - y);
            seen |= dx * dx + dy * dy < reveal.reach * reveal.reach;
        }
        if seen { None } else { Some(Barred::NotSeen) }
    }

    /// Brings one of a player's waiting reinforcements in from hyperspace at a point (`deployReinforcement`): of a type
    /// they wait on, with room in their population, where [`World::cant_reinforce`] finds nothing against it facing
    /// the way given where finite, else as their reinforcements face. It leaves their waiting list, jumps in facing
    /// the way given (0 where none), takes the bonuses its company left to carry ([`World::bonus_arrival`]), and the
    /// room is told it was built. Its number where anything was made.
    pub fn deploy_reinforcement(
        &mut self,
        database: &Database,
        player: i32,
        kind: usize,
        [x, y]: [f64; 2],
        heading: Option<f64>,
    ) -> Result<Option<u32>, Barred> {
        let waiting = self.player(player).and_then(|owner| owner.reinforcements.iter().position(|&wait| wait == kind));
        let (Some(at), Some(object)) = (waiting, database.types.at(kind)) else { return Err(Barred::NotAvailable) };
        if self.pop_room(database, player) < reinforce_pop(&object) {
            return Err(Barred::PopulationCap);
        }
        let facing = heading.filter(|heading| heading.is_finite());
        if let Some(barred) = self.cant_reinforce(database, player, [x, y], Some(&object), facing) {
            return Err(barred);
        }
        if let Some(owner) = self.player_mut(player) {
            owner.reinforcements.remove(at);
        }
        let made = self.spawn_from_hyperspace(database, &object, player, [x, y, heading.unwrap_or(0.0)]);
        self.bonus_arrival(database, player, kind, made);
        let unit_kind = self.made_kind(made);
        self.events.push(Event::Built { player, kind, unit: made, unit_kind, replaced: None });
        Ok(made)
    }

    /// Keeps the bonuses a company leaves for one of its types to carry once it comes in (`carryOnArrival`), where the
    /// company is another type.
    pub fn carry_on_arrival(&mut self, player: i32, kind: usize, company: usize) {
        if company != kind {
            self.carried.push(Carried { player, kind, company });
        }
    }

    /// What comes in of a type takes the bonuses its company left for the first of that type and player to carry
    /// (`bonusArrival`), where any were left and anything came.
    pub(crate) fn bonus_arrival(&mut self, database: &Database, player: i32, kind: usize, host: Option<u32>) {
        let Some(host) = host else { return };
        let Some(at) = self.carried.iter().position(|carried| carried.player == player && carried.kind == kind) else {
            return;
        };
        let carried = self.carried.remove(at);
        if let Some(company) = database.types.at(carried.company) {
            self.carry_bonuses(database, &company, player, host, &[], &|_| true);
        }
    }
}

/// Bonuses a company left for one of its types to carry once it comes in, by the type's and company's places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carried {
    pub player: i32,
    pub kind: usize,
    pub company: usize,
}
