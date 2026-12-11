//! The black market (`reference/galaxy/market.mjs`): its items, locks, prices, offers, respawns, the AI's picks,
//! checks, the market used and purchases completed.

use galaxy::{
    GalacticUnit, Galaxy, MarketActivation, MarketItem, MarketRow, PanelSide, Planet, Player, activate_black_market,
    ai_choice, black_market_items, can_black_market, complete_purchase, galactic_ability_locked, item_price, offers,
    roll_respawn, type_abilities,
};
use game::Random;
use serde_json::{Value, json};
use xml::{Database, Node};

use super::{database, encoded, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let moon = database.object_type("Moon").expect("a moon").place();
    let planets = list(&held["planets"]).iter().map(|planet| {
        let index = whole(&planet["index"]);
        #[expect(clippy::cast_precision_loss, reason = "a planet's place")]
        let pos = [index as f64, 0.0, 0.0];
        Planet {
            index,
            kind: moon,
            pos,
            owner: owned(&planet["owner"]),
            political_owner: owned(&planet["politicalOwner"]),
            #[expect(clippy::cast_possible_truncation, reason = "a kind of corruption")]
            current_corruption: super::optional(&planet["corruption"]).map(|value| value as i32),
            ..Planet::default()
        }
    });
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        tech: number(&player["tech"]),
        tutorial: flag(&player["tutorial"]),
        black_market: list(&player["blackMarket"]).iter().map(|name| text(name).to_owned()).collect(),
        ..Player::default()
    });
    let humans =
        (!held["humans"].is_null()).then(|| list(&held["humans"]).iter().map(|name| text(name).to_owned()).collect());
    Galaxy {
        planets: planets.collect(),
        players: players.collect(),
        humans,
        random: Random::seeded(u32::try_from(whole(&held["seed"])).expect("a seed")),
        ..Galaxy::default()
    }
}

fn items_value(items: &[MarketItem]) -> Value {
    let item = |item: &MarketItem| {
        json!({
            "name": item.name, "faction": item.faction, "tech": encoded(item.tech), "abilities": item.abilities,
            "cost": encoded(item.cost), "uncommon": encoded(item.uncommon), "icon": item.icon, "title": item.title,
            "description": item.description, "units": item.units, "tutorialTech": encoded(item.tutorial_tech),
            "tutorialCost": encoded(item.tutorial_cost)
        })
    };
    json!(items.iter().map(item).collect::<Vec<_>>())
}

fn row_value(row: &MarketRow) -> Value {
    json!([row.item, encoded(row.price), row.bought])
}

fn rows_value(rows: &[MarketRow]) -> Value {
    json!(rows.iter().map(row_value).collect::<Vec<_>>())
}

fn dump(galaxy: &Galaxy) -> Value {
    let players: Vec<Value> =
        galaxy.players.iter().map(|player| json!([encoded(player.credits), player.black_market])).collect();
    let killed: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|planet| {
            json!(
                planet
                    .killed_heroes
                    .iter()
                    .map(|entry| json!([entry.kind, entry.owner, encoded(entry.due)]))
                    .collect::<Vec<_>>()
            )
        })
        .collect();
    json!({ "players": players, "killed": killed, "random": galaxy.random.state() })
}

fn index(value: &Value) -> Option<usize> {
    value.as_i64().and_then(|at| usize::try_from(at).ok())
}

fn draw(galaxy: &mut Galaxy) -> impl FnMut() -> f64 + '_ {
    move || galaxy.random.draw()
}

fn step(galaxy: &mut Galaxy, database: &Database, items: &[MarketItem], step: &Value) -> (Value, Value) {
    let buyer = database.object_type("Buyer").expect("a buyer").place();
    let abilities: Vec<Node> = type_abilities(database, buyer).into_iter().cloned().collect();
    let ability = &abilities[index(&step["at"]).unwrap_or(0)];
    let owner = owned(&step["owner"]);
    let owner = owner.as_deref();
    let planet = index(&step["p"]).unwrap_or(0);
    let player = index(&step["player"]).unwrap_or(0);
    let actor = GalacticUnit {
        kind: buyer,
        owner: owner.map(str::to_owned),
        dead: step["dead"].as_bool().unwrap_or(false),
        ..GalacticUnit::default()
    };
    let row_of = |held: &Value| MarketRow { item: whole(&held[0]), price: number(&held[1]), bought: flag(&held[2]) };
    match text(&step["op"]) {
        "locked" => (json!(galactic_ability_locked(galaxy, items, owner, ability)), Value::Null),
        "price" => {
            let used = index(&step["at"]).map(|_| ability);
            let item = &items[whole(&step["item"])];
            let price = item_price(galaxy, database, (item, &galaxy.planets[planet]), used, index(&step["buyer"]));
            (encoded(price), Value::Null)
        }
        "offers" => (rows_value(&offers(galaxy, database, items, (player, planet), Some(ability))), Value::Null),
        "respawn" => {
            let at = galaxy.players[player].clone();
            let mut random = galaxy.random.clone();
            let respawn = roll_respawn(galaxy, database, &at, ability, &mut || random.draw());
            galaxy.random = random;
            (encoded(respawn), Value::Null)
        }
        "choice" => {
            let rows = offers(galaxy, database, items, (player, planet), Some(ability));
            let chosen = ai_choice(&rows, number(&step["credits"]), &mut draw(galaxy));
            (chosen.as_ref().map_or(Value::Null, row_value), Value::Null)
        }
        "can" => (json!(can_black_market(database, owner, &galaxy.planets[planet])), Value::Null),
        "activate" => {
            let side = match text(&step["side"]) {
                "ai" => PanelSide::Ai,
                "local" => PanelSide::Local,
                _ => PanelSide::Remote,
            };
            match activate_black_market(galaxy, database, Some(items), (&actor, owner, planet), (ability, side)) {
                MarketActivation::Refused => (json!(false), Value::Null),
                MarketActivation::Offered { rows, respawn } => {
                    (json!(false), json!([rows_value(&rows), encoded(respawn)]))
                }
                MarketActivation::Bought(row) => (json!(row.is_some()), Value::Null),
            }
        }
        _ => {
            let row = row_of(&step["row"]);
            let done =
                complete_purchase(galaxy, database, items, (&actor, owner, planet), (&row, number(&step["respawn"])));
            (json!(done), Value::Null)
        }
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let texts = &case["texts"];
        let database = database(texts);
        let source: Option<Vec<u8>> = texts.get("Data/XML/BlackMarketItems.xml").map(|text| {
            self::text(text).chars().map(|character| u8::try_from(character).expect("windows-1252")).collect()
        });
        let items = black_market_items(source.as_deref());
        same(tally, index, "items", &items_value(&items), &case["items"]);
        let mut galaxy = galaxy(&database, &case["galaxy"]);
        for held in list(&case["steps"]) {
            let op = text(&held["op"]);
            let (answer, offered) = step(&mut galaxy, &database, &items, held);
            same(tally, index, op, &answer, &held["answer"]);
            if op == "activate" {
                same(tally, index, "offered", &offered, &held["offered"]);
            }
            if !held["after"].is_null() {
                same(tally, index, &format!("{op} after"), &dump(&galaxy), &held["after"]);
            }
        }
    }
}
