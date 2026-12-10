//! One step of a sabotage case, as the reference's script takes it.

use galaxy::{
    GalacticUnit, Galaxy, PanelSide, Sabotaged, activate_sabotage, can_sabotage_with, sabotage_options, sabotage_price,
    sabotage_reward, sabotage_structure, structures_of,
};
use serde_json::{Value, json};
use xml::Database;

use super::{ability, place, place_value};
use crate::cases::{flag, number, whole};
use crate::galaxy::{encoded, name, owned, text};

pub(super) fn step(galaxy: &mut Galaxy, database: &Database, step: &Value) -> (Value, Value) {
    let ability = ability(database);
    let planet = whole(&step["p"]);
    let owner = owned(&step["owner"]);
    let owner = owner.as_deref();
    let actor = |name: &str| GalacticUnit {
        kind: database.object_type(name).expect("an actor").place(),
        owner: owner.map(str::to_owned),
        ..GalacticUnit::default()
    };
    match text(&step["op"]) {
        "price" => {
            let at = &galaxy.planets[planet];
            let structures: Vec<Value> = structures_of(at).into_iter().map(place_value).collect();
            let structure = galaxy.unit(place(planet, &step["place"])).kind;
            let price = sabotage_price(database, ability, (at, structure), flag(&step["tutorial"]));
            (json!([structures, encoded(price)]), Value::Null)
        }
        "options" => {
            let at = &galaxy.planets[planet];
            let port = json!([sabotage_options(ability, at, owner), can_sabotage_with(database, owner, at, ability)]);
            (port, Value::Null)
        }
        "structure" => {
            let unit = name(&step["actor"]).map(actor);
            let given = unit.as_ref().map(|unit| (unit, owner));
            let structure = place(planet, &step["place"]);
            let done = sabotage_structure(
                galaxy,
                database,
                (given, planet),
                (structure, number(&step["price"]), flag(&step["free"])),
            );
            (json!(done), Value::Null)
        }
        "activate" => {
            let mut unit = actor(text(&step["actor"]));
            if flag(&step["carried"]) {
                unit.carries = Some(unit.kind);
                unit.kind = database.object_type("Man").expect("a man").place();
            }
            let side = match text(&step["side"]) {
                "ai" => PanelSide::Ai,
                "local" => PanelSide::Local,
                _ => PanelSide::Remote,
            };
            match activate_sabotage(galaxy, database, (&unit, owner, planet), ability, side) {
                Sabotaged::Refused => (json!(false), Value::Null),
                Sabotaged::Vigilance => (json!(true), Value::Null),
                Sabotaged::Offered(rows) => {
                    let rows: Vec<Value> =
                        rows.into_iter().map(|(at, price)| json!([place_value(at), encoded(price)])).collect();
                    (json!(false), json!(rows))
                }
                Sabotaged::Done { done, .. } => (json!(done), Value::Null),
            }
        }
        _ => (json!(sabotage_reward(galaxy, database, planet, text(&step["type"]))), Value::Null),
    }
}
