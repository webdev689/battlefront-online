//! The galaxy's step (`reference/galaxy/simulate.mjs`): random galaxies stepped, fleets arriving, raiding, landing
//! and firing their abilities, by the galaxy's step or the room's, with what each step tells and the game after.

use galaxy::{BattlePath, Engagement, Game, ProductionItem, Seat, Setup, merge_fleets, stamp_ids};
use serde_json::{Value, json};
use xml::{CampaignData, Database};

use super::fight::{dump, galaxy, given};
use super::turn::Recorder;
use super::{database, encoded, owned, same, text};
use crate::cases::{Tally, list, number, whole};

fn request(engagement: Option<&Engagement>) -> Value {
    engagement.map_or(Value::Null, |engaged| {
        json!([engaged.planet, engaged.attacker, engaged.defender, if engaged.land { "land" } else { "space" }])
    })
}

fn state(database: &Database, game: &Game) -> Value {
    let fleets = &game.galaxy.fleets;
    let ids: Vec<Value> = fleets
        .iter()
        .map(|fleet| {
            let units: Vec<Option<u32>> = fleet.units.iter().map(|unit| unit.id).collect();
            json!([fleet.id, units, fleet.raid, fleet.land_on, fleet.slot])
        })
        .collect();
    let pending: Vec<Vec<Option<usize>>> =
        fleets.iter().map(|fleet| fleet.units.iter().map(|unit| unit.pending_ability).collect()).collect();
    let political: Vec<Value> =
        game.galaxy.planets.iter().map(|planet| planet.political_value.map_or(Value::Null, encoded)).collect();
    let winner = game.victory.winner.as_ref().map_or(Value::Null, |winner| json!([winner.kind, winner.player]));
    let seen = game.galaxy.visibility.as_ref();
    let discovered: Vec<bool> = seen
        .map(|seen| seen.planets.iter().map(|intel| intel.as_ref().is_some_and(|intel| intel.discovered)).collect())
        .unwrap_or_default();
    let mut others: Vec<(&String, f64)> = game
        .galaxy
        .visibility_by_faction
        .iter()
        .flat_map(|by| by.iter().map(|(faction, other)| (faction, other.clock)))
        .collect();
    others.sort_by(|a, b| a.0.cmp(b.0));
    let others: Vec<Value> = others.into_iter().map(|(faction, clock)| json!([faction, encoded(clock)])).collect();
    let fog =
        json!([seen.map(|seen| seen.viewer.clone()), encoded(seen.map_or(0.0, |seen| seen.clock)), discovered, others]);
    json!({
        "fog": fog,
        "galaxy": dump(database, &game.galaxy, &game.battles),
        "waiting": request(game.waiting.as_ref()),
        "battle": request(game.battle.as_ref()),
        "over": game.over,
        "ids": ids,
        "pending": pending,
        "queues": game.galaxy.planets.iter().map(|planet| [planet.production.space.len(), planet.production.ground.len()]).collect::<Vec<_>>(),
        "political": political,
        "time": encoded(game.galaxy.time),
        "winner": winner,
    })
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let campaign = CampaignData::load(&|_| None);
        let (held, start) = (&case["galaxy"], &case["start"]);
        let mut galaxy = galaxy(&database, held);
        galaxy.active = text(&held["active"]).to_owned();
        for (planet, value) in galaxy.planets.iter_mut().zip(list(&held["political"])) {
            planet.political_value = value.as_f64();
        }
        for (fleet, extra) in galaxy.fleets.iter_mut().zip(list(&held["arrivals"])) {
            let Some(to) = fleet.leg.as_ref().map(|leg| leg.b).filter(|_| !extra.is_null()) else { continue };
            fleet.raid = given(&extra["raid"]).then_some(to);
            fleet.land_on = given(&extra["landOn"]).then_some(to);
            fleet.player_order = given(&extra["playerOrder"]);
            if given(&extra["slot"]) {
                fleet.dest = to as i64;
                fleet.destination_slot = Some(0);
            }
            for (unit, waits) in fleet.units.iter_mut().zip(list(&extra["pending"])) {
                unit.pending_ability = given(waits).then_some(to);
            }
        }
        for (planet, item) in galaxy.planets.iter_mut().zip(list(&held["production"])) {
            if item.is_null() {
                continue;
            }
            let kind = database.object_type(text(&item["type"])).expect("a type").place();
            let queued = ProductionItem {
                kind,
                owner: owned(&item["owner"]),
                cost: 100.0,
                total: 5.0,
                left: number(&item["left"]),
                ..ProductionItem::default()
            };
            if text(&item["type"]) == "Troopers" {
                planet.production.ground.push(queued)
            } else {
                planet.production.space.push(queued)
            }
        }
        if given(&start["merged"]) {
            merge_fleets(&mut galaxy);
        }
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
            net: given(&start["net"]),
            lone_human: BattlePath::Prompt,
            auto_resolve: None,
            auto_resolve_option: given(&start["autoResolveOption"]),
        };
        let main = database.object_type("Main").expect("the campaign");
        let mut game = Game::new(galaxy, &database, &main, setup, game::UnitNames::default());
        game.battles.dirty.clear();
        game.battle = start["battle"].as_array().map(|battle| Engagement {
            planet: crate::cases::whole(&battle[0]),
            attacker: owned(&battle[1]),
            defender: owned(&battle[2]),
            ..Engagement::default()
        });
        let room = given(&start["netStep"]);
        if given(&start["paused"]) {
            game.pause.pause(true);
        }
        game.holds = u32::try_from(whole(&start["holds"])).unwrap_or(0);
        game.over |= given(&start["over"]);
        let mut hooks = Recorder::new(&database, case, given(&held["story"]), Vec::new());
        hooks.holds_on_step = given(&start["storyHolds"]);
        let data = (&database, &campaign);
        if let Some(vote) = start["vote"].as_array() {
            let engagement = Engagement {
                planet: whole(&vote[0]),
                attacker: owned(&vote[1]),
                defender: owned(&vote[2]),
                land: given(&vote[3]),
                ..Engagement::default()
            };
            game.begin(data, &hooks, engagement);
            if let Some(open) = game.pending.vote.as_mut() {
                open.steps = open.timeout - number(&start["voteLeft"]);
            }
        }
        for step in list(&case["steps"]) {
            hooks.calls.borrow_mut().clear();
            if room {
                game.step(data, &hooks, number(&step["dt"]));
            } else {
                game.simulate(data, &hooks, number(&step["dt"]));
                game.presented();
            }
            same(tally, index, "step calls", &hooks.heard(), &step["calls"]);
            same(tally, index, "step after", &state(&database, &game), &step["after"]);
        }
    }
}
