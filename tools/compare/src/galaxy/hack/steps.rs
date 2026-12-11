//! One step of a hacking case, as the reference's script takes it.

use galaxy::{
    GalacticUnit, Galaxy, Hacked, PanelSide, activate_hack, activate_spy, can_hack, can_spy, destroy_planet,
    execute_hack, hack_cost, type_abilities,
};
use serde_json::{Value, json};
use xml::Database;

use super::kind;
use crate::cases::{flag, whole};
use crate::galaxy::{encoded, name, owned, text};

fn done(hacked: &Hacked) -> (Value, Value) {
    match hacked {
        Hacked::Refused => (json!(false), json!(false)),
        Hacked::Offered => (json!(false), json!(true)),
        Hacked::Done { .. } => (json!(true), json!(false)),
    }
}

pub(super) fn step(galaxy: &mut Galaxy, database: &Database, step: &Value) -> (Value, Value) {
    let planet = whole(&step["p"]);
    if text(&step["op"]) == "destroy" {
        return (json!(destroy_planet(galaxy, database, planet)), Value::Null);
    }
    let owner = owned(&step["owner"]);
    let owner = owner.as_deref();
    let mut actor = GalacticUnit {
        kind: kind(database, text(&step["actor"])),
        owner: owner.map(str::to_owned),
        dead: flag(&step["dead"]),
        ..GalacticUnit::default()
    };
    if flag(&step["carried"]) {
        actor.carries = Some(actor.kind);
        actor.kind = kind(database, "Man");
    }
    let side = match text(&step["side"]) {
        "ai" => PanelSide::Ai,
        "local" => PanelSide::Local,
        _ => PanelSide::Remote,
    };
    match text(&step["op"]) {
        "can" => {
            let answer = json!([
                can_hack(galaxy, database, (owner, planet), side),
                can_spy(galaxy, database, owner, planet),
                encoded(hack_cost(database))
            ]);
            (answer, Value::Null)
        }
        "activate" => done(&activate_hack(galaxy, database, (&actor, owner, planet), side)),
        "execute" => {
            (done(&execute_hack(galaxy, database, (&actor, owner, planet), flag(&step["free"]))).0, Value::Null)
        }
        _ => {
            let spy = kind(database, "Spy");
            let ability = type_abilities(database, spy)[0].clone();
            let object = name(&step["type"]).and_then(|name| database.object_type(name));
            let spied = activate_spy(galaxy, database, (&actor, owner, planet), &ability, object.as_ref());
            (json!(spied.is_some()), Value::Null)
        }
    }
}
