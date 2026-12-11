//! The weather, combat modifiers, energy, bonuses and the surface under each unit (`reference/land/combat.mjs`): each
//! case's database, tables, terrain, world and units made, then each step's operations taken in turn, and every
//! unit's health, shields, energy, factors, range, sight and speed, the weather and the bonus holders compared.

use indexmap::IndexMap;
use land::{LandSetup, LandUnit, LandWorld, ModSource, UnitMods};
use maps::{Ground, Terrain};
use serde_json::Value;
use tactical::Mod;
use xml::{Database, LandTables, Phase, Scenario, Weather};

use crate::cases::{Tally, flag, list, number, numbers, whole};
use crate::galaxy::{database, text};
use crate::land::surfaces;

fn tables(case: &Value) -> LandTables {
    let by = |pairs: &Value| -> IndexMap<String, f64> {
        list(pairs).iter().map(|pair| (text(&pair[0]).to_owned(), number(&pair[1]))).collect()
    };
    let weather = list(&case["weather"]).iter().map(|entry| {
        (text(&entry[0]).to_owned(), Weather { sight: by(&entry[1]), speed: by(&entry[2]), ..Weather::default() })
    });
    let scenarios = list(&case["scenarios"]).iter().map(|entry| {
        let phases = list(&entry[2])
            .iter()
            .map(|phase| {
                let values = numbers(&Value::Array(list(phase)[1..].to_vec()));
                Phase {
                    name: text(&phase[0]).to_owned(),
                    strength: values[0],
                    seconds: values[1],
                    ease: values[2],
                    lightning: values[3],
                    fog: values[4],
                }
            })
            .collect();
        (text(&entry[0]).to_owned(), Scenario { emitter: text(&entry[1]).to_owned(), phases })
    });
    LandTables { weather: weather.collect(), scenarios: scenarios.collect(), ..surfaces::tables(&case["table"]) }
}

fn place_of(database: &Database, name: &Value) -> usize {
    database.object_type(text(name)).expect("a type of the case").place()
}

fn side(value: &Value) -> i32 {
    number(value) as i32
}

fn add_unit(database: &Database, world: &mut LandWorld, given: &Value) {
    let id = world.add_unit(place_of(database, &given["type"]), side(&given["side"]));
    let unit = world.unit_mut(id).expect("the unit just made");
    (unit.x, unit.y, unit.dead, unit.inside) =
        (number(&given["x"]), number(&given["y"]), flag(&given["dead"]), flag(&given["inside"]));
    (unit.max_health, unit.health) = (number(&given["maxHealth"]), number(&given["health"]));
    (unit.max_shield, unit.shield) = (number(&given["maxShield"]), number(&given["shield"]));
    unit.base_range = Some(number(&given["baseRange"]));
    (unit.restoring, unit.unpowered, unit.structure) =
        (flag(&given["restoring"]), flag(&given["unpowered"]), flag(&given["structure"]));
    unit.mods = (!given["mod"].is_null()).then(|| {
        let [energy, energy_interval] = crate::cases::pair(&given["mod"]);
        UnitMods { energy, energy_interval, ..UnitMods::default() }
    });
}

fn id_at(world: &LandWorld, at: &Value) -> u32 {
    world.units[whole(at)].id
}

fn host(world: &LandWorld, at: &Value) -> Option<u32> {
    usize::try_from(number(at) as i64).ok().map(|at| world.units[at].id)
}

/// One operation of a step but the weather's turn, the burns it deals given back by the units' places.
fn operate(database: &Database, terrain: &Terrain, world: &mut LandWorld, op: &Value, out: &mut Vec<(f64, f64)>) {
    let kind = |name: &Value| database.object_type(text(name)).expect("a type of the case");
    let ground = Ground::default();
    match text(&op[0]) {
        "weather" => world.set_weather(text(&op[1])),
        "add" => {
            let source = ModSource::Surface(text(&op[4]).to_owned());
            let id = id_at(world, &op[1]);
            world.add_combat_mod(database, id, Mod::ALL[whole(&op[2])], number(&op[3]), source, number(&op[5]));
        }
        "drop" => world.drop_combat_mod(id_at(world, &op[1]), &ModSource::Surface(text(&op[2]).to_owned())),
        "dropKey" => {
            let holder = world.bonus_holders[whole(&op[2])].id;
            world.drop_combat_mod(id_at(world, &op[1]), &ModSource::Bonus { holder, place: whole(&op[3]) });
        }
        "source" => {
            let host = host(world, &op[3]);
            world.bonus_source(database, &kind(&op[1]), side(&op[2]), host);
        }
        "carry" => {
            let host = host(world, &op[2]);
            let made: Vec<usize> = list(&op[3]).iter().map(|name| kind(name).place()).collect();
            let given = (!op[4].is_null()).then(|| side(&op[4]));
            world.carry_bonuses(database, &kind(&op[1]), host, &made, given);
        }
        "dropCarried" => {
            let hosts: Vec<u32> = list(&op[1]).iter().map(|at| id_at(world, at)).collect();
            world.drop_carried(database, &hosts);
        }
        "power" => {
            world.powers.set(text(&op[1]), text(&op[2]), text(&op[3]), flag(&op[4]));
            world.refresh_bonuses(database, kind(&op[2]).place());
        }
        "sync" => world.sync_combat_bonuses(database),
        "unit" => add_unit(database, world, &op[1]),
        "die" => world.units[whole(&op[1])].dead = true,
        "gone" => {
            let unit = &mut world.units[whole(&op[1])];
            (unit.dead, unit.gone) = (true, true);
        }
        "move" => {
            let unit = &mut world.units[whole(&op[1])];
            (unit.x, unit.y) = (number(&op[2]), number(&op[3]));
        }
        "proof" => {
            for side in world.team_sides(side(&op[1])) {
                world.weatherproof.insert(side);
            }
        }
        "energy" => {
            let live: Vec<u32> =
                world.units.iter().filter(|unit| !unit.dead && unit.energy != Some(None)).map(|unit| unit.id).collect();
            for id in live {
                world.service_energy(database, id, number(&op[1]));
            }
        }
        "surfaces" => {
            world.time += number(&op[1]);
            for burn in world.tick_surfaces(database, terrain, &ground) {
                let at = world.units.iter().position(|unit| unit.id == burn.unit).expect("a unit burnt");
                out.push((at as f64, burn.damage));
            }
        }
        other => panic!("not an operation: {other}"),
    }
}

fn compare_unit(
    tally: &mut Tally,
    index: usize,
    database: &Database,
    world: &LandWorld,
    unit: &LandUnit,
    reference: &Value,
) {
    let values = [unit.health, unit.max_health, unit.shield, unit.max_shield];
    for (port, reference) in values.iter().zip(list(reference)) {
        tally.number(index, "health or shields", *port, number(reference));
    }
    let energy = match unit.energy {
        None => vec![-1.0],
        Some(None) => vec![-2.0],
        Some(Some(energy)) => vec![energy.value, energy.tick, energy.every, LandUnit::energy_cap(&energy, unit)],
    };
    let reference_energy = numbers(&reference[4]);
    tally.number(index, "energy's values", energy.len() as f64, reference_energy.len() as f64);
    for (port, reference) in energy.iter().zip(reference_energy) {
        tally.number(index, "energy", *port, reference);
    }
    for (kind, reference) in Mod::ALL.iter().zip(numbers(&reference[5])) {
        tally.number(index, "factor", unit.combat_factor(*kind), reference);
    }
    tally.number(index, "range", unit.range().unwrap_or(f64::NAN), number(&reference[6]));
    tally.number(index, "sight mod", world.sight_mod(database, unit), number(&reference[7]));
    tally.number(index, "weather's speed", world.weather_of(database, unit).speed, number(&reference[8]));
    let surface = unit.standing.surface;
    tally.number(index, "surface", surface.map_or(f64::NAN, f64::from), number(&reference[9]));
    tally.number(index, "burns at", surface.map_or(f64::NAN, |_| unit.standing.burn_at), number(&reference[10]));
    tally.number(index, "modifiers", unit.combat_mods.len() as f64, number(&reference[11]));
}

fn compare_step(tally: &mut Tally, index: usize, database: &Database, world: &LandWorld, step: &Value) {
    let weather = &world.weather;
    let reference = list(&step["weather"]);
    let port = [weather.phase as f64, weather.left];
    for (port, reference) in port.iter().zip(reference) {
        tally.number(index, "weather", *port, number(reference));
    }
    tally.text(index, "weather's name", &weather.name, text(&reference[2]));
    let port = [weather.strength, weather.level, weather.ease, f64::from(u8::from(weather.out))];
    for (port, reference) in port.iter().zip(&reference[3..7]) {
        tally.number(index, "weather", *port, number(reference));
    }
    for (port, reference) in [weather.lightning, weather.fog].iter().zip(&reference[7..9]) {
        tally.number(index, "weather", *port, number(reference));
    }
    tally.text(index, "weather's emitter", &weather.emitter, text(&reference[9]));
    let units = list(&step["units"]);
    tally.number(index, "units", world.units.len() as f64, units.len() as f64);
    for (unit, reference) in world.units.iter().zip(units) {
        compare_unit(tally, index, database, world, unit, reference);
    }
    let holders = list(&step["holders"]);
    tally.number(index, "holders", world.bonus_holders.len() as f64, holders.len() as f64);
    let at = |id: u32| world.units.iter().position(|unit| unit.id == id).map_or(-1.0, |at| at as f64);
    for (holder, reference) in world.bonus_holders.iter().zip(holders) {
        let kind = database.types.at(holder.object_type).expect("a holder's type");
        let types = ["T0", "T1", "T2", "T3", "T4"];
        let place = types.iter().position(|name| *name == kind.name()).map_or(-1.0, |at| at as f64);
        tally.number(index, "holder's type", place, number(&reference[0]));
        tally.number(index, "holder's side", f64::from(holder.side), number(&reference[1]));
        tally.number(index, "holder's host", holder.host.map_or(-1.0, at), number(&reference[2]));
        tally.number(index, "holder carried", f64::from(u8::from(holder.carried)), number(&reference[3]));
        let given: Option<Vec<f64>> = holder.given.as_ref().map(|given| given.iter().map(|&id| at(id)).collect());
        let reference = (!reference[4].is_null()).then(|| numbers(&reference[4]));
        tally.number(
            index,
            "holder's list",
            f64::from(u8::from(given.is_some())),
            f64::from(u8::from(reference.is_some())),
        );
        if let (Some(given), Some(reference)) = (given, reference) {
            tally.number(index, "given", given.len() as f64, reference.len() as f64);
            for (port, reference) in given.iter().zip(reference) {
                tally.number(index, "given unit", *port, reference);
            }
        }
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["files"]);
        let terrain = surfaces::terrain(case);
        let setup = LandSetup {
            factions: list(&case["factions"]).iter().map(|name| text(name).to_owned()).collect(),
            teams: (!case["teams"].is_null())
                .then(|| numbers(&case["teams"]).iter().map(|&team| team as i32).collect()),
            credits: 0.0,
            ..LandSetup::default()
        };
        let mut world = LandWorld::new(&database, &terrain, &setup);
        world.tables = Some(tables(case));
        for given in list(&case["units"]) {
            add_unit(&database, &mut world, given);
        }
        for step in list(&case["steps"]) {
            let mut out = Vec::new();
            let mut named = Vec::new();
            for op in list(&step["ops"]) {
                if text(&op[0]) == "tick" {
                    if let Some(name) = world.tick_weather(number(&op[1])) {
                        named.push(name);
                    }
                    continue;
                }
                operate(&database, &terrain, &mut world, op, &mut out);
            }
            let weathered = list(&step["weathered"]);
            tally.number(index, "weather changes", named.len() as f64, weathered.len() as f64);
            for (name, reference) in named.iter().zip(weathered) {
                tally.text(index, "weather changed to", name, text(reference));
            }
            let burns = list(&step["burns"]);
            tally.number(index, "burns", out.len() as f64, burns.len() as f64);
            for ((at, damage), reference) in out.iter().zip(burns) {
                tally.number(index, "burnt unit", *at, number(&reference[0]));
                tally.number(index, "burn", *damage, number(&reference[1]));
            }
            compare_step(tally, index, &database, &world, step);
        }
    }
}
