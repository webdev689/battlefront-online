//! Planet destruction and the abilities a hero uses on the ground (`reference/galaxy/destruction.mjs`): which types
//! destroy planets, where they may, planets destroyed, and every ground-activated ability a hero holds.

use galaxy::{
    CorruptionTurn, Fleet, GalacticUnit, Galaxy, GroundContext, Leg, MarketItem, PanelSide, Planet, Player, UnitPlace,
    Victory, activate_planet_destruction, black_market_items, ground_activated, has_planet_destruction,
    planet_destruction_allowed,
};
use game::Random;
use serde_json::{Value, json};
use xml::Database;

use super::{database, encoded, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

fn unit(database: &Database, held: &Value) -> GalacticUnit {
    let named = kind(database, text(&held["type"]));
    let carried = flag(&held["carried"]);
    GalacticUnit {
        kind: if carried { kind(database, "Ship") } else { named },
        carries: carried.then_some(named),
        owner: owned(&held["owner"]),
        dead: flag(&held["dead"]),
        ..GalacticUnit::default()
    }
}

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let planets = list(&held["planets"]).iter().enumerate().map(|(index, planet)| Planet {
        index,
        name: format!("P{index}"),
        kind: kind(database, "World"),
        owner: owned(&planet["owner"]),
        political_owner: owned(&planet["politicalOwner"]),
        political_target_owner: owned(&planet["politicalTargetOwner"]),
        background: flag(&planet["background"]),
        destroyed: flag(&planet["destroyed"]),
        #[expect(clippy::cast_precision_loss, reason = "a planet's place")]
        pos: [index as f64, 0.0, 0.0],
        #[expect(clippy::cast_possible_truncation, reason = "a kind of corruption")]
        current_corruption: super::optional(&planet["corruption"]).map(|value| value as i32),
        sabotage_restricted: flag(&planet["restricted"]),
        garrison: list(&planet["garrison"]).iter().map(|held| unit(database, held)).collect(),
        ground_structures: list(&planet["ground"]).iter().map(|held| unit(database, held)).collect(),
        ..Planet::default()
    });
    let fleets = list(&held["fleets"]).iter().map(|fleet| Fleet {
        owner: owned(&fleet["owner"]),
        planet: i64::try_from(whole(&fleet["planet"])).expect("a planet"),
        leg: flag(&fleet["leg"]).then(Leg::default),
        units: list(&fleet["units"]).iter().map(|held| unit(database, held)).collect(),
        ..Fleet::default()
    });
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        tech: 2.0,
        max_tech: 5.0,
        ..Player::default()
    });
    Galaxy {
        planets: planets.collect(),
        fleets: fleets.collect(),
        players: players.collect(),
        active: text(&held["active"]).to_owned(),
        sabotage_off: flag(&held["sabotageOff"]),
        time: number(&held["time"]),
        random: Random::seeded(u32::try_from(whole(&held["seed"])).expect("a seed")),
        ..Galaxy::default()
    }
}

fn dump(database: &Database, galaxy: &Galaxy, victory: &Victory) -> Value {
    let name = |kind: usize| database.types.at(kind).map_or(Value::Null, |object| json!(object.name()));
    let planets: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|at| {
            let effects: Vec<Value> = at
                .political_effects
                .iter()
                .map(|effect| json!([effect.group, encoded(effect.value), encoded(effect.until), effect.source]))
                .collect();
            let killed: Vec<Value> =
                at.killed_heroes.iter().map(|entry| json!([entry.kind, entry.owner, encoded(entry.due)])).collect();
            let seen: Vec<Value> = at
                .visibility_modifiers
                .iter()
                .map(|modifier| json!([modifier.owner, modifier.source, modifier.mask]))
                .collect();
            let work = at.corruption_work.map(|work| match work {
                galaxy::CorruptionWork::Remove => "remove",
                galaxy::CorruptionWork::Corrupt => "corrupt",
            });
            json!([
                at.owner,
                at.destroyed,
                at.garrison.iter().map(|unit| name(unit.kind)).collect::<Vec<_>>(),
                at.ground_level.map(encoded),
                at.current_corruption,
                work,
                effects,
                killed,
                seen
            ])
        })
        .collect();
    let credits: Vec<Value> = galaxy.players.iter().map(|player| encoded(player.credits)).collect();
    let market: Vec<Value> = galaxy.players.iter().map(|player| json!(player.black_market)).collect();
    let unlocked: Vec<Value> = galaxy.players.iter().map(|player| json!(player.unlocked_types)).collect();
    let winner = victory.winner.as_ref().map(|winner| json!([winner.kind, winner.player, encoded(winner.frames)]));
    json!({ "planets": planets, "credits": credits, "market": market, "unlocked": unlocked, "winner": winner, "random": galaxy.random.state() })
}

fn step(
    galaxy: &mut Galaxy,
    database: &Database,
    (victory, items): (&mut Victory, &[MarketItem]),
    step: &Value,
) -> Value {
    if text(&step["op"]) == "has" {
        let object = database.object_type(text(&step["type"])).expect("a type");
        return json!(has_planet_destruction(database, &object));
    }
    let held = &step["place"];
    let (place, planet) = if text(&held[0]) == "fleet" {
        let (fleet, unit) = (whole(&held[1]), whole(&held[2]));
        let at = &galaxy.fleets[fleet];
        let planet = if at.leg.is_some() { None } else { usize::try_from(at.planet).ok() };
        (UnitPlace::Fleet { fleet, unit }, planet)
    } else {
        let (planet, unit) = (whole(&held[1]), whole(&held[2]));
        (UnitPlace::Garrison { planet, unit }, Some(planet))
    };
    let mut actor = galaxy.unit(place).clone();
    actor.contested_space_ignored = flag(&step["ignore"]);
    let owner = owned(&step["owner"]);
    let owner = owner.as_deref();
    let side = match text(&step["side"]) {
        "ai" => PanelSide::Ai,
        "local" => PanelSide::Local,
        _ => PanelSide::Remote,
    };
    let at = step.get("p").map_or(0, whole);
    match text(&step["op"]) {
        "allowed" => json!(planet_destruction_allowed(galaxy, database, (&actor, owner, at))),
        "destroy" => json!(activate_planet_destruction(galaxy, database, Some(victory), (&actor, owner, at))),
        _ => {
            let mut answers = list(&step["neutralized"]).iter().map(|answer| answer.as_bool().unwrap_or(false));
            let context = GroundContext {
                side,
                corruption: CorruptionTurn { side, missions: false, tactical_busy: false, story: false },
                items: Some(items),
                disabled: flag(&step["disabled"]),
                victory: Some(victory),
            };
            let filter = step["filter"].as_str();
            let done = ground_activated(galaxy, database, (&actor, owner, place, planet), filter, context, &mut |_| {
                answers.next().unwrap_or(false)
            });
            json!(done.activated)
        }
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let mut galaxy = galaxy(&database, &case["galaxy"]);
        let campaign = database.object_type("Main").expect("a campaign");
        let mut victory = Victory::new(&galaxy, &database, &campaign, None);
        let items = black_market_items(Some(text(&case["items"]).as_bytes()));
        for held in list(&case["steps"]) {
            let op = text(&held["op"]);
            let answer = step(&mut galaxy, &database, (&mut victory, &items), held);
            same(tally, index, op, &answer, &held["answer"]);
            if !held["after"].is_null() {
                same(tally, index, &format!("{op} after"), &dump(&database, &galaxy, &victory), &held["after"]);
            }
        }
    }
}
