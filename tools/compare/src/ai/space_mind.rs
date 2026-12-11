//! What the space AI perceives (`reference/ai/space-mind.mjs`): every perception over units, places, regions and
//! none, and equations naming perceptions.

use ai::{
    Equations, Parameter, Reason, SpaceField, SpaceMind, SpacePlayer, SpaceRetreat, SpaceTarget, SpaceTeam, SpaceUnit,
    SpaceView, Word, parse,
};
use game::Random;
use serde_json::Value;
use xml::Database;

use crate::cases::{Tally, flag, list, number, whole};
use crate::galaxy::{database, name, text};

fn place(value: &Value) -> Option<usize> {
    (!value.is_null()).then(|| whole(value))
}

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).map(|kind| kind.place()).expect("a type")
}

fn view(database: &Database, held: &Value) -> SpaceView {
    let pair = |value: &Value| (number(&value[0]), number(&value[1]));
    let units = list(&held["units"]).iter().map(|unit| SpaceUnit {
        id: u32::try_from(whole(&unit["id"])).expect("an id"),
        kind: kind(database, text(&unit["type"])),
        player: whole(&unit["player"]),
        dead: flag(&unit["dead"]),
        pad: flag(&unit["pad"]),
        hyper: flag(&unit["hyper"]),
        x: number(&unit["x"]),
        y: number(&unit["y"]),
        hit_radius: number(&unit["hitRadius"]),
        max_range: number(&unit["maxRange"]),
        weapon_range: (!unit["weapon"].is_null()).then(|| number(&unit["weapon"])),
        health_fraction: (!unit["health"].is_null()).then(|| number(&unit["health"])),
        shield: number(&unit["shield"]),
        max_shield: number(&unit["maxShield"]),
        hardpoints: list(&unit["hardpoints"])
            .iter()
            .map(|point| (text(&point[0]).to_owned(), flag(&point[1])))
            .collect(),
        structure: flag(&unit["structure"]),
        building: name(&unit["building"]).map(|built| kind(database, built)),
        pad_child: flag(&unit["padChild"]),
        pad_owner: place(&unit["padOwner"]),
        capture: flag(&unit["capture"]),
        mobile: flag(&unit["mobile"]),
        engine_alive: flag(&unit["engine"]),
        seen_by: u32::try_from(whole(&unit["seenBy"])).expect("a mask"),
    });
    let players = list(&held["players"]).iter().map(|player| SpacePlayer {
        id: number(&player["id"]) as i64,
        team: whole(&player["team"]),
        bit: u32::try_from(whole(&player["bit"])).expect("a bit"),
        reinforcements: list(&player["reinforcements"]).iter().map(|named| kind(database, text(named))).collect(),
        tech_level: number(&player["tech"]),
        pop_cap: number(&player["popCap"]),
        pop: number(&player["pop"]),
        credits: number(&player["credits"]),
        faction: text(&player["faction"]).to_owned(),
        difficulty: text(&player["difficulty"]).to_owned(),
        station: place(&player["station"]),
    });
    let teams =
        list(&held["teams"]).iter().map(|team| SpaceTeam { first_station: place(&team[0]), station: place(&team[1]) });
    let fields = list(&held["fields"]).iter().map(|field| SpaceField {
        x: number(&field["x"]),
        y: number(&field["y"]),
        radius: number(&field["r"]),
        asteroid: flag(&field["asteroid"]),
        nebula: flag(&field["nebula"]),
    });
    let retreat = (!held["retreat"].is_null()).then(|| SpaceRetreat {
        can_retreat: list(&held["retreat"]["can"]).iter().map(|can| number(can) as i32).collect(),
        active_team: place(&held["retreat"]["active"]),
    });
    SpaceView {
        units: units.collect(),
        players: players.collect(),
        teams: teams.collect(),
        fog: flag(&held["fog"]),
        campaign: flag(&held["campaign"]),
        time: number(&held["time"]),
        fields: fields.collect(),
        defender_team: place(&held["defender"]),
        retreat,
        min: pair(&held["min"]),
        max: pair(&held["max"]),
    }
}

fn target(view: &SpaceView, held: &Value) -> SpaceTarget {
    if let Some(unit) = held.get("unit") {
        return SpaceTarget::unit(view, whole(unit));
    }
    if let Some(place) = held.get("place") {
        return SpaceTarget::place(number(&place[0]), number(&place[1]), number(&place[2]));
    }
    let region = &held["region"];
    let at = |index: usize| number(&region[index]);
    SpaceTarget::region(whole(&region[0]), at(1), at(2), at(3), at(4), at(5))
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let view = view(&database, &case["world"]);
        let mut random = Random::seeded(u32::try_from(whole(&case["seed"])).expect("a seed"));
        let mut draw = || random.draw();
        let seen_at = (!case["seenAt"].is_null()).then(|| number(&case["seenAt"]));
        let seen = |target: &SpaceTarget| seen_at.unwrap_or(0.0) + target.x / 1000.0;
        let mut mind = SpaceMind::new(&database, &view, whole(&case["me"]), &mut draw);
        if seen_at.is_some() {
            mind.seen = Some(&seen);
        }
        mind.enemy_start =
            (!case["enemyStart"].is_null()).then(|| (number(&case["enemyStart"][0]), number(&case["enemyStart"][1])));
        let mut brain = Equations::default();
        brain.equations.insert("A".to_owned(), parse("Variable_Self.Force + Variable_Target.EnemyForce * 2 # 3"));
        brain.equations.insert("B".to_owned(), parse("Function_A.Evaluate + Game.Age {Parameter_Category = Fighter}"));
        let targets: Vec<SpaceTarget> = list(&case["targets"]).iter().map(|held| target(&view, held)).collect();
        let mut reason = Reason::default();
        for step in list(&case["steps"]) {
            let aimed = place(&step["target"]).map(|at| &targets[at]);
            let port = if let Some(named) = step.get("fn") {
                reason.function(&brain, &mut mind, text(named), aimed)
            } else {
                let parameters: Vec<Parameter> = list(&step["params"])
                    .iter()
                    .map(|pair| Parameter {
                        name: Word::Text(text(&pair[0]).to_owned()),
                        value: text(&pair[1]).to_owned(),
                    })
                    .collect();
                mind.perceive(text(&step["name"]), &parameters, aimed)
            };
            let what = step.get("name").map_or("function", |named| text(named));
            tally.number(index, what, port, number(&step["answer"]));
        }
    }
}
