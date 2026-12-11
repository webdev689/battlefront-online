//! The land battle's world (`land.js`'s `LandWorld`) as its constructor makes it: its sides and teams, what each side
//! owns, holds and earns, each side's unit cap, and the ground's grid of kinds of ground; with the counts its squads
//! and companies are numbered by.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use js::{number, sort_by, to_int32};
use maps::Terrain;
use paths::{LandGround, LandPaths};
use xml::{Database, LandTables, Object, PrioritySets, terrain};

use tactical::BattlePowers;

use crate::bonuses::BonusHolder;
use crate::grid::Kept;
use crate::points::CapturePoint;
use crate::population::CapMemo;
use crate::sight::{Ping, Reveal};
use crate::targeting::FoeGrid;
use crate::unit::{LandSquad, LandUnit, Members};
use crate::weather::Weather;

/// What a battle starts with (the constructor's options): its factions, the team of each (its place by default),
/// each side's credits and a population cap set for the battle (0 for each faction's own); and the play area.
#[derive(Debug, Clone, PartialEq)]
pub struct LandSetup {
    pub factions: Vec<String>,
    pub teams: Option<Vec<i32>>,
    pub credits: f64,
    pub pop_cap: f64,
    pub play_min: Option<[f64; 2]>,
    pub play_max: Option<[f64; 2]>,
}

impl Default for LandSetup {
    fn default() -> Self {
        Self {
            factions: vec!["Empire".to_owned(), "Rebel".to_owned()],
            teams: None,
            credits: 6000.0,
            pop_cap: 0.0,
            play_min: None,
            play_max: None,
        }
    }
}

/// What a side's difficulty multiplies (`mods`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SideMods {
    pub build: f64,
    pub credit: f64,
    pub damage: f64,
    pub health: f64,
    pub shield: f64,
}

impl Default for SideMods {
    fn default() -> Self {
        Self { build: 1.0, credit: 1.0, damage: 1.0, health: 1.0, shield: 1.0 }
    }
}

/// The ground's grid: each cell's kinds of ground as the map gives them and as they are now, whether it is open and
/// whether it is wet; the masks units walk by, the count of its changes, and the paths over it.
#[derive(Debug, Clone)]
pub struct Ground {
    pub size: usize,
    pub kind: Vec<u16>,
    pub base_kind: Vec<u16>,
    pub open: Vec<u8>,
    pub wet: Vec<u8>,
    /// The masks of kinds of ground beyond the two every world has, by the number a need holds (`masks`).
    pub masks: Vec<u32>,
    /// What occupies each cell, by its owner's number, with the kinds of ground it gives it (`occ`).
    pub occupied: BTreeMap<usize, Vec<(u32, u16)>>,
    /// The count of its changes (`groundVer`); change the ground through [`Ground::changed`], which counts it.
    pub version: u64,
    pub play_min: Option<[f64; 2]>,
    pub play_max: Option<[f64; 2]>,
    pub paths: LandPaths,
    pub(crate) kept: RefCell<Kept>,
}

impl Ground {
    /// The ground as the paths read it.
    #[must_use]
    pub fn for_paths(&self) -> LandGround<'_> {
        LandGround {
            size: self.size,
            version: self.version,
            kinds: &self.kind,
            open: &self.open,
            play_min: self.play_min,
            play_max: self.play_max,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LandWorld {
    pub factions: Vec<String>,
    /// Each side's team.
    pub team: Vec<i32>,
    /// What each team owns, by type name in the order first owned, and the set each side shares with its team
    /// (`owned`).
    pub owned: Vec<Vec<String>>,
    pub owned_by_side: Vec<usize>,
    pub beaten: BTreeSet<i32>,
    pub mods: Vec<SideMods>,
    pub credits: Vec<f64>,
    pub earned: Vec<f64>,
    pub collected: Vec<f64>,
    /// The side that loses, -1 while none has.
    pub loser: i32,
    /// A population cap set for the battle, 0 for each faction's own (`popOverride`).
    pub pop_override: f64,
    /// The side of what belongs to no faction: the one after the factions (`wild`).
    pub wild: i32,
    pub reveal_until: Vec<f64>,
    pub time: f64,
    /// Each side's unit cap by its faction's table (`popLimits`).
    pub pop_limits: Vec<f64>,
    pub campaign: bool,
    pub campaign_attacker: i32,
    pub ground: Ground,
    /// The land tables, once the battle gives them (`tables`).
    pub tables: Option<LandTables>,
    /// Its units in the order made, and its squads in the order they joined it.
    pub units: Vec<LandUnit>,
    pub squads: Vec<LandSquad>,
    /// The last numbers given to a unit, a squad and a company (`SQUAD_ID`, `COMPANY_ID`).
    pub last_unit: u32,
    pub last_squad: u32,
    pub last_company: u32,
    /// Units waiting to be sent round a change, in the order they began waiting (`toRepath`).
    pub to_repath: Vec<u32>,
    /// Whether the fog is on (`fowOn`), and when the teams next look about (`sightAt`).
    pub fog_on: bool,
    pub sight_at: f64,
    /// Places abilities and scripts show (`pings`, `reveals`).
    pub pings: Vec<Ping>,
    pub reveals: Vec<Reveal>,
    /// Its capture points, in the order added (`points`).
    pub points: Vec<CapturePoint>,
    /// Companies a structure let out, which count for no population (`uncountedCompanies`).
    pub uncounted_companies: BTreeSet<u32>,
    /// The skirmish's population caps worked out this moment (`capMemo`).
    pub cap_memo: RefCell<CapMemo>,
    /// The time to the losing teams' next bonus (`bonusTimer`), and how many sides are players (`playerSides`), all
    /// where none is given.
    pub bonus_timer: Option<f64>,
    pub player_sides: Option<usize>,
    /// The weather (`weather`), and the sides it does nothing to (`weatherproof`).
    pub weather: Weather,
    pub weatherproof: BTreeSet<i32>,
    /// The battle's story powers (`powerOverrides`).
    pub powers: BattlePowers,
    /// The holders of bonus sources (`bonusHolders`), the last holder's number, and how many units have been
    /// looked at for bonuses (`bonusSeen`).
    pub bonus_holders: Vec<BonusHolder>,
    pub last_holder: u32,
    pub bonus_seen: usize,
    /// The targeting priority sets (`priorities.js`'s `sets`), the sides scripts keep calm (`calmSides`), and whether
    /// a mission script has the computer's units hold (`aiSuspended`).
    pub priority_sets: PrioritySets,
    pub calm_sides: BTreeSet<i32>,
    pub ai_suspended: bool,
    /// The cells units were filed in to find foes near a place, and the widest structure, each as of a moment
    /// (`foeGrid`, `edgeMax`).
    pub(crate) foe_grid: RefCell<FoeGrid>,
    pub(crate) widest: Cell<Option<(f64, f64)>>,
}

/// A faction's unit cap for a battle of `sides` (`popLimits`): its table's pairs of a count of players and a cap,
/// ordered by count, the cap at the count or between the two round it, 0 past either end, whole toward 0; 10 for a
/// table of fewer than two pairs. The reference splits the table at commas and at the letter s.
fn pop_limit(database: &Database, faction: &str, sides: usize) -> f64 {
    let table = database.faction(faction).map_or("", |faction| faction.str("Land_Skirmish_Unit_Cap_By_Player_Count"));
    let values: Vec<f64> = table.split(['s', ',']).filter(|word| !word.is_empty()).map(number).collect();
    let mut pairs: Vec<[f64; 2]> = values.chunks_exact(2).map(|pair| [pair[0], pair[1]]).collect();
    sort_by(&mut pairs, |first, second| first[0] - second[0]);
    if pairs.len() < 2 {
        return 10.0;
    }
    let count = sides as f64;
    let found = pairs.iter().position(|pair| pair[0] >= count);
    let Some(at) = found.filter(|_| count.partial_cmp(&pairs[0][0]) != Some(std::cmp::Ordering::Less)) else {
        return 0.0;
    };
    if at == 0 || pairs[at][0] == count {
        return pairs[at][1];
    }
    let ([low_count, low_cap], [high_count, high_cap]) = (pairs[at - 1], pairs[at]);
    (low_cap + ((count - low_count) / (high_count - low_count)) * (high_cap - low_cap)).trunc()
}

/// Each cell's kinds of ground, clear dropped where it has others, held in 16 bits; and whether it is wet.
fn ground_cells(terrain_grid: &Terrain) -> (Vec<u16>, Vec<u8>) {
    let cells = terrain_grid.size * terrain_grid.size;
    let (mut kinds, mut wet) = (vec![0; cells], vec![0; cells]);
    for cell in 0..cells {
        let layer = terrain_grid.layer_index.get(cell).and_then(|&layer| terrain_grid.layers.get(usize::from(layer)));
        let textured = layer.is_some_and(|layer| !layer.texture.is_empty());
        let given = if !textured {
            terrain::IMPASSABLE
        } else {
            terrain_grid.passability.as_ref().map_or(terrain::CLEAR, |passability| passability[cell])
        };
        let bits = to_int32(f64::from(given));
        let others = bits & !(terrain::CLEAR as i32);
        kinds[cell] = (if others != 0 { others } else { bits }) as u16;
        let flooded = terrain_grid
            .water
            .as_ref()
            .is_some_and(|water| water.on() && f64::from(terrain_grid.heights[cell]) < water.level);
        wet[cell] = u8::from(bits & terrain::WATER as i32 != 0 || flooded);
    }
    (kinds, wet)
}

impl LandWorld {
    /// The world before any unit is in it (`constructor`).
    #[must_use]
    pub fn new(database: &Database, terrain_grid: &Terrain, setup: &LandSetup) -> Self {
        let sides = setup.factions.len();
        let team = setup.teams.clone().unwrap_or_else(|| (0..sides as i32).collect());
        let mut teams_seen: Vec<i32> = Vec::new();
        let owned_by_side = team
            .iter()
            .map(|number| {
                teams_seen.iter().position(|seen| seen == number).unwrap_or_else(|| {
                    teams_seen.push(*number);
                    teams_seen.len() - 1
                })
            })
            .collect();
        let (kind, wet) = ground_cells(terrain_grid);
        let size = terrain_grid.size;
        let ground = Ground {
            size,
            base_kind: kind.clone(),
            kind,
            open: vec![1; size * size],
            wet,
            masks: vec![0],
            occupied: BTreeMap::new(),
            version: 0,
            play_min: setup.play_min,
            play_max: setup.play_max,
            paths: LandPaths::new(),
            kept: RefCell::default(),
        };
        Self {
            pop_limits: setup.factions.iter().map(|faction| pop_limit(database, faction, sides)).collect(),
            factions: setup.factions.clone(),
            owned: vec![Vec::new(); teams_seen.len()],
            owned_by_side,
            team,
            beaten: BTreeSet::new(),
            mods: vec![SideMods::default(); sides],
            credits: vec![setup.credits; sides],
            earned: vec![0.0; sides],
            collected: vec![0.0; sides],
            loser: -1,
            pop_override: setup.pop_cap,
            wild: sides as i32,
            reveal_until: vec![0.0; sides],
            time: 0.0,
            campaign: false,
            campaign_attacker: -1,
            ground,
            tables: None,
            units: Vec::new(),
            squads: Vec::new(),
            last_unit: 0,
            last_squad: 0,
            last_company: 0,
            to_repath: Vec::new(),
            fog_on: false,
            sight_at: 0.0,
            pings: Vec::new(),
            reveals: Vec::new(),
            points: Vec::new(),
            uncounted_companies: BTreeSet::new(),
            cap_memo: RefCell::default(),
            bonus_timer: None,
            player_sides: None,
            weather: Weather::default(),
            weatherproof: BTreeSet::new(),
            powers: BattlePowers::new(),
            bonus_holders: Vec::new(),
            last_holder: 0,
            bonus_seen: 0,
            priority_sets: PrioritySets::default(),
            calm_sides: BTreeSet::new(),
            ai_suspended: false,
            foe_grid: RefCell::default(),
            widest: Cell::new(None),
        }
    }

    /// What a side's team owns, by type name.
    #[must_use]
    pub fn owned_by(&self, side: usize) -> Option<&[String]> {
        self.owned_by_side.get(side).map(|&set| self.owned[set].as_slice())
    }

    /// A type now owned by a side's team.
    pub fn own(&mut self, side: usize, name: &str) {
        if let Some(&set) = self.owned_by_side.get(side)
            && !self.owned[set].iter().any(|owned| owned == name)
        {
            self.owned[set].push(name.to_owned());
        }
    }

    /// The prerequisites a type names that a side's team does not own (`missingFor`).
    #[must_use]
    pub fn missing_for<'database>(
        &self,
        database: &'database Database,
        side: usize,
        object: &Object<'_>,
    ) -> Vec<Object<'database>> {
        let owned = self.owned_by(side);
        object
            .list("Tactical_Build_Prerequisites")
            .iter()
            .filter_map(|name| database.object_type(name))
            .filter(|prerequisite| !owned.is_some_and(|owned| owned.iter().any(|name| name == prerequisite.name())))
            .collect()
    }

    /// A squad of a type for a side, numbered next (`new LandSquad`); it joins the world where the caller puts it.
    pub fn make_squad(&mut self, object_type: usize, side: i32) -> LandSquad {
        self.last_squad += 1;
        LandSquad::new(self.last_squad, object_type, side)
    }

    /// The next company's number (`++COMPANY_ID`).
    pub fn next_company(&mut self) -> u32 {
        self.last_company += 1;
        self.last_company
    }

    /// A unit of a type for a side, numbered next, in the world.
    pub fn add_unit(&mut self, object_type: usize, side: i32) -> u32 {
        self.last_unit += 1;
        self.units.push(LandUnit::new(self.last_unit, object_type, side));
        self.last_unit
    }

    /// A unit by its number.
    #[must_use]
    pub fn unit(&self, id: u32) -> Option<&LandUnit> {
        self.units.binary_search_by_key(&id, |unit| unit.id).ok().map(|place| &self.units[place])
    }

    pub fn unit_mut(&mut self, id: u32) -> Option<&mut LandUnit> {
        self.units.binary_search_by_key(&id, |unit| unit.id).ok().map(|place| &mut self.units[place])
    }

    /// A squad's members, in order, for its totals.
    #[must_use]
    pub fn members_of(&self, squad: &LandSquad) -> Vec<&LandUnit> {
        squad.members.iter().filter_map(|&id| self.unit(id)).collect()
    }
}

/// A squad's totals, given its members.
#[must_use]
pub fn members<'units>(squad: &'units LandSquad, units: &'units [&'units LandUnit]) -> Members<'units> {
    Members { squad, units }
}
