//! Retreats (`reference/tactical/retreat.mjs`): a coordinator run step for step as the reference ran it, on the case's
//! database and a battle answering as the reference's adapter did; each call the battle is given, each answer, the
//! coordinator as saved after each step, and which types stop a retreat.

use game::Random;
use serde_json::{Value, json};
use tactical::{
    BattleKind, Line, Retreat, RetreatBattle, RetreatDisabled, RetreatRules, RetreatState, SavedCountdown, SavedFlight,
    SavedRetreat, has_retreat_prevention,
};
use xml::{Database, Object};

use crate::cases::{Tally, flag, list, number, whole};
use crate::galaxy::{encoded, same};
use crate::tactical::bounty::{database, text};

struct Player {
    faction: String,
    team: usize,
    side: bool,
    local: bool,
    blockaded: bool,
    reachable: bool,
    units: Vec<usize>,
}

struct Entity {
    player: usize,
    kind: Option<String>,
    carried: Option<String>,
    dead: bool,
    kept: bool,
    parts: Vec<usize>,
}

/// The battle as the reference's adapter answered for it, each call it is given kept as the reference wrote it.
struct Battle<'d> {
    database: &'d Database,
    kind: BattleKind,
    time: f64,
    skirmish: bool,
    players: Vec<Player>,
    entities: Vec<Entity>,
    blockers: Vec<u32>,
    disabled: RetreatDisabled,
    flies: bool,
    camera: Option<Vec<Option<f64>>>,
    cameras: usize,
    reach: bool,
    keeps: bool,
    random: Random,
    told: Vec<Value>,
}

fn optional_text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

fn wholes(value: &Value) -> Vec<usize> {
    list(value).iter().map(whole).collect()
}

impl<'d> Battle<'d> {
    fn new(database: &'d Database, setup: &Value) -> Self {
        let players = list(&setup["players"])
            .iter()
            .map(|player| Player {
                faction: text(&player["faction"]).to_owned(),
                team: whole(&player["team"]),
                side: flag(&player["side"]),
                local: flag(&player["local"]),
                blockaded: flag(&player["blockaded"]),
                reachable: flag(&player["reachable"]),
                units: wholes(&player["units"]),
            })
            .collect();
        let entities = list(&setup["entities"])
            .iter()
            .map(|entity| {
                let parts = &entity["parts"];
                let held = ["fighters", "members", "holds", "cargo"].iter().flat_map(|key| wholes(&parts[*key]));
                Entity {
                    player: whole(&entity["player"]),
                    kind: optional_text(&entity["type"]),
                    carried: optional_text(&entity["carried"]),
                    dead: flag(&entity["dead"]),
                    kept: flag(&entity["kept"]),
                    parts: held.collect(),
                }
            })
            .collect();
        let mut disabled = RetreatDisabled::default();
        let given: Vec<String> = list(&setup["disabled"]).iter().map(|faction| text(faction).to_owned()).collect();
        disabled.set_list(&given);
        let camera = setup["camera"]
            .as_array()
            .map(|totals| totals.iter().map(|total| (!total.is_null()).then(|| number(total))).collect());
        Self {
            database,
            kind: if text(&setup["kind"]) == "Space" { BattleKind::Space } else { BattleKind::Land },
            time: number(&setup["time"]),
            skirmish: flag(&setup["skirmish"]),
            players,
            entities,
            blockers: list(&setup["blockers"]).iter().map(|code| whole(code) as u32).collect(),
            disabled,
            flies: flag(&setup["flies"]),
            camera,
            cameras: 0,
            reach: flag(&setup["reach"]),
            keeps: flag(&setup["keeps"]),
            random: Random::seeded(number(&setup["seed"]) as u32),
            told: Vec::new(),
        }
    }

    fn entity(&self, entity: usize) -> &Entity {
        &self.entities[entity - 1]
    }

    /// The retreat as the reference's adapter wrote it: its player, what goes, its phase, and each player's factors.
    fn state_of(&self, state: &RetreatState<usize, usize>) -> Value {
        let phase = match state.phase {
            tactical::Phase::Countdown => "countdown",
            tactical::Phase::Flight => "flight",
        };
        let factors: Vec<Value> = (0..self.players.len())
            .map(|player| {
                let faction = &self.players[player].faction;
                json!([encoded(state.pursuit(self.database, faction)), encoded(state.damage(self.database, faction))])
            })
            .collect();
        json!([state.player, state.list, phase, factors])
    }
}

impl RetreatBattle for Battle<'_> {
    type Player = usize;
    type Entity = usize;

    fn time(&self) -> f64 {
        self.time
    }
    fn players(&self) -> Vec<usize> {
        (0..self.players.len()).collect()
    }
    fn faction_of(&self, player: usize) -> String {
        self.players[player].faction.clone()
    }
    fn team_of(&self, player: usize) -> usize {
        self.players[player].team
    }
    fn is_side(&self, player: usize) -> bool {
        self.players[player].side
    }
    fn is_local(&self, player: usize) -> bool {
        self.players[player].local
    }
    fn skirmish_rules(&self) -> bool {
        self.skirmish
    }
    fn retreat_disabled(&self, faction: &str) -> bool {
        self.disabled.contains(faction)
    }
    fn blocker(&self, player: usize) -> u32 {
        self.blockers[player]
    }
    fn units(&self, player: usize) -> Vec<usize> {
        self.players[player].units.clone()
    }
    fn everything(&self, player: usize) -> Vec<usize> {
        let standing =
            |(place, entity): (usize, &Entity)| (entity.player == player && !entity.dead).then_some(place + 1);
        self.entities.iter().enumerate().filter_map(standing).collect()
    }
    fn blockaded(&self, player: usize) -> bool {
        self.kind == BattleKind::Land && self.players[player].blockaded
    }
    fn type_of<'a>(&self, database: &'a Database, entity: usize) -> Option<Object<'a>> {
        self.entity(entity).kind.as_deref().and_then(|name| database.object_type(name))
    }
    fn carried<'a>(&self, database: &'a Database, entity: usize) -> Option<Object<'a>> {
        self.entity(entity).carried.as_deref().and_then(|name| database.object_type(name))
    }
    fn parts(&self, entity: usize) -> Vec<usize> {
        self.entity(entity).parts.clone()
    }
    fn dead(&self, entity: usize) -> bool {
        self.entity(entity).dead
    }
    fn flies(&self) -> bool {
        self.flies
    }
    fn retreat_reachable(&self, player: usize) -> bool {
        !self.reach || self.players[player].reachable
    }
    fn kept_anyway(&self, entity: usize) -> bool {
        self.keeps && self.entity(entity).kept
    }
    fn draw(&mut self) -> f64 {
        self.random.draw()
    }
    fn camera_start(&mut self, state: &RetreatState<usize, usize>, list: &[usize]) -> Option<f64> {
        let totals = self.camera.as_ref()?;
        let total = totals[self.cameras % totals.len()];
        self.cameras += 1;
        self.told.push(json!(["cameraStart", self.state_of(state), list]));
        total
    }

    fn play(&mut self, sound: &str, player: usize) {
        self.told.push(json!(["play", sound, player]));
    }
    fn generic(&mut self, name: &str) {
        self.told.push(json!(["generic", name]));
    }
    fn show(&mut self, line: Option<Line>) {
        let line = line.map(|line| json!([line.text, line.color, encoded(line.left)]));
        self.told.push(json!(["show", line]));
    }
    fn begin(&mut self, state: &RetreatState<usize, usize>) {
        let state = self.state_of(state);
        self.told.push(json!(["begin", state]));
    }
    fn cancelled(&mut self, state: &RetreatState<usize, usize>) {
        let state = self.state_of(state);
        self.told.push(json!(["cancelled", state]));
    }
    fn flight_start(&mut self, state: &RetreatState<usize, usize>, list: &[usize]) {
        let state = self.state_of(state);
        self.told.push(json!(["flightStart", state, list]));
    }
    fn camera_frame(&mut self, frame: f64) {
        self.told.push(json!(["cameraFrame", encoded(frame)]));
    }
    fn camera_end(&mut self) {
        self.told.push(json!(["cameraEnd"]));
    }
    fn explode(&mut self, player: usize) {
        self.told.push(json!(["explode", player]));
    }
    fn released(&mut self, entity: usize) {
        self.told.push(json!(["released", entity]));
    }
    fn move_by(&mut self, entity: usize, distance: f64) {
        self.told.push(json!(["move", entity, encoded(distance)]));
    }
    fn end(&mut self, enemy: Option<usize>, player: usize) {
        self.told.push(json!(["end", enemy, player]));
    }
    fn remove(&mut self, entity: usize, lost: bool) {
        self.told.push(json!(["remove", entity, lost]));
        self.entities[entity - 1].dead = true;
    }
    fn flight_end(&mut self, state: &RetreatState<usize, usize>) {
        let state = self.state_of(state);
        self.told.push(json!(["flightEnd", state]));
    }
}

/// The coordinator as the reference's `snapshot` wrote it.
fn saved(saved: &SavedRetreat<usize>) -> Value {
    let place = |player: Option<usize>| player.map_or(json!(-1), |player| json!(player));
    let mut out = json!({ "start": encoded(saved.start), "done": saved.done });
    if let Some(SavedCountdown { player, left, list }) = &saved.countdown {
        out["active"] = json!({ "player": place(*player), "left": encoded(*left), "list": list });
    }
    if let Some(SavedFlight { player, list, frame, released, wait, acc, total }) = &saved.flight {
        out["flight"] = json!({ "player": place(*player), "list": list, "frame": encoded(*frame),
            "released": encoded(*released), "wait": encoded(*wait), "acc": encoded(*acc), "total": encoded(*total) });
    }
    out
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["files"]);
        for (name, expected) in list(&case["names"]).iter().zip(list(&case["prevention"])) {
            let kind = database.object_type(text(name));
            let prevents = kind.is_some_and(|kind| has_retreat_prevention(&database, &kind));
            tally.text(index, "prevention", &prevents.to_string(), &flag(expected).to_string());
        }
        let setup = &case["setup"];
        let mut battle = Battle::new(&database, setup);
        let principals =
            setup["principals"].as_array().map(|names| names.iter().map(|name| text(name).to_owned()).collect());
        let rules = RetreatRules { kind: battle.kind, campaign: flag(&setup["campaign"]), principals };
        let mut retreat = Retreat::new(rules.clone(), battle.time);
        for step in list(&case["steps"]) {
            battle.told.clear();
            let kind = text(&step["kind"]);
            let answer = match kind {
                "request" => json!(retreat.request(&mut battle, &database, whole(&step["player"]))),
                "faction" => json!(retreat.request_by_faction(&mut battle, &database, text(&step["faction"]))),
                "script" => json!(retreat.request_by_script(&mut battle, &database, text(&step["faction"]))),
                "plan" => {
                    let player = step["player"].as_u64().map(|player| player as usize);
                    json!(retreat.request_by_plan(&mut battle, &database, player))
                }
                "can" => {
                    let asked: Vec<Value> = (0..battle.players.len())
                        .map(|player| {
                            let code = retreat.can_retreat(&battle, &database, player);
                            let refusals: Vec<String> =
                                (1..=7).map(|code| retreat.refusal(&battle, &database, player, code)).collect();
                            json!([code, refusals])
                        })
                        .collect();
                    json!(asked)
                }
                "cancel" => {
                    retreat.cancel(&mut battle, &database, flag(&step["automatic"]));
                    Value::Null
                }
                "step" | "run" => {
                    let seconds = number(&step["seconds"]);
                    for _ in 0..whole(&step["times"]) {
                        battle.time += seconds;
                        retreat.step(&mut battle, &database, seconds);
                    }
                    Value::Null
                }
                "change" => {
                    change(&mut battle, step);
                    Value::Null
                }
                "save" => {
                    let kept = retreat.snapshot(&battle);
                    retreat = Retreat::new(rules.clone(), battle.time);
                    retreat.restore(&mut battle, &database, &kept);
                    Value::Null
                }
                other => panic!("no step {other}"),
            };
            if !step["answer"].is_null() || !answer.is_null() {
                same(tally, index, &format!("{kind}: answer"), &answer, &step["answer"]);
            }
            let expected = list(&step["told"]);
            tally.number(index, &format!("{kind}: calls"), battle.told.len() as f64, expected.len() as f64);
            for (told, expected) in battle.told.iter().zip(expected) {
                same(tally, index, &format!("{kind}: {}", text(&expected[0])), told, expected);
            }
            same(tally, index, &format!("{kind}: saved"), &saved(&retreat.snapshot(&battle)), &step["saved"]);
            let disabled: Vec<Value> = battle.disabled.list().iter().map(|faction| json!(faction)).collect();
            same(tally, index, "disabled", &json!(disabled), &step["disabled"]);
        }
    }
}

/// A change to what blocks a side, as the case made it.
fn change(battle: &mut Battle<'_>, step: &Value) {
    match text(&step["what"]) {
        "blocker" => battle.blockers[whole(&step["player"])] = whole(&step["code"]) as u32,
        "skirmish" => battle.skirmish = flag(&step["on"]),
        "disable" => battle.disabled.set(text(&step["faction"]), true),
        "enable" => battle.disabled.set(text(&step["faction"]), false),
        "kill" => {
            if let Some(entity) = step["entity"].as_u64() {
                battle.entities[entity as usize - 1].dead = true;
            }
        }
        other => panic!("no change {other}"),
    }
}
