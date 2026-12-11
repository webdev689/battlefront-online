//! The galactic AI's network of routes (`galacticnetwork.js`): the jumps' lengths between planets, each side's
//! weights on the planets its enemies hold in strength, and its cheapest paths over the planets it may use.

use galaxy::{Galaxy, given};
use indexmap::IndexMap;
use xml::{CampaignData, Database};

use crate::forces::{GalacticForces, Side};

/// A cost no path reaches (`INF`).
const UNREACHED: u32 = u32::MAX;

/// The jump lengths between planets (`edges`), from row to column, in tenths of a unit, at most 65,535 (kept to 16
/// bits), or -1 where there is no jump: along a trade route (the last named for the pair) its length over its
/// HS_Speed_Factor (1 where none), else where within MaximumFleetMovementDistance (100 where none). The second
/// planet's height is raised by the first's type's Layer_Z_Adjust.
fn edges(database: &Database, campaign: &CampaignData, galaxy: &Galaxy) -> Vec<i32> {
    let count = galaxy.planets.len();
    let radius = database.constants().num("MaximumFleetMovementDistance").unwrap_or(100.0);
    let mut routes: IndexMap<(usize, usize), usize> = IndexMap::new();
    for route in &galaxy.routes {
        routes.insert((route.a, route.b), route.kind);
        routes.insert((route.b, route.a), route.kind);
    }
    let mut lengths = vec![-1; count * count];
    for (from, a) in galaxy.planets.iter().enumerate() {
        let raise = database.types.at(a.kind).and_then(|kind| kind.num("Layer_Z_Adjust")).unwrap_or(0.0);
        for (to, b) in galaxy.planets.iter().enumerate().filter(|&(to, _)| to != from) {
            let mut length = js::hypot(&[b.pos[0] - a.pos[0], b.pos[1] - a.pos[1], b.pos[2] + raise - a.pos[2]]);
            match routes.get(&(from, to)) {
                Some(&kind) => {
                    length /= campaign.routes.at(kind).and_then(|kind| kind.num("HS_Speed_Factor")).unwrap_or(1.0)
                }
                None if length > radius => continue,
                None => {}
            }
            lengths[from * count + to] = js::to_int32((length * 10.0).trunc()) & 65535;
        }
    }
    lengths
}

/// The cheapest paths from one planet (`routeRow`): each planet's cost and the planet before it on the way, or -1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub cost: Vec<u32>,
    pub previous: Vec<i64>,
}

/// One side's network (`matrix`): when it was made, the planets it may use, each planet's weight (the enemies' power
/// there over 100, made whole, in the upper 16 bits), the jumps' lengths, and the rows worked out so far.
#[derive(Debug, Clone, PartialEq)]
pub struct Matrix {
    pub time: f64,
    pub usable: Vec<bool>,
    pub weight: Vec<i32>,
    pub lengths: Vec<i32>,
    rows: IndexMap<usize, Row>,
}

impl Matrix {
    fn count(&self) -> usize {
        self.usable.len()
    }

    /// The cheapest paths from a planet over the usable planets (Dijkstra's search, ties to the lower planet), each
    /// step costing the length of the jump and the weight of the planet entered, at most `u32::MAX - 1`.
    pub fn row(&mut self, from: usize) -> &Row {
        if !self.rows.contains_key(&from) {
            let row = self.work_out(from);
            self.rows.insert(from, row);
        }
        &self.rows[&from]
    }

    fn work_out(&self, from: usize) -> Row {
        let count = self.count();
        let mut row = Row { cost: vec![UNREACHED; count], previous: vec![-1; count] };
        if from >= count {
            return row;
        }
        row.cost[from] = 0;
        if !self.usable[from] {
            return row;
        }
        let mut best = vec![f64::INFINITY; count];
        let mut done = vec![false; count];
        best[from] = 0.0;
        loop {
            let mut next: Option<usize> = None;
            for at in 0..count {
                if !done[at]
                    && self.usable[at]
                    && best[at] < f64::INFINITY
                    && next.is_none_or(|next| best[at] < best[next])
                {
                    next = Some(at);
                }
            }
            let Some(at) = next else { break };
            done[at] = true;
            for to in (0..count).filter(|&to| !done[to] && self.usable[to]) {
                let length = self.lengths[at * count + to];
                if length < 0 {
                    continue;
                }
                let value = best[at] + f64::from(self.weight[to].wrapping_add(length) as u32);
                if value < best[to] {
                    best[to] = value;
                    row.previous[to] = at as i64;
                }
            }
        }
        for to in (0..count).filter(|&to| to != from && best[to] < f64::INFINITY) {
            row.cost[to] = if best[to] >= f64::from(UNREACHED) { UNREACHED - 1 } else { best[to] as u32 };
        }
        row
    }
}

/// Each side's network, by faction as named (`GalacticNetwork`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GalacticNetwork {
    cache: IndexMap<String, Matrix>,
}

/// What a network is made from: the database, the campaign's data, the galaxy and the AI's picture of its forces.
#[derive(Debug, Clone, Copy)]
pub struct Seen<'a> {
    pub database: &'a Database,
    pub campaign: &'a CampaignData,
    pub galaxy: &'a Galaxy,
    pub forces: &'a GalacticForces,
}

impl GalacticNetwork {
    /// A side's network (`matrix`): kept for 3 seconds of game time, then made again. A planet may be used where it is
    /// not in the background, destroyed or restricted, and planets reveal themselves, it is revealed or humans play.
    /// Its weight counts the enemies' power in space there, and a station whose owner (its own, else the planet's) is
    /// an enemy by its AI_Combat_Power.
    pub fn matrix(&mut self, seen: Seen<'_>, faction: &str) -> &mut Matrix {
        let Seen { database, campaign, galaxy, forces } = seen;
        let fresh = self.cache.get(faction).is_some_and(|old| galaxy.time - old.time < 3.0);
        if !fresh {
            let usable = galaxy.planets.iter().map(|planet| {
                let seen = galaxy.auto_reveal != Some(false) || planet.revealed || galaxy.humans.is_some();
                !planet.background && !planet.destroyed && !planet.restricted && seen
            });
            let enemies = Side { owner: Some(faction), friendly: false };
            let weight = galaxy.planets.iter().enumerate().map(|(at, planet)| {
                let mut power = forces.total(database, galaxy, enemies, true, &[], Some(at));
                if let Some(station) = planet.station {
                    let owner = given(planet.station_owner.as_deref()).or(planet.owner.as_deref());
                    if forces.related(database, galaxy, Some(faction), owner, false) {
                        power += database.types.at(station).and_then(|kind| kind.num("AI_Combat_Power")).unwrap_or(0.0);
                    }
                }
                js::to_int32((power / 100.0).trunc()).wrapping_shl(16)
            });
            let matrix = Matrix {
                time: galaxy.time,
                usable: usable.collect(),
                weight: weight.collect(),
                lengths: edges(database, campaign, galaxy),
                rows: IndexMap::new(),
            };
            self.cache.insert(faction.to_owned(), matrix);
        }
        self.cache.get_mut(faction).unwrap_or_else(|| unreachable!("the side's network was just kept"))
    }

    /// The planets along a side's cheapest path between two (`path`), both ends with them; none where the side has no
    /// AI, either end is missing, or the path cannot be followed back within the planets' count.
    pub fn path(
        &mut self,
        seen: Seen<'_>,
        controller: Option<&str>,
        from: Option<usize>,
        to: Option<usize>,
    ) -> Vec<usize> {
        let (Some(faction), Some(from), Some(to)) = (controller, from, to) else { return Vec::new() };
        if from == to {
            return vec![from, to];
        }
        let matrix = self.matrix(seen, faction);
        let count = matrix.count();
        let previous = &matrix.row(from).previous;
        let mut path = vec![to];
        let mut at = to;
        while at != from {
            let Some(&before) = previous.get(at) else { return Vec::new() };
            if before < 0 || path.len() > count {
                return Vec::new();
            }
            at = before as usize;
            path.insert(0, at);
        }
        path
    }
}
