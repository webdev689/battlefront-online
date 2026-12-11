//! A fought space battle's result applied (`reference/galaxy/result.mjs`): what each result tells the story, the AI,
//! the budget and the log, and the galaxy, victory, upgrades and powers after.

use galaxy::{BattleCredits, BattlePath, Engagement, Game, Seat, Setup, SpaceResult, stamp_ids};
use indexmap::IndexMap;
use serde_json::{Value, json};
use xml::{CampaignData, Database};

use super::fight::{dump, galaxy, given};
use super::turn::Recorder;
use super::{database, owned, same, text};
use crate::cases::{Tally, list, number, whole};

fn result(value: &Value) -> SpaceResult {
    let texts = |value: &Value| list(value).iter().map(|one| text(one).to_owned()).collect::<Vec<_>>();
    let pairs = |value: &Value| list(value).iter().map(|pair| (text(&pair[0]).to_owned(), owned(&pair[1]))).collect();
    let credits = list(&value["credits"])
        .iter()
        .map(|entry| {
            let parts = list(&entry[3]).iter().map(|part| (text(&part[0]).to_owned(), number(&part[1]))).collect();
            let given =
                BattleCredits { credits: number(&entry[1]), ai: given(&entry[2]), parts, delta: number(&entry[4]) };
            (text(&entry[0]).to_owned(), given)
        })
        .collect();
    let powers = list(&value["powers"])
        .iter()
        .map(|entry| {
            let map: IndexMap<String, bool> =
                list(&entry[1]).iter().map(|pair| (text(&pair[0]).to_owned(), given(&pair[1]))).collect();
            (text(&entry[0]).to_owned(), map)
        })
        .collect();
    SpaceResult {
        planet: whole(&value["planet"]),
        sides: value["sides"].as_array().map(|sides| [owned(&sides[0]), owned(&sides[1])]),
        winner: value["winner"].as_u64().map(|winner| winner as usize),
        alive: texts(&value["alive"]),
        victory_type: value["victoryType"].as_f64(),
        station: given(&value["station"]),
        station_level: value["stationLevel"].as_f64(),
        station_fought: owned(&value["stationFought"]),
        orbital_fought: texts(&value["orbitalFought"]),
        planet_destroyed: given(&value["planetDestroyed"]),
        credits,
        powers,
        upgrades_built: pairs(&value["upgradesBuilt"]),
        superweapons: pairs(&value["superweapons"]),
    }
}

fn state(database: &Database, game: &Game) -> Value {
    let galaxy = &game.galaxy;
    let winner = game.victory.winner.as_ref().map_or(Value::Null, |winner| json!([winner.kind, winner.player]));
    let upgrades: Vec<Value> = galaxy.planets.iter().map(|planet| json!(planet.upgrades)).collect();
    let powers: Vec<Value> = galaxy
        .players
        .iter()
        .map(|player| {
            player.ability_overrides.as_ref().map_or(Value::Null, |map| {
                json!(map.iter().map(|(entry, &disabled)| json!([entry, disabled])).collect::<Vec<_>>())
            })
        })
        .collect();
    let respawns: Vec<usize> = galaxy.planets.iter().map(|planet| planet.killed_heroes.len()).collect();
    json!({
        "galaxy": dump(database, galaxy, &game.battles),
        "battle": game.battle.as_ref().map(|battle| battle.planet),
        "winner": winner,
        "upgrades": upgrades,
        "powers": powers,
        "overridden": galaxy.ability_overridden,
        "respawns": respawns,
    })
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let campaign = CampaignData::load(&|_| None);
        let held = &case["galaxy"];
        let mut galaxy = galaxy(&database, held);
        galaxy.active = text(&held["active"]).to_owned();
        stamp_ids(&mut galaxy);
        let humans: Vec<&str> = list(&held["humans"]).iter().map(text).collect();
        let seats = ["Empire", "Rebel", "Hutts"]
            .iter()
            .map(|&faction| Seat { faction: faction.to_owned(), human: humans.contains(&faction), left: false })
            .collect();
        let setup = Setup {
            seats,
            single_player_campaign: false,
            net: false,
            lone_human: BattlePath::Prompt,
            auto_resolve: None,
            auto_resolve_option: false,
        };
        let main = database.object_type("Main").expect("the campaign");
        let mut game = Game::new(galaxy, &database, &main, setup, game::UnitNames::default());
        game.battles.dirty.clear();
        game.me = owned(&case["start"]["me"]);
        let hooks = Recorder::new(&database, case, given(&held["story"]), Vec::new());
        for step in list(&case["steps"]) {
            hooks.calls.borrow_mut().clear();
            game.battle =
                step["battle"].as_u64().map(|planet| Engagement { planet: planet as usize, ..Engagement::default() });
            game.apply_space_result((&database, &campaign), &hooks, &result(&step["result"]));
            same(tally, index, "calls", &hooks.heard(), &step["calls"]);
            same(tally, index, "after", &state(&database, &game), &step["after"]);
        }
    }
}
