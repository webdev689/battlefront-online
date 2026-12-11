//! Capture points, population and the economy (`reference/land/economy.mjs`): each case's database, world, points,
//! squads and units made, then each step taken in turn, and the points, credits, earnings, timers, health, caps, use
//! and answers to bringing types in compared.

use land::{CantReinforce, Heal, Income, IncomeSplit, LandSetup, LandWorld};
use maps::Terrain;
use serde_json::Value;
use xml::Database;

use crate::cases::{Tally, flag, list, number, numbers, whole};
use crate::galaxy::{database, text};
use crate::land::world::layer;

fn terrain(size: usize) -> Terrain {
    Terrain {
        size,
        width: 0,
        depth: 0,
        shade: vec![0; size * size],
        heights: vec![0.0; size * size],
        layer_index: vec![0; size * size],
        layers: vec![layer("grass.dds")],
        water: None,
        clouds: None,
        passability: None,
    }
}

fn place_of(database: &Database, name: &Value) -> usize {
    database.object_type(text(name)).expect("a type of the case").place()
}

fn words(value: &Value) -> Vec<String> {
    list(value).iter().map(|word| text(word).to_owned()).collect()
}

fn income(given: &Value) -> Option<Income> {
    if given.is_null() {
        return None;
    }
    let split = given.get("split").map(|split| IncomeSplit {
        split: flag(split),
        full: flag(&given["full"]),
        favors: flag(&given["favors"]),
        owner_share: Some(number(&given["ownerShare"])).filter(|share| !share.is_nan()),
    });
    Some(Income {
        value: number(&given["value"]),
        every: number(&given["every"]),
        timer: number(&given["timer"]),
        skirmish: flag(&given["skirmish"]),
        split,
    })
}

fn heal(given: &Value) -> Heal {
    Heal {
        range: number(&given["range"]),
        amount: number(&given["amount"]),
        percent: number(&given["percent"]),
        every: number(&given["every"]),
        timer: number(&given["timer"]),
        categories: words(&given["cats"]),
        types: words(&given["types"]),
        excluded: words(&given["excluded"]),
        sound: text(&given["sfx"]).to_owned(),
        effect: text(&given["fx"]).to_owned(),
    }
}

fn world(database: &Database, terrain: &Terrain, case: &Value) -> LandWorld {
    let setup = LandSetup {
        factions: words(&case["factions"]),
        teams: (!case["teams"].is_null()).then(|| numbers(&case["teams"]).iter().map(|&team| team as i32).collect()),
        credits: number(&case["setup"]["credits"]),
        pop_cap: number(&case["setup"]["popCap"]),
        ..LandSetup::default()
    };
    let mut world = LandWorld::new(database, terrain, &setup);
    if !case["campaign"].is_null() {
        (world.campaign, world.campaign_attacker) = (true, number(&case["campaign"]) as i32);
    }
    world.player_sides = (!case["playerSides"].is_null()).then(|| whole(&case["playerSides"]));
    for (mods, credit) in world.mods.iter_mut().zip(numbers(&case["credit"])) {
        mods.credit = credit;
    }
    world.beaten = numbers(&case["beaten"]).iter().map(|&team| team as i32).collect();
    for own in list(&case["owns"]) {
        world.own(whole(&own[0]), text(&own[1]));
    }
    for given in list(&case["points"]) {
        let at = world.add_point(
            database,
            place_of(database, &given["type"]),
            numbers(&given["pos"]).try_into().expect("a place"),
            number(&given["side"]) as i32,
        );
        (world.points[at].locked, world.points[at].hostile) = (flag(&given["locked"]), flag(&given["hostile"]));
    }
    for given in list(&case["squads"]) {
        let mut squad = world.make_squad(place_of(database, &given["type"]), number(&given["side"]) as i32);
        (squad.structure, squad.native, squad.arriving) =
            (flag(&given["structure"]), flag(&given["native"]), flag(&given["arriving"]));
        squad.company = (!given["company"].is_null()).then(|| whole(&given["company"]) as u32);
        world.squads.push(squad);
    }
    world.uncounted_companies = numbers(&case["uncounted"]).iter().map(|&company| company as u32).collect();
    for given in list(&case["units"]) {
        let id = world.add_unit(place_of(database, &given["type"]), number(&given["side"]) as i32);
        let optional = |value: &Value| Some(number(value)).filter(|value| !value.is_nan());
        let unit = world.unit_mut(id).expect("the unit just made");
        (unit.x, unit.y, unit.dead, unit.inside) =
            (number(&given["x"]), number(&given["y"]), flag(&given["dead"]), flag(&given["inside"]));
        (unit.captures, unit.structure, unit.base_site) =
            (flag(&given["captures"]), flag(&given["structure"]), flag(&given["base"]));
        (unit.health, unit.max_health) = (number(&given["health"]), number(&given["maxHealth"]));
        (unit.no_reinforce, unit.no_force) = (optional(&given["noReinforce"]), optional(&given["noForce"]));
        unit.income = income(&given["income"]);
        unit.heals = list(&given["heals"]).iter().map(heal).collect();
        if let Ok(squad) = usize::try_from(number(&given["squad"]) as i64) {
            world.squads[squad].members.push(id);
        }
    }
    world
}

/// The reference's text for each answer, by its place in the case's list.
fn answer(why: Option<CantReinforce>) -> f64 {
    match why {
        None => -1.0,
        Some(CantReinforce::UnknownUnit) => 0.0,
        Some(CantReinforce::PopulationLimit) => 1.0,
        Some(CantReinforce::NotNearPoint) => 2.0,
        Some(CantReinforce::NoRoom) => 3.0,
        Some(CantReinforce::NearEnemyBase) => 4.0,
    }
}

fn compare_step(tally: &mut Tally, index: usize, database: &Database, world: &LandWorld, step: &Value) {
    let points = list(&step["points"]);
    tally.number(index, "points", world.points.len() as f64, points.len() as f64);
    for (point, reference) in world.points.iter().zip(points) {
        tally.number(index, "point's side", f64::from(point.side), number(&reference[0]));
        tally.number(index, "point's taker", f64::from(point.taker), number(&reference[1]));
        tally.number(index, "point's progress", point.progress, number(&reference[2]));
        tally.number(
            index,
            "point hostile",
            f64::from(u8::from(point.hostile)),
            f64::from(u8::from(flag(&reference[3]))),
        );
    }
    for (what, port, reference) in
        [("credits", &world.credits, &step["credits"]), ("earned", &world.earned, &step["earned"])]
    {
        for (port, reference) in port.iter().zip(numbers(reference)) {
            tally.number(index, what, *port, reference);
        }
    }
    tally.number(index, "bonus timer", world.bonus_timer.unwrap_or(f64::NAN), number(&step["bonusTimer"]));
    for (unit, reference) in world.units.iter().zip(list(&step["units"])) {
        let mut port = vec![unit.health, unit.income.as_ref().map_or(f64::NAN, |income| income.timer)];
        port.extend(unit.heals.iter().map(|heal| heal.timer));
        let reference = numbers(reference);
        tally.number(index, "unit's values", port.len() as f64, reference.len() as f64);
        for (port, reference) in port.iter().zip(reference) {
            tally.number(index, "unit's value", *port, reference);
        }
    }
    for (at, (cap, used)) in numbers(&step["caps"]).into_iter().zip(numbers(&step["used"])).enumerate() {
        let side = at as i32 - 1;
        tally.number(index, "cap", world.pop_cap(database, side), cap);
        tally.number(index, "used", world.pop_used(database, side), used);
    }
    for ask in list(&step["asks"]) {
        let why = world.cant_reinforce(
            database,
            number(&ask[0]) as i32,
            text(&ask[1]),
            [number(&ask[2]), number(&ask[3])],
            number(&ask[4]),
        );
        tally.number(index, "can't reinforce", answer(why), number(&ask[5]));
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["files"]);
        let terrain = terrain(whole(&case["size"]));
        let mut world = world(&database, &terrain, case);
        for step in list(&case["steps"]) {
            let dt = number(&step["dt"]);
            world.time += dt;
            for moved in list(&step["moves"]) {
                let unit = &mut world.units[whole(&moved[0])];
                (unit.x, unit.y) = (number(&moved[1]), number(&moved[2]));
            }
            for died in list(&step["deaths"]) {
                world.units[whole(died)].dead = true;
            }
            let events: Vec<[f64; 3]> = world
                .update_points(&database, dt)
                .into_iter()
                .map(|event| match event {
                    land::PointEvent::Taking { point, lead } => [0.0, point as f64, f64::from(lead)],
                    land::PointEvent::Taken { point, was } => [1.0, point as f64, f64::from(was)],
                })
                .collect();
            let reference = list(&step["events"]);
            tally.number(index, "events", events.len() as f64, reference.len() as f64);
            for (event, reference) in events.iter().zip(reference) {
                let kind = if text(&reference[0]) == "taking" { 0.0 } else { 1.0 };
                for (port, reference) in event.iter().zip([kind, number(&reference[1]), number(&reference[2])]) {
                    tally.number(index, "event", *port, reference);
                }
            }
            let healed = world.update_economy(&database, dt);
            let reference = list(&step["healed"]);
            tally.number(index, "healed", healed.len() as f64, reference.len() as f64);
            for (healed, reference) in healed.iter().zip(reference) {
                let unit = world.units.iter().position(|unit| unit.id == healed.unit).expect("a unit healed");
                tally.number(index, "healed unit", unit as f64, number(&reference[0]));
                tally.text(index, "healed sound", &healed.sound, text(&reference[1]));
                tally.text(index, "healed effect", &healed.effect, text(&reference[2]));
            }
            compare_step(tally, index, &database, &world, step);
        }
    }
}
