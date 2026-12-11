//! What the space world's comparison takes and compares of players' commands (`world-commands.mjs`): the steps that
//! send one, by a player the world has, its things by number; and after the steps, what each answered, with what its
//! player fires at will and whether that may be fired at the command's target, and the beacons standing.

use serde_json::Value;
use space::{Answer, Command, PlayerSpecial, Why, World};
use xml::Database;

use super::build::worded;
use super::check::{Check, optional, type_name};
use super::{given, integer, text};
use crate::cases::{flag, list, number, whole};

/// What a command answered, as the reference words it, and what its player fires at will then, where anything.
pub struct Answered {
    kind: String,
    answer: String,
    special: Option<Special>,
}

/// What a player fires at will: the weapon by its place among the world's, or the station by number and its hardpoint
/// by place, with its charge; and whether it may be fired at the command's target, where that names anything.
struct Special {
    weapon: Option<usize>,
    station: Option<u32>,
    hardpoint: Option<usize>,
    charge: f64,
    targets: Option<bool>,
}

/// The live units of other players' teams, nearest first to the first live station of the player's team, else to their first
/// live unit, else to the middle; the nearer of two as far placed first.
fn closest(world: &World, player: i32) -> Vec<u32> {
    let team = |id: i32| world.player(id).map(|it| it.team);
    let live = || world.units.iter().filter(|unit| !unit.dead);
    let station = live().find(|unit| unit.is_station && team(unit.player) == team(player));
    let from =
        station.or_else(|| live().find(|unit| unit.player == player)).map_or([0.0, 0.0], |unit| [unit.x, unit.y]);
    let far = |unit: &space::Unit| (unit.x - from[0]) * (unit.x - from[0]) + (unit.y - from[1]) * (unit.y - from[1]);
    let enemy = |unit: &&space::Unit| unit.player >= 0 && team(unit.player) != team(player);
    let enemies: Vec<&space::Unit> = live().filter(enemy).collect();
    #[expect(clippy::cast_precision_loss, reason = "a list's place, far below 2^52")]
    let mut rows: Vec<(f64, f64, u32)> =
        enemies.iter().enumerate().map(|(at, unit)| (far(unit), at as f64, unit.id)).collect();
    js::sort_by(&mut rows, |a, b| {
        let by = a.0 - b.0;
        if by != 0.0 && !by.is_nan() { by } else { a.1 - b.1 }
    });
    rows.into_iter().map(|(_, _, id)| id).collect()
}

/// The number a step names something by: a unit's or squadron's by its place among the world's, or among the live
/// units or squadrons of the player sending it, the live units that offer it something to build, the live stations
/// of its team, or the live units of other players' teams in the world's order or nearest first, counted round (0 where there
/// is none), else the number given.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the numbers given are small and whole")]
fn named(database: &Database, world: &World, player: i32, value: &Value) -> u32 {
    let among = |ids: Vec<u32>, at: &Value| if ids.is_empty() { 0 } else { ids[whole(at) % ids.len()] };
    let team = |id: i32| world.player(id).map(|it| it.team);
    let live = world.units.iter().filter(|unit| !unit.dead);
    if let Some(unit) = given(&value["unit"]) {
        world.units.get(whole(unit)).map_or(0, |unit| unit.id)
    } else if let Some(squad) = given(&value["squad"]) {
        world.squads.get(whole(squad)).map_or(0, |squad| squad.id)
    } else if let Some(at) = given(&value["own"]) {
        among(live.filter(|unit| unit.player == player).map(|unit| unit.id).collect(), at)
    } else if let Some(at) = given(&value["ownSquad"]) {
        let squads = world.squads.iter().filter(|squad| !squad.dead && squad.player == player);
        among(squads.map(|squad| squad.id).collect(), at)
    } else if let Some(at) = given(&value["ownBuilder"]) {
        let offers = |place: usize| !world.build_options(database, place, player).is_empty();
        let builders = (0..world.units.len()).filter(|&place| !world.units[place].dead && offers(place));
        among(builders.map(|place| world.units[place].id).collect(), at)
    } else if let Some(at) = given(&value["enemy"]) {
        let enemies = live.filter(|unit| unit.player >= 0 && team(unit.player) != team(player));
        among(enemies.map(|unit| unit.id).collect(), at)
    } else if let Some(at) = given(&value["closest"]) {
        among(closest(world, player), at)
    } else if let Some(at) = given(&value["station"]) {
        let stations = live.filter(|unit| unit.is_station && team(unit.player) == team(player));
        among(stations.map(|unit| unit.id).collect(), at)
    } else {
        number(&value["id"]) as u32
    }
}

/// A name a step gives as it is, or one picked, counted round: of the kinds of the abilities of the player's live
/// units (`NOPE` where none), of the types the builder offers the player, its queues and what they hold, or of the
/// types the player waits on (`Missing` or `none` where none).
fn name_of(database: &Database, world: &World, player: i32, builder: u32, given: &Value) -> String {
    if let Value::String(name) = given {
        return name.clone();
    }
    let pick = |names: Vec<String>, at: &Value, none: &str| {
        if names.is_empty() { none.to_owned() } else { names[whole(at) % names.len()].clone() }
    };
    let name = |kind: usize| type_name(database, kind);
    let mut place = world.place_of(builder);
    while let Some(next) = place.and_then(|at| world.units[at].building.replaced_by).and_then(|id| world.place_of(id)) {
        place = Some(next);
    }
    let queues: Vec<(&String, &Vec<space::Queued>)> =
        place.map(|at| world.units[at].building.queues.iter().collect()).unwrap_or_default();
    if let Some(at) = super::given(&given["held"]) {
        let live = world.units.iter().filter(|unit| !unit.dead && unit.player == player);
        let kinds = live.flat_map(|unit| {
            let definitions = space::definitions(database, unit);
            definitions.into_iter().take(unit.abilities.len()).map(|it| it.kind).collect::<Vec<String>>()
        });
        pick(kinds.collect(), at, "NOPE")
    } else if let Some(at) = super::given(&given["offered"]) {
        let own = world.place_of(builder);
        let offered = own.map(|at| world.build_options(database, at, player)).unwrap_or_default();
        pick(offered.into_iter().map(name).collect(), at, "Missing")
    } else if let Some(at) = super::given(&given["queue"]) {
        pick(queues.iter().map(|(queue, _)| (*queue).clone()).collect(), at, "none")
    } else if let Some(at) = super::given(&given["queued"]) {
        let items = queues.iter().flat_map(|(_, items)| items.iter().map(|item| name(item.kind)));
        pick(items.collect(), at, "Missing")
    } else {
        let waiting = world.player(player).map(|owner| owner.reinforcements.clone()).unwrap_or_default();
        pick(waiting.into_iter().map(name).collect(), &given["waiting"], "Missing")
    }
}

/// The command a step sends, its numbers not given as not numbers, as the reference reads them; none for a kind it
/// does not know.
fn command(database: &Database, world: &World, player: i32, sent: &Value) -> Option<Command> {
    let float = |key: &str| given(&sent[key]).map_or(f64::NAN, number);
    let truthy = |key: &str| given(&sent[key]).is_some_and(flag);
    let builder = given(&sent["b"]).map_or(0, |value| named(database, world, player, value));
    let words = |key: &str| {
        given(&sent[key]).map_or_else(String::new, |words| name_of(database, world, player, builder, words))
    };
    let thing = |key: &str| given(&sent[key]).map_or(0, |value| named(database, world, player, value));
    let units = || list(&sent["u"]).iter().map(|value| named(database, world, player, value)).collect::<Vec<u32>>();
    Some(match text(&sent["c"]) {
        "move" => Command::Move {
            units: units(),
            x: float("x"),
            y: float("y"),
            attack: truthy("attack"),
            waypoint: truthy("waypoint"),
            fast: truthy("fast"),
        },
        "face" => Command::Face { units: units(), heading: float("h") },
        "formmove" => Command::Placed {
            placed: list(&sent["p"])
                .iter()
                .map(|row| (named(database, world, player, &row[0]), number(&row[1]), number(&row[2])))
                .collect(),
            heading: float("h"),
            attack: truthy("attack"),
        },
        "attack" => Command::Attack { units: units(), target: thing("t"), hardpoint: given(&sent["hp"]).map(number) },
        "guard" => Command::Guard { units: units(), target: thing("t"), x: float("x"), y: float("y") },
        "stop" => Command::Stop { units: units() },
        "repair" => Command::Repair { target: thing("t"), hardpoint: float("hp") },
        "ability" => Command::Ability {
            units: units(),
            kind: words("kind"),
            on: truthy("on"),
            target: thing("t"),
            point: given(&sent["x"]).map(|x| [number(x), float("y")]),
        },
        "auto" => Command::Auto { units: units(), kind: words("kind"), on: truthy("on") },
        "beacon" => Command::Beacon { x: float("x"), y: float("y"), z: float("z") },
        "autofire" => Command::Autofire { on: truthy("on") },
        "build" => Command::Build { builder: thing("b"), kind: words("type"), count: float("n") },
        "cancel" => Command::Cancel { builder: thing("b"), queue: words("q"), index: float("i"), kind: words("type") },
        "reinforce" => Command::Reinforce { kind: words("type"), x: float("x"), y: float("y"), heading: float("h") },
        "special" => Command::Special { target: thing("t") },
        "retreat" => Command::Retreat,
        "left" => Command::Left,
        _ => return None,
    })
}

/// Why a command did not do what it asked, as the reference words it.
fn why(why: &Why) -> String {
    match why {
        Why::Ability(refusal) => refusal.message(),
        Why::Build(unbuildable) => worded(unbuildable),
        Why::Reinforce(barred) => barred.words().to_owned(),
        Why::Special(words) => (*words).to_owned(),
        Why::NothingToRepair => "Nothing to repair".to_owned(),
        Why::NotAValidTarget => "Not a valid target".to_owned(),
    }
}

/// A step that sends a command: whether the step was one. What it answered is kept. A repair may first wear the
/// hardpoint it names.
pub fn take(database: &Database, world: &mut World, step: &Value, answers: &mut Vec<Answered>) -> bool {
    let Some(player) = given(&step["command"]).map(integer) else { return false };
    if !world.players.iter().any(|it| it.id == player) {
        return true;
    }
    let sent = &step["cmd"];
    let target = given(&sent["t"]).map(|value| named(database, world, player, value));
    if let Some(wear) = given(&step["wear"]) {
        let at = given(&sent["hp"]).map(number).filter(|at| *at >= 0.0 && at.fract() == 0.0);
        let unit = target.and_then(|id| world.place_of(id));
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a small whole number from 0")]
        if let (Some(unit), Some(at)) = (unit, at)
            && let Some(hardpoint) = world.units[unit].hardpoints.get_mut(at as usize)
        {
            hardpoint.health -= number(wear);
        }
    }
    let answer = match command(database, world, player, sent) {
        Some(command) => match world.execute(database, player, &command) {
            Answer::Nothing => "nothing".to_owned(),
            Answer::Used => "used".to_owned(),
            Answer::Refused(refused) => why(&refused),
        },
        None => "nothing".to_owned(),
    };
    let special = world.player_special(database, player).map(|special| {
        let found = target.filter(|&id| id != 0 && (world.unit(id).is_some() || world.squad(id).is_some()));
        let targets = found.map(|id| world.special_targets(database, &special, id));
        match special {
            PlayerSpecial::Weapon { weapon, charge } => {
                Special { weapon: Some(weapon), station: None, hardpoint: None, charge, targets }
            }
            PlayerSpecial::Station { station, hardpoint, charge } => {
                Special { weapon: None, station: Some(world.units[station].id), hardpoint, charge, targets }
            }
        }
    });
    answers.push(Answered { kind: text(&sent["c"]).to_owned(), answer, special });
    true
}

/// What each command answered, and the beacons standing.
pub fn check(check: &mut Check<'_>, database: &Database, world: &World, answered: &[Answered], answer: &Value) {
    let reference = list(&answer["commands"]);
    check.number("commands", answered.len() as f64, &Value::from(reference.len()));
    for (port, reference) in answered.iter().zip(reference) {
        check.text("command", &port.kind, &reference["c"]);
        check.text("command answer", &port.answer, &reference["answer"]);
        let special = &reference["special"];
        let Some(port) = &port.special else {
            check.text("player special", "null", special);
            continue;
        };
        check.text("player special weapon", &optional(port.weapon), &special["weapon"]);
        check.text("player special station", &optional(port.station), &special["station"]);
        check.text("player special hardpoint", &optional(port.hardpoint), &special["hp"]);
        check.number("player special charge", port.charge, &special["charge"]);
        check.text("player special targets", &optional(port.targets), &special["targets"]);
    }
    let beacons: Vec<_> = world.beacons.live(world.time).collect();
    let reference = list(&answer["beacons"]);
    check.number("beacons", beacons.len() as f64, &Value::from(reference.len()));
    for (port, reference) in beacons.iter().zip(reference) {
        check.number("beacon owner", f64::from(port.owner), &reference["owner"]);
        check.text("beacon type", &type_name(database, port.kind), &reference["type"]);
        let [x, y, z] = port.at;
        check.numbers("beacon", &[x, y, z, port.until], &reference["numbers"]);
    }
}
