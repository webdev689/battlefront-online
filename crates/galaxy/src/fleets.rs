//! Fleets in hyperspace (`fleets.js`): their speed, the path search between planets, orders to move, jumps under way,
//! arrivals, and the bribes and piracy that go with them. The AI's route filter (`airoute.js`) is the AI's, behind
//! [`AiRoutes`].

use core::cmp::Ordering;

use js::hypot;
use xml::{CampaignData, Database};

use crate::bribe::{BribeRun, bribe_run, can_bribe, hud_quote, human_penalty, pass_by_bribe, pay_bribes};
use crate::forces::is_human_faction;
use crate::record::{Fleet, GalacticUnit, Galaxy, Leg, Planet, given};
use crate::relation::conflict_at;

/// The galaxy's steps a second (`LOGIC_FPS`).
pub const LOGIC_FPS: f64 = 30.0;

/// The AI's route filter (`airoute.js`'s `aiRoute` and `hopBlocked`), which comes with the AI.
pub trait AiRoutes {
    /// What a fleet moving in an AI status pays to enter a planet from another, or none where it may not.
    fn penalty(&self, galaxy: &Galaxy, fleet: usize, status: i32, entering: (usize, bool, usize)) -> Option<f64>;
    /// Whether the AI holds a fleet back from its first hop.
    fn hop_blocked(&self, galaxy: &Galaxy, fleet: usize, hop: (usize, usize), status: i32) -> bool;
}

/// The slowest hyperspace speed among a fleet's units, a squadron's by its members (`hyperspaceSpeed`); 1 for a unit
/// that names none, 0 for a fleet with none in hyperspace.
#[must_use]
pub fn hyperspace_speed(database: &Database, units: &[GalacticUnit]) -> f64 {
    let mut lowest = f64::INFINITY;
    let mut take = |kind: usize| {
        let Some(object) = database.types.at(kind) else { return };
        if object.bool("Hyperspace") != Some(true) {
            return;
        }
        lowest = js::min(lowest, object.num("Hyperspace_Speed").unwrap_or(1.0));
    };
    for unit in units {
        let Some(object) = database.types.at(unit.kind) else { continue };
        if object.tag() == "Squadron" {
            for member in object.list("Squadron_Units").into_iter().filter_map(|name| database.object_type(name)) {
                take(member.place());
            }
        } else {
            take(unit.kind);
        }
    }
    if lowest.is_finite() { lowest } else { 0.0 }
}

/// How far a fleet jumps in a step (`baseSpeed`): its hyperspace speed, its units' least speed scale, its faction's
/// Hyperspace_Speed_Factor (0.07 where none) and Object_Max_Speed_Multiplier_Galactic (5 where none).
#[must_use]
pub fn base_speed(database: &Database, fleet: &Fleet) -> f64 {
    let scale = fleet.units.iter().fold(1.0, |least, unit| js::min(least, unit.speed_scale.unwrap_or(1.0)));
    let faction = given(fleet.owner.as_deref()).and_then(|owner| database.faction(owner));
    let factor = faction.map_or(0.07, |faction| faction.num("Hyperspace_Speed_Factor").unwrap_or(0.07));
    let galactic = database.constants().num("Object_Max_Speed_Multiplier_Galactic").unwrap_or(5.0);
    hyperspace_speed(database, &fleet.units) * scale * factor * galactic
}

/// How much faster a jump goes (`legFactor`): along a trade route by its HS_Speed_Factor, and between two corrupted
/// planets by Corruption_Hyperspace_Bonus for a faction that benefits; the larger, at least 1.
#[must_use]
pub fn leg_factor(
    galaxy: &Galaxy,
    data: (&Database, &CampaignData),
    (a, b): (usize, usize),
    owner: Option<&str>,
) -> f64 {
    let (database, campaign) = data;
    let mut factor: f64 = 1.0;
    let route = galaxy.routes.iter().find(|route| (route.a == a && route.b == b) || (route.a == b && route.b == a));
    if let Some(route) = route {
        factor =
            js::max(factor, campaign.routes.at(route.kind).and_then(|kind| kind.num("HS_Speed_Factor")).unwrap_or(1.0));
    }
    let corrupted = |planet: usize| galaxy.planets[planet].current_corruption.unwrap_or(-1) != -1;
    if given(owner).is_some() && can_bribe(database, owner) && corrupted(a) && corrupted(b) {
        factor = js::max(factor, database.constants().num("Corruption_Hyperspace_Bonus").unwrap_or(1.0));
    }
    factor
}

/// The fastest trade route's speed factor, at least 1, which keeps the path search's estimate below every cost.
fn route_factor(galaxy: &Galaxy, campaign: &CampaignData) -> f64 {
    let mut factor: f64 = 1.0;
    for link in galaxy.links.iter().flatten() {
        if let Some(route) = link.route {
            let speed = campaign
                .routes
                .at(galaxy.routes[route].kind)
                .and_then(|kind| kind.num("HS_Speed_Factor"))
                .unwrap_or(1.0);
            factor = js::max(factor, if speed == 0.0 { 1.0 } else { speed });
        }
    }
    factor
}

/// Whether a planet may be entered (`canEnter`), and what entering it costs more, or none where it may not
/// (`penalty`), each told whether the planet is the target; the penalty also where the fleet comes from.
pub struct PathRules<'a> {
    pub can_enter: Option<CanEnter<'a>>,
    pub penalty: Option<Penalty<'a>>,
}

/// Whether a planet may be entered, told whether it is the target.
pub type CanEnter<'a> = &'a dyn Fn(&Planet, bool) -> bool;
/// What entering a planet costs more, told whether it is the target and where the fleet comes from.
pub type Penalty<'a> = &'a dyn Fn(&Planet, bool, &Planet) -> Option<f64>;

impl core::fmt::Debug for PathRules<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.debug_struct("PathRules").finish_non_exhaustive()
    }
}

/// The cheapest path between two planets along the galaxy's links (`findPath`): an A* search, its estimate the
/// straight distance over the fastest route, its open list a binary heap ordered as the reference's. The planets
/// after the start, none where the start is the goal, or nothing where none is open.
#[must_use]
pub fn find_path(
    galaxy: &Galaxy,
    campaign: &CampaignData,
    (from, to): (usize, usize),
    route: &PathRules<'_>,
) -> Option<Vec<usize>> {
    if from == to {
        return Some(Vec::new());
    }
    let planets = &galaxy.planets;
    let count = planets.len();
    let (mut cost, mut estimate) = (vec![f64::INFINITY; count], vec![0.0; count]);
    let (mut previous, mut state, mut slot) = (vec![usize::MAX; count], vec![0_u8; count], vec![0_usize; count]);
    let mut heap: Vec<usize> = Vec::new();
    let goal = planets[to].pos;
    let factor = route_factor(galaxy, campaign);
    let heuristic = |at: usize| {
        let place = planets[at].pos;
        hypot(&[place[0] - goal[0], place[1] - goal[1], place[2] - goal[2]]) / factor
    };
    cost[from] = 0.0;
    estimate[from] = heuristic(from);
    state[from] = 1;
    heap.push(from);
    while !heap.is_empty() {
        let current = heap[0];
        let last = heap.pop().expect("not empty");
        if !heap.is_empty() {
            heap[0] = last;
            slot[last] = 0;
            down(&mut heap, &mut slot, &estimate, 0);
        }
        state[current] = 2;
        if current == to {
            let mut path = Vec::new();
            let mut at = to;
            while at != from {
                path.insert(0, at);
                at = previous[at];
            }
            return Some(path);
        }
        for link in &galaxy.links[current] {
            let next = link.to;
            if state[next] == 2 {
                continue;
            }
            let target = next == to;
            if route.can_enter.is_some_and(|can_enter| !can_enter(&planets[next], target)) {
                continue;
            }
            let extra = match route.penalty {
                Some(penalty) => match penalty(&planets[next], target, &planets[current]) {
                    Some(extra) => extra,
                    None => continue,
                },
                None => 0.0,
            };
            let reached = cost[current] + link.cost + extra;
            if reached.is_nan() || reached >= cost[next] {
                continue;
            }
            cost[next] = reached;
            estimate[next] = reached + heuristic(next);
            previous[next] = current;
            if state[next] == 1 {
                let at = slot[next];
                up(&mut heap, &mut slot, &estimate, at);
            } else {
                state[next] = 1;
                heap.push(next);
                let end = heap.len() - 1;
                up(&mut heap, &mut slot, &estimate, end);
            }
        }
    }
    None
}

fn up(heap: &mut [usize], slot: &mut [usize], estimate: &[f64], mut at: usize) {
    let item = heap[at];
    while at > 0 {
        let parent = (at - 1) >> 1;
        if estimate[item].partial_cmp(&estimate[heap[parent]]) != Some(Ordering::Less) {
            break;
        }
        heap[at] = heap[parent];
        slot[heap[at]] = at;
        at = parent;
    }
    heap[at] = item;
    slot[item] = at;
}

fn down(heap: &mut [usize], slot: &mut [usize], estimate: &[f64], mut at: usize) {
    let item = heap[at];
    let size = heap.len();
    loop {
        let mut child = 2 * at + 1;
        if child >= size {
            break;
        }
        if child + 1 < size && estimate[heap[child + 1]] < estimate[heap[child]] {
            child += 1;
        }
        if estimate[heap[child]].partial_cmp(&estimate[item]) != Some(Ordering::Less) {
            break;
        }
        heap[at] = heap[child];
        slot[heap[at]] = at;
        at = child;
    }
    heap[at] = item;
    slot[item] = at;
}

/// Whether a planet stops a fleet passing through: it meets an enemy there (`blocks`).
#[must_use]
pub fn blocks(galaxy: &Galaxy, database: &Database, planet: usize, owner: Option<&str>, fleet: Option<usize>) -> bool {
    conflict_at(galaxy, database, planet, owner, fleet)
}

/// The slot a fleet takes arriving at a planet (`arrivalSlot`): the one it left from, else 1, 2 or 0, the first not
/// held by another of its owner's fleets there.
#[must_use]
pub fn arrival_slot(galaxy: &Galaxy, fleet: usize, planet: usize) -> u32 {
    let mover = &galaxy.fleets[fleet];
    let same = |a: Option<&str>, b: Option<&str>| a.unwrap_or("").to_uppercase() == b.unwrap_or("").to_uppercase();
    let here = i64::try_from(planet).expect("few planets");
    let taken: Vec<u32> = galaxy
        .fleets
        .iter()
        .enumerate()
        .filter(|(place, other)| {
            *place != fleet
                && other.leg.is_none()
                && other.planet == here
                && !other.units.is_empty()
                && same(other.owner.as_deref(), mover.owner.as_deref())
        })
        .map(|(_, other)| other.slot.unwrap_or(0))
        .collect();
    [mover.depart_slot.unwrap_or(0), 1, 2, 0].into_iter().find(|slot| *slot <= 2 && !taken.contains(slot)).unwrap_or(0)
}

/// Fleets jumping to a planet that an arriving fleet's owner or the planet's owner sends, pulled into orbit there at
/// once (`pullIn`).
pub fn pull_in(galaxy: &mut Galaxy, planet: usize, arriving: usize) -> Vec<usize> {
    let same = |a: Option<&str>, b: Option<&str>| a.unwrap_or("").to_uppercase() == b.unwrap_or("").to_uppercase();
    let here = i64::try_from(planet).expect("few planets");
    let (mover, holder) = (galaxy.fleets[arriving].owner.clone(), galaxy.planets[planet].owner.clone());
    let mut pulled = Vec::new();
    for other in 0..galaxy.fleets.len() {
        let fleet = &galaxy.fleets[other];
        let ours = same(fleet.owner.as_deref(), mover.as_deref()) || same(fleet.owner.as_deref(), holder.as_deref());
        if other == arriving || fleet.leg.is_none() || fleet.dest != here || !ours {
            continue;
        }
        let slot = fleet.destination_slot.unwrap_or_else(|| arrival_slot(galaxy, other, planet));
        let fleet = &mut galaxy.fleets[other];
        fleet.slot = Some(slot);
        fleet.destination_slot = None;
        fleet.leg = None;
        fleet.path.clear();
        fleet.planet = here;
        pulled.push(other);
    }
    pulled
}

/// What a viewer would pay in bribes to send a fleet to a planet by a human's route (`bribeQuote`).
#[must_use]
pub fn bribe_quote(
    galaxy: &Galaxy,
    data: (&Database, &CampaignData),
    fleet: usize,
    to: usize,
    me: Option<&str>,
) -> f64 {
    let (database, campaign) = data;
    let mover = &galaxy.fleets[fleet];
    let Ok(from) = usize::try_from(mover.planet) else { return 0.0 };
    if from == to {
        return 0.0;
    }
    let penalty = |planet: &Planet, target: bool, _: &Planet| human_penalty(galaxy, database, mover, planet, target);
    let path = find_path(galaxy, campaign, (from, to), &PathRules { can_enter: None, penalty: Some(&penalty) });
    path.filter(|path| !path.is_empty()).map_or(0.0, |path| hud_quote(galaxy, database, mover, &path, me))
}

/// A human's path for a fleet from a planet (`humanPath`).
#[must_use]
pub fn human_path(
    galaxy: &Galaxy,
    data: (&Database, &CampaignData),
    fleet: usize,
    to: usize,
    from: i64,
) -> Option<Vec<usize>> {
    let (database, campaign) = data;
    let from = usize::try_from(from).ok()?;
    let mover = &galaxy.fleets[fleet];
    let penalty = |planet: &Planet, target: bool, _: &Planet| human_penalty(galaxy, database, mover, planet, target);
    find_path(galaxy, campaign, (from, to), &PathRules { can_enter: None, penalty: Some(&penalty) })
}

pub(crate) fn bribe_for(galaxy: &Galaxy, database: &Database, fleet: usize, path: &[usize]) -> BribeRun {
    bribe_run(galaxy, database, &galaxy.fleets[fleet], path, true)
}

pub(crate) fn pay(galaxy: &mut Galaxy, database: &Database, fleet: usize, run: &BribeRun) -> bool {
    let owner = galaxy.fleets[fleet].owner.clone();
    pay_bribes(galaxy, database, owner.as_deref(), run)
}

pub(crate) fn pass(galaxy: &mut Galaxy, database: &Database, fleet: usize, planet: usize) -> bool {
    pass_by_bribe(galaxy, database, fleet, planet)
}

/// Starts a fleet's jump between two planets (`startLeg`): from the edge of the one to the edge of the other, at its
/// speed times the jump's factor.
pub fn start_leg(galaxy: &mut Galaxy, data: (&Database, &CampaignData), fleet: usize, (a, b): (usize, usize)) {
    let (from, to) = (galaxy.planets[a].pos, galaxy.planets[b].pos);
    let radius = |planet: usize| or_zero(galaxy.planets[planet].radius);
    let (from_radius, to_radius) = (radius(a), radius(b));
    let difference = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let length = hypot(&difference);
    let length = if length == 0.0 || length.is_nan() { 1.0 } else { length };
    let dir = difference.map(|axis| axis / length);
    let owner = galaxy.fleets[fleet].owner.clone();
    let speed = base_speed(data.0, &galaxy.fleets[fleet]) * leg_factor(galaxy, data, (a, b), owner.as_deref());
    let leg = Leg {
        a,
        b,
        from: [0, 1, 2].map(|axis| from[axis] + dir[axis] * from_radius),
        to: [0, 1, 2].map(|axis| to[axis] - dir[axis] * to_radius),
        dir,
        speed,
        t: Some(0.0),
    };
    let fleet = &mut galaxy.fleets[fleet];
    fleet.pos = Some(leg.from);
    fleet.leg = Some(leg);
}

fn or_zero(value: f64) -> f64 {
    if value.is_nan() { 0.0 } else { value }
}

/// How many steps a jump takes, at least one (`legFrames`).
#[must_use]
pub fn leg_frames(leg: &Leg) -> f64 {
    let length = hypot(&[leg.to[0] - leg.from[0], leg.to[1] - leg.from[1], leg.to[2] - leg.from[2]]);
    js::max(1.0, (length / leg.speed - 2.0).floor() + 1.0)
}

/// Whether a restricted planet turns back a player's fleet (`barred`): a human's, unless the story lets it in.
pub(crate) fn barred(galaxy: &Galaxy, fleet: usize, to: usize, story_entry: &dyn Fn(usize, usize) -> bool) -> bool {
    let Some(planet) = galaxy.planets.get(to) else { return false };
    if !planet.restricted {
        return false;
    }
    let owner = galaxy.fleets[fleet].owner.as_deref();
    let Some(player) = galaxy.players.iter().find(|player| Some(player.faction.as_str()) == owner) else {
        return false;
    };
    let human = if galaxy.humans.is_some() {
        is_human_faction(galaxy, owner.unwrap_or(""))
    } else {
        given(player.ai.as_deref()).is_none()
    };
    human && !story_entry(fleet, to)
}
