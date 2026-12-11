//! Where each ship of a group sent at a target stands off it (`orders.js`'s `attackSlots`). The ships of each layer
//! meet the target where it will be when the first of them could come within reach of it (`meetTime`, with
//! `leadPoint`); those already within reach keep where they stand, and the rest are set out in rings about that
//! point, the furthest out first (`ring`), each spot within the map, clear of the spots taken (`spotsHeldAgainst`, the
//! spots of other attacks on the target) and of what would block it (`obstacleAt`, `blocks`, `nearPath`), fields among
//! them ([`World::field_blocks`]). The
//! reference files the units that could block by cell to look at fewer (`spotBlockers`); the port looks at each,
//! which finds the same and works out the courses at the same moment.

use paths::Track;
use xml::Database;

use crate::formation::{Body, Mover, Occupation, travel_time};
use crate::numbers::{or_zero, truthy};
use crate::orders::{OrderKind, going_at};
use crate::unit_type::number_or;
use crate::world::World;

const DEGREE: f64 = core::f64::consts::PI / 180.0;
const HALF_TURN: f64 = core::f64::consts::PI;
/// How many spots of a ring the port looks at for one ship where the reference would look on for ever (its bound
/// not a number): every spot the reference could find, ten times over.
const RING_TRIES: usize = 1440;

/// A ship's spot off its target (`attackSlots`' answer): its offset from where the target will be, the share of its
/// speed it goes at (none for one already within reach), and when its layer meets the target and when it sets off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Slot {
    pub offset: [f64; 2],
    pub pace: Option<f64>,
    pub meet_at: f64,
    pub start_at: f64,
}

/// What attack slots read of a ship: its place, what a group order reads of it, its room, and the reach it attacks
/// from and the least distance it attacks at before the target's hit radius (`reachOf`, `tooCloseOf`).
#[derive(Debug, Clone, Copy)]
struct Attacker {
    place: usize,
    body: Body,
    room: f64,
    longest: f64,
    least: f64,
}

impl Attacker {
    fn reach(&self, edge: f64) -> f64 {
        self.longest + edge
    }

    fn too_close(&self, edge: f64) -> f64 {
        self.least + edge
    }

    /// How wide it turns (`sweep`).
    fn sweep(&self) -> f64 {
        if self.body.turn_rate > 0.0 { self.body.max_speed / self.body.turn_rate } else { 0.0 }
    }
}

/// Where a target stands (`posOf`): a unit, a squadron's first fighter, or the squadron itself where it has none; its
/// heading, hit radius and the speed it goes at (`goingAt`), and the unit, by place, where it is one.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Mark {
    pub x: f64,
    pub y: f64,
    pub heading: f64,
    pub hit_radius: f64,
    pub going: f64,
    pub unit: Option<usize>,
}

/// What one call reads as it goes: the ships of the group, the units that could block a spot, by place, the
/// courses once worked out, the room given round structures, and how room is reckoned.
struct Slotting {
    group: Vec<usize>,
    /// The fields the group may fly through, as bits.
    through: u32,
    blockers: Vec<usize>,
    courses: Option<Vec<Track>>,
    bonus: f64,
    occupation: Occupation,
}

/// What a ring answers: whether it fits all its ships, the spot each was put at, by its place, in the order put, and
/// how far in the next ring is to start (none where it fits none from the start).
struct Ring {
    ok: bool,
    places: Vec<(Attacker, [f64; 2])>,
    out: Option<f64>,
}

impl Ring {
    fn failed(out: Option<f64>) -> Self {
        Self { ok: false, places: Vec::new(), out }
    }
}

/// Sets a ship's slot, as the reference's map of them does: in its place where it has one.
fn set(slots: &mut Vec<(usize, Slot)>, place: usize, slot: Slot) {
    match slots.iter_mut().find(|(at, _)| *at == place) {
        Some(entry) => entry.1 = slot,
        None => slots.push((place, slot)),
    }
}

/// How near a point comes to a course (`nearPath`).
fn near_path(track: &Track, [x, y]: [f64; 2]) -> f64 {
    let points = &track.points;
    let mut best = js::hypot(&[x - points[0].x, y - points[0].y]);
    for pair in points.windows(2) {
        let (ax, ay) = (pair[0].x, pair[0].y);
        let (bx, by) = (pair[1].x - ax, pair[1].y - ay);
        let length = bx * bx + by * by;
        let share =
            if length > 0.0 { js::max(0.0, js::min(1.0, ((x - ax) * bx + (y - ay) * by) / length)) } else { 0.0 };
        best = js::min(best, js::hypot(&[x - ax - bx * share, y - ay - by * share]));
    }
    best
}

impl World {
    /// Where a target stands (`posOf`), as attack slots read it.
    pub(crate) fn mark(&self, target: u32) -> Mark {
        let squad = self.squad(target);
        let unit = match squad {
            Some(squad) => squad.fighters.first().and_then(|&first| self.place_of(first)),
            None => self.place_of(target),
        };
        if let Some(place) = unit {
            let unit = &self.units[place];
            let (x, y, heading, hit_radius) = (unit.x, unit.y, unit.heading, unit.hit_radius);
            return Mark { x, y, heading, hit_radius, going: going_at(unit), unit: Some(place) };
        }
        squad.map_or(
            Mark { x: f64::NAN, y: f64::NAN, heading: f64::NAN, hit_radius: f64::NAN, going: 0.0, unit: None },
            |squad| Mark {
                x: squad.x,
                y: squad.y,
                heading: squad.heading,
                hit_radius: f64::NAN,
                going: 0.0,
                unit: None,
            },
        )
    }

    /// Where a target is expected some seconds on (`leadPoint` on what it names): a squadron with no fighter stands
    /// still, its courses worked out all the same, as the reference asks the path finder for its course.
    pub(crate) fn lead_of(&mut self, target: u32, seconds: f64) -> [f64; 2] {
        let mark = self.mark(target);
        if js::max(0.0, or_zero(seconds)) <= 0.0 {
            return [mark.x, mark.y];
        }
        match mark.unit {
            Some(place) => {
                let course = if self.units[place].is_fighter { None } else { self.course_of(place) };
                crate::orders::lead_point(&self.units[place], course.as_ref(), self.time, seconds)
            }
            None => {
                self.courses();
                [mark.x, mark.y]
            }
        }
    }

    fn attacker(&self, database: &Database, occupation: Occupation, place: usize) -> Attacker {
        let unit = &self.units[place];
        let kind = database.types.at(unit.kind);
        let number = |key: &str| kind.as_ref().map_or(0.0, |kind| number_or(kind, key, 0.0));
        let longest = number("Targeting_Max_Attack_Distance");
        let longest = if truthy(longest) { longest } else { or_zero(unit.max_range) };
        let body = self.body(database, Mover::Unit(place));
        Attacker { place, body, room: occupation.of(&body), longest, least: number("Targeting_Min_Attack_Distance") }
    }

    /// The units that could block a spot of a group's: live, not of the group, and neither fighters, build pads nor
    /// a field put down as an object (`fieldProp`: a structure that is an asteroid field, nebula or ion storm).
    fn blockers(&self, database: &Database, group: &[usize]) -> Vec<usize> {
        let field = |kind: usize| {
            database.types.at(kind).is_some_and(|kind| {
                ["Is_Asteroid_Field", "Is_Nebula", "Is_Ion_Storm"].iter().any(|key| kind.bool(key).unwrap_or(false))
            })
        };
        (0..self.units.len())
            .filter(|place| {
                let unit = &self.units[*place];
                !unit.dead
                    && !group.contains(place)
                    && !unit.is_fighter
                    && !unit.is_pad
                    && !(unit.is_structure && field(unit.kind))
            })
            .collect()
    }

    /// When a layer of a group meets its target (`meetTime`): the soonest one of them could catch it going as it goes,
    /// less the share of the way the layer's shortest reach saves; 0 where none could, and where it is within reach.
    fn meet_time(ships: &[Attacker], mark: &Mark) -> f64 {
        let heading = or_zero(mark.heading);
        let (vx, vy) = (libm::cos(heading) * mark.going, libm::sin(heading) * mark.going);
        let edge = or_zero(mark.hit_radius);
        let reach = ships.iter().fold(f64::INFINITY, |reach, ship| js::min(reach, ship.reach(edge)));
        let mut best: Option<f64> = None;
        for ship in ships {
            let (dx, dy) = (mark.x - ship.body.x, mark.y - ship.body.y);
            let speed = or_zero(ship.body.max_speed);
            let a = vx * vx + vy * vy - speed * speed;
            let b = 2.0 * (vx * dx + vy * dy);
            let gap = dx * dx + dy * dy;
            let time = if libm::fabs(a) < 1e-4 {
                if !truthy(b) {
                    continue;
                }
                -gap / b
            } else {
                let disc = b * b - 4.0 * a * gap;
                if disc < 0.0 {
                    continue;
                }
                let first = (-b - libm::sqrt(disc)) / (2.0 * a);
                let second = (-b + libm::sqrt(disc)) / (2.0 * a);
                let (low, high) = (js::min(first, second), js::max(first, second));
                if high < 0.0 {
                    continue;
                }
                if low > 0.0 { low } else { high }
            };
            if time >= 0.0 && best.is_none_or(|best| time < best) {
                best = Some(time);
                let distance = libm::sqrt(gap);
                if time > 0.0 {
                    best = Some(if reach <= distance { js::max(0.0, time - reach * time / distance) } else { 0.0 });
                }
            }
        }
        best.unwrap_or(0.0)
    }

    /// The spots of other attacks on the same target in the layer (`spotsHeldAgainst`): each live ship not of the
    /// group with an attack on it and an offset holds its offset from where the target will be, by its room.
    fn spots_held_against(&self, target: u32, at: [f64; 2], layer: u32, slotting: &Slotting) -> Vec<[f64; 3]> {
        let mut spots = Vec::new();
        for (place, other) in self.units.iter().enumerate() {
            let order = other.order;
            if other.dead
                || slotting.group.contains(&place)
                || other.layer != layer
                || order.kind != OrderKind::Attack
                || order.target != Some(target)
            {
                continue;
            }
            if let Some([x, y]) = order.offset {
                spots.push([at[0] + x, at[1] + y, slotting.occupation.of_unit(other)]);
            }
        }
        spots
    }

    /// Whether a unit blocks a spot of the room `r` (`blocks`): a structure within reach of it, its radius and the
    /// room given round structures counted (that across the way more than along); else a ship of the same layer on
    /// a course that comes within its reach of the spot, or, without a course, within its room.
    fn blocks(&mut self, slotting: &mut Slotting, ship: &Attacker, [x, y]: [f64; 2], room: f64, place: usize) -> bool {
        let other = &self.units[place];
        let (dx, dy) = (x - other.x, y - other.y);
        let distance = js::hypot(&[dx, dy]);
        if other.is_structure {
            let own = [other.radius, other.hit_radius].into_iter().find(|&radius| truthy(radius)).unwrap_or(0.0);
            let lean =
                if distance > 0.0 { slotting.bonus * ((dy / distance) * (dy / distance)) } else { slotting.bonus };
            return distance < room + own + lean;
        }
        if other.layer != ship.body.layer {
            return false;
        }
        let (id, own) = (u64::from(other.id), slotting.occupation.of_unit(other));
        let courses = slotting.courses.get_or_insert_with(|| self.courses());
        if let Some(track) = courses.iter().find(|track| track.id == id) {
            if x + room + 1e-6 < track.low[0]
                || x - room - 1e-6 > track.high[0]
                || y + room + 1e-6 < track.low[1]
                || y - room - 1e-6 > track.high[1]
            {
                return false;
            }
            return near_path(track, [x, y]) < room + track.extent.radius;
        }
        distance < room + own
    }

    /// Whether a spot is free for a ship near where its target will be (`free`, `obstacleAt`): within the map, clear
    /// of the spots taken, and blocked by no unit nor field.
    fn free(
        &mut self,
        slotting: &mut Slotting,
        taken: &[[f64; 3]],
        ship: &Attacker,
        at: [f64; 2],
        room: f64,
        target: [f64; 2],
    ) -> bool {
        let [x, y] = at;
        let within = x >= self.min[0] && x <= self.max[0] && y >= self.min[1] && y <= self.max[1];
        if !within || !taken.iter().all(|&[ox, oy, or]| js::hypot(&[x - ox, y - oy]) >= room + or) {
            return false;
        }
        for index in 0..slotting.blockers.len() {
            if self.blocks(slotting, ship, at, room, slotting.blockers[index]) {
                return false;
            }
        }
        !self.field_blocks(ship.place, slotting.through, at, room, target)
    }
    /// Sets out ships in a ring about where the target will be (`ring`), `d` in from it (behind it where below 0):
    /// the ring at the least reach of the ships at most and their least attack distance at least, the middle ship
    /// first, on the free spot nearest the ships' way round, then those to each side in turn, each as near the last
    /// as their rooms let, every spot within the bound of the turn their sizes take. It fails where the ring would go
    /// beyond their reach behind the target, or a ship finds no spot within the bound.
    #[expect(clippy::too_many_arguments, reason = "the reference's own arguments")]
    fn ring(
        &mut self,
        slotting: &mut Slotting,
        ships: &[Attacker],
        [tx, ty]: [f64; 2],
        edge: f64,
        [cx, cy]: [f64; 2],
        depth: f64,
        mut taken: Vec<[f64; 3]>,
    ) -> Ring {
        let count = ships.len();
        let rooms: Vec<f64> = ships.iter().map(|ship| ship.room).collect();
        let least_reach = 0.9 * ships.iter().fold(f64::INFINITY, |least, ship| js::min(least, ship.reach(edge)));
        let widest = rooms.iter().fold(f64::NEG_INFINITY, |widest, &room| js::max(widest, room));
        let nearest = ships.iter().fold(f64::NEG_INFINITY, |nearest, ship| js::max(nearest, ship.too_close(edge)));
        let mut inner = depth - widest;
        if libm::fabs(inner) < widest {
            inner = -widest;
        }
        if inner < -least_reach {
            return Ring::failed(None);
        }
        let mut radius = js::min(inner, least_reach);
        if libm::fabs(radius) < nearest {
            radius = if radius < 0.0 { -nearest } else { nearest };
        }
        let sign = if radius < 0.0 { -1.0 } else { 1.0 };
        let span = libm::fabs(radius);
        let (mut ux, mut uy) = (cx - tx, cy - ty);
        let length = js::hypot(&[ux, uy]);
        (ux, uy) = if length < 1e-3 { (1.0, 0.0) } else { (ux / length, uy / length) };
        let at = |turn: f64| {
            let (cos, sin) = (libm::cos(turn), libm::sin(turn));
            [tx + (cos * ux - sin * uy) * radius, ty + (sin * ux + cos * uy) * radius]
        };
        let out = if libm::fabs(radius - widest) < widest { -widest } else { radius - widest };
        let (dx, dy) = (-ux, -uy);
        let (px, py) = (-dy, dx);
        let keys: Vec<f64> = ships
            .iter()
            .map(|ship| {
                let off = ship.body.heading - libm::atan2(dy, dx);
                let mut turn = libm::atan2(libm::sin(off), libm::cos(off));
                if turn > HALF_TURN / 2.0 {
                    turn -= HALF_TURN;
                } else if turn < -HALF_TURN / 2.0 {
                    turn += HALF_TURN;
                }
                let swept = (1.0 - libm::cos(turn)) * ship.sweep();
                (ship.body.x - cx) * px + (ship.body.y - cy) * py + if turn > 0.0 { -swept } else { swept }
            })
            .collect();
        let mut order: Vec<usize> = (0..count).collect();
        js::sort_by(&mut order, |&first, &second| keys[second] - keys[first]);
        let mut centre = 0.0;
        for step in 0..=45_u32 {
            let side = if step & 1 == 1 { 1.0 } else { -1.0 };
            let turn = side * f64::from(step.div_ceil(2)) * 4.0 * DEGREE;
            if self.free(slotting, &taken, &ships[order[0]], at(turn), rooms[order[0]], [tx, ty]) {
                centre = turn;
                break;
            }
        }
        let middle = count >> 1;
        let (mut left, mut right) = (0.0, 0.0);
        for (rank, &index) in order.iter().enumerate() {
            if rank < middle {
                left += 2.04 * rooms[index];
            } else if rank > middle {
                right += 2.04 * rooms[index];
            }
        }
        let half = |chord: f64| {
            if chord >= 2.0 * span {
                HALF_TURN
            } else {
                libm::acos(libm::sqrt(js::max(0.0, radius * radius - chord * chord / 4.0)) / span)
            }
        };
        let first_turn = centre + sign * half(0.5 * (left - right));
        let bound = js::min(libm::fabs(libm::atan2(left + right + rooms[order[middle]], span)), HALF_TURN / 2.0);
        let beyond = |turn: f64| libm::fabs(turn - centre) >= bound;
        let mut places: Vec<(Attacker, [f64; 2])> = Vec::new();
        let mut put = |world: &mut Self, rank: usize, turn: f64, taken: &mut Vec<[f64; 3]>| {
            let index = order[rank];
            let spot = at(turn);
            if !world.free(slotting, taken, &ships[index], spot, rooms[index], [tx, ty]) {
                return false;
            }
            match places.iter_mut().find(|(ship, _)| ship.place == ships[index].place) {
                Some(entry) => entry.1 = spot,
                None => places.push((ships[index], spot)),
            }
            taken.push([spot[0], spot[1], rooms[index]]);
            true
        };
        // Where the bound is not a number the reference turns round the ring until a spot is free, for ever where
        // none is; the port stops once it has looked at every spot ten times over.
        let endless = |tries: usize| bound.is_nan() && tries > RING_TRIES;
        let mut turn = first_turn;
        let mut tries = 0;
        while !put(self, middle, turn, &mut taken) {
            turn = if turn > 0.0 {
                -turn
            } else if turn < 0.0 {
                -turn + 5.0 * DEGREE
            } else {
                5.0 * DEGREE
            };
            tries += 1;
            if beyond(turn) || endless(tries) {
                return Ring::failed(Some(out));
            }
        }
        let mid = turn;
        for way in [-1.0, 1.0] {
            turn = mid;
            let mut rank = middle;
            loop {
                let next = if way < 0.0 { rank.checked_sub(1) } else { Some(rank + 1).filter(|&next| next < count) };
                let Some(next) = next else { break };
                turn += way * sign * 2.0 * half(1.02 * (rooms[order[rank]] + rooms[order[next]]));
                let mut tries = 0;
                while !put(self, next, turn, &mut taken) {
                    turn += way * sign * 5.0 * DEGREE;
                    tries += 1;
                    if beyond(turn) || endless(tries) {
                        return Ring::failed(Some(out));
                    }
                }
                if beyond(turn) {
                    return Ring::failed(Some(out));
                }
                rank = next;
            }
        }
        Ring { ok: true, places, out: Some(out) }
    }

    /// Where each ship of a group sent at a target stands off it, by place (`attackSlots`): see the module. A ship
    /// within reach of the target keeps its offset from where the target will be and sets off now; the rest go at the
    /// share of their speed their travel time takes of the longest (or of `longest` where given), the room's idle
    /// movement speed at least, and set off in turn, the furthest from the target first.
    pub(crate) fn attack_slots(
        &mut self,
        database: &Database,
        ships: &[usize],
        target: u32,
        through: u32,
        longest: Option<f64>,
    ) -> Vec<(usize, Slot)> {
        let mut slots = Vec::new();
        if ships.is_empty() {
            return slots;
        }
        let constants = database.constants();
        let occupation = Occupation::read(&constants);
        let every = number_or(&constants, "SpacePathfindFrameDelayDelta", 2.0) / 30.0;
        let floor = number_or(&constants, "SpaceIdleMovementSpeed", 0.0);
        let bonus = number_or(&constants, "SpaceStaticObstacleAvoidanceBonusDistance", 0.0);
        let now = self.time;
        let attackers: Vec<Attacker> = ships.iter().map(|&place| self.attacker(database, occupation, place)).collect();
        let blockers = self.blockers(database, ships);
        let mut slotting = Slotting { group: ships.to_vec(), through, blockers, courses: None, bonus, occupation };
        let mark = self.mark(target);
        let eta = |ship: &Attacker| travel_time(&ship.body, [mark.x, mark.y]);
        let longest =
            longest.unwrap_or_else(|| attackers.iter().fold(0.0, |longest, ship| js::max(longest, eta(ship))));
        let pace = |ship: &Attacker| {
            if longest > 0.0 {
                js::max(floor / js::max(1.0, ship.body.max_speed), js::min(1.0, eta(ship) / longest))
            } else {
                1.0
            }
        };
        let mut layers: Vec<(u32, Vec<Attacker>)> = Vec::new();
        for ship in &attackers {
            match layers.iter_mut().find(|(layer, _)| *layer == ship.body.layer) {
                Some((_, list)) => list.push(*ship),
                None => layers.push((ship.body.layer, vec![*ship])),
            }
        }
        for (layer, list) in &layers {
            let meet = Self::meet_time(list, &self.mark(target));
            let lead = self.lead_of(target, meet);
            let now_at = self.mark(target);
            let (edge, meet_at) = (or_zero(now_at.hit_radius), now + meet);
            let count = list.len() as f64;
            let cx = list.iter().fold(0.0, |sum, ship| sum + ship.body.x) / count;
            let cy = list.iter().fold(0.0, |sum, ship| sum + ship.body.y) / count;
            let (mut ax, mut ay) = (cx - lead[0], cy - lead[1]);
            let length = js::hypot(&[ax, ay]);
            (ax, ay) = if length < 1e-3 { (1.0, 0.0) } else { (ax / length, ay / length) };
            let ahead = |ship: &Attacker, way: f64| (ship.body.x - cx) * ax * way + (ship.body.y - cy) * ay * way;
            let mut order = list.clone();
            js::sort_by(&mut order, |first, second| ahead(second, 1.0) - ahead(first, 1.0));
            let mut taken = self.spots_held_against(target, lead, *layer, &slotting);
            let mut rest = Vec::new();
            for ship in order {
                let distance = js::hypot(&[ship.body.x - now_at.x, ship.body.y - now_at.y]);
                if distance <= ship.reach(edge) && distance > ship.too_close(edge) {
                    let offset = [ship.body.x - lead[0], ship.body.y - lead[1]];
                    set(&mut slots, ship.place, Slot { offset, pace: None, meet_at, start_at: now });
                    taken.push([ship.body.x, ship.body.y, ship.room]);
                } else {
                    rest.push(ship);
                }
            }
            let (mut depth, mut best) = (100_000.0, 0.0);
            let mut placed: Vec<Attacker> = Vec::new();
            while !rest.is_empty() {
                let (mut most, mut sum, mut limit) = (0, 0.0, f64::INFINITY);
                for ship in &rest {
                    sum += ship.room;
                    limit = js::min(limit, js::min(0.9 * ship.reach(edge), libm::fabs(depth)));
                    if sum <= HALF_TURN * limit {
                        most += 1;
                    } else {
                        break;
                    }
                }
                let (mut low, mut high) = (1, usize::min(most, rest.len()));
                let (mut got, mut fitted, mut last_out, mut first) = (None, 0, None, true);
                while low <= high {
                    let middle = if first { high } else { (low + high) >> 1 };
                    first = false;
                    let ring = self.ring(&mut slotting, &rest[..middle], lead, edge, [cx, cy], depth, taken.clone());
                    if ring.ok {
                        (got, fitted, low) = (Some(ring), middle, middle + 1);
                    } else {
                        (last_out, high) = (ring.out, middle - 1);
                    }
                }
                match got.filter(|_| fitted > 0) {
                    None => {
                        let next = last_out.unwrap_or(depth) - 200.0;
                        depth = if next < depth { next } else { depth - 200.0 };
                    }
                    Some(ring) => {
                        for (ship, [x, y]) in ring.places {
                            let offset = [x - lead[0], y - lead[1]];
                            set(
                                &mut slots,
                                ship.place,
                                Slot { offset, pace: Some(pace(&ship)), meet_at, start_at: now },
                            );
                            placed.push(ship);
                            taken.push([x, y, ship.room]);
                        }
                        rest.drain(..fitted);
                        depth = ring.out.unwrap_or(f64::NAN);
                    }
                }
                best = js::max(best, depth);
                if depth < -best && !rest.is_empty() {
                    break;
                }
            }
            js::sort_by(&mut placed, |first, second| ahead(second, -1.0) - ahead(first, -1.0));
            for (rank, ship) in placed.iter().enumerate() {
                if let Some((_, slot)) = slots.iter_mut().find(|(at, _)| *at == ship.place) {
                    slot.start_at = now + rank as f64 * every;
                }
            }
        }
        slots
    }
}
