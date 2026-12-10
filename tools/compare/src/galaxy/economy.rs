//! The economy (`reference/galaxy/economy.mjs`): the campaign data read, then random steps on a random galaxy, and the
//! galaxy after.

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Gambling, Leg, Planet, Player, Route, adjust_credits, battle_upgrades, credit_cap,
    give_free_upgrades, income_breakdown, net_income, orbit_fleets, planet_breakdown, planet_income, player_income,
    step_gambling, step_income, tech_factor, text_or,
};
use game::Random;
use serde_json::Value;
use xml::{CampaignData, Database, Object, Table};

use super::{database, name, text};
use crate::cases::{Tally, flag, list, number, whole};

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

fn owned(value: &Value) -> Option<String> {
    name(value).map(str::to_owned)
}

fn optional(value: &Value) -> Option<f64> {
    (!value.is_null()).then(|| number(value))
}

fn units(database: &Database, value: &Value) -> Vec<GalacticUnit> {
    let unit = |held: &Value| GalacticUnit {
        kind: kind(database, text(&held["type"])),
        owner: owned(&held["owner"]),
        dead: flag(&held["dead"]),
        ..GalacticUnit::default()
    };
    list(value).iter().map(unit).collect()
}

fn planet(database: &Database, index: usize, held: &Value) -> Planet {
    let gambling = &held["gambling"];
    Planet {
        kind: kind(database, text(&held["type"])),
        index,
        owner: owned(&held["owner"]),
        political_owner: owned(&held["politicalOwner"]),
        political_value: optional(&held["politicalValue"]),
        current_corruption: (!held["corruption"].is_null()).then(|| number(&held["corruption"]) as i32),
        destroyed: flag(&held["destroyed"]),
        income_halted: flag(&held["halted"]),
        income_halt_until: optional(&held["haltUntil"]).unwrap_or(0.0),
        income_mult: optional(&held["incomeMult"]),
        gambling: (!gambling.is_null())
            .then(|| Gambling { next: number(&gambling["next"]), modifier: number(&gambling["mod"]) }),
        station: name(&held["station"]).map(|station| kind(database, station)),
        station_owner: owned(&held["stationOwner"]),
        ground_structures: units(database, &held["ground"]),
        orbital_structures: units(database, &held["orbital"]),
        garrison: units(database, &held["garrison"]),
        credit_siphon_owner: owned(&held["siphonOwner"]),
        credit_siphon_pct: optional(&held["siphonPct"]),
        credit_siphon_end: optional(&held["siphonEnd"]).unwrap_or(0.0),
        piracy: optional(&held["piracy"]).unwrap_or(0.0),
        background: flag(&held["background"]),
        ..Planet::default()
    }
}

fn galaxy(held: &Value, database: &Database, campaign: &CampaignData) -> Galaxy {
    let routes = list(&held["routes"]).iter().filter_map(|route| {
        let kind = campaign.routes.place(text(&route["name"]))?;
        Some(Route { kind, a: whole(&route["a"]), b: whole(&route["b"]) })
    });
    let fleets = list(&held["fleets"]).iter().map(|fleet| Fleet {
        owner: owned(&fleet["owner"]),
        planet: number(&fleet["planet"]) as i64,
        leg: flag(&fleet["leg"]).then(Leg::default),
        units: list(&fleet["units"])
            .iter()
            .map(|unit| GalacticUnit {
                kind: kind(database, text(&unit["type"])),
                carries: name(&unit["carries"]).map(|carried| kind(database, carried)),
                ..GalacticUnit::default()
            })
            .collect(),
        ..Fleet::default()
    });
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        credit_multiplier: optional(&player["multiplier"]),
        ..Player::default()
    });
    let seed = u32::try_from(whole(&held["seed"])).expect("a seed");
    Galaxy {
        planets: list(&held["planets"])
            .iter()
            .enumerate()
            .map(|(index, planet)| self::planet(database, index, planet))
            .collect(),
        routes: routes.collect(),
        fleets: fleets.collect(),
        players: players.collect(),
        time: number(&held["time"]),
        credit_cap_override: optional(&held["capOverride"]).unwrap_or(0.0),
        random: Random::seeded(seed),
        ..Galaxy::default()
    }
}

fn shown(value: f64) -> String {
    format!("{value:?}")
}

fn expected_number(value: &Value) -> String {
    shown(number(value))
}

fn terms(terms: &[galaxy::Term]) -> String {
    terms.iter().map(|term| format!("{}={}", term.label, shown(term.value))).collect::<Vec<_>>().join(";")
}

fn expected_terms(value: &Value) -> String {
    list(value)
        .iter()
        .map(|term| format!("{}={}", text(&term[0]), expected_number(&term[1])))
        .collect::<Vec<_>>()
        .join(";")
}

fn step(galaxy: &mut Galaxy, data: (&Database, &CampaignData), step: &Value, tally: &mut Tally, index: usize) {
    let database = data.0;
    let answer = &step["answer"];
    let planet = step.get("planet").filter(|planet| !planet.is_null()).map(whole);
    let who = name(&step["owner"]);
    match text(&step["op"]) {
        "tech" => tally.number(index, "tech", tech_factor(galaxy, database, who), number(answer)),
        "upgrades" => {
            let found = battle_upgrades(galaxy, database, planet);
            let port: Vec<String> =
                found.iter().map(|(faction, own)| format!("{faction}:{:?}:{:?}", own.space, own.land)).collect();
            let expected: Vec<String> = list(answer)
                .iter()
                .map(|row| {
                    let names = |at: usize| list(&row[at]).iter().map(|name| text(name).to_owned()).collect::<Vec<_>>();
                    format!("{}:{:?}:{:?}", text(&row[0]), names(1), names(2))
                })
                .collect();
            tally.text(index, "upgrades", &port.join(" "), &expected.join(" "));
        }
        "free" => {
            let names: Vec<&str> = list(&step["names"]).iter().map(text).collect();
            let held: Vec<&str> = list(&step["held"]).iter().map(text).collect();
            let type_name = |kind: usize| database.types.at(kind).expect("a type").name().to_owned();
            let (mut asked, mut given) = (Vec::new(), Vec::new());
            give_free_upgrades(
                database,
                &names,
                text(&step["faction"]),
                |kind| {
                    asked.push(type_name(kind));
                    held.contains(&type_name(kind).as_str())
                },
                |kind| given.push(type_name(kind)),
            );
            let expected = |at: usize| list(&answer[at]).iter().map(|name| text(name).to_owned()).collect::<Vec<_>>();
            tally.text(index, "free asked", &asked.join(","), &expected(0).join(","));
            tally.text(index, "free given", &given.join(","), &expected(1).join(","));
        }
        "income" => {
            let orbit = flag(&step["orbit"]).then(|| orbit_fleets(galaxy));
            let mut found = Vec::new();
            let planet = planet.expect("a planet");
            let value = planet_income(galaxy, data, &galaxy.planets[planet], who, orbit.as_ref(), Some(&mut found));
            tally.number(index, "income", value, number(&answer[0]));
            tally.text(index, "income terms", &terms(&found), &expected_terms(&answer[1]));
        }
        "net" => {
            let value = net_income(galaxy, data, planet.expect("a planet"), who, None);
            tally.number(index, "net", value, number(answer));
        }
        "player" => {
            let value = player_income(galaxy, data, who.expect("an owner"), flag(&step["commit"]));
            tally.number(index, "player income", value, number(answer));
        }
        "breakdown" => {
            let (rows, corruption) = income_breakdown(galaxy, data, who.expect("an owner"));
            tally.text(index, "breakdown", &terms(&rows), &expected_terms(&answer[0]));
            let expected = if answer[1].is_null() { "none".to_owned() } else { expected_number(&answer[1]) };
            tally.text(index, "corruption", &corruption.map_or_else(|| "none".to_owned(), shown), &expected);
        }
        "planetBreakdown" => {
            let rows = planet_breakdown(galaxy, data, planet.expect("a planet"), name(&step["viewer"]));
            let port: Vec<String> =
                rows.iter().map(|(term, tint)| format!("{}={}:{tint}", term.label, shown(term.value))).collect();
            let expected: Vec<String> = list(answer)
                .iter()
                .map(|row| format!("{}={}:{}", text(&row[0]), expected_number(&row[1]), flag(&row[2])))
                .collect();
            tally.text(index, "planet breakdown", &port.join(";"), &expected.join(";"));
        }
        "cap" => tally.number(index, "cap", credit_cap(galaxy, database, who.expect("an owner")), number(answer)),
        "adjust" => {
            let after = adjust_credits(galaxy, database, who.expect("an owner"), number(&step["amount"]));
            let expected = if answer.is_null() { "none".to_owned() } else { expected_number(answer) };
            tally.text(index, "adjusted", &after.map_or_else(|| "none".to_owned(), shown), &expected);
        }
        "gamble" => step_gambling(galaxy, database, number(&step["now"])),
        "ticks" => {
            let paid: Vec<String> = (0..10)
                .flat_map(|_| step_income(galaxy, data, 0.1))
                .map(|payment| format!("{}={}", payment.owner, shown(payment.amount)))
                .collect();
            tally.text(index, "tick payments", &paid.join(";"), &expected_terms(answer));
        }
        _ => {
            let paid = step_income(galaxy, data, number(&step["seconds"]));
            let port: Vec<String> =
                paid.iter().map(|payment| format!("{}={}", payment.owner, shown(payment.amount))).collect();
            tally.text(index, "payments", &port.join(";"), &expected_terms(answer));
        }
    }
}

fn table(table: &Table) -> String {
    let keys = ["Credit_Gain_Factor", "Point_A", "Locations", "Starting_Credits", "Width", "Trade_Routes", "Nested"];
    let object = |object: Object<'_>| {
        let values: Vec<String> = keys
            .iter()
            .map(|key| {
                let number = object.num(key).unwrap_or(f64::NAN);
                format!(
                    "{}|{:?}|{:?}|{number:?}|{}",
                    text_or(&object, key, "-"),
                    object.list(key),
                    object.tuples(key),
                    object.sub(key).len()
                )
            })
            .collect();
        format!("{}:{}:{}", object.tag(), object.name(), values.join(","))
    };
    table.iter().map(object).collect::<Vec<_>>().join(" ")
}

fn expected_table(value: &Value) -> String {
    let object = |object: &Value| {
        let values: Vec<String> = list(&object["values"])
            .iter()
            .map(|row| {
                let words = |at: usize| list(&row[at]).iter().map(text).collect::<Vec<_>>();
                let tuples: Vec<Vec<&str>> =
                    list(&row[2]).iter().map(|tuple| list(tuple).iter().map(text).collect()).collect();
                format!("{}|{:?}|{tuples:?}|{:?}|{}", text(&row[0]), words(1), number(&row[3]), whole(&row[4]))
            })
            .collect();
        format!("{}:{}:{}", text(&object["tag"]), text(&object["name"]), values.join(","))
    };
    list(value).iter().map(object).collect::<Vec<_>>().join(" ")
}

fn end(galaxy: &Galaxy, expected: &Value, tally: &mut Tally, index: usize) {
    let shown_name = |value: Option<&str>| value.map_or_else(|| "none".to_owned(), str::to_owned);
    for (planet, row) in galaxy.planets.iter().zip(list(&expected["planets"])) {
        tally.text(
            index,
            "siphon owner",
            &shown_name(planet.credit_siphon_owner.as_deref()),
            &shown_name(name(&row[0])),
        );
        let pct = planet.credit_siphon_pct.map_or_else(|| "none".to_owned(), shown);
        tally.text(
            index,
            "siphon share",
            &pct,
            &if row[1].is_null() { "none".to_owned() } else { expected_number(&row[1]) },
        );
        tally.number(index, "siphon amount", planet.credit_siphon_amount, number(&row[2]));
        tally.text(index, "siphon type", &shown_name(planet.credit_siphon_type.as_deref()), &shown_name(name(&row[3])));
        let gambling = planet
            .gambling
            .map_or_else(|| "none".to_owned(), |state| format!("{}:{}", shown(state.next), shown(state.modifier)));
        let expected_gambling = if row[4].is_null() {
            "none".to_owned()
        } else {
            format!("{}:{}", expected_number(&row[4][0]), expected_number(&row[4][1]))
        };
        tally.text(index, "gambling", &gambling, &expected_gambling);
        let multiplier = planet.income_mult.map_or_else(|| "none".to_owned(), shown);
        tally.text(
            index,
            "income mult",
            &multiplier,
            &if row[5].is_null() { "none".to_owned() } else { expected_number(&row[5]) },
        );
        tally.number(index, "piracy", planet.piracy, number(&row[6]));
    }
    for (player, credits) in galaxy.players.iter().zip(list(&expected["players"])) {
        tally.number(index, "credits", player.credits, number(credits));
    }
    let fiscal = galaxy.fiscal.map_or_else(
        || "none".to_owned(),
        |fiscal| format!("{}:{}:{}", fiscal.cycle, shown(fiscal.previous), shown(fiscal.next)),
    );
    let held = &expected["fiscal"];
    let expected_fiscal = if held.is_null() {
        "none".to_owned()
    } else {
        format!("{}:{}:{}", whole(&held[0]), expected_number(&held[1]), expected_number(&held[2]))
    };
    tally.text(index, "fiscal", &fiscal, &expected_fiscal);
    tally.number(index, "time", galaxy.time, number(&expected["time"]));
    let state: Vec<u64> = list(&expected["random"][0]).iter().map(|word| whole(word) as u64).collect();
    let port: Vec<u64> = galaxy.random.state().iter().map(|&word| u64::from(word)).collect();
    tally.text(index, "random state", &format!("{port:?}"), &format!("{state:?}"));
    tally.text(index, "draws", &galaxy.random.draws().to_string(), &whole(&expected["random"][1]).to_string());
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let texts = &case["texts"];
        let database = database(texts);
        let bytes = |text: &str| -> Vec<u8> {
            text.chars().map(|character| u8::try_from(character).expect("windows-1252")).collect()
        };
        let campaign = CampaignData::load(&|path| texts.get(path).map(|text| bytes(self::text(text))));
        let tables = [&campaign.campaigns, &campaign.routes, &campaign.lines];
        for (port, expected) in tables.into_iter().zip(list(&case["campaign"])) {
            tally.text(index, "campaign table", &table(port), &expected_table(expected));
        }
        let mut galaxy = galaxy(&case["galaxy"], &database, &campaign);
        for each in list(&case["steps"]) {
            step(&mut galaxy, (&database, &campaign), each, tally, index);
        }
        end(&galaxy, &case["end"], tally, index);
    }
}
