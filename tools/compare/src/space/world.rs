//! A space battle's sides and the units made from their types (`reference/space/world.mjs`): each case's database and
//! setup set up by the port, the same units killed and made after, and every unit, player and team compared, with the
//! random stream's draws and state.

use game::RuleMode;
use serde_json::Value;
use space::{
    AbilityState, Adjust, Hardpoint, MapObject, Player, PlayerEntry, PlayerSetup, Setup, Team, TeamSetup, Unit, Weapon,
    World,
};
use xml::Database;

use crate::cases::{Tally, flag, list, number, numbers, whole};

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("not a text: {value}"))
}

/// A value the setup may leave out.
fn given(value: &Value) -> Option<&Value> {
    (!value.is_null()).then_some(value)
}

#[expect(clippy::cast_possible_truncation, reason = "the case's whole numbers fit")]
fn integer(value: &Value) -> i32 {
    number(value) as i32
}

fn database(texts: &Value) -> Database {
    // The reference's texts are of windows-1252's characters at and above 160, where it agrees with Unicode.
    let bytes = |text: &str| -> Vec<u8> {
        text.chars()
            .map(|character| u8::try_from(character).unwrap_or_else(|_| panic!("not windows-1252: {character}")))
            .collect()
    };
    let read = |path: &str| texts.get(path).map(|text| bytes(self::text(text)));
    Database::load(&read).unwrap_or_else(|error| panic!("not loaded: {error}"))
}

fn place(value: &Value) -> [f64; 2] {
    [number(&value["x"]), number(&value["y"])]
}

fn player_entry(value: &Value) -> PlayerEntry {
    let defaults = PlayerSetup::default();
    let setup = PlayerSetup {
        human: given(&value["human"]).is_some_and(flag),
        credits: given(&value["credits"]).map_or(defaults.credits, number),
        pop_cap: given(&value["popCap"]).map_or(defaults.pop_cap, number),
        name: given(&value["name"]).map_or(defaults.name, |name| text(name).to_owned()),
        difficulty: given(&value["difficulty"]).map_or(defaults.difficulty, |name| text(name).to_owned()),
    };
    let adjust = given(&value["adjust"]).map(|adjust| Adjust {
        health: number(&adjust["health"]),
        shield: number(&adjust["shield"]),
        damage: number(&adjust["damage"]),
        credit: number(&adjust["credit"]),
        build_space: number(&adjust["buildSpace"]),
    });
    let upgrades = given(&value["upgrades"]).map(list).unwrap_or_default();
    PlayerEntry {
        id: integer(&value["id"]),
        team: integer(&value["team"]),
        setup,
        adjust,
        ai_player_type: given(&value["aiPlayerType"]).map(|kind| text(kind).to_owned()),
        campaign_tech: given(&value["campaignTech"]).map(number),
        credit_cap: given(&value["creditCap"]).map(number),
        autofire: given(&value["autofire"]).map(flag),
        spawn: given(&value["spawn"]).map(place),
        upgrades: upgrades.iter().map(|name| text(name).to_owned()).collect(),
    }
}

fn setup(value: &Value) -> Setup {
    let rules = given(&value["rules"]).map(|rules| RuleMode {
        campaign: flag(&rules["campaign"]),
        skirmish: flag(&rules["skirmish"]),
        corrupted: flag(&rules["corrupted"]),
    });
    let teams = list(&value["teams"]).iter().map(|team| TeamSetup {
        faction: text(&team["faction"]).to_owned(),
        map_side: flag(&team["mapSide"]),
        spawn_points: list(&team["spawnPoints"]).iter().map(place).collect(),
        station: given(&team["station"]).map(whole),
    });
    let objects = list(&value["mapObjects"]).iter().map(|object| MapObject {
        kind: text(&object["type"]).to_owned(),
        player: integer(&object["player"]),
        x: number(&object["x"]),
        y: number(&object["y"]),
        z: number(&object["z"]),
        heading: number(&object["heading"]),
        roll: number(&object["roll"]),
        pitch: number(&object["pitch"]),
        map_index: whole(&object["mapIndex"]),
    });
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a seed is a 32-bit whole number")]
    let seed = number(&value["seed"]) as u32;
    let [min, max] = [&value["playMin"], &value["playMax"]].map(|corner| match numbers(corner).as_slice() {
        &[x, y] => [x, y],
        other => panic!("not a corner: {other:?}"),
    });
    Setup {
        seed,
        min,
        max,
        fog: flag(&value["fog"]),
        autofire: given(&value["autofire"]).map(flag),
        skirmish: flag(&value["skirmish"]),
        campaign: flag(&value["campaign"]),
        rules,
        teams: teams.collect(),
        players: list(&value["players"]).iter().map(player_entry).collect(),
        map_objects: objects.collect(),
    }
}

/// The units killed and made once the world is set up, as the reference did; the numbers of those made.
fn afterwards(database: &Database, world: &mut World, steps: &Value) -> Vec<Option<u32>> {
    let mut made = Vec::new();
    for step in list(steps) {
        if let Some(kill) = given(&step["kill"]) {
            if let Some(unit) = world.units.get_mut(whole(kill)) {
                unit.dead = true;
            }
            continue;
        }
        let player = integer(&step["player"]);
        let kind = database.object_type(text(&step["type"])).unwrap_or_else(|| panic!("no type: {step}"));
        let place = [number(&step["x"]), number(&step["y"]), number(&step["heading"])];
        let known = world.player(player).is_some();
        made.push(if known { world.spawn(database, &kind, player, place) } else { None });
    }
    made
}

struct Check<'t> {
    case: usize,
    tally: &'t mut Tally,
}

impl Check<'_> {
    fn number(&mut self, what: &str, port: f64, reference: &Value) {
        self.tally.number(self.case, what, port, number(reference));
    }

    fn numbers(&mut self, what: &str, port: &[f64], reference: &Value) {
        let reference = numbers(reference);
        self.tally.number(self.case, &format!("{what} count"), port.len() as f64, reference.len() as f64);
        for (index, (port, reference)) in port.iter().zip(reference).enumerate() {
            self.tally.number(self.case, &format!("{what} {index}"), *port, reference);
        }
    }

    fn text(&mut self, what: &str, port: &str, reference: &Value) {
        let reference = match reference {
            Value::Null => "null".to_owned(),
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        self.tally.text(self.case, what, port, &reference);
    }

    fn flags(&mut self, what: &str, port: &[bool], reference: &Value) {
        let reference: Vec<bool> = list(reference).iter().map(flag).collect();
        self.tally.text(self.case, what, &format!("{port:?}"), &format!("{reference:?}"));
    }

    fn texts(&mut self, what: &str, port: &[String], reference: &Value) {
        let reference: Vec<&str> = list(reference).iter().map(text).collect();
        self.tally.text(self.case, what, &format!("{port:?}"), &format!("{reference:?}"));
    }

    fn named_numbers(&mut self, what: &str, port: &[(&str, f64)], reference: &Value) {
        let count = reference.as_object().map_or(0, serde_json::Map::len);
        self.tally.number(self.case, &format!("{what} count"), port.len() as f64, count as f64);
        for (name, value) in port {
            self.number(&format!("{what} {name}"), *value, &reference[*name]);
        }
    }

    fn strays(&mut self, what: &str, port: &[(String, f64)], reference: &Value) {
        let reference = list(reference);
        self.tally.number(self.case, &format!("{what} count"), port.len() as f64, reference.len() as f64);
        for ((category, distance), reference) in port.iter().zip(reference) {
            self.text(what, category, &reference[0]);
            self.number(what, *distance, &reference[1]);
        }
    }
}

fn type_name(database: &Database, place: usize) -> String {
    database.types.at(place).map_or_else(|| "none".to_owned(), |kind| kind.name().to_owned())
}

fn optional(value: Option<impl ToString>) -> String {
    value.map_or_else(|| "null".to_owned(), |value| value.to_string())
}

fn hardpoint(check: &mut Check<'_>, database: &Database, port: &Hardpoint, reference: &Value) {
    let definition = database.hardpoints.at(port.definition).map_or("none", |definition| definition.name());
    check.text("hardpoint", definition, &reference["definition"]);
    check.text("hardpoint kind", &port.kind, &reference["kind"]);
    check.text("hardpoint mesh", &port.mesh, &reference["mesh"]);
    check.text("hardpoint route", &optional(port.route), &reference["route"]);
    check.text(
        "hardpoint projectile",
        &optional(port.projectile.map(|kind| type_name(database, kind))),
        &reference["projectile"],
    );
    check.text("hardpoint damage type", &port.damage_type, &reference["damageType"]);
    check.number("hardpoint modes", f64::from(port.modes), &reference["modes"]);
    match &port.delays {
        Some(delays) => check.named_numbers("hardpoint delays", delays.multipliers(), &reference["delays"]),
        None => check.text("hardpoint delays", "null", &reference["delays"]),
    }
    check.strays("hardpoint inaccuracy", &port.inaccuracy, &reference["inaccuracy"]);
    check.texts("hardpoint restrict", &port.restrict, &reference["restrict"]);
    let flags = [port.alive, port.targetable, port.destroyable, port.forward, port.random_between_bones];
    check.flags("hardpoint flags", &flags, &reference["flags"]);
    let numbers = [
        port.max_health,
        port.health,
        port.range,
        port.min_range,
        port.cone_width,
        port.cone_half,
        port.cone_up,
        port.turret,
        port.recharge_min,
        port.recharge_max,
        port.pulses,
        port.pulse_delay,
        port.projectile_damage,
        port.cooldown,
        port.pulses_left,
        port.pulse_timer,
        port.fire_index as f64,
        port.facing,
    ];
    check.numbers("hardpoint numbers", &numbers, &reference["numbers"]);
}

fn weapon(check: &mut Check<'_>, database: &Database, port: Option<&Weapon>, reference: &Value) {
    let Some(port) = port else {
        check.text("weapon", "null", reference);
        return;
    };
    check.text("weapon projectile", &type_name(database, port.projectile), &reference["projectile"]);
    check.text("weapon damage type", &port.damage_type, &reference["damageType"]);
    let strays = list(&reference["inaccuracy"]);
    check.number("weapon inaccuracies", port.inaccuracy.len() as f64, &Value::from(strays.len()));
    for (port, reference) in port.inaccuracy.iter().zip(strays) {
        check.strays("weapon inaccuracy", port, reference);
    }
    check.number("weapon fixed", port.fixed.map_or(-1.0, |fixed| fixed as f64), &reference["fixed"]);
    let numbers = [
        port.pulses,
        port.pulse_delay,
        port.recharge,
        port.energy,
        port.cooldown,
        port.pulses_left,
        port.pulse_timer,
        port.range,
        port.damage,
        port.muzzle_index as f64,
    ];
    check.numbers("weapon numbers", &numbers, &reference["numbers"]);
}

fn abilities(check: &mut Check<'_>, what: &str, port: &[AbilityState], reference: &Value) {
    let reference = list(reference);
    check.number(&format!("{what} count"), port.len() as f64, &Value::from(reference.len()));
    for (port, reference) in port.iter().zip(reference) {
        check.flags(what, &[port.active, port.auto, port.pending], &reference["flags"]);
        check.numbers(what, &[port.timer, port.cooldown, port.accumulated], &reference["numbers"]);
    }
}

fn unit(check: &mut Check<'_>, database: &Database, port: &Unit, reference: &Value) {
    check.number("unit id", f64::from(port.id), &reference["id"]);
    check.text("unit type", &type_name(database, port.kind), &reference["type"]);
    check.number("unit player", f64::from(port.player), &reference["player"]);
    check.text("unit name", &optional(port.unit_name.as_ref()), &reference["unitName"]);
    check.text("unit size class", port.size_class, &reference["sizeClass"]);
    check.text("unit armour", &port.armor, &reference["armor"]);
    check.text("unit shield armour", &port.shield_armor, &reference["shieldArmor"]);
    check.number("unit layer", f64::from(port.layer), &reference["layer"]);
    check.text("unit map index", &optional(port.map_index), &reference["mapIndex"]);
    let flags = [
        port.dead,
        port.reveals_firing,
        port.is_fighter,
        port.is_mobile,
        port.is_pad,
        port.is_station,
        port.is_structure,
        port.attack_move_stops,
        port.asteroid_damage,
        port.under_construction,
        port.selectable,
        port.targetable_unit,
        port.hardpoints_driven,
        port.hardpoints_kill,
        port.has_weapons,
        port.modifies_income,
    ];
    check.flags("unit flags", &flags, &reference["flags"]);
    let numbers = [
        port.x,
        port.y,
        port.z,
        port.heading,
        port.roll,
        port.pitch,
        port.speed,
        port.scale,
        port.max_speed,
        port.min_speed,
        port.turn_rate,
        port.bank_angle,
        port.roll_rate,
        port.acceleration,
        port.max_shield,
        port.shield,
        port.shield_rate,
        port.attack_range,
        port.pop,
        port.base_health,
        port.max_health,
        port.health,
        port.scan_timer,
        port.radius,
        port.hit_radius,
        port.height,
        port.reveal_range,
        port.visual_radius,
        port.ring_size,
        port.ring_z,
        port.select_scale,
        port.max_range,
        port.engage_range,
        port.spawn_timer,
        port.spawn_delay.unwrap_or(f64::NAN),
    ];
    check.numbers("unit numbers", &numbers, &reference["numbers"]);
    match port.energy {
        Some(energy) => {
            let named = [
                ("value", energy.value),
                ("cap", energy.cap),
                ("refill", energy.refill),
                ("tick", energy.tick),
                ("every", energy.every),
            ];
            check.named_numbers("energy", &named, &reference["energy"]);
        }
        None => check.text("energy", "null", &reference["energy"]),
    }
    let hardpoints = list(&reference["hardpoints"]);
    check.number("hardpoints", port.hardpoints.len() as f64, &Value::from(hardpoints.len()));
    for (port, reference) in port.hardpoints.iter().zip(hardpoints) {
        hardpoint(check, database, port, reference);
    }
    match &port.weapons {
        Some(weapons) => {
            let reference = list(&reference["weapons"]);
            check.number("weapons", weapons.len() as f64, &Value::from(reference.len()));
            for (port, reference) in weapons.iter().zip(reference) {
                weapon(check, database, port.as_ref(), reference);
            }
        }
        None => check.text("weapons", "null", &reference["weapons"]),
    }
    check.number("weapon index", port.weapon_index as f64, &reference["weaponIndex"]);
    let weapon = port.weapons.as_ref().map(|_| port.weapon.map_or(-1.0, |weapon| weapon as f64));
    check.text("weapon in use", &optional(weapon), &reference["weapon"]);
    match port.income {
        Some(income) => {
            check.text("income skirmish", &income.skirmish.to_string(), &reference["income"]["skirmish"]);
            check.numbers("income", &[income.value, income.interval, income.timer], &reference["income"]["numbers"]);
        }
        None => check.text("income", "null", &reference["income"]),
    }
    let heals = list(&reference["heals"]);
    check.number("heals", port.heals.len() as f64, &Value::from(heals.len()));
    for (port, reference) in port.heals.iter().zip(heals) {
        check.text("heal single", &port.single.to_string(), &reference["single"]);
        check.texts("heal categories", &port.categories, &reference["categories"]);
        check.texts("heal types", &port.types, &reference["types"]);
        check.texts("heal excluded", &port.excluded, &reference["excluded"]);
        let numbers = [port.range, port.percent, port.amount, port.interval, port.timer];
        check.numbers("heal", &numbers, &reference["numbers"]);
    }
    let built: Vec<String> = port.build_list.iter().map(|&kind| type_name(database, kind)).collect();
    check.texts("build list", &built, &reference["buildList"]);
    let garrison = list(&reference["garrison"]);
    check.number("garrison", port.garrison.len() as f64, &Value::from(garrison.len()));
    for (port, reference) in port.garrison.iter().zip(garrison) {
        check.text("garrison type", &type_name(database, port.kind), &reference["type"]);
        check.number("garrison want", port.want, &reference["want"]);
        check.number("garrison remaining", port.remaining, &reference["remaining"]);
    }
    match port.capture {
        Some(capture) => {
            let named = [("radius", capture.radius), ("time", capture.time), ("progress", capture.progress)];
            check.named_numbers("capture", &named, &reference["capture"]);
        }
        None => check.text("capture", "null", &reference["capture"]),
    }
    abilities(check, "abilities", &port.abilities, &reference["abilities"]);
    abilities(check, "passives", &port.passives, &reference["passives"]);
    let bonus = port.bonus;
    let named = [
        ("damage", bonus.damage),
        ("defense", bonus.defense),
        ("speed", bonus.speed),
        ("health", bonus.health),
        ("shield", bonus.shield),
        ("energy", bonus.energy),
        ("range", bonus.range),
        ("hm", bonus.health_adjust),
        ("fireRate", bonus.fire_rate),
        ("sight", bonus.sight),
    ];
    check.named_numbers("bonus", &named, &reference["bonus"]);
}

/// A player compared; the neutral side's population room is left, which the reference never counts.
fn player(check: &mut Check<'_>, database: &Database, world: &World, port: &Player, reference: &Value, counted: bool) {
    check.number("player id", f64::from(port.id), &reference["id"]);
    check.number("player team", f64::from(port.team), &reference["team"]);
    check.text("player faction", &port.faction_name, &reference["factionName"]);
    check.text("player human", &port.human.to_string(), &reference["human"]);
    check.text("player name", &port.name, &reference["name"]);
    check.text("player difficulty", &port.difficulty, &reference["difficulty"]);
    check.text("player AI", &optional(port.ai_player_type.as_ref()), &reference["aiPlayerType"]);
    check.text("player autofire", &optional(port.autofire), &reference["autofire"]);
    match port.spawn {
        Some(spawn) => check.numbers("player spawn", &spawn, &reference["spawn"]),
        None => check.text("player spawn", "null", &reference["spawn"]),
    }
    match port.adjust {
        Some(adjust) => {
            let named = [
                ("health", adjust.health),
                ("shield", adjust.shield),
                ("damage", adjust.damage),
                ("credit", adjust.credit),
                ("buildSpace", adjust.build_space),
            ];
            check.named_numbers("player adjust", &named, &reference["adjust"]);
        }
        None => check.text("player adjust", "null", &reference["adjust"]),
    }
    let stats = port.stats;
    let named = [("built", stats.built), ("lost", stats.lost), ("killed", stats.killed), ("earned", stats.earned)];
    check.named_numbers("player stats", &named, &reference["stats"]);
    check.number("player tech level", world.tech_level(database, port), &reference["techLevel"]);
    let room = if counted { port.pop_extra } else { number(&reference["numbers"][4]) };
    let numbers = [
        port.credits,
        port.pop,
        port.pop_cap,
        port.pop_cap_fixed,
        room,
        port.bounty,
        port.campaign_tech.unwrap_or(f64::NAN),
        port.credit_cap,
    ];
    check.numbers("player numbers", &numbers, &reference["numbers"]);
}

fn team(check: &mut Check<'_>, port: &Team, reference: &Value) {
    check.number("team id", f64::from(port.id), &reference["id"]);
    check.text("team faction", &port.faction_name, &reference["factionName"]);
    let players: Vec<f64> = port.players.iter().map(|&id| f64::from(id)).collect();
    check.numbers("team players", &players, &reference["players"]);
    check.text("team station", &optional(port.station), &reference["station"]);
    check.text("team first station", &optional(port.first_station), &reference["firstStation"]);
    let points = list(&reference["spawnPoints"]);
    check.number("team spawn points", port.spawn_points.len() as f64, &Value::from(points.len()));
    for (port, reference) in port.spawn_points.iter().zip(points) {
        check.numbers("team spawn point", port, reference);
    }
    let upgrades: Vec<String> = port.upgrades.iter().cloned().collect();
    check.texts("team upgrades", &upgrades, &reference["upgrades"]);
    check.text("team defeated", &port.defeated.to_string(), &reference["defeated"]);
    check.number("team bit", f64::from(port.bit), &reference["bit"]);
    check.text("team map side", &port.map_side.to_string(), &reference["mapSide"]);
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let answer = &case["answer"];
        let mut check = Check { case: index, tally };
        let mut world = match World::set_up(&database, &setup(&case["setup"])) {
            Ok(world) => world,
            Err(_) => {
                check.text("refused", "true", &answer["refused"]);
                continue;
            }
        };
        let made = afterwards(&database, &mut world, &case["setup"]["afterwards"]);
        check.text("refused", "false", &answer["refused"]);
        let made: Vec<String> = made.iter().map(|id| optional(*id)).collect();
        let reference: Vec<String> = list(&answer["made"]).iter().map(|id| optional(id.as_u64())).collect();
        check.tally.text(index, "made after", &format!("{made:?}"), &format!("{reference:?}"));
        let units = list(&answer["units"]);
        check.number("units", world.units.len() as f64, &Value::from(units.len()));
        for (port, reference) in world.units.iter().zip(units) {
            unit(&mut check, &database, port, reference);
        }
        let players = list(&answer["players"]);
        check.number("players", world.players.len() as f64, &Value::from(players.len()));
        for (port, reference) in world.players.iter().zip(players) {
            player(&mut check, &database, &world, port, reference, true);
        }
        player(&mut check, &database, &world, &world.neutral, &answer["neutral"], false);
        let teams = list(&answer["teams"]);
        check.number("teams", world.teams.len() as f64, &Value::from(teams.len()));
        for (port, reference) in world.teams.iter().zip(teams) {
            team(&mut check, port, reference);
        }
        let income: Vec<f64> = world.income_mod_units.iter().map(|&id| f64::from(id)).collect();
        check.numbers("income modifying units", &income, &answer["incomeModUnits"]);
        check.number("draws", world.random.draws() as f64, &answer["draws"]);
        let state: Vec<f64> = world.random.state().iter().map(|&word| f64::from(word)).collect();
        check.numbers("stream state", &state, &answer["state"]);
    }
}
