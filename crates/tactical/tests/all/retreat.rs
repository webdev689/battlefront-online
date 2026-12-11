//! A side's retreat through its public coordinator, on databases built here and a battle that keeps what it is told;
//! the expected values are the reference's own `retreat.js` on the same files.

use std::collections::BTreeMap;

use game::Random;
use xml::{Database, Object};

use tactical::{
    BattleKind, Line, Retreat, RetreatBattle, RetreatDisabled, RetreatRules, RetreatState, has_retreat_prevention,
};

const FACTIONS: &str = r#"<Factions>
<Faction Name="Empire"><Is_Playable>Yes</Is_Playable>
  <Space_Retreat_Countdown_Seconds>1</Space_Retreat_Countdown_Seconds>
  <Space_Retreat_Countdown_Text_ID>TEXT_RETREAT</Space_Retreat_Countdown_Text_ID>
  <Space_Retreat_Countdown_Color_RGBA>255,0,0,255</Space_Retreat_Countdown_Color_RGBA>
  <Space_Retreat_Begin_SFXEvent>Begin</Space_Retreat_Begin_SFXEvent>
  <Space_Retreat_Enemy_Begin_SFXEvent>Enemy</Space_Retreat_Enemy_Begin_SFXEvent>
  <Space_Retreat_Cancel_SFXEvent>Cancel</Space_Retreat_Cancel_SFXEvent>
  <Space_Retreat_Not_Allowed_SFXEvent>No</Space_Retreat_Not_Allowed_SFXEvent>
  <Space_Retreat_Not_Allowed_Reason_2_SFXEvent> Prevented </Space_Retreat_Not_Allowed_Reason_2_SFXEvent>
  <Space_Retreat_Unit_Increment_Wait_Frames>2</Space_Retreat_Unit_Increment_Wait_Frames>
  <Space_Retreat_Flight_Move_Increment>100</Space_Retreat_Flight_Move_Increment>
  <Space_Retreat_Pursue_Max_Speed_Mod_Factor>1.5</Space_Retreat_Pursue_Max_Speed_Mod_Factor>
  <Land_Retreat_Countdown_Seconds>2</Land_Retreat_Countdown_Seconds>
</Faction>
<Faction Name="Rebel"><Is_Playable>yes</Is_Playable></Faction>
<Faction Name="Hutts"><Is_Playable>No</Is_Playable></Faction>
</Factions>"#;

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Frigate">
  <SFXEvent_Retreat_Start> Frigate_Go </SFXEvent_Retreat_Start><SFXEvent_Retreat_Cancel>Frigate_Stay</SFXEvent_Retreat_Cancel>
</SpaceUnit>
<SpaceUnit Name="Hero"><Is_Named_Hero>Yes</Is_Named_Hero></SpaceUnit>
<SpaceUnit Name="Shielded"><Abilities SubObjectList="Yes">
  <Retreat_Protection_Ability Name="a"><Retreat_Loss_Mitigation>0.25</Retreat_Loss_Mitigation>
    <Stacking_Category>1</Stacking_Category></Retreat_Protection_Ability>
  <RETREAT_PROTECTION_ABILITY Name="b"><Retreat_Loss_Mitigation>0.5</Retreat_Loss_Mitigation>
    <Stacking_Category>1</Stacking_Category></RETREAT_PROTECTION_ABILITY>
  <Retreat_Protection_Ability Name="c"><Retreat_Loss_Mitigation>1</Retreat_Loss_Mitigation></Retreat_Protection_Ability>
  <Retreat_Protection_Ability Name="d"><Retreat_Loss_Mitigation>0.25</Retreat_Loss_Mitigation></Retreat_Protection_Ability>
</Abilities></SpaceUnit>
<SpaceUnit Name="Interdictor"><Abilities SubObjectList="Yes">
  <retreat_prevention_ability Name="p"/></Abilities></SpaceUnit>
<SpaceUnit Name="Idle_Interdictor"><Abilities SubObjectList="Yes">
  <Retreat_Prevention_Ability Name="p"><Initially_Enabled> false </Initially_Enabled></Retreat_Prevention_Ability>
</Abilities></SpaceUnit>
<SpaceUnit Name="Escort"><Squadron_Units>Frigate, Interdictor</Squadron_Units></SpaceUnit>
<SpaceUnit Name="Runner"><Prevents_Blockade_Run_Attrition>yes</Prevents_Blockade_Run_Attrition></SpaceUnit>
</Units>"#;

/// A database of the factions and units above and the constants given.
fn database(constants: &str) -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("Factions.xml", FACTIONS.to_owned()),
        ("Units.xml", UNITS.to_owned()),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

const ALLOWED: &str = "<Space_Retreat_Allowed_Countdown_Seconds>5</Space_Retreat_Allowed_Countdown_Seconds>";

struct Side {
    faction: &'static str,
    team: usize,
    side: bool,
    blockaded: bool,
}

struct Held {
    player: usize,
    kind: &'static str,
    carries: Option<&'static str>,
    dead: bool,
    parts: Vec<usize>,
}

/// A battle of players by place and what they hold by place, keeping each thing it is told as a line of text.
struct Battle {
    time: f64,
    players: Vec<Side>,
    entities: Vec<Held>,
    blockers: Vec<u32>,
    disabled: RetreatDisabled,
    flies: bool,
    camera: Option<f64>,
    random: Random,
    told: Vec<String>,
}

const fn side(faction: &'static str, team: usize) -> Side {
    Side { faction, team, side: true, blockaded: false }
}

fn held(player: usize, kind: &'static str) -> Held {
    Held { player, kind, carries: None, dead: false, parts: Vec::new() }
}

impl Battle {
    /// The Empire's player 0 against the Rebels' player 1, with a Rebel onlooker 2, at time 10.
    fn new(entities: Vec<Held>) -> Self {
        let players = vec![side("Empire", 0), side("Rebel", 1), Side { side: false, ..side("Rebel", 1) }];
        let blockers = vec![0; players.len()];
        let disabled = RetreatDisabled::default();
        Self {
            time: 10.0,
            players,
            entities,
            blockers,
            disabled,
            flies: false,
            camera: None,
            random: Random::seeded(1),
            told: Vec::new(),
        }
    }

    fn told(&mut self) -> Vec<String> {
        std::mem::take(&mut self.told)
    }
}

impl RetreatBattle for Battle {
    type Player = usize;
    type Entity = usize;

    fn time(&self) -> f64 {
        self.time
    }
    fn players(&self) -> Vec<usize> {
        (0..self.players.len()).collect()
    }
    fn faction_of(&self, player: usize) -> String {
        self.players[player].faction.to_owned()
    }
    fn team_of(&self, player: usize) -> usize {
        self.players[player].team
    }
    fn is_side(&self, player: usize) -> bool {
        self.players[player].side
    }
    fn retreat_disabled(&self, faction: &str) -> bool {
        self.disabled.contains(faction)
    }
    fn blocker(&self, player: usize) -> u32 {
        self.blockers[player]
    }
    fn units(&self, player: usize) -> Vec<usize> {
        (0..self.entities.len()).filter(|&entity| self.entities[entity].player == player).collect()
    }
    fn everything(&self, player: usize) -> Vec<usize> {
        self.units(player).into_iter().filter(|&entity| !self.entities[entity].dead).collect()
    }
    fn blockaded(&self, player: usize) -> bool {
        self.players[player].blockaded
    }
    fn type_of<'d>(&self, database: &'d Database, entity: usize) -> Option<Object<'d>> {
        database.object_type(self.entities[entity].kind)
    }
    fn carried<'d>(&self, database: &'d Database, entity: usize) -> Option<Object<'d>> {
        database.object_type(self.entities[entity].carries?)
    }
    fn parts(&self, entity: usize) -> Vec<usize> {
        self.entities[entity].parts.clone()
    }
    fn dead(&self, entity: usize) -> bool {
        self.entities[entity].dead
    }
    fn flies(&self) -> bool {
        self.flies
    }
    fn draw(&mut self) -> f64 {
        self.random.draw()
    }
    fn camera_start(&mut self, _state: &RetreatState<usize, usize>, list: &[usize]) -> Option<f64> {
        self.told.push(format!("camera {list:?}"));
        self.camera
    }
    fn play(&mut self, sound: &str, player: usize) {
        self.told.push(format!("play {sound:?} to {player}"));
    }
    fn generic(&mut self, name: &str) {
        self.told.push(name.to_owned());
    }
    fn show(&mut self, line: Option<Line>) {
        self.told.push(match line {
            Some(Line { text, color, left }) => format!("show {text} {color} {left}"),
            None => "show none".to_owned(),
        });
    }
    fn begin(&mut self, state: &RetreatState<usize, usize>) {
        self.told.push(format!("begin {} {:?}", state.player, state.list));
    }
    fn cancelled(&mut self, state: &RetreatState<usize, usize>) {
        self.told.push(format!("cancelled {}", state.player));
    }
    fn flight_start(&mut self, _state: &RetreatState<usize, usize>, list: &[usize]) {
        self.told.push(format!("flight {list:?}"));
    }
    fn camera_frame(&mut self, _frame: f64) {}
    fn camera_end(&mut self) {
        self.told.push("camera end".to_owned());
    }
    fn explode(&mut self, player: usize) {
        self.told.push(format!("explode {player}"));
    }
    fn released(&mut self, entity: usize) {
        self.told.push(format!("released {entity}"));
    }
    fn move_by(&mut self, entity: usize, distance: f64) {
        self.told.push(format!("move {entity} {distance}"));
    }
    fn end(&mut self, enemy: Option<usize>, player: usize) {
        self.told.push(format!("end {enemy:?} {player}"));
    }
    fn remove(&mut self, entity: usize, lost: bool) {
        self.told.push(format!("remove {entity} {}", if lost { "lost" } else { "gone" }));
        self.entities[entity].dead = true;
    }
    fn flight_end(&mut self, state: &RetreatState<usize, usize>) {
        self.told.push(format!("flight end {:?}", state.phase));
    }
}

fn space() -> Retreat<usize, usize> {
    Retreat::new(RetreatRules { kind: BattleKind::Space, campaign: true, principals: None }, 0.0)
}

#[test]
fn a_side_counts_down_then_goes_and_what_it_leaves_is_taken() {
    let database = database(ALLOWED);
    let dead = Held { dead: true, ..held(0, "Frigate") };
    let mut battle = Battle::new(vec![held(0, "Frigate"), held(0, "Hero"), dead, held(1, "Frigate")]);
    let mut retreat = space();
    assert_eq!(retreat.request(&mut battle, &database, 0), 0);
    let begun =
        ["begin 0 [0, 1, 2]", "play \"Frigate_Go\" to 0", "play \"Enemy\" to 1", "show TEXT_RETREAT 255,0,0,255 1"];
    assert_eq!(battle.told(), begun, "the onlooker is told nothing");
    assert_eq!(retreat.state().map(|state| state.pursuit(&database, "Empire")), Some(1.5));
    retreat.step(&mut battle, &database, 0.5);
    assert_eq!(battle.told(), ["show TEXT_RETREAT 255,0,0,255 0.5"]);
    retreat.step(&mut battle, &database, 0.5);
    let gone = ["show none", "end Some(1) 0", "remove 0 gone", "remove 1 gone", "flight end Flight"];
    assert_eq!(battle.told(), gone);
    assert_eq!(battle.random.draws(), 2, "a draw for each that carries no hero, the dead too");
    assert!(retreat.done() && retreat.state().is_none());
    assert_eq!(retreat.can_retreat(&battle, &database, 1), 1, "none once one has gone");
}

#[test]
fn a_side_may_not_retreat_too_soon_nor_against_its_campaign() {
    let database = database(ALLOWED);
    let mut battle = Battle::new(vec![held(0, "Frigate"), held(1, "Frigate")]);
    battle.time = 4.0;
    let mut retreat = space();
    assert_eq!(retreat.request(&mut battle, &database, 0), 2);
    assert_eq!(battle.told(), ["play \"No\" to 0"]);
    battle.time = 10.0;
    for (code, sound) in [(4, "Prevented"), (3, "No"), (6, "No"), (7, "No")] {
        battle.blockers[0] = code;
        assert_eq!(retreat.request(&mut battle, &database, 0), code);
        assert_eq!(battle.told(), [format!("play {sound:?} to 0")]);
    }
    battle.blockers[0] = 0;
    assert_eq!(retreat.can_retreat(&battle, &database, 2), 1, "not a side");
    battle.disabled.set("empire", true);
    assert_eq!(retreat.can_retreat(&battle, &database, 0), 1, "stopped by its campaign");
    battle.disabled.set("EMPIRE", false);
    battle.players[0].faction = "Hutts";
    assert_eq!(retreat.can_retreat(&battle, &database, 0), 1, "not playable");
    battle.players[0].faction = "Empire";
    let mut named = Retreat::new(
        RetreatRules { kind: BattleKind::Space, campaign: true, principals: Some(vec!["rebel".to_owned()]) },
        0.0,
    );
    assert_eq!([named.can_retreat(&battle, &database, 0), named.can_retreat(&battle, &database, 1)], [1, 0]);
    assert_eq!(named.request(&mut battle, &database, 1), 0);
    battle.told();
    assert_eq!(named.request(&mut battle, &database, 0), 1, "not a campaign's side");
    assert_eq!(named.can_retreat(&battle, &database, 1), 0);
    let skirmish = RetreatRules { kind: BattleKind::Space, campaign: false, principals: None };
    assert_eq!(Retreat::new(skirmish, 0.0).can_retreat(&battle, &database, 0), 1);
}

#[test]
fn one_side_retreats_at_a_time_and_asking_again_cancels() {
    let database = database(ALLOWED);
    let mut battle = Battle::new(vec![held(0, "Frigate"), held(1, "Hero")]);
    let mut retreat = space();
    assert_eq!(retreat.request(&mut battle, &database, 1), 0);
    battle.told();
    assert_eq!(retreat.can_retreat(&battle, &database, 0), 5);
    assert_eq!(retreat.request(&mut battle, &database, 1), 0);
    assert_eq!(battle.told(), ["cancelled 1", "play \"\" to 1", "show none"], "the Rebels have no cancel sound");
    retreat.request(&mut battle, &database, 0);
    battle.told();
    assert_eq!(retreat.request(&mut battle, &database, 0), 0);
    assert_eq!(battle.told(), ["cancelled 0", "play \"Frigate_Stay\" to 0", "show none"]);
    retreat.request(&mut battle, &database, 0);
    battle.told();
    battle.blockers[0] = 4;
    retreat.step(&mut battle, &database, 0.25);
    let automatic = ["cancelled 0", "play \"Cancel\" to 0", "show none"];
    assert_eq!(battle.told(), automatic, "cancelled by itself, its sound the faction's");
}

#[test]
fn the_ai_and_scripts_ask_for_a_faction() {
    let database = database(ALLOWED);
    let mut battle = Battle::new(vec![held(0, "Frigate"), held(1, "Frigate")]);
    let mut retreat = space();
    assert!(!retreat.request_by_faction(&mut battle, &database, "Hutts"));
    assert!(retreat.request_by_faction(&mut battle, &database, "rebel"));
    assert!(!retreat.request_by_script(&mut battle, &database, "EMPIRE"), "while one counts down");
    assert_eq!(retreat.request_by_plan(&mut battle, &database, Some(1)), 5);
    assert_eq!(retreat.request_by_plan(&mut battle, &database, None), 1);
    battle.told();
    let mut retreat = space();
    battle.time = 1.0;
    assert!(!retreat.request_by_script(&mut battle, &database, "Empire"), "too soon, and no refusal played");
    assert_eq!(battle.told(), Vec::<String>::new());
    assert!(!retreat.request_by_faction(&mut battle, &database, "Empire"));
    assert_eq!(battle.told(), ["play \"No\" to 0"]);
}

/// The units each retreat with the attrition given loses, and the draws it takes.
fn lost(constants: &str, kind: BattleKind, entities: Vec<Held>, blockaded: bool) -> (Vec<usize>, u64) {
    let database = database(&format!(
        "{ALLOWED}<Land_Retreat_Allowed_Countdown_Seconds>0</Land_Retreat_Allowed_Countdown_Seconds>{constants}"
    ));
    let mut battle = Battle::new(entities);
    battle.players[0].blockaded = blockaded;
    let mut retreat = Retreat::new(RetreatRules { kind, campaign: true, principals: None }, 0.0);
    retreat.request(&mut battle, &database, 0);
    retreat.step(&mut battle, &database, 5.0);
    let told = battle.told();
    let lost = told.iter().filter_map(|line| line.strip_suffix(" lost")?.strip_prefix("remove ")?.parse().ok());
    (lost.collect(), battle.random.draws())
}

#[test]
fn units_are_lost_at_the_attrition_but_heroes_and_those_carrying_them() {
    let always = "<Space_Retreat_Attrition_Factor>1</Space_Retreat_Attrition_Factor>";
    let carrier = Held { parts: vec![2], ..held(0, "Frigate") };
    let transport = Held { carries: Some("Hero"), ..held(0, "Frigate") };
    let entities = vec![held(0, "Frigate"), carrier, held(0, "Hero"), held(0, "Frigate"), transport];
    assert_eq!(lost(always, BattleKind::Space, entities, false), (vec![0, 3], 2), "one holds a hero, one carries one");
    let never = "<Space_Retreat_Attrition_Factor>0.5</Space_Retreat_Attrition_Factor>";
    let shielded = vec![held(0, "Frigate"), held(0, "Shielded"), held(0, "Frigate")];
    assert_eq!(lost(never, BattleKind::Space, shielded, false), (vec![], 3), "the best in each category, summed");
}

#[test]
fn shields_protect_by_their_sum() {
    // 1 less 0.5 and 0.25: each unit lost at a draw below 0.25.
    let attrition = "<Space_Retreat_Attrition_Factor>1</Space_Retreat_Attrition_Factor>";
    let entities = (0..12).map(|place| held(0, if place == 0 { "Shielded" } else { "Frigate" })).collect();
    let (lost, draws) = lost(attrition, BattleKind::Space, entities, false);
    let mut random = Random::seeded(1);
    let expected: Vec<usize> = (0..12).filter(|_| random.draw() < 1.0 - 0.75).collect();
    assert!(!expected.is_empty());
    assert_eq!((lost, draws), (expected, 12));
}

#[test]
fn a_draw_at_the_chance_itself_keeps_the_unit() {
    // This state's first draw is just below 0.5, and its second exactly 0.5.
    let database = database(&format!("{ALLOWED}<Space_Retreat_Attrition_Factor>0.5</Space_Retreat_Attrition_Factor>"));
    let mut battle = Battle::new(vec![held(0, "Frigate"), held(0, "Frigate"), held(1, "Frigate")]);
    battle.random.set_state([0, 0, 0, 0x7fff_ffff]);
    let mut retreat = space();
    retreat.request(&mut battle, &database, 0);
    battle.told();
    retreat.step(&mut battle, &database, 1.0);
    let gone = ["show none", "remove 0 lost", "end Some(1) 0", "remove 1 gone", "flight end Flight"];
    assert_eq!(battle.told(), gone);
}

#[test]
fn a_blockade_adds_its_attrition_on_land_unless_a_unit_runs_it() {
    let blockade = "<Blockade_Run_Attrition_Factor>1</Blockade_Run_Attrition_Factor>";
    let units = || vec![held(0, "Frigate"), held(0, "Frigate")];
    assert_eq!(lost(blockade, BattleKind::Land, units(), true), (vec![0, 1], 2));
    assert_eq!(lost(blockade, BattleKind::Land, units(), false).0, Vec::<usize>::new());
    assert_eq!(lost(blockade, BattleKind::Space, units(), true).0, Vec::<usize>::new(), "not in space");
    let run = vec![held(0, "Frigate"), held(0, "Runner")];
    assert_eq!(lost(blockade, BattleKind::Land, run, true).0, Vec::<usize>::new());
}

/// A retreat flown out, as told from the step it goes to its last; the time each step is given.
fn flown(camera: Option<f64>, seconds: f64) -> Vec<String> {
    let database = database(ALLOWED);
    let mut battle = Battle::new(vec![held(0, "Frigate"), held(0, "Frigate"), held(0, "Frigate"), held(1, "Frigate")]);
    battle.flies = true;
    battle.camera = camera;
    let mut retreat = space();
    retreat.request(&mut battle, &database, 0);
    battle.told();
    retreat.step(&mut battle, &database, 1.0);
    let mut told = battle.told();
    // One that went dies before the flight's first frame, and flies on.
    battle.entities[2].dead = true;
    while retreat.flying() {
        retreat.step(&mut battle, &database, seconds);
        told.extend(battle.told());
    }
    told
}

#[test]
fn a_flight_moves_all_slowly_then_lets_each_go_in_turn() {
    let told = flown(None, 1.0 / 30.0);
    let slow: Vec<&String> = told.iter().filter(|line| *line == "move 0 8.125").collect();
    assert_eq!(slow.len(), 29, "the first 29 frames");
    assert_eq!(told[..3], ["show none", "camera [0, 1, 2]", "flight [0, 1, 2]"]);
    let after: Vec<&str> = told.iter().map(String::as_str).skip(3 + 29 * 3).take(12).collect();
    let expected = [
        "move 0 100",
        "move 1 8.125",
        "move 2 8.125",
        "released 0",
        "move 0 100",
        "move 1 100",
        "move 2 8.125",
        "released 1",
        "move 0 100",
        "move 1 100",
        "move 2 8.125",
        "move 0 100",
    ];
    assert_eq!(after, expected, "let go one by one, two frames apart, at the faction's speed");
    let last =
        ["retreat_complete", "camera end", "end Some(1) 0", "remove 0 gone", "remove 1 gone", "flight end Flight"];
    assert_eq!(told[told.len() - 6..], last, "the dead one is not taken again");
    assert!(!told.iter().any(|line| line.starts_with("explode")), "89 frames");
    let long = flown(Some(200.0), 0.5);
    let explosion = long.iter().position(|line| line == "explode 0");
    assert_eq!(explosion.map(|at| &long[at + 1..]), Some(&long[long.len() - 6..]), "the station blows up at 181");
    assert!(long.iter().any(|line| line == "released 2"));
}

#[test]
fn a_flight_the_camera_gives_no_frames_ends_at_once() {
    let told = flown(Some(0.0), 1.0);
    let finished = [
        "show none",
        "camera [0, 1, 2]",
        "flight [0, 1, 2]",
        "retreat_complete",
        "camera end",
        "end Some(1) 0",
        "remove 0 gone",
        "remove 1 gone",
        "remove 2 gone",
        "flight end Flight",
    ];
    assert_eq!(told, finished);
}

#[test]
fn a_saved_retreat_goes_on_as_it_would_have() {
    let database = database(ALLOWED);
    let make = || {
        let mut battle = Battle::new(vec![held(0, "Frigate"), held(0, "Frigate"), held(1, "Frigate")]);
        battle.flies = true;
        battle
    };
    let run = |save_at: Option<usize>| {
        let mut battle = make();
        let mut retreat = space();
        retreat.request(&mut battle, &database, 0);
        for step in 0..12 {
            if save_at == Some(step) {
                let saved = retreat.snapshot(&battle);
                retreat = space();
                retreat.restore(&mut battle, &database, &saved);
            }
            retreat.step(&mut battle, &database, 0.2);
        }
        battle
            .told()
            .into_iter()
            .filter(|line| !line.starts_with("show") && !line.starts_with("begin"))
            .collect::<Vec<_>>()
    };
    let whole = run(None);
    for save_at in [2, 6, 9] {
        let restored = run(Some(save_at));
        let flight = |told: &[String]| told.iter().filter(|line| line.starts_with("move")).count();
        assert_eq!(flight(&restored), flight(&whole), "saved at step {save_at}");
        assert_eq!(restored.last(), whole.last());
    }
}

#[test]
fn a_type_stops_retreats_where_it_or_its_squadron_prevents_them() {
    let database = database("");
    let prevents = |name: &str| has_retreat_prevention(&database, &database.object_type(name).unwrap());
    let names = ["Interdictor", "Idle_Interdictor", "Escort", "Frigate"];
    assert_eq!(names.map(prevents), [true, false, true, false]);
}

#[test]
fn the_disabled_list_holds_each_faction_once_in_upper_case() {
    let mut disabled = RetreatDisabled::default();
    disabled.set_list(&["Empire".to_owned(), "rebel".to_owned(), "EMPIRE".to_owned()]);
    assert_eq!(disabled.list(), ["EMPIRE", "REBEL"]);
    disabled.set("empire", false);
    disabled.set("Empire", true);
    assert_eq!(disabled.list(), ["REBEL", "EMPIRE"]);
    assert!(disabled.contains("rebel") && !disabled.contains("Hutts"));
}
