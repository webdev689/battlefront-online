//! What the space world's comparison compares: each unit, with its hardpoints, weapons, abilities and what hits left
//! on it, each player and team, and the world's events, respawns and the rest.

use serde_json::Value;
use space::{BonusHolder, Event, Hardpoint, Player, Team, Unit, Weapon, World};
use tactical::Mod;
use xml::Database;

use super::{play, text};
use crate::cases::{Tally, flag, list, number, numbers};

pub struct Check<'t> {
    pub case: usize,
    pub tally: &'t mut Tally,
}

impl Check<'_> {
    pub fn number(&mut self, what: &str, port: f64, reference: &Value) {
        self.tally.number(self.case, what, port, number(reference));
    }

    pub fn numbers(&mut self, what: &str, port: &[f64], reference: &Value) {
        let reference = numbers(reference);
        self.tally.number(self.case, &format!("{what} count"), port.len() as f64, reference.len() as f64);
        for (index, (port, reference)) in port.iter().zip(reference).enumerate() {
            self.tally.number(self.case, &format!("{what} {index}"), *port, reference);
        }
    }

    pub fn text(&mut self, what: &str, port: &str, reference: &Value) {
        let reference = match reference {
            Value::Null => "null".to_owned(),
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        self.tally.text(self.case, what, port, &reference);
    }

    pub fn flags(&mut self, what: &str, port: &[bool], reference: &Value) {
        let reference: Vec<bool> = list(reference).iter().map(flag).collect();
        self.tally.text(self.case, what, &format!("{port:?}"), &format!("{reference:?}"));
    }

    pub fn texts(&mut self, what: &str, port: &[String], reference: &Value) {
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

pub fn type_name(database: &Database, place: usize) -> String {
    database.types.at(place).map_or_else(|| "none".to_owned(), |kind| kind.name().to_owned())
}

pub fn optional(value: Option<impl ToString>) -> String {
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

pub fn unit(check: &mut Check<'_>, database: &Database, port: &Unit, reference: &Value) {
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
            let numbers = [income.value, income.interval, income.timer, income.rate.unwrap_or(f64::NAN)];
            check.numbers("income", &numbers, &reference["income"]["numbers"]);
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
    match port.capture {
        Some(capture) => {
            check.text("capture by", &optional(capture.by), &reference["capture"]["by"]);
            let numbers = [capture.radius, capture.time, capture.progress];
            check.numbers("capture", &numbers, &reference["capture"]["numbers"]);
        }
        None => check.text("capture", "null", &reference["capture"]),
    }
    check.text("pad owner", &optional(port.pad_owner), &reference["padOwner"]);
    let turn = [port.shield_tick, port.fly_timer.unwrap_or(f64::NAN)];
    check.numbers("unit turn", &turn, &reference["turn"]);
    play::abilities(check, "abilities", &port.abilities, &reference["abilities"]);
    play::abilities(check, "passives", &port.passives, &reference["passives"]);
    play::in_play(check, port, reference);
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
    let sums = Mod::ALL.iter().map(|&kind| port.combat_mods.sum(kind, None));
    let mods: Vec<f64> = std::iter::once(port.combat_mods.len() as f64).chain(sums).collect();
    check.numbers("unit mods", &mods, &reference["mods"]);
    check.flags("unit scripted", &[port.invulnerable, port.limbo, port.cannot_die], &reference["scripted"]);
    let hurt = [
        port.shield_down_timer,
        port.last_normal_hit.unwrap_or(f64::NAN),
        port.loss_rate,
        port.loss_at,
        port.hurt_by_next.unwrap_or(f64::NAN),
        port.last_hit_time,
        port.station_level.unwrap_or(f64::NAN),
    ];
    check.numbers("unit hurt", &hurt, &reference["hurt"]);
    let hurt_by = list(&reference["hurtBy"]);
    check.number("hurt by", port.hurt_by.len() as f64, &Value::from(hurt_by.len()));
    for (port, reference) in port.hurt_by.iter().zip(hurt_by) {
        let row = [f64::from(port.from), port.value, port.at, port.tracked];
        check.numbers("hurt by", &row, reference);
    }
}

/// What an event names, as the reference writes them.
const EVENT_KEYS: [&str; 12] =
    ["unit", "killer", "team", "winner", "level", "player", "by", "replaced", "station", "old", "weapon", "target"];

/// The numbers of what an event names, by [`EVENT_KEYS`], from those it names.
fn named(given: &[(&str, Option<f64>)]) -> [Option<f64>; 12] {
    EVENT_KEYS.map(|key| given.iter().find(|(named, _)| *named == key).and_then(|&(_, number)| number))
}

/// An event as the reference names it, with the numbers of what it names, by [`EVENT_KEYS`]; whether it says
/// something was switched on, where it does; and the type it names, where it names one.
fn event(port: &Event) -> (&'static str, [Option<f64>; 12], Option<bool>, Option<usize>) {
    let id = |id: u32| Some(f64::from(id));
    let player = |id: i32| Some(f64::from(id));
    #[expect(clippy::cast_precision_loss, reason = "a list's place, far below 2^52")]
    let place = |at: usize| Some(at as f64);
    let (name, numbers) = match *port {
        Event::Interdict { unit, on } => return ("interdict", named(&[("unit", id(unit))]), Some(on), None),
        Event::Built { player: by, kind, unit, replaced, .. } => {
            let numbers = [("unit", unit.and_then(id)), ("player", player(by)), ("replaced", replaced.and_then(id))];
            return ("built", named(&numbers), None, Some(kind));
        }
        Event::Upgrade { player: by, kind } => return ("upgrade", named(&[("player", player(by))]), None, Some(kind)),
        Event::ReinforcementReady { player: by, kind } => {
            return ("reinforcementReady", named(&[("player", player(by))]), None, Some(kind));
        }
        Event::StationUpgraded { player: by, station, old } => {
            ("stationUpgraded", named(&[("player", player(by)), ("station", id(station)), ("old", id(old))]))
        }
        Event::BaseAttacked { unit } => ("baseAttacked", named(&[("unit", id(unit))])),
        Event::StationLevelLost { unit, level } => {
            ("stationLevelLost", named(&[("unit", id(unit)), ("level", Some(level))]))
        }
        Event::Killed { unit, killer } => ("killed", named(&[("unit", id(unit)), ("killer", killer.and_then(player))])),
        Event::Died { unit } => ("died", named(&[("unit", id(unit))])),
        Event::TeamDefeated { team, winner } => {
            ("teamDefeated", named(&[("team", player(team)), ("winner", player(winner))]))
        }
        Event::Overrun { team } => ("overrun", named(&[("team", player(team))])),
        Event::GameOver { winner } => ("gameover", named(&[("winner", player(winner))])),
        Event::Healed { unit, by } => ("healed", named(&[("unit", id(unit)), ("by", id(by))])),
        Event::Captured { pad, player: taker } => ("captured", named(&[("unit", id(pad)), ("player", player(taker))])),
        Event::Neutralised { pad, player: holder } => {
            ("neutralised", named(&[("unit", id(pad)), ("player", player(holder))]))
        }
        Event::SpecialWeaponFired { weapon, target } => {
            ("specialWeaponFired", named(&[("weapon", place(weapon)), ("target", id(target))]))
        }
        Event::SpecialWeaponOnline { weapon } => ("specialWeaponOnline", named(&[("weapon", place(weapon))])),
        // What a tactical superweapon tells its battle, compared with what the reference's hooks heard.
        Event::SuperweaponCamera { .. }
        | Event::SuperweaponMusic { .. }
        | Event::SuperweaponVoice { .. }
        | Event::SuperweaponReplacement { .. }
        | Event::SuperweaponTargetGone { .. }
        | Event::SuperweaponReset
        | Event::PlanetDestroyed { .. } => ("superweapon", named(&[])),
        Event::Beacon { player: by, kind, .. } => {
            return ("beacon", named(&[("player", player(by))]), None, Some(kind));
        }
    };
    (name, numbers, None, None)
}

/// The world's events, the map's objects waiting to come back and gone, the winner, the time and the base alerts.
pub fn world(check: &mut Check<'_>, database: &Database, world: &World, reference: &Value) {
    let events = list(&reference["events"]);
    let told: Vec<&Event> = world.events.iter().filter(|event| !super::tsw::told(event)).collect();
    check.number("events", told.len() as f64, &Value::from(events.len()));
    for (port, reference) in told.into_iter().zip(events) {
        let (name, numbers, on, kind) = event(port);
        check.text("event", name, &reference["name"]);
        check.text("event on", &optional(on), &reference["on"]);
        let kind = kind.map_or_else(|| "null".to_owned(), |kind| type_name(database, kind));
        check.text("event type", &kind, &reference["type"]);
        for (number, key) in numbers.iter().zip(EVENT_KEYS) {
            match (number, &reference[key]) {
                (None, Value::Null) => {}
                (Some(number), given) if !given.is_null() => check.number(&format!("event {key}"), *number, given),
                (number, given) => check.text(&format!("event {key}"), &optional(*number), given),
            }
        }
    }
    let respawns = list(&reference["respawns"]);
    check.number("respawns", world.respawns.len() as f64, &Value::from(respawns.len()));
    for (port, reference) in world.respawns.iter().zip(respawns) {
        check.text("respawn type", &type_name(database, port.kind), &reference["type"]);
        check.number("respawn owner", f64::from(port.owner), &reference["owner"]);
        check.number("respawn old", f64::from(port.old), &reference["old"]);
        check.number("respawn map index", port.map_index as f64, &reference["mapIndex"]);
        check.numbers("respawn", &[port.at, port.x, port.y, port.z, port.heading], &reference["numbers"]);
    }
    let gone: Vec<f64> = world.map_gone.iter().map(|&index| index as f64).collect();
    check.numbers("map gone", &gone, &reference["mapGone"]);
    check.text("winner", &optional(world.winner), &reference["winner"]);
    check.number("time", world.time, &reference["time"]);
    let alerts: Vec<f64> = world.base_alerts.iter().flat_map(|&(team, time)| [f64::from(team), time]).collect();
    let reference_alerts: Vec<Value> =
        list(&reference["baseAlerts"]).iter().flat_map(|row| list(row).iter().cloned()).collect();
    check.numbers("base alerts", &alerts, &Value::from(reference_alerts));
    play::world(check, world, reference);
    let holders = list(&reference["holders"]);
    check.number("holders", world.bonus_holders.len() as f64, &Value::from(holders.len()));
    for (port, reference) in world.bonus_holders.iter().zip(holders) {
        holder(check, database, world, port, reference);
    }
}

/// A holder of bonuses, with the live units it gave to in the order of their numbers.
fn holder(check: &mut Check<'_>, database: &Database, world: &World, port: &BonusHolder, reference: &Value) {
    check.text("holder type", &type_name(database, port.kind), &reference["type"]);
    check.number("holder owner", f64::from(port.owner), &reference["owner"]);
    check.text("holder host", &optional(port.host), &reference["host"]);
    check.text("holder alias", &port.alias.to_string(), &reference["alias"]);
    check.text("holder carried", &port.carried.to_string(), &reference["carried"]);
    let ids = |ids: &mut dyn Iterator<Item = &u32>| -> Vec<f64> { ids.map(|&id| f64::from(id)).collect() };
    match &port.hosts {
        Some(hosts) => check.numbers("holder hosts", &ids(&mut hosts.iter()), &reference["hosts"]),
        None => check.text("holder hosts", "null", &reference["hosts"]),
    }
    match &port.given {
        Some(given) => {
            let mut live = ids(&mut given.iter().filter(|&&id| world.unit(id).is_some_and(|unit| !unit.dead)));
            live.sort_by(f64::total_cmp);
            check.numbers("holder given", &live, &reference["given"]);
        }
        None => check.text("holder given", "null", &reference["given"]),
    }
}

/// A player compared; the neutral side's population room is left, which the reference never counts.
pub fn player(
    check: &mut Check<'_>,
    database: &Database,
    world: &World,
    port: &Player,
    reference: &Value,
    counted: bool,
) {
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
    check.numbers("player manual", &[port.manual_start, port.manual_span], &reference["manual"]);
    check.text("player left", &port.left.to_string(), &reference["left"]);
}

pub fn team(check: &mut Check<'_>, port: &Team, reference: &Value) {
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
    let income = list(&reference["incomeMods"]);
    check.number("team income mods", port.income_mods.len() as f64, &Value::from(income.len()));
    for (port, reference) in port.income_mods.iter().zip(income) {
        check.text("team income mod stack", &port.stack, &reference["stack"]);
        check.text("team income mod source", &port.source, &reference["source"]);
        check.numbers("team income mod", &[port.multiplier, port.add], &reference["numbers"]);
    }
    check.text("team defeated", &port.defeated.to_string(), &reference["defeated"]);
    check.number("team bit", f64::from(port.bit), &reference["bit"]);
    check.text("team map side", &port.map_side.to_string(), &reference["mapSide"]);
}
