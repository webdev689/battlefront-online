//! Landing companies as the game does it (`reference/galaxy/landing.mjs`): fleets landing, raids arriving and the
//! computer's raids, with what each tells and the game after.

use galaxy::{BattlePath, Engagement, Game, Seat, Setup, stamp_ids};
use serde_json::{Value, json};
use xml::{CampaignData, Database};

use super::fight::{dump, galaxy, given};
use super::turn::Recorder;
use super::{database, owned, same, text};
use crate::cases::{Tally, list, whole};

fn request(engagement: Option<&Engagement>) -> Value {
    engagement.map_or(Value::Null, |engaged| {
        json!([engaged.planet, engaged.attacker, engaged.defender, if engaged.land { "land" } else { "space" }])
    })
}

fn state(database: &Database, game: &Game) -> Value {
    let ids: Vec<Value> = game
        .galaxy
        .fleets
        .iter()
        .map(|fleet| json!([fleet.id, fleet.units.iter().map(|unit| unit.id).collect::<Vec<_>>()]))
        .collect();
    let winner = game.victory.winner.as_ref().map_or(Value::Null, |winner| json!([winner.kind, winner.player]));
    json!({
        "galaxy": dump(database, &game.galaxy, &game.battles),
        "waiting": request(game.waiting.as_ref()),
        "battle": request(game.battle.as_ref()),
        "pause": [game.pause.count, game.pause.paused],
        "ids": ids,
        "winner": winner,
    })
}

fn ids(value: &Value) -> Vec<u32> {
    list(value).iter().map(|id| whole(id) as u32).collect()
}

/// Marks the units with the ids given raiding, as the case did.
fn mark_raiding(game: &mut Game, ids: &[u32], raiding: &Value) {
    for (id, on) in ids.iter().zip(list(raiding)) {
        if given(on)
            && let Some(unit) =
                game.galaxy.fleets.iter_mut().flat_map(|fleet| fleet.units.iter_mut()).find(|unit| unit.id == Some(*id))
        {
            unit.raiding = true;
        }
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let campaign = CampaignData::load(&|_| None);
        let (held, start) = (&case["galaxy"], &case["start"]);
        let mut galaxy = galaxy(&database, held);
        galaxy.active = text(&held["active"]).to_owned();
        stamp_ids(&mut galaxy);
        let humans: Vec<String> = list(&held["humans"]).iter().map(|faction| text(faction).to_owned()).collect();
        let seats = ["Empire", "Rebel", "Hutts"]
            .iter()
            .map(|&faction| Seat {
                faction: faction.to_owned(),
                human: humans.iter().any(|human| human == faction),
                left: false,
            })
            .collect();
        let setup = Setup {
            seats,
            single_player_campaign: false,
            net: false,
            lone_human: BattlePath::Prompt,
            auto_resolve: None,
            auto_resolve_option: given(&start["autoResolveOption"]),
        };
        let main = database.object_type("Main").expect("the campaign");
        let mut game = Game::new(galaxy, &database, &main, setup, game::UnitNames::default());
        game.battles.dirty.clear();
        let bounced = list(&start["bounced"]).iter().map(given).collect();
        let hooks = Recorder::new(&database, case, given(&held["story"]), bounced);
        let data = (&database, &campaign);
        for step in list(&case["steps"]) {
            hooks.calls.borrow_mut().clear();
            let op = text(&step["op"]);
            let planet = step["p"].as_u64().map(|planet| planet as usize);
            match op {
                "battle" => {
                    game.battle = step["battle"].as_array().map(|battle| Engagement {
                        planet: whole(&battle[0]),
                        attacker: owned(&battle[1]),
                        defender: owned(&battle[2]),
                        ..Engagement::default()
                    });
                }
                "over" => game.over = given(&step["on"]),
                "land" => {
                    game.me = owned(&step["me"]);
                    let records: Option<Vec<usize>> =
                        step["records"].as_array().map(|records| records.iter().map(whole).collect());
                    let fleet = whole(&step["fleet"]);
                    let landed = game.land(
                        data,
                        &hooks,
                        (fleet, planet.expect("a planet")),
                        records.as_deref(),
                        given(&step["raid"]),
                    );
                    same(tally, index, "land answer", &json!(landed), &step["answer"]);
                }
                "raid" => {
                    game.me = owned(&step["me"]);
                    let units = ids(&step["ids"]);
                    mark_raiding(&mut game, &units, &step["raiding"]);
                    game.raid_landing(data, &hooks, &units, planet.expect("a planet"));
                }
                "computer" => {
                    let units = ids(&step["ids"]);
                    mark_raiding(&mut game, &units, &step["raiding"]);
                    let fleet = whole(&step["fleet"]);
                    let raided = game.computer_raid(data, &hooks, (fleet, planet.expect("a planet")), &units);
                    same(tally, index, "computer answer", &json!(raided), &step["answer"]);
                }
                _ => {}
            }
            game.presented();
            same(tally, index, &format!("{op} calls"), &hooks.heard(), &step["calls"]);
            same(tally, index, &format!("{op} after"), &state(&database, &game), &step["after"]);
        }
    }
}
