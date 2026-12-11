//! The galaxy as the reference holds it: the plain record `galaxy.js`'s `startingGalaxy` makes and every galactic row
//! reads and changes. Types are held by their place in the database's table of types; factions by name, as written.

use game::Random;
use indexmap::IndexMap;

use crate::stealth::EffectsCache;
use crate::strategic::StrategicCache;

/// A conquest's galaxy. What the reference keeps module-wide for the page is the galaxy's own here: the relations a
/// story set (`galacticrelation.js`'s overrides) and whether a story has switched an ability (`abilityoverride.js`'s
/// `overrideState`), what types' abilities make them (`galacticfog.js`'s cache), types' strategic weights
/// (`galacticforces.js`'s caches) and the random stream (`simrandom.js`), seeded by the room.
#[derive(Debug, Clone, PartialEq)]
pub struct Galaxy {
    pub planets: Vec<Planet>,
    pub routes: Vec<Route>,
    /// For each planet, the planets a fleet may jump to from it.
    pub links: Vec<Vec<Link>>,
    pub fleets: Vec<Fleet>,
    pub players: Vec<Player>,
    /// The faction the one human player plays where `humans` is not given (`active`).
    pub active: String,
    /// The factions human players play, in capitals, in a game of several.
    pub humans: Option<Vec<String>>,
    /// Game time, in seconds.
    pub time: f64,
    /// Relations a story set between two factions, by both names in capitals joined by `|` (`diplomacy`).
    pub diplomacy: IndexMap<String, i32>,
    /// Whether any story has switched a unit's ability on or off for a player (`overrideState.any`).
    pub ability_overridden: bool,
    /// What each type's abilities and members make it, as worked out so far (`galacticfog.js`'s `typeEffects`).
    pub effects: EffectsCache,
    /// Types' strategic categories and power, and factions' first owners (`galacticforces.js`'s caches).
    pub strategic: StrategicCache,
    pub random: Random,
    /// The fiscal cycles, once income has stepped.
    pub fiscal: Option<Fiscal>,
    /// The most credits a player may hold, where a campaign sets it; 0 where it does not (`creditCapOverride`).
    pub credit_cap_override: f64,
    /// The campaign it was made from, by its place among the campaign data's campaigns.
    pub campaign: Option<usize>,
    /// Whether planets are revealed by themselves, where the campaign says (`autoReveal`).
    pub auto_reveal: Option<bool>,
    /// Whether the AI's fleets find their way by pathfinders (`aiPathfinders`).
    pub ai_pathfinders: bool,
    /// The id the next fleet or unit stamped takes (`nextId`).
    pub next_id: u32,
    /// The mark the next unit held by a battle waiting takes ([`Held`]).
    pub next_held: u64,
    /// The population every player may hold, where a campaign sets it; 0 where it does not (`popCapOverride`).
    pub pop_cap_override: f64,
    /// Whether a story turned sabotage off (`sabotageOff`).
    pub sabotage_off: bool,
    /// The land and space pop caps its battles are fought with, where set; 0 for the game's own (`landPopCap`,
    /// `spacePopCap`).
    pub land_pop_cap: f64,
    pub space_pop_cap: f64,
    /// Whether ground battles are auto-resolved, random events happen, and how battles auto-resolve, where set
    /// (`groundAutoResolve`, `randomEvents`, `campaignAutoResolve`).
    pub ground_auto_resolve: Option<bool>,
    pub random_events: Option<bool>,
    pub campaign_auto_resolve: Option<f64>,
    /// What the player whose view the galaxy holds knows of each planet, where the fog runs (`visibility`), and, in a
    /// game of humans, every other human's, by faction in capitals (`visibilityByFaction`).
    pub visibility: Option<Visibility>,
    pub visibility_by_faction: Option<IndexMap<String, Visibility>>,
    /// Whether the galaxy is watched by an observer, who sees everything.
    pub observer: bool,
    /// The frame the next hero is due back, where one is (`heroRespawnNext`).
    pub hero_respawn_next: Option<f64>,
    /// Each faction's history, by its name as written, and the frame last sampled (`log.history`, `historyFrame`).
    pub history: IndexMap<String, Vec<HistoryRow>>,
    pub history_frame: Option<f64>,
    /// Each type's combat power, as worked out so far (`galacticlogdata.js`'s `powers`).
    pub combat_powers: IndexMap<usize, f64>,
}

/// A faction's state at a frame, for the galactic log's chart: its credits and military to a single's precision, the
/// planets it holds and its technology.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HistoryRow {
    pub frame: f64,
    pub economy: f64,
    pub planets: f64,
    pub tech: f64,
    pub military: f64,
}

/// What a viewer knows of the planets (`visibility`): each by its place, none for a planet not yet looked at; the
/// steps' fraction carried over, and whether a planet was found this step or waits to be told.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Visibility {
    pub viewer: String,
    pub clock: f64,
    pub planets: Vec<Option<Intel>>,
    pub revealed: bool,
    pub reveal_pending: bool,
}

/// What a viewer knows of a planet: whether it has found it, how long its fleets have watched it, the owner it last
/// knew, what it sees there (`VIS` bits), and what that lets it know.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Intel {
    pub discovered: bool,
    pub reveal_frames: f64,
    pub remembered_owner: Option<String>,
    pub mask: u32,
    pub ground_blocked: bool,
    pub space_blocked: bool,
    pub ground_level: bool,
    pub space_level: bool,
    pub ground_contents: bool,
    pub ground_count: bool,
    pub fleet_contents: bool,
    pub fleet_count: bool,
    pub fleet_presence: bool,
    pub fleet_overlay: bool,
    pub income: bool,
    pub owner_known: bool,
}

/// A grant of sight at a planet to a faction, by a story or a spy (its source), until a time where it has one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VisibilityModifier {
    pub owner: Option<String>,
    pub source: String,
    pub mask: u32,
    pub expires: Option<f64>,
}

impl Default for Galaxy {
    fn default() -> Self {
        Self {
            planets: Vec::new(),
            routes: Vec::new(),
            links: Vec::new(),
            fleets: Vec::new(),
            players: Vec::new(),
            active: String::new(),
            humans: None,
            time: 0.0,
            diplomacy: IndexMap::new(),
            ability_overridden: false,
            effects: EffectsCache::default(),
            strategic: StrategicCache::default(),
            random: Random::seeded(0),
            fiscal: None,
            credit_cap_override: 0.0,
            campaign: None,
            auto_reveal: None,
            ai_pathfinders: false,
            next_id: 0,
            next_held: 0,
            pop_cap_override: 0.0,
            sabotage_off: false,
            land_pop_cap: 0.0,
            space_pop_cap: 0.0,
            ground_auto_resolve: None,
            random_events: None,
            campaign_auto_resolve: None,
            visibility: None,
            visibility_by_faction: None,
            observer: false,
            hero_respawn_next: None,
            history: IndexMap::new(),
            history_frame: None,
            combat_powers: IndexMap::new(),
        }
    }
}

/// The fiscal cycles: how many have passed, and when the last ended and the next ends.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Fiscal {
    pub cycle: u32,
    pub previous: f64,
    pub next: f64,
}

/// A planet's gambling arenas' turn: when they next play, and what their last play does to its income.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Gambling {
    pub next: f64,
    pub modifier: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Planet {
    /// Its type's place among the database's types.
    pub kind: usize,
    pub index: usize,
    /// Its type's name, as written.
    pub name: String,
    pub selectable: bool,
    /// The forces the campaign started it with: each faction and type.
    pub forces: Vec<(String, usize)>,
    pub revealed: bool,
    pub restricted: bool,
    /// The types only it may build, in capitals (`specialProduction`).
    pub special_production: Vec<String>,
    /// The groups its forces were last placed in (`fleetSeq`).
    pub fleet_seq: u32,
    /// Its ground base level, where set.
    pub ground_level: Option<f64>,
    pub pos: [f64; 3],
    pub radius: f64,
    pub background: bool,
    pub owner: Option<String>,
    /// Its space station's type and owner, where it has one, and the station's level.
    pub station: Option<usize>,
    pub station_owner: Option<String>,
    pub space_level: f64,
    pub ground_structures: Vec<GalacticUnit>,
    pub orbital_structures: Vec<GalacticUnit>,
    pub garrison: Vec<GalacticUnit>,
    pub destroyed: bool,
    /// What a campaign or story set in place of its type's values (`statCreditValue`, `statPolitical`,
    /// `statMaxStarbase`, `structureSlots`).
    pub stat_credit_value: Option<f64>,
    pub stat_political: Option<f64>,
    pub stat_max_starbase: Option<f64>,
    pub structure_slots: Option<f64>,
    /// The faction that holds it politically, where not its owner.
    pub political_owner: Option<String>,
    /// How firmly it is held politically, where politics has run (`politicalValue`).
    pub political_value: Option<f64>,
    /// The corruption it suffers, by its kind's place among the eight; none or -1 where it suffers none.
    pub current_corruption: Option<i32>,
    /// Its income stopped, for good or until a time (`incomeHaltUntil`; 0 for none, below 0 for good).
    pub income_halted: bool,
    pub income_halt_until: f64,
    /// What its income is multiplied by this cycle, where the black market sets it (`incomeMult`).
    pub income_mult: Option<f64>,
    pub gambling: Option<Gambling>,
    /// Who siphons its credits, what share, the last amount taken, until when, and by what type (`creditSiphon*`).
    pub credit_siphon_owner: Option<String>,
    pub credit_siphon_pct: Option<f64>,
    pub credit_siphon_amount: f64,
    pub credit_siphon_end: f64,
    pub credit_siphon_type: Option<String>,
    /// Credits pirates took here for the faction that benefits from corruption, paid at the next cycle.
    pub piracy: f64,
    /// The control its owner works towards and how slowly, whether it is kept from falling, and when politics last
    /// looked at it (below 0 to look again at once), where politics has run (`politicalTarget` and the rest).
    pub political_target: Option<f64>,
    pub political_rate: Option<f64>,
    pub political_protected: bool,
    pub political_checked: Option<f64>,
    /// The faction politics is turning it to, where any.
    pub political_target_owner: Option<String>,
    /// Abilities' effects on its control.
    pub political_effects: Vec<PoliticalEffect>,
    /// What it is building, space and ground.
    pub production: Production,
    /// Structures a land battle left on it.
    pub tactical_structures: Vec<TacticalStructure>,
    /// The upgrades its battles built, by type name and owner (`upgrades`).
    pub upgrades: Vec<(String, Option<String>)>,
    /// Whether a story bars sabotage, or the galactic abilities, there (`sabotageRestricted`, `abilitiesRestricted`).
    pub sabotage_restricted: bool,
    pub abilities_restricted: bool,
    /// Whether a story bars the black market there (`marketRestricted`).
    pub market_restricted: bool,
    /// Whether a story lets others invade it (`invasionEnabled`); none where none has said.
    pub invasion_enabled: Option<bool>,
    /// The corruption under way, what it will set, and when it began and ends (`corruption*`).
    pub corruption_work: Option<CorruptionWork>,
    pub corruption_pending: Option<i32>,
    pub corruption_start: f64,
    pub corruption_end: f64,
    /// When its corruption last changed, whether a story bars corrupting it, and whether its siphon was found
    /// (`corruptionLast`, `corruptionRestricted`, `creditSiphonFound`).
    pub corruption_last: f64,
    pub corruption_restricted: bool,
    pub credit_siphon_found: bool,
    /// How many times it was sabotaged (`sabotageCount`).
    pub sabotage_count: f64,
    /// The heroes killed here, due back (`killedHeroes`).
    pub killed_heroes: Vec<KilledHero>,
    /// Its owner's ground and space levels when production last stepped, to drop what a fall in them bars.
    pub production_levels: Option<BaseLevels>,
    /// When it last saw a battle in space and on land (`lastSpaceConflict`, `lastGroundConflict`).
    pub last_space_conflict: Option<f64>,
    pub last_ground_conflict: Option<f64>,
    /// Who holds its ground base, where a land battle set it (`groundBaseOwner`).
    pub ground_base_owner: Option<String>,
    /// Whether a story revealed it, and sight stories granted there.
    pub story_revealed: bool,
    pub visibility_modifiers: Vec<VisibilityModifier>,
}

/// A faction's ground and space base levels at a planet.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BaseLevels {
    pub ground: f64,
    pub space: f64,
}

/// An ability's effect on a planet's control: its group (3 for a bonus, 14 for sabotage), its value, until when (below
/// 0 for good) and the ability or unit it came from, in capitals.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PoliticalEffect {
    pub group: i32,
    pub value: f64,
    pub until: f64,
    pub source: String,
}

/// A planet's production queues.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Production {
    pub space: Vec<ProductionItem>,
    pub ground: Vec<ProductionItem>,
}

/// A type being built: for whom, what it cost, its time in all and left, and whether it is paid as it goes and how much
/// is paid (not a number for an item paid up front, which keeps no count).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProductionItem {
    pub kind: usize,
    pub owner: Option<String>,
    pub cost: f64,
    pub total: f64,
    pub left: f64,
    pub pay_as_you_go: bool,
    pub paid: f64,
    /// Queued by the AI, which pays as it goes, and the planet it named.
    pub ai: bool,
    pub planet: Option<usize>,
}

/// A unit, company or structure of the galaxy (the reference's unit record).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GalacticUnit {
    /// Its type's place: a company's transport, for a company in space.
    pub kind: usize,
    /// The company a transport carries.
    pub carries: Option<usize>,
    /// Its own owner, where a story or script gave it one; else its fleet's or the one it was placed for.
    pub owner: Option<String>,
    /// The forces placed together, so they move together.
    pub group: Option<u32>,
    pub dead: bool,
    /// Whether it is stealthed, where something set it rather than its type deciding (`stealth`).
    pub stealth: Option<bool>,
    /// The id orders name it by (`nid`).
    pub id: Option<u32>,
    /// Its mark, once a battle waiting holds it ([`Held`]).
    pub held: Option<u64>,
    /// Its name, once looked for: none where its type deals none (`unitName`).
    pub unit_name: Option<Option<String>>,
    /// What its hyperspace speed is scaled by, where something slows it (`speedScale`).
    pub speed_scale: Option<f64>,
    /// Whether it leads its fleet through hyperspace lanes (`pathfinder`), or raids a planet (`raiding`).
    pub pathfinder: bool,
    pub raiding: bool,
    /// Whether it may destroy a planet with enemies in orbit, where a story said (`checkContestedSpace` false).
    pub contested_space_ignored: bool,
    /// The faction whose blow killed it, where a battle said (`finalBlowOwner`).
    pub final_blow_owner: Option<String>,
    /// The marker of its planet's land map it stands at, where one was given (`markerId`; -1 for none given).
    pub marker_id: Option<i64>,
    /// When each of its detection abilities next looks, by the ability's Name in capitals (`detectNext`).
    pub detect_next: IndexMap<String, f64>,
    /// The planet a hero was sent to use its ability at as it arrives, where it was (`pendingAbility`).
    pub pending_ability: Option<usize>,
}

/// A hero killed at a planet, due back: its type's name, owner, killer, and the frames it died and is due.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KilledHero {
    pub kind: String,
    pub owner: Option<String>,
    pub killer: Option<String>,
    pub start: f64,
    pub due: f64,
}

/// A structure a land battle left on a planet: its type's place, owner and place on the map.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TacticalStructure {
    pub kind: usize,
    pub owner: Option<String>,
    pub position: Vec<f64>,
}

/// What corruption is under way at a planet (`corruptionKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CorruptionWork {
    Corrupt,
    Remove,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fleet {
    pub owner: Option<String>,
    pub units: Vec<GalacticUnit>,
    /// The planet it orbits, or -1 in hyperspace.
    pub planet: i64,
    pub pos: Option<[f64; 3]>,
    /// The planets still ahead, and where it is bound, or -1.
    pub path: Vec<usize>,
    pub dest: i64,
    pub leg: Option<Leg>,
    /// Its place among the fleets at a planet, 0 to 2, where it has one.
    pub slot: Option<u32>,
    /// The id orders name it by (`nid`).
    pub id: Option<u32>,
    /// The slot it left from, and the one it is bound for at its destination, where given.
    pub depart_slot: Option<u32>,
    pub destination_slot: Option<u32>,
    /// How the AI moves it, where it does (`aiStatus`); whether a human or a free order moved it, and whether a
    /// player's order did, which restricted planets bounce.
    pub ai_status: Option<i32>,
    pub human_order: bool,
    pub player_order: bool,
    /// The planet it was sent to raid, and the one it lands on as it arrives, where it was (`raid`, `landOn`).
    pub raid: Option<usize>,
    pub land_on: Option<usize>,
}

/// A jump between two planets under way.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Leg {
    pub a: usize,
    pub b: usize,
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub dir: [f64; 3],
    pub speed: f64,
    /// The steps flown, where known; a saved leg may lack it.
    pub t: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Route {
    /// Its type's place among the campaign data's trade routes.
    pub kind: usize,
    pub a: usize,
    pub b: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Link {
    pub to: usize,
    /// The trade route it runs along, by its place among the galaxy's routes.
    pub route: Option<usize>,
    pub cost: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Player {
    pub faction: String,
    pub credits: f64,
    /// What credits it gains are multiplied by, where a campaign sets it.
    pub credit_multiplier: Option<f64>,
    /// The planets it was paid for taking, by type name (`captureRewards`).
    pub capture_rewards: Vec<String>,
    /// The AI that plays it, where the campaign names one.
    pub ai: Option<String>,
    /// Its technology level and the most it may reach.
    pub tech: f64,
    pub max_tech: f64,
    /// Its home planet's place, or -1.
    pub home: i64,
    /// Types unlocked, locked and disabled for it, by name, and those its last rise in technology unlocked.
    pub unlocked_types: Vec<String>,
    pub locked_types: Vec<String>,
    pub disabled_types: Vec<String>,
    pub tech_unlocked: Vec<String>,
    /// Whether it plays the tutorial, where sabotage has its own prices.
    pub tutorial: bool,
    /// How many of each type it has built (`builtCounts`).
    pub built_counts: IndexMap<String, f64>,
    /// The black market's items it holds.
    pub black_market: Vec<String>,
    /// The bounty it was paid for kills in the galaxy.
    pub bounty: f64,
    /// What its bribes cost it, where a campaign sets it (`bribeMultiplier`).
    pub bribe_multiplier: Option<f64>,
    /// The corruption missions of each kind it has run.
    pub corruption_missions: [f64; 8],
    /// Whether it is shown the advisor's hints in the galaxy, in space and on land, and where its hints stand.
    pub advisor_hints: [bool; 3],
    pub advisor_hint_index: f64,
    pub advisor_hint_frame: f64,
    /// When it last defended and attacked, in space and on land (`lastSpaceDefense` and the rest).
    pub last_space_defense: Option<f64>,
    pub last_ground_defense: Option<f64>,
    pub last_space_attack: Option<f64>,
    pub last_ground_attack: Option<f64>,
    /// Units' abilities a story switched off (true) or on (false), by the type's and ability's names in capitals
    /// joined by `|` (`abilityOverrides`). None until a story switches one.
    pub ability_overrides: Option<IndexMap<String, bool>>,
}

/// Where a unit of the galaxy is: in a fleet, or on a planet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitPlace {
    Fleet { fleet: usize, unit: usize },
    Garrison { planet: usize, unit: usize },
    GroundStructure { planet: usize, unit: usize },
    OrbitalStructure { planet: usize, unit: usize },
}

impl Galaxy {
    /// The unit at a place.
    ///
    /// # Panics
    /// Where nothing is at the place.
    #[must_use]
    pub fn unit(&self, place: UnitPlace) -> &GalacticUnit {
        match place {
            UnitPlace::Fleet { fleet, unit } => &self.fleets[fleet].units[unit],
            UnitPlace::Garrison { planet, unit } => &self.planets[planet].garrison[unit],
            UnitPlace::GroundStructure { planet, unit } => &self.planets[planet].ground_structures[unit],
            UnitPlace::OrbitalStructure { planet, unit } => &self.planets[planet].orbital_structures[unit],
        }
    }

    /// The unit at a place, to change.
    ///
    /// # Panics
    /// Where nothing is at the place.
    pub fn unit_mut(&mut self, place: UnitPlace) -> &mut GalacticUnit {
        match place {
            UnitPlace::Fleet { fleet, unit } => &mut self.fleets[fleet].units[unit],
            UnitPlace::Garrison { planet, unit } => &mut self.planets[planet].garrison[unit],
            UnitPlace::GroundStructure { planet, unit } => &mut self.planets[planet].ground_structures[unit],
            UnitPlace::OrbitalStructure { planet, unit } => &mut self.planets[planet].orbital_structures[unit],
        }
    }
}

/// A name in capitals as the reference keys factions and types (`String(name || '').toUpperCase()`).
#[must_use]
pub fn key(name: Option<&str>) -> String {
    name.unwrap_or_default().to_uppercase()
}

/// A name the reference reads as true: there and not empty.
#[must_use]
pub fn given(name: Option<&str>) -> Option<&str> {
    name.filter(|name| !name.is_empty())
}

/// A tag's last value, or a default where the tag has none (`str` with a default): a value given empty stays empty.
#[must_use]
pub fn text_or<'a>(object: &xml::Object<'a>, key: &str, default: &'a str) -> &'a str {
    object.raw(key).and_then(<[String]>::last).map_or(default, String::as_str)
}
