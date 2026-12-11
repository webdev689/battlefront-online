//! One step of a corruption case, as the reference's script takes it.

use galaxy::{
    Corrupted, CorruptionActivation, CorruptionChoice, CorruptionTurn, GalacticUnit, Galaxy, PanelSide, Siphoned,
    UnitPlace, activate_corruption, activate_removal, activate_siphon, ai_pick, can_corrupt, can_remove, choices_of,
    execute_corruption, mission_result, requirements, set_corruption_now, step_corruption, type_abilities, type_named,
};
use serde_json::{Value, json};
use xml::{CampaignData, Database};

use super::{place_value, type_name};
use crate::cases::{flag, number, whole};
use crate::galaxy::{encoded, owned, text};

/// A step's answer, the units the story despawned, and the mission queued.
pub(super) struct Done {
    pub answer: Value,
    pub despawned: Vec<Value>,
    pub mission: Value,
}

fn row(database: &Database, choice: &CorruptionChoice) -> Value {
    let units: Vec<Value> = choice.units.iter().map(|&kind| type_name(database, Some(kind))).collect();
    let mode = choice.land.map(|land| if land { "land" } else { "space" });
    json!([
        choice.slot,
        choice.kind,
        encoded(choice.cost),
        units,
        encoded(choice.unit_count),
        choice.mission_kind,
        encoded(choice.mission_count),
        choice.planets,
        choice.map,
        choice.script,
        mode,
        encoded(choice.bonus),
        choice.unlock
    ])
}

fn place(held: &Value) -> Option<UnitPlace> {
    (!held.is_null()).then(|| {
        let (at, unit) = (whole(&held[1]), whole(&held[2]));
        if text(&held[0]) == "fleet" {
            UnitPlace::Fleet { fleet: at, unit }
        } else {
            UnitPlace::Garrison { planet: at, unit }
        }
    })
}

fn turn(step: &Value) -> CorruptionTurn {
    let flags = &step["flags"];
    let side = match text(&flags["side"]) {
        "ai" => PanelSide::Ai,
        "local" => PanelSide::Local,
        _ => PanelSide::Remote,
    };
    CorruptionTurn { side, missions: flag(&flags["missions"]), tactical_busy: flag(&flags["busy"]), story: true }
}

/// What a corruption did, for the comparison: the reference's answer, its despawns (the actor last) and mission.
fn corrupted(done: Option<Corrupted>, out: &mut Done) {
    let Some(done) = done else { return };
    out.answer = json!(true);
    out.despawned.extend(done.hero.map(place_value));
    out.despawned.extend(done.despawned.into_iter().map(place_value));
    out.despawned.push(json!("actor"));
    out.mission = done.mission.map_or(Value::Null, |mission| {
        let mode = if mission.land { "land" } else { "space" };
        json!([mission.planet, mode, mission.attacker, mission.defender, mission.map, mission.script, mission.kind])
    });
}

pub(super) fn step(galaxy: &mut Galaxy, data: (&Database, &CampaignData), step: &Value) -> Done {
    let database = data.0;
    let mut out = Done { answer: Value::Null, despawned: Vec::new(), mission: Value::Null };
    let planet = if step["p"].is_null() { 0 } else { whole(&step["p"]) };
    let owner = owned(&step["owner"]);
    let owner = owner.as_deref();
    let choices =
        || database.types.at(galaxy.planets[planet].kind).map(|kind| choices_of(database, &kind)).unwrap_or_default();
    let actor = |galaxy: &Galaxy, held: Option<UnitPlace>| match held {
        Some(at) => GalacticUnit { dead: false, ..galaxy.unit(at).clone() },
        None => GalacticUnit {
            kind: database.object_type(text(&step["actor"])).expect("an actor").place(),
            owner: owner.map(str::to_owned),
            ..GalacticUnit::default()
        },
    };
    let ability = || type_abilities(database, database.object_type("Agent").expect("an agent").place())[0];
    match text(&step["op"]) {
        "choices" => out.answer = json!(choices().iter().map(|choice| row(database, choice)).collect::<Vec<_>>()),
        "named" => out.answer = json!(type_named(text(&step["name"]))),
        "can" => out.answer = json!([can_corrupt(galaxy, database, owner, planet), can_remove(galaxy, owner, planet)]),
        "requirements" => {
            let met = requirements(galaxy, database, whole(&step["pl"]), &choices()[whole(&step["c"])]);
            out.answer = json!([met.credits, met.missions, met.planets, met.units, met.have_units, met.have_missions]);
        }
        "pick" => {
            let choices = choices();
            let pick = ai_pick(galaxy, database, whole(&step["pl"]), &choices);
            out.answer = json!([pick, galaxy.random.state()]);
        }
        "activate" => {
            let held = place(&step["place"]);
            let unit = actor(galaxy, held);
            out.answer = json!(false);
            if let CorruptionActivation::Corrupted(done) =
                activate_corruption(galaxy, database, (&unit, owner, planet, held), turn(step))
            {
                corrupted(done, &mut out);
            }
        }
        "execute" => {
            let held = place(&step["place"]);
            let unit = actor(galaxy, held);
            let choice = choices()[whole(&step["c"])].clone();
            out.answer = json!(false);
            corrupted(
                execute_corruption(galaxy, database, (&unit, owner, planet, held), &choice, turn(step)),
                &mut out,
            );
        }
        "step" => {
            galaxy.time += number(&step["dt"]);
            step_corruption(galaxy, data);
        }
        "now" => {
            set_corruption_now(galaxy, data, planet, number(&step["kind"]) as i32);
        }
        "result" => {
            mission_result(galaxy, (planet, number(&step["kind"]) as i32, owner), flag(&step["won"]));
        }
        "removal" => out.answer = json!(activate_removal(galaxy, database, (owner, planet), ability())),
        _ => {
            let unit = actor(galaxy, None);
            let done = activate_siphon(galaxy, database, (&unit, owner, planet), ability(), Some(unit.kind));
            if done == Siphoned::Vigilance {
                out.despawned.push(json!("actor"));
            }
            out.answer = json!(done == Siphoned::Started);
        }
    }
    out
}
