//! A battle waiting for its players (`reference/galaxy/waiting.mjs`): battles engaged, prompts answered, votes cast,
//! left and counted, and steps of the story holding or deferring, with what each tells and the game after.

use std::cell::{Cell, RefCell};

use galaxy::{BattlePath, Choice, ContrastList, Engagement, Fought, Game, Seat, Setup, Told, TurnHooks};
use serde_json::{Value, json};
use xml::{CampaignData, Database};

use super::fight::{calls, dump, galaxy, given, on_land};
use super::{database, owned, same, text};
use crate::cases::{Tally, list, number, whole};

/// The story, the AI and the client as the reference's stand-in game records them.
struct Recorder<'a> {
    database: &'a Database,
    contrast: Vec<(String, ContrastList)>,
    story: bool,
    bounty_on: Option<bool>,
    deferring: Cell<bool>,
    fought: RefCell<Vec<(usize, Fought)>>,
    calls: RefCell<Vec<Value>>,
}

impl TurnHooks for Recorder<'_> {
    fn told(&self, told: Told) {
        match told {
            Told::Fought { planet, event, .. } => self.fought.borrow_mut().push((planet, event)),
            Told::Conflict { planet, sides, space } => {
                self.calls.borrow_mut().push(json!(["conflict", planet, sides.0, sides.1, space, true]));
            }
            Told::Presented { request, silent, .. } => {
                let events: Vec<Fought> = self.fought.borrow_mut().drain(..).map(|(_, event)| event).collect();
                let sides = [request.attacker.as_deref(), request.defender.as_deref()];
                let made = calls(self.database, (request.planet, sides, self.story), &events);
                let mut out = self.calls.borrow_mut();
                out.extend(if request.land { on_land(made) } else { made });
                out.push(json!(["present", request.planet, silent]));
            }
            _ => {}
        }
    }

    fn story(&self) -> bool {
        self.story
    }

    fn bounty_on(&self) -> Option<bool> {
        self.bounty_on
    }

    fn contrast(&self) -> Vec<(String, ContrastList)> {
        self.contrast.clone()
    }

    fn deferring(&self) -> bool {
        self.deferring.get()
    }
}

fn request(engagement: Option<&Engagement>) -> Value {
    engagement.map_or(Value::Null, |engaged| {
        json!([engaged.planet, engaged.attacker, engaged.defender, if engaged.land { "land" } else { "space" }])
    })
}

fn choice_name(choice: Choice) -> &'static str {
    match choice {
        Choice::Fight => "fight",
        Choice::Resolve => "resolve",
    }
}

fn choice_of(value: &Value) -> Choice {
    if text(value) == "fight" { Choice::Fight } else { Choice::Resolve }
}

fn state(database: &Database, game: &Game) -> Value {
    let vote = game.pending.vote.as_ref().map(|vote| {
        let answers: Vec<Value> =
            vote.answers.iter().map(|&(seat, choice)| json!([seat, choice_name(choice)])).collect();
        json!([
            vote.id,
            vote.voters,
            answers,
            vote.steps as u64,
            vote.timeout as u64,
            vote.locked,
            choice_name(vote.fallback),
            vote.humans
        ])
    });
    json!({
        "galaxy": dump(database, &game.galaxy, &game.battles),
        "waiting": request(game.waiting.as_ref()),
        "deferred": request(game.deferred.as_ref()),
        "battle": request(game.battle.as_ref()),
        "pause": [game.pause.count, game.pause.paused],
        "bounties": game.galaxy.players.iter().map(|player| player.bounty).collect::<Vec<_>>(),
        "vote": vote,
    })
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let campaign = CampaignData::load(&|_| None);
        let (held, start) = (&case["galaxy"], &case["start"]);
        let net = given(&start["net"]);
        let mut galaxy = galaxy(&database, held);
        galaxy.humans = net.then(|| list(&held["humans"]).iter().map(|faction| text(faction).to_uppercase()).collect());
        galaxy.active = text(&held["active"]).to_owned();
        for (player, given) in galaxy.players.iter_mut().zip(list(&held["players"])) {
            player.bounty = number(&given["bounty"]);
        }
        galaxy.ground_auto_resolve = given(&held["groundAutoResolve"]).then_some(true);
        galaxy.campaign_auto_resolve = held["campaignAutoResolve"].as_f64();
        let seats = list(&start["players"])
            .iter()
            .map(|seat| Seat {
                faction: text(&seat["faction"]).to_owned(),
                human: given(&seat["human"]),
                left: given(&seat["left"]),
            })
            .collect();
        let setup = Setup {
            seats,
            single_player_campaign: given(&start["singlePlayerCampaign"]),
            net,
            lone_human: BattlePath::Prompt,
            auto_resolve: start["autoResolve"].as_f64(),
            auto_resolve_option: given(&start["autoResolveOption"]),
        };
        let main = database.object_type("Moon").expect("a planet type");
        let mut game = Game::new(galaxy, &database, &main, setup, game::UnitNames::default());
        game.battles.dirty.clear();
        let contrast = list(&case["contrast"])
            .iter()
            .map(|entry| {
                let kinds = list(&entry[1]).iter().map(|pair| (text(&pair[0]).to_owned(), number(&pair[1]))).collect();
                (text(&entry[0]).to_owned(), ContrastList { types: Vec::new(), kinds })
            })
            .collect();
        let hooks = Recorder {
            database: &database,
            contrast,
            story: given(&held["story"]),
            bounty_on: held["bountyOn"].as_bool(),
            deferring: Cell::new(given(&start["deferring"])),
            fought: RefCell::new(Vec::new()),
            calls: RefCell::new(Vec::new()),
        };
        let data = (&database, &campaign);
        for step in list(&case["steps"]) {
            hooks.calls.borrow_mut().clear();
            let op = text(&step["op"]);
            match op {
                "engage" | "begin" => {
                    let ids = step["ids"].as_array().map(|ids| ids.iter().map(|id| text(id).to_owned()).collect());
                    let engagement = Engagement {
                        planet: whole(&step["p"]),
                        attacker: owned(&step["attacker"]),
                        defender: owned(&step["defender"]),
                        land: given(&step["land"]),
                        raid: false,
                        invasion_ids: ids,
                        ..Engagement::default()
                    };
                    let answer = if op == "begin" {
                        game.begin(data, &hooks, engagement)
                    } else {
                        game.engage(data, &hooks, engagement)
                    };
                    same(tally, index, &format!("{op} answer"), &json!(answer), &step["answer"]);
                }
                "choose" => {
                    game.choose(data, &hooks, choice_of(&step["choice"]));
                }
                "answer" => {
                    let id = whole(&step["id"]) as u32;
                    game.answer(data, &hooks, (whole(&step["seat"]), id), choice_of(&step["choice"]));
                }
                "left" => {
                    let seat = whole(&step["seat"]);
                    let gone = given(&step["gone"]);
                    if gone {
                        game.setup.seats[seat].left = true;
                    }
                    let faction = game.setup.seats[seat].faction.clone();
                    game.left(data, &hooks, (seat, &faction), gone);
                }
                "disable" => game.pending.disable(whole(&step["p"]), given(&step["on"])),
                "deferring" => hooks.deferring.set(given(&step["on"])),
                _ => {
                    game.holds = u32::from(given(&step["held"]));
                    for _ in 0..whole(&step["times"]) {
                        game.tick(data, &hooks);
                    }
                }
            }
            game.presented();
            same(tally, index, &format!("{op} calls"), &json!(*hooks.calls.borrow()), &step["calls"]);
            same(tally, index, &format!("{op} after"), &state(&database, &game), &step["after"]);
        }
    }
}
