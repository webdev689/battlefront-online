//! Routes between a land map's AI zones (`landzones.js`'s `LandZonePaths`): a search over the zones' links, costed by
//! distance, the links' kinds, the zones' values and the threat in them; and the zones reached from one without
//! crossing a threat.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use js::{hypot, to_int32};
use maps::Zone;

/// A zone's place as the reference marks it for ordering links: the CRC-32 of its x, y and z as 32-bit floats
/// (`crcOf`).
fn place_mark(zone: &Zone) -> u32 {
    let bytes: Vec<u8> = [zone.x, zone.y, zone.z].iter().flat_map(|&value| (value as f32).to_le_bytes()).collect();
    // The reference's CRC of a type's name takes each unit's low byte, so a byte as a character gives the byte's CRC.
    xml::crc32(&bytes.iter().map(|&byte| char::from(byte)).collect::<String>())
}

/// What a zone route weighs (`route`'s options).
pub struct ZoneRouteOptions<'options> {
    /// The threat a zone may hold and be crossed, and how much the threat below it weighs; 10^18 and 1 by default.
    pub threshold: Option<f64>,
    pub weight: Option<f64>,
    /// The kinds a link must have one of to be taken, any by default (-1).
    pub link_mask: Option<f64>,
    /// Each kind of link and how much dearer a link of it is.
    pub link_factors: Vec<(f64, f64)>,
    /// Zone values that make a zone dearer: the value's name, the level counted from and the weight.
    pub hints: Vec<ZoneHint>,
    /// The threat in a zone, by its place among the zones; none by default.
    pub threat: Option<&'options dyn Fn(usize) -> f64>,
}

impl std::fmt::Debug for ZoneRouteOptions<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("ZoneRouteOptions").field("threshold", &self.threshold).finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZoneHint {
    pub name: String,
    pub base: f64,
    pub weight: f64,
}

/// The names every JavaScript object answers to, its own or not: a hint of one of these reads a value that is not a
/// number where the zone has none of its own.
const OBJECT_NAMES: [&str; 12] = [
    "constructor",
    "toString",
    "toLocaleString",
    "valueOf",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "__proto__",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// The zones' links as the searches walk them.
#[derive(Debug, Clone, Default)]
pub struct LandZonePaths {
    /// Each zone's neighbours, joined only by links from a zone to one after it, in the order of their places' marks.
    neighbours: Vec<Vec<usize>>,
    /// Each link's kinds, by its first zone's place times the count of zones and its second's number, the last of a
    /// key: a link to a number past the zones lands on a later zone's key, as in the reference.
    flags: BTreeMap<usize, u32>,
    count: usize,
}

/// A zone route: the zones from the first to the last, by their places, and its cost.
#[derive(Debug, Clone, PartialEq)]
pub struct ZoneRoute {
    pub zones: Vec<usize>,
    pub cost: f64,
}

impl LandZonePaths {
    #[must_use]
    pub fn new(zones: &[Zone]) -> Self {
        let count = zones.len();
        let mut neighbours = vec![Vec::new(); count];
        for (place, zone) in zones.iter().enumerate() {
            let mut links: Vec<usize> =
                zone.links.iter().filter(|link| link.flags != 0 && link.to < count).map(|link| link.to).collect();
            links.sort_by(|&a, &b| place_mark(&zones[a]).cmp(&place_mark(&zones[b])));
            for other in links {
                if place < other {
                    neighbours[other].push(place);
                    neighbours[place].push(other);
                }
            }
        }
        let mut flags = BTreeMap::new();
        for (place, zone) in zones.iter().enumerate() {
            for link in &zone.links {
                flags.insert(place * count + link.to, link.flags);
            }
        }
        Self { neighbours, flags, count }
    }

    fn flags_of(&self, from: usize, to: usize) -> i32 {
        to_int32(f64::from(self.flags.get(&(from * self.count + to)).copied().unwrap_or(0)))
    }

    /// The cheapest route from one zone to another (`route`), none where there is none; the first alone where they
    /// are one.
    #[must_use]
    pub fn route(&self, zones: &[Zone], from: usize, to: usize, options: &ZoneRouteOptions) -> Option<ZoneRoute> {
        if from >= zones.len() || to >= zones.len() {
            return None;
        }
        if from == to {
            return Some(ZoneRoute { zones: vec![from], cost: f64::NAN });
        }
        let threshold = options.threshold.unwrap_or(1e18);
        let weight = options.weight.unwrap_or(1.0);
        let mask = options.link_mask.unwrap_or(-1.0);
        let goal = &zones[to];
        let distance = |a: &Zone, b: &Zone| f64::from(hypot(&[a.x - b.x, a.y - b.y, a.z - b.z]) as f32);
        let step = |at: usize, next: usize| -> f64 {
            let kinds = self.flags_of(at, next);
            if mask != -1.0 && kinds & to_int32(mask) == 0 {
                return -1.0;
            }
            let mut cost = distance(&zones[at], &zones[next]);
            if next == to {
                return cost;
            }
            let factor = options
                .link_factors
                .iter()
                .filter(|(flags, _)| kinds & to_int32(*flags) != 0)
                .fold(1.0, |k, (_, by)| k * by);
            cost = f64::from((factor * cost) as f32);
            for hint in &options.hints {
                let value = match zones[next].props.get(&hint.name) {
                    Some(&value) => Some(f64::from(value)),
                    None => OBJECT_NAMES.contains(&hint.name.as_str()).then_some(f64::NAN),
                };
                let base = if hint.base.is_nan() || hint.base == 0.0 { 0.0 } else { hint.base };
                let extra = value.map_or(0.0, |value| (value - base) * cost * hint.weight);
                cost = f64::from((extra + cost) as f32);
            }
            let threat = options.threat.map_or(0.0, |threat| threat(next));
            if threat != 0.0 {
                if threshold < threat {
                    return -1.0;
                }
                cost = f64::from((((threat * weight) / threshold + 1.0) * cost) as f32);
            }
            cost
        };
        let count = zones.len();
        let (mut seen, mut closed, mut best) = (vec![false; count], vec![false; count], vec![0.0_f32; count]);
        let (mut node_zone, mut node_before) = (vec![from], vec![-1_i64]);
        let (mut entry_node, mut entry_spent, mut entry_guess) = (vec![0_usize], vec![0.0_f64], vec![0.0_f64]);
        let mut heap = vec![0_usize, 0];
        seen[from] = true;
        while heap.len() > 1 {
            let entry = pop(&mut heap, &entry_guess);
            let node = entry_node[entry];
            let zone = node_zone[node];
            if zone == to {
                let mut route = Vec::new();
                let mut at = node as i64;
                while let Ok(place) = usize::try_from(at) {
                    route.push(node_zone[place]);
                    at = node_before[place];
                }
                route.reverse();
                return Some(ZoneRoute { zones: route, cost: entry_spent[entry] });
            }
            closed[zone] = true;
            for &next in &self.neighbours[zone] {
                if seen[next] && closed[next] {
                    continue;
                }
                let cost = step(zone, next);
                if cost < 0.0 {
                    continue;
                }
                let spent = f64::from((cost + entry_spent[entry]) as f32);
                if seen[next] && spent.partial_cmp(&f64::from(best[next])) != Some(Ordering::Less) {
                    continue;
                }
                node_zone.push(next);
                node_before.push(node as i64);
                entry_node.push(node_zone.len() - 1);
                entry_spent.push(spent);
                let (zone, left) = (&zones[next], goal);
                let straight = hypot(&[zone.x - left.x, zone.y - left.y, zone.z - left.z]);
                entry_guess.push(f64::from((straight + spent) as f32));
                push(&mut heap, &entry_guess, entry_node.len() - 1);
                seen[next] = true;
                best[next] = spent as f32;
                closed[next] = false;
            }
        }
        None
    }

    /// The zones reached from one without crossing a zone whose threat passes the threshold (`reach`): from the zone
    /// itself, ring by ring; where it is itself past the threshold, the largest such group beside it.
    #[must_use]
    pub fn reach(
        &self,
        zones: &[Zone],
        from: usize,
        threshold: Option<f64>,
        threat: Option<&dyn Fn(usize) -> f64>,
    ) -> Vec<usize> {
        if from >= zones.len() {
            return Vec::new();
        }
        let threshold = threshold.unwrap_or(1e18);
        let over = |zone: usize| {
            let level = threat.map_or(0.0, |threat| threat(zone));
            level != 0.0 && threshold < level
        };
        let mut marked = vec![false; zones.len()];
        if !over(from) {
            return self.fill(from, &mut marked, &over);
        }
        let mut most = Vec::new();
        for &next in &self.neighbours[from] {
            if marked[next] {
                continue;
            }
            if over(next) {
                marked[next] = true;
                continue;
            }
            let got = self.fill(next, &mut marked, &over);
            if got.len() > most.len() {
                most = got;
            }
        }
        most
    }

    fn fill(&self, from: usize, marked: &mut [bool], over: &dyn Fn(usize) -> bool) -> Vec<usize> {
        let mut out = Vec::new();
        marked[from] = true;
        let mut ring = vec![from];
        while !ring.is_empty() {
            let mut next_ring = Vec::new();
            for zone in ring {
                out.push(zone);
                for &next in &self.neighbours[zone] {
                    if marked[next] {
                        continue;
                    }
                    marked[next] = true;
                    if !over(next) {
                        next_ring.push(next);
                    }
                }
            }
            ring = next_ring;
        }
        out
    }
}

fn push(heap: &mut Vec<usize>, guess: &[f64], entry: usize) {
    heap.push(entry);
    let mut place = heap.len() - 1;
    while place > 1 {
        let parent = heap[place >> 1];
        if guess[parent] <= guess[entry] {
            break;
        }
        heap[place] = parent;
        place >>= 1;
    }
    heap[place] = entry;
}

fn pop(heap: &mut Vec<usize>, guess: &[f64]) -> usize {
    let top = heap[1];
    let last = heap.len() - 1;
    heap[1] = heap[last];
    heap.pop();
    let size = heap.len() - 1;
    let mut place = 1;
    loop {
        let mut least = place;
        if 2 * place <= size && guess[heap[2 * place]] < guess[heap[place]] {
            least = 2 * place;
        }
        if 2 * place < size && guess[heap[2 * place + 1]] < guess[heap[least]] {
            least = 2 * place + 1;
        }
        if least == place {
            break;
        }
        heap.swap(place, least);
        place = least;
    }
    top
}
