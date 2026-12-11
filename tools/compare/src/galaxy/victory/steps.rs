//! One step of a victory case, as the reference's script takes it.

use galaxy::{BattleOutcome, Galaxy, Victory};
use serde_json::{Value, json};
use xml::Database;

use super::unit;
use crate::cases::{flag, list, number, whole};
use crate::galaxy::{owned, text};

fn names(value: &Value) -> Vec<String> {
    list(value).iter().map(|name| text(name).to_owned()).collect()
}

fn outcome(held: &Value) -> BattleOutcome {
    BattleOutcome {
        planet: whole(&held["planet"]),
        sides: (!held["sides"].is_null()).then(|| [owned(&held["sides"][0]), owned(&held["sides"][1])]),
        attacker_won: text(&held["winner"]) == "attacker",
        land: text(&held["mode"]) == "land",
        alive: names(&held["alive"]),
        participants: names(&held["participants"]),
        superweapons: list(&held["superweapons"])
            .iter()
            .map(|weapon| (text(&weapon["gid"]).to_owned(), owned(&weapon["owner"])))
            .collect(),
        superweapon_destroyed: flag(&held["superweaponDestroyed"]),
    }
}

pub(super) fn step(victory: &mut Victory, galaxy: &mut Galaxy, database: &Database, step: &Value) -> (Value, Value) {
    let owner = owned(&step["owner"]);
    let owner = owner.as_deref();
    let kind = || whole(&step["kind"]);
    match text(&step["op"]) {
        "test" => (json!(victory.test(galaxy, database, kind(), owner)), Value::Null),
        "ownership" => {
            victory.ownership_changed(galaxy, database);
            (Value::Null, Value::Null)
        }
        "enable" => {
            victory.enable(galaxy, database, flag(&step["on"]));
            (Value::Null, Value::Null)
        }
        "declare" => (json!(victory.declare_condition(kind(), owner, number(&step["frames"]), false)), Value::Null),
        "story" => (json!(victory.story_victory(galaxy, owner, flag(&step["suppress"]))), Value::Null),
        "killed" => {
            let record = unit(database, &step["unit"]);
            let killer = owned(&step["killer"]);
            victory.hero_killed(galaxy, database, (&record, whole(&step["planet"])), (owner, killer.as_deref()));
            (Value::Null, Value::Null)
        }
        "spawned" => {
            let spawned = database.object_type(text(&step["type"])).expect("a type").place();
            victory.hero_spawned(database, spawned, owner);
            (Value::Null, Value::Null)
        }
        "tactical" | "superweapon" => {
            let mut held = outcome(&step["r"]);
            if text(&step["op"]) == "tactical" {
                victory.tactical_deaths(galaxy, database, &held);
            } else {
                victory.superweapon_battle(galaxy, database, &mut held);
            }
            (Value::Null, json!([held.alive, held.superweapon_destroyed]))
        }
        "change" => {
            let planet = &mut galaxy.planets[whole(&step["p"])];
            let to = owned(&step["to"]);
            match text(&step["change"]) {
                "owner" => planet.owner = to,
                "politicalOwner" => planet.political_owner = to,
                _ => planet.political_target_owner = to,
            }
            (Value::Null, Value::Null)
        }
        _ => {
            if !step["credits"].is_null() {
                galaxy.players[whole(&step["credits"][0])].credits = number(&step["credits"][1]);
            }
            if let (Some(fiscal), Some(cycle)) = (galaxy.fiscal.as_mut(), step["cycle"].as_u64()) {
                fiscal.cycle = u32::try_from(cycle).expect("a cycle");
            }
            galaxy.time += number(&step["seconds"]);
            let (_, ended) = victory.update(galaxy, database);
            let ended = ended.map_or(Value::Null, |winner| {
                json!({ "type": winner.kind, "player": winner.player, "frames": crate::galaxy::encoded(winner.frames), "suppressNotice": winner.suppress_notice })
            });
            (Value::Null, ended)
        }
    }
}
