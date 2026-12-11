//! Spawning (`reference/land/spawn.mjs`): each case's world made on its ground, some cells closed, with its movement
//! classes and difficulty; each spawn asked in turn, then what each gave back and every unit and squad made compared.

use game::{Random, UnitNames};
use land::{LandSetup, LandUnit, LandWorld, Making, ModelBox, SavedMember, SpawnAsk, UnitKind};
use maps::Terrain;
use serde_json::Value;
use xml::{Database, LandTables};

use crate::cases::{Tally, flag, list, number, numbers, whole};
use crate::galaxy::{database, text};
use crate::land::world::layer;

fn world(database: &Database, case: &Value) -> LandWorld {
    let size = whole(&case["terrain"]["size"]);
    let terrain = Terrain {
        size,
        width: 0,
        depth: 0,
        shade: vec![0; size * size],
        heights: vec![0.0; size * size],
        layer_index: vec![0; size * size],
        layers: vec![layer("grass.dds")],
        water: None,
        clouds: None,
        passability: Some(list(&case["terrain"]["passability"]).iter().map(|kind| number(kind) as u32).collect()),
    };
    let mut world = LandWorld::new(database, &terrain, &LandSetup::default());
    for cell in list(&case["closed"]) {
        world.ground.open[whole(cell)] = 0;
    }
    if !case["moves"].is_null() {
        let moves = list(&case["moves"]).iter().map(|pair| (text(&pair[0]).to_owned(), number(&pair[1]) as u32));
        world.tables = Some(LandTables { moves: moves.collect(), ..LandTables::default() });
    }
    for (mods, given) in world.mods.iter_mut().zip(list(&case["mods"])) {
        (mods.health, mods.shield) = (number(&given[0]), number(&given[1]));
    }
    world
}

fn names(database: &Database, files: &Value) -> UnitNames {
    let tuples = database.constants().tuples("ShipNameTextFiles");
    UnitNames::new(&tuples, |file| {
        let given = files.get(file).map(|text| self::text(text).to_owned()).unwrap_or_default();
        given
            .split('\n')
            .map(|line| js::trim(line.strip_suffix('\r').unwrap_or(line)).to_owned())
            .filter(|line| !line.is_empty())
            .collect()
    })
}

fn saved(given: &Value) -> SavedMember {
    let optional = |value: &Value| (!value.is_null()).then(|| number(value));
    SavedMember {
        object_type: text(&given["type"]).to_owned(),
        rider: given.get("rider").map(|rider| text(rider).to_owned()),
        x: number(&given["x"]),
        y: number(&given["y"]),
        heading: number(&given["h"]),
        health: optional(&given["hp"]),
        shield: optional(&given["sh"]),
        offset: given.get("o").map(|offset| numbers(offset).try_into().expect("two numbers")),
    }
}

const fn kind_name(kind: UnitKind) -> &'static str {
    match kind {
        UnitKind::Infantry => "INFANTRY",
        UnitKind::Air => "AIR",
        UnitKind::Structure => "STRUCTURE",
        UnitKind::Vehicle => "VEHICLE",
    }
}

fn compare_numbers(tally: &mut Tally, index: usize, what: &str, port: &[f64], reference: &Value) {
    let reference = numbers(reference);
    tally.number(index, &format!("{what} length"), port.len() as f64, reference.len() as f64);
    for (port, reference) in port.iter().zip(&reference) {
        tally.number(index, what, *port, *reference);
    }
}

fn compare_unit(tally: &mut Tally, index: usize, database: &Database, unit: &LandUnit, reference: &Value) {
    let name = |place: usize| database.types.at(place).map(|kind| kind.name().to_owned()).unwrap_or_default();
    tally.text(index, "type", &name(unit.object_type), text(&reference["type"]));
    let rider = reference["rider"].as_str().unwrap_or("");
    tally.text(index, "rider", &unit.rider.map(name).unwrap_or_default(), rider);
    tally.number(index, "squad", f64::from(unit.squad.unwrap_or(0)), number(&reference["squad"]));
    tally.text(
        index,
        "unit name",
        unit.unit_name.as_deref().unwrap_or("-"),
        reference["unitName"].as_str().unwrap_or("-"),
    );
    let place = [unit.x, unit.y, unit.z, unit.heading, unit.offset[0], unit.offset[1]];
    compare_numbers(tally, index, "place", &place, &reference["place"]);
    let values = [
        unit.speed,
        unit.turn,
        unit.stop_turn,
        unit.max_health,
        unit.health,
        unit.max_shield,
        unit.shield,
        unit.aim_z,
        unit.base_range.unwrap_or(f64::NAN),
        unit.min_range,
        unit.hit_radius,
        unit.lift,
        unit.hover_height,
        unit.body,
        f64::from(unit.need),
        unit.range().unwrap_or(f64::NAN),
        unit.combat_mods.len() as f64,
    ];
    compare_numbers(tally, index, "numbers", &values, &reference["numbers"]);
    let flags = [
        unit.untargetable,
        unit.captures,
        unit.flies,
        unit.crusher,
        unit.supercrusher,
        unit.squashable,
        unit.squashable_big,
        unit.restoring,
        unit.foot,
        unit.pre_turns,
        unit.walk_transition,
    ];
    for (port, reference) in flags.iter().zip(list(&reference["flags"])) {
        tally.number(index, "flag", f64::from(u8::from(*port)), f64::from(u8::from(flag(reference))));
    }
    tally.text(index, "armor", &unit.armor, text(&reference["armor"]));
    tally.text(index, "kind", kind_name(unit.kind), text(&reference["kind"]));
    let spread: Vec<String> = unit.inaccuracy.iter().map(|(category, value)| format!("{category} {value}")).collect();
    let given: Vec<String> =
        list(&reference["inaccuracy"]).iter().map(|pair| format!("{} {}", text(&pair[0]), number(&pair[1]))).collect();
    tally.text(index, "inaccuracy", &spread.join(","), &given.join(","));
    let ranks = unit.ranks.map(|ranks| vec![ranks.vehicle, ranks.infantry, ranks.air, ranks.other]);
    tally.number(
        index,
        "ranks",
        f64::from(u8::from(ranks.is_some())),
        f64::from(u8::from(!reference["ranks"].is_null())),
    );
    if let Some(ranks) = ranks.filter(|_| !reference["ranks"].is_null()) {
        compare_numbers(tally, index, "rank", &ranks, &reference["ranks"]);
    }
    let wear = &reference["wear"];
    tally.number(index, "wear", f64::from(u8::from(unit.wear.is_some())), f64::from(u8::from(!wear.is_null())));
    if let Some(port) = unit.wear.as_ref().filter(|_| !wear.is_null()) {
        compare_numbers(tally, index, "wear at", &port.at, &wear["at"]);
        let sounds: Vec<&str> = list(&wear["sfx"]).iter().map(text).collect();
        tally.text(index, "wear sounds", &port.sounds.join(","), &sounds.join(","));
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    let empty: ModelBox = [[-1.0; 3], [1.0; 3]];
    let model_box = |file: &str| (file == "m.alo").then_some(empty);
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["files"]);
        let mut names = names(&database, &case["files"]);
        let random = Random::seeded(whole(&case["seed"]) as u32);
        let mut world = world(&database, case);
        for asked in list(&case["spawns"]) {
            let saved: Option<Vec<SavedMember>> =
                (!asked["saved"].is_null()).then(|| list(&asked["saved"]).iter().map(saved).collect());
            let spawn = SpawnAsk {
                type_name: text(&asked["type"]),
                x: number(&asked["x"]),
                y: number(&asked["y"]),
                heading: number(&asked["heading"]),
                side: number(&asked["side"]) as i32,
                saved: saved.as_deref(),
            };
            let mut making = Making { names: Some(&mut names), random: &random, model_box: &model_box };
            let squad = world.spawn(&database, &mut making, &spawn);
            let reference = (!asked["squad"].is_null()).then(|| number(&asked["squad"]));
            tally.number(index, "spawned", squad.map_or(-1.0, f64::from), reference.unwrap_or(-1.0));
            let members = squad
                .and_then(|id| world.squads.iter().find(|squad| squad.id == id))
                .map_or(0, |squad| squad.members.len());
            tally.number(index, "members", members as f64, number(&asked["members"]));
        }
        tally.number(index, "units", world.units.len() as f64, list(&case["units"]).len() as f64);
        for (unit, reference) in world.units.iter().zip(list(&case["units"])) {
            compare_unit(tally, index, &database, unit, reference);
        }
        tally.number(index, "squads", world.squads.len() as f64, list(&case["squads"]).len() as f64);
        for (squad, reference) in world.squads.iter().zip(list(&case["squads"])) {
            tally.number(index, "squad id", f64::from(squad.id), number(&reference["id"]));
            let name = database.types.at(squad.object_type).map(|kind| kind.name().to_owned()).unwrap_or_default();
            tally.text(index, "squad type", &name, text(&reference["type"]));
            tally.number(index, "squad side", f64::from(squad.side), number(&reference["side"]));
            tally.number(index, "company", f64::from(squad.company.unwrap_or(0)), number(&reference["company"]));
            tally.number(index, "expected", f64::from(squad.expected), number(&reference["expected"]));
            tally.number(
                index,
                "forming",
                f64::from(u8::from(squad.forming)),
                f64::from(u8::from(flag(&reference["forming"]))),
            );
            tally.number(index, "full", squad.full, number(&reference["full"]));
            let ids = |ids: &[u32]| ids.iter().map(|&id| f64::from(id)).collect::<Vec<_>>();
            compare_numbers(tally, index, "mates", &ids(&squad.mates), &reference["mates"]);
            compare_numbers(tally, index, "members", &ids(&squad.members), &reference["members"]);
            tally.number(index, "roster length", squad.roster.len() as f64, list(&reference["roster"]).len() as f64);
            for (entry, given) in squad.roster.iter().zip(list(&reference["roster"])) {
                let name =
                    |place: usize| database.types.at(place).map(|kind| kind.name().to_owned()).unwrap_or_default();
                tally.text(index, "roster type", &name(entry.object_type), text(&given[0]));
                tally.text(
                    index,
                    "roster rider",
                    &entry.rider.map(name).unwrap_or_default(),
                    given[1].as_str().unwrap_or(""),
                );
                tally.number(index, "roster x", entry.offset[0], number(&given[2]));
                tally.number(index, "roster y", entry.offset[1], number(&given[3]));
            }
        }
        compare_numbers(
            tally,
            index,
            "masks",
            &world.ground.masks.iter().map(|&mask| f64::from(mask)).collect::<Vec<_>>(),
            &case["masks"],
        );
    }
}
