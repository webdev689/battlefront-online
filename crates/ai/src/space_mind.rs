//! What the space AI perceives (`spacebrain.js`'s `SpaceMind`): forces summed and spread over threat cells, nearest
//! units, and each perception its equations name, over the space world as its AI sees it.

use indexmap::IndexMap;
use xml::Database;

use crate::space_view::{SpaceTarget, SpaceUnit, SpaceView};

/// A space side's mind (`SpaceMind`): its friends and foes counted (alive, of a player, no pad, not in hyperspace, not
/// a team's first station), with the first stations among all, the total power, threat cells and base levels. Sums
/// and threat cells are kept for the mind's life.
pub struct SpaceMind<'a> {
    pub database: &'a Database,
    pub view: &'a SpaceView,
    pub player: usize,
    pub friends: Vec<usize>,
    pub foes: Vec<usize>,
    pub friends_all: Vec<usize>,
    pub foes_all: Vec<usize>,
    pub total: f64,
    pub cell: f64,
    pub cells_x: usize,
    pub cells_y: usize,
    pub area_scale: f64,
    pub level: f64,
    pub their_level: f64,
    /// How long ago the side last saw a target, where it remembers (`seen`), and the enemy's start (`enemyStart`).
    pub seen: Option<&'a dyn Fn(&SpaceTarget) -> f64>,
    pub enemy_start: Option<(f64, f64)>,
    /// The room's random stream (`simRandom`).
    pub random: &'a mut dyn FnMut() -> f64,
    sums: IndexMap<String, f64>,
    pub(crate) grids: IndexMap<String, Vec<f32>>,
}

impl core::fmt::Debug for SpaceMind<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("SpaceMind")
            .field("player", &self.player)
            .field("total", &self.total)
            .finish_non_exhaustive()
    }
}

/// Which of a mind's lists a sum is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Friends,
    Foes,
    FriendsAll,
    FoesAll,
}

/// `Math.max(0, Math.min(high, value))` as an index: none where not a number.
pub(crate) fn clamp_index(value: f64, high: usize) -> Option<usize> {
    let held = js::max(0.0, js::min(high as f64, value));
    (!held.is_nan()).then_some(held as usize)
}

/// A number JavaScript reads as true: not 0 and not a number.
pub(crate) fn truthy(number: f64) -> bool {
    number != 0.0 && !number.is_nan()
}

impl<'a> SpaceMind<'a> {
    /// A side's mind over the view (`constructor`).
    pub fn new(database: &'a Database, view: &'a SpaceView, player: usize, random: &'a mut dyn FnMut() -> f64) -> Self {
        let team = view.players[player].team;
        let first_of = |team: usize| view.teams.get(team).and_then(|found| found.first_station);
        let counted = |at: &usize| {
            let unit = &view.units[*at];
            !unit.dead
                && view.players[unit.player].id >= 0
                && !unit.pad
                && !unit.hyper
                && first_of(view.players[unit.player].team) != Some(*at)
        };
        let all: Vec<usize> = (0..view.units.len()).filter(counted).collect();
        let team_of = |at: usize| view.players[view.units[at].player].team;
        let friends: Vec<usize> = all.iter().copied().filter(|&at| team_of(at) == team).collect();
        let foes: Vec<usize> = all.iter().copied().filter(|&at| team_of(at) != team).collect();
        let firsts: Vec<usize> = view
            .teams
            .iter()
            .filter_map(|found| found.first_station)
            .filter(|&at| !view.units[at].dead && !view.units[at].hyper)
            .collect();
        let friends_all =
            friends.iter().copied().chain(firsts.iter().copied().filter(|&at| team_of(at) == team)).collect();
        let foes_all = foes.iter().copied().chain(firsts.iter().copied().filter(|&at| team_of(at) != team)).collect();
        let constants = database.constants();
        let number = |key: &str, default: f64| constants.num(key).unwrap_or(default);
        let cell = js::max(
            50.0,
            number("DesiredSpaceFOWCellSize", 100.0) * js::max(1.0, number("AI_FogCellsPerThreatCell", 4.0)),
        );
        let cells = |span: f64| js::max(1.0, (span / cell).ceil()) as usize;
        let scale = number("AI_SpaceAreaThreatScaleFactor", 1.0);
        let base = |at: usize| {
            database.types.at(view.units[at].kind).and_then(|object| object.num("Base_Level")).unwrap_or(1.0)
        };
        let station = view.players[player].station;
        let level = match station {
            Some(at) if !view.units[at].dead && first_of(team) != Some(at) => base(at),
            _ => 0.0,
        };
        let foe = view
            .teams
            .iter()
            .enumerate()
            .find(|(index, found)| *index != team && found.station.is_some_and(|at| !view.units[at].dead));
        let their_level = match foe {
            Some((_, found)) if found.station != found.first_station => found.station.map_or(0.0, base),
            _ => 0.0,
        };
        let mut mind = Self {
            database,
            view,
            player,
            friends,
            foes,
            friends_all,
            foes_all,
            total: 0.0,
            cell,
            cells_x: cells(view.max.0 - view.min.0),
            cells_y: cells(view.max.1 - view.min.1),
            area_scale: if truthy(scale) { scale } else { 1.0 },
            level,
            their_level,
            seen: None,
            enemy_start: None,
            random,
            sums: IndexMap::new(),
            grids: IndexMap::new(),
        };
        mind.total = mind.sum(Side::Friends, None, &[], 0.0) + mind.sum(Side::Foes, None, &[], 0.0);
        mind
    }

    pub(crate) fn unit(&self, at: usize) -> &SpaceUnit {
        &self.view.units[at]
    }

    pub(crate) fn team_of(&self, at: usize) -> usize {
        self.view.players[self.unit(at).player].team
    }

    pub(crate) fn categories(&self, at: usize) -> Vec<String> {
        self.database.types.at(self.unit(at).kind).map(|object| self.database.categories(&object)).unwrap_or_default()
    }

    pub(crate) fn upper_name(&self, kind: usize) -> String {
        self.database.types.at(kind).map(|object| object.name().to_uppercase()).unwrap_or_default()
    }

    /// Whether a unit is of any category wanted (`inCats`): a SPACEHERO counts as a HERO.
    pub(crate) fn in_categories(&self, at: usize, wanted: Option<&[String]>) -> bool {
        let Some(wanted) = wanted else { return true };
        let held = self.categories(at);
        wanted.iter().any(|category| {
            held.contains(category) || (category == "HERO" && held.iter().any(|held| held == "SPACEHERO"))
        })
    }

    pub(crate) fn fits(&self, at: usize, wanted: Option<&[String]>, types: &[String]) -> bool {
        self.in_categories(at, wanted) && (types.is_empty() || types.contains(&self.upper_name(self.unit(at).kind)))
    }

    /// A unit's power (`weigh`): its AI_Combat_Power, at least 0, less what it has lost times the attenuation.
    #[must_use]
    pub fn weigh(&self, at: usize, attenuation: f64) -> f64 {
        let unit = self.unit(at);
        let power = js::max(
            0.0,
            self.database.types.at(unit.kind).and_then(|object| object.num("AI_Combat_Power")).unwrap_or(0.0),
        );
        let health = js::max(0.0, js::min(1.0, unit.health_fraction.unwrap_or(1.0)));
        power * if truthy(attenuation) { 1.0 - (1.0 - health) * attenuation } else { 1.0 }
    }

    fn list(&self, side: Side) -> &[usize] {
        match side {
            Side::Friends => &self.friends,
            Side::Foes => &self.foes,
            Side::FriendsAll => &self.friends_all,
            Side::FoesAll => &self.foes_all,
        }
    }

    /// The power of a list's units of the categories and types (`sum`), kept for the mind's life.
    pub fn sum(&mut self, side: Side, wanted: Option<&[String]>, types: &[String], attenuation: f64) -> f64 {
        let tag = match side {
            Side::Friends => "f",
            Side::Foes => "e",
            Side::FriendsAll => "F",
            Side::FoesAll => "E",
        };
        let key = format!(
            "{tag}|{}|{}|{}",
            wanted.map(|found| found.join("|")).unwrap_or_default(),
            types.join("|"),
            js::number_text(attenuation)
        );
        if let Some(&kept) = self.sums.get(&key) {
            return kept;
        }
        let mut total = 0.0;
        for &at in self.list(side) {
            if self.fits(at, wanted, types) {
                total += self.weigh(at, attenuation);
            }
        }
        self.sums.insert(key, total);
        total
    }

    /// A value over a whole (`norm`): 0 at or below 0, 1 above it.
    #[must_use]
    pub fn norm(value: f64, by: f64) -> f64 {
        if value <= 0.0 {
            0.0
        } else if value > by {
            1.0
        } else {
            value / by
        }
    }

    /// The nearest unit of a list to a target, edge to edge (`nearest`); 1e18 for none.
    pub(crate) fn nearest(&self, side: Side, target: &SpaceTarget, wanted: Option<&[String]>, types: &[String]) -> f64 {
        let reach = target.unit.map_or(0.0, |at| self.unit(at).hit_radius);
        let mut least = 1e18;
        for &at in self.list(side) {
            if target.unit == Some(at) || !self.fits(at, wanted, types) {
                continue;
            }
            let unit = self.unit(at);
            let distance = js::hypot(&[unit.x - target.x, unit.y - target.y]) - reach - unit.hit_radius;
            if distance < least {
                least = distance;
            }
        }
        least
    }
}
