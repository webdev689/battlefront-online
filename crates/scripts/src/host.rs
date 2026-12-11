//! The battle's script host (`scripts.js`'s `ScriptHost`): the game's scripts by key, the scripts it runs
//! (instances), each with its own globals, main thread and threads, served on the battle's time, and game scoring's
//! script, which the battle's events are told to (`tell`).

use std::cell::RefCell;
use std::rc::Rc;

use galaxy::StrategicCache;
use game::RuleMode;
use indexmap::{IndexMap, IndexSet};
use xml::Database;

use crate::host_globals::define_globals;
use crate::host_instance::{Instance, InstanceRef, ThreadRef, start};
use crate::host_players::{CampaignPlayer, PlayerKey, PlayerState, define_player_globals};
use crate::host_types::define_type_globals;
use crate::host_units::ThingState;
use crate::machine::{ScriptMachine, Scripts};
use crate::thing::Thing;
use crate::value::{HostValue, Record};

/// The battle the host runs on: its world as the host reads and orders it.
pub trait Battle: 'static {
    /// The battle's time in seconds (`world.time`).
    fn time(&self) -> f64;
    /// The next number of the room's random stream (`simRandom`), which the world draws from too.
    fn draw(&mut self) -> f64;
    /// Whether it is a land battle.
    fn land(&self) -> bool {
        false
    }

    /// The object database its types come from (`db`); a battle without one has no types.
    fn database(&self) -> Option<&Database> {
        None
    }

    /// The rules it is played by (`tacticalRules`).
    fn rules(&self) -> RuleMode {
        RuleMode::default()
    }

    /// Its players' numbers, in the order added (`players`), the neutral side not among them.
    fn player_ids(&self) -> Vec<i32> {
        Vec::new()
    }

    /// The number of the side that owns what nobody does (`neutral`), and of the enemy of all, where the battle has
    /// one (`hostile`).
    fn neutral_id(&self) -> Option<i32> {
        None
    }

    fn hostile_id(&self) -> Option<i32> {
        None
    }

    /// A player as scripts read them.
    fn player(&self, id: i32) -> Option<PlayerInfo> {
        let _ = id;
        None
    }

    /// Sets a player's credits.
    fn set_credits(&mut self, id: i32, credits: f64) {
        let _ = (id, credits);
    }

    /// The types scripts lock a player out of building (`lockedTech`), by their places.
    fn locked_tech(&self, id: i32) -> Option<&IndexSet<usize>> {
        let _ = id;
        None
    }

    fn locked_tech_mut(&mut self, id: i32) -> Option<&mut IndexSet<usize>> {
        let _ = id;
        None
    }

    /// A player moved to another's team (`joinTeam`), or to a team of their own, added (`leaveTeam`).
    fn join_team(&mut self, id: i32, other: i32) {
        let _ = (id, other);
    }

    fn leave_team(&mut self, id: i32) {
        let _ = id;
    }

    /// A unit or squadron the battle holds, by its number, as scripts' questions read it.
    fn thing(&self, id: u32) -> Option<Thing> {
        let _ = id;
        None
    }

    /// The live station of a player's team (`station`), by number.
    fn station(&self, player: i32) -> Option<u32> {
        let _ = player;
        None
    }
}

/// A player of the battle as scripts read them.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerInfo {
    pub id: i32,
    pub team: i32,
    pub faction_name: String,
    /// Whether their faction says it is neutral (`Is_Neutral`).
    pub neutral_faction: bool,
    pub name: String,
    pub human: bool,
    pub credits: f64,
    pub difficulty: String,
    pub tech_level: f64,
    /// What their credits given are multiplied by, where the setup adjusts them (`adjust.credit`).
    pub credit_adjust: Option<f64>,
}

/// A file of the game's scripts: its path in the game's files, as `DATA\SCRIPTS\...\NAME.LUA`, and its text.
#[derive(Debug, Clone)]
pub struct ScriptFile {
    pub path: String,
    pub text: Vec<u8>,
}

/// What the battle starts the host with (`game.setup`).
#[derive(Debug, Clone, Default)]
pub struct HostSetup {
    /// The map's file (`setup.mapFile`).
    pub map_file: String,
    /// Whether it is a campaign's battle (`setup.campaign`) and a game over the network (`setup.net`).
    pub campaign: bool,
    pub net: bool,
    /// The player at this screen (`game.human`), whom `LOCAL` finds where the game is not over the network.
    pub human: Option<i32>,
    /// The campaign's global values (`setup.campaign.globalValues`).
    pub global_values: Record,
}

/// The game's scripts by key: each file under every tail of its path below `SCRIPTS`, the library's first.
#[derive(Debug, Default)]
pub(crate) struct Library {
    index: IndexMap<Vec<u8>, usize>,
    files: Vec<ScriptFile>,
}

impl Library {
    fn new(files: Vec<ScriptFile>) -> Self {
        let mut files = files;
        let in_library = |file: &ScriptFile| file.path.contains("\\LIBRARY\\");
        files.sort_by_key(|file| !in_library(file));
        let mut index = IndexMap::new();
        for (place, file) in files.iter().enumerate() {
            let below = file.path.find("\\SCRIPTS\\").map_or(file.path.as_str(), |at| &file.path[at + 9..]);
            let below = below.strip_suffix(".LUA").unwrap_or(below);
            let parts: Vec<&str> = below.split('\\').collect();
            for first in 0..parts.len() {
                index.entry(parts[first..].join("/").into_bytes()).or_insert(place);
            }
        }
        Self { index, files }
    }

    /// `source`: a script's text by its key, or none.
    pub fn source(&self, key: &[u8]) -> Option<&[u8]> {
        self.index.get(key).map(|&place| self.files[place].text.as_slice())
    }

    pub fn has(&self, key: &[u8]) -> bool {
        self.index.contains_key(key)
    }
}

/// What the host keeps, which its functions for scripts reach.
pub(crate) struct HostState {
    pub instances: Vec<InstanceRef>,
    /// The instance whose script is running (`current`).
    pub current: Option<InstanceRef>,
    pub scoring: Option<InstanceRef>,
    /// What scoring is told before its script starts, told it once it does.
    pub told: Vec<(Vec<u8>, Vec<HostValue>)>,
    pub errors: IndexMap<Vec<u8>, Vec<u8>>,
    pub messages: IndexMap<Vec<u8>, Vec<Vec<u8>>>,
    pub values: IndexMap<Vec<u8>, HostValue>,
    pub story_time: f64,
    /// Threads killed, let go once no service may still resume them.
    pub killed: Vec<ThreadRef>,
    pub sids: u32,
    /// The object made for each type scripts were handed, by the type's place, the same each time (`wrapped`).
    pub types: IndexMap<usize, HostValue>,
    /// What types' power is worked out from, kept for the battle (`galacticforces.js`'s caches).
    pub strategic: StrategicCache,
    pub setup: HostSetup,
    /// The object made for each player scripts were handed, the same each time, and what the host keeps of each.
    pub players: IndexMap<PlayerKey, HostValue>,
    pub player_states: IndexMap<PlayerKey, PlayerState>,
    /// The factions of a campaign that have no player in the battle, in the order first found (`campaignPlayers`).
    pub campaign_players: Vec<CampaignPlayer>,
    /// What the host keeps of each unit or squadron scripts were handed, its object among it, by its number.
    pub things: IndexMap<u32, ThingState>,
}

/// The host as its functions for scripts hold it.
pub(crate) struct Shared<W> {
    pub world: Rc<RefCell<W>>,
    pub library: Rc<Library>,
    pub state: RefCell<HostState>,
}

pub(crate) type SharedRef<W> = Rc<Shared<W>>;

/// The script host of a battle.
pub struct ScriptHost<W: Battle> {
    machine: ScriptMachine,
    shared: SharedRef<W>,
}

impl<W: Battle> std::fmt::Debug for ScriptHost<W> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ScriptHost")
    }
}

const SCORING: &[u8] = b"GAMESCORING";
/// How many calls scoring is told before its script starts, at most.
const TOLD_MOST: usize = 400;
/// The most instances kept before those over are dropped from the list.
const INSTANCES_KEPT: usize = 64;

impl<W: Battle> ScriptHost<W> {
    /// The host of a battle on its world, with the game's scripts and its setup. Game scoring's script is told the
    /// mode starting.
    pub fn new(world: Rc<RefCell<W>>, files: Vec<ScriptFile>, setup: HostSetup) -> Self {
        let library = Rc::new(Library::new(files));
        let source = {
            let library = Rc::clone(&library);
            Box::new(move |key: &[u8]| library.source(key).map(<[u8]>::to_vec))
        };
        let drawn = Rc::clone(&world);
        let machine = ScriptMachine::new(source, move || drawn.borrow_mut().draw());
        let values = setup.global_values.entries().into_iter().map(|(key, value)| (key.to_vec(), value.clone()));
        let state = HostState {
            instances: Vec::new(),
            current: None,
            scoring: None,
            told: Vec::new(),
            errors: IndexMap::new(),
            messages: IndexMap::new(),
            values: values.collect(),
            story_time: 0.0,
            killed: Vec::new(),
            sids: 0,
            types: IndexMap::new(),
            strategic: StrategicCache::default(),
            setup: HostSetup::default(),
            players: IndexMap::new(),
            player_states: IndexMap::new(),
            campaign_players: Vec::new(),
            things: IndexMap::new(),
        };
        let map = setup.map_file.clone();
        let mut state = state;
        state.setup = setup;
        let shared = Rc::new(Shared { world, library, state: RefCell::new(state) });
        let mut host = Self { machine, shared };
        define_globals(&mut host.machine.scripts(), &host.shared);
        define_type_globals(&mut host.machine.scripts(), &host.shared);
        define_player_globals(&mut host.machine.scripts(), &host.shared);
        if host.shared.library.has(SCORING) {
            let scoring = Instance::global(b"GameScoring", SCORING);
            add(&host.shared, &scoring);
            host.shared.state.borrow_mut().scoring = Some(scoring);
            let land = host.shared.world.borrow().land();
            let map = if map.len() >= 4 && map[map.len() - 4..].eq_ignore_ascii_case(".TED") {
                &map[..map.len() - 4]
            } else {
                map.as_str()
            };
            let mode = HostValue::text(if land { "Land" } else { "Space" });
            host.tell(b"Game_Mode_Starting_Event", vec![mode, HostValue::text(map)]);
        }
        host
    }

    /// `prime`: game scoring's script started before the battle, and told what it was told before.
    pub fn prime(&mut self) {
        let scoring = self.shared.state.borrow().scoring.clone();
        if let Some(scoring) = scoring.filter(|scoring| scoring.borrow().is_new()) {
            let scripts = &mut self.machine.scripts();
            if start(scripts, &self.shared, &scoring) {
                let mut world = self.shared.world.borrow_mut();
                let next = world.time() + world.draw() * 0.3;
                drop(world);
                scoring.borrow_mut().next = next;
                flush_told(scripts, &self.shared);
            }
        }
    }

    /// `update`: a step of the battle's scripts. Up to two waiting to start are started, each served at its next
    /// time.
    pub fn update(&mut self) {
        let scripts = &mut self.machine.scripts();
        let list = self.shared.state.borrow().instances.clone();
        let mut started = 0;
        for instance in &list {
            if instance.borrow().story {
                continue;
            }
            if instance.borrow().is_new() {
                if started < 2 && start(scripts, &self.shared, instance) {
                    started += 1;
                    let mut world = self.shared.world.borrow_mut();
                    let next = world.time() + world.draw() * 0.3;
                    drop(world);
                    instance.borrow_mut().next = next;
                    let is_scoring = self
                        .shared
                        .state
                        .borrow()
                        .scoring
                        .as_ref()
                        .is_some_and(|scoring| Rc::ptr_eq(scoring, instance));
                    if is_scoring {
                        flush_told(scripts, &self.shared);
                    }
                }
                continue;
            }
            let time = self.shared.world.borrow().time();
            if instance.borrow().is_running() && time >= instance.borrow().next {
                let rate = instance.borrow().rate;
                instance.borrow_mut().next = time + rate;
                crate::host_instance::service(scripts, &self.shared, instance);
            }
        }
        let mut state = self.shared.state.borrow_mut();
        if state.instances.len() > INSTANCES_KEPT && state.instances.iter().any(|instance| instance.borrow().is_over())
        {
            state.instances.retain(|instance| !instance.borrow().is_over());
        }
    }

    /// `tell`: a function of game scoring's script called, its first result given; kept until the script starts.
    pub fn tell(&mut self, name: &[u8], arguments: Vec<HostValue>) -> HostValue {
        tell(&mut self.machine.scripts(), &self.shared, name, arguments)
    }

    /// The errors scripts raised, by the script, in the order each first raised one.
    pub fn errors(&self) -> Vec<(Vec<u8>, Vec<u8>)> {
        self.shared.state.borrow().errors.iter().map(|(name, error)| (name.clone(), error.clone())).collect()
    }

    /// What scripts wrote with `_CustomScriptMessage`, by the file named, in the order each was first named.
    pub fn messages(&self) -> Vec<(Vec<u8>, Vec<Vec<u8>>)> {
        self.shared.state.borrow().messages.iter().map(|(file, lines)| (file.clone(), lines.clone())).collect()
    }

    /// The campaign's global values as scripts left them (`GlobalValue`).
    pub fn global_values(&self) -> Vec<(Vec<u8>, HostValue)> {
        self.shared.state.borrow().values.iter().map(|(name, value)| (name.clone(), value.clone())).collect()
    }

    /// `wrap`: the object scripts hold for a unit or squadron, by its number, the same each time; none where the
    /// battle has none of that number.
    pub fn object(&mut self, id: u32) -> Option<HostValue> {
        let known = self.shared.state.borrow().things.contains_key(&id);
        (known || self.shared.world.borrow().thing(id).is_some())
            .then(|| crate::host_units::thing_object(&self.shared, id))
    }

    /// Game scoring's script's state: `new`, `run` or `over`, or `none` where the game has none.
    pub fn scoring_state(&self) -> &'static str {
        let state = self.shared.state.borrow();
        state.scoring.as_ref().map_or("none", |scoring| {
            let scoring = scoring.borrow();
            if scoring.is_new() {
                "new"
            } else if scoring.is_running() {
                "run"
            } else {
                "over"
            }
        })
    }

    /// The scripts' machine.
    pub fn machine(&mut self) -> &mut ScriptMachine {
        &mut self.machine
    }
}

/// `add`: an instance the host serves.
pub(crate) fn add<W>(shared: &Shared<W>, instance: &InstanceRef) {
    let mut state = shared.state.borrow_mut();
    state.sids += 1;
    let sid = state.sids;
    instance.borrow_mut().sid.get_or_insert(sid);
    state.instances.push(Rc::clone(instance));
}

fn flush_told<W: Battle>(scripts: &mut Scripts<'_>, shared: &SharedRef<W>) {
    let told = std::mem::take(&mut shared.state.borrow_mut().told);
    for (name, arguments) in told {
        tell(scripts, shared, &name, arguments);
    }
}

pub(crate) fn tell<W>(
    scripts: &mut Scripts<'_>,
    shared: &Shared<W>,
    name: &[u8],
    arguments: Vec<HostValue>,
) -> HostValue {
    let Some(scoring) = shared.state.borrow().scoring.clone() else {
        return HostValue::Nil;
    };
    if scoring.borrow().is_over() {
        return HostValue::Nil;
    }
    let environment = scoring.borrow().environment();
    let Some(environment) = environment.filter(|_| scoring.borrow().is_running()) else {
        let mut state = shared.state.borrow_mut();
        if state.told.len() < TOLD_MOST {
            state.told.push((name.to_vec(), arguments));
        }
        return HostValue::Nil;
    };
    shared.state.borrow_mut().current = Some(Rc::clone(&scoring));
    let called = scripts.call(environment, name, &arguments);
    let mut state = shared.state.borrow_mut();
    state.current = None;
    match called {
        crate::machine::Called::Returned(value) => value,
        crate::machine::Called::Missing => HostValue::Nil,
        crate::machine::Called::Failed(error) => {
            state.errors.insert([b"GameScoring.".as_slice(), name].concat(), error);
            HostValue::Nil
        }
    }
}
