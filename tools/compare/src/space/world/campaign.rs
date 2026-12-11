//! What the space world's comparison takes and compares of a campaign's battle (`reference/space/world-campaign.mjs`):
//! the battle the galaxy hands the world, set out as its page sets it out once the world is set up; and after the
//! steps (the battle's own among them: retreats asked, the battle stepped, a cinematic's jumps), the book with what was
//! built since, the flagships and their riders, the retreat's way and place, whether hyperspace is held, each team's
//! being beaten, what the battle told, who won, each unit's part in a retreat, the jumps, and the battle's result for
//! the case's winner.

use serde_json::{Value, json};
use space::{
    CampaignBattle, CampaignBook, CampaignPlay, CampaignSide, CampaignTold, Linked, MapPlace, Orbital, Roster, World,
};
use xml::Database;

use super::check::{Check, optional, type_name};
use super::{given, integer, text};
use crate::cases::{flag, list, number};
use crate::galaxy::{encoded, same};

/// A battle set out: as the galaxy handed it, its book, the winner named, how many events came before the steps, the
/// battle as it is played, the player on the page, and what it told the page.
pub struct Opened {
    battle: CampaignBattle,
    book: CampaignBook,
    winner: i32,
    from: usize,
    play: CampaignPlay,
    human: Option<i32>,
    told: Vec<Value>,
}

/// What the battle told, as the reference's page keeps it: sounds the player on the page hears, or heard at a place.
fn told(told: CampaignTold, human: Option<i32>) -> Option<Value> {
    let numbers = |values: &[f64]| values.iter().map(|&value| encoded(value)).collect::<Vec<_>>();
    Some(match told {
        CampaignTold::Sound { sound, player: Some(player), .. } => {
            return (Some(player) == human).then(|| json!(["heard", sound]));
        }
        CampaignTold::Sound { sound, player: None, at } => {
            let [x, y] = at.unwrap_or([f64::NAN; 2]);
            json!(["sound", sound, encoded(x), encoded(y)])
        }
        CampaignTold::CameraStart { station, flyers, direction, marker } => {
            let place = |at: Option<[f64; 3]>| at.map(|at| numbers(&at));
            json!(["camera", station, flyers, place(direction), place(marker)])
        }
        CampaignTold::CameraFrame(frame) => json!(["frame", frame]),
        CampaignTold::CameraEnd => json!(["end"]),
        CampaignTold::Line(line) => {
            json!(["line", line.map(|line| json!([line.text, line.color, encoded(line.left)]))])
        }
        CampaignTold::Generic(name) => json!(["generic", name]),
    })
}

impl Opened {
    /// Keeps what the battle has told.
    fn keep(&mut self) {
        let human = self.human;
        self.told.extend(self.play.take_told().into_iter().filter_map(|said| told(said, human)));
    }
}

/// A player of the world's, by the number a step names.
fn player(world: &World, value: &Value) -> Option<i32> {
    given(value).map(integer).filter(|&id| world.players.iter().any(|player| player.id == id))
}

/// A step of the battle's own: a player asks to retreat (what it answers kept), the battle steps alone or after the
/// world's turn, or a story's cinematic sends a player's ships out.
pub fn take(database: &Database, world: &mut World, step: &Value, opened: &mut Option<Opened>) -> bool {
    if given(&step["retreat"]).is_some() {
        if let Some(opened) = opened
            && let Some(player) = player(world, &step["retreat"])
        {
            let answer = opened.play.request_retreat(world, database, player);
            opened.keep();
            opened.told.push(json!(["asked", answer]));
        }
    } else if let Some(dt) = given(&step["campaignStep"]).or_else(|| given(&step["campaignTurn"])) {
        let turn = given(&step["campaignTurn"]).is_some();
        for _ in 0..crate::cases::whole(&step["times"]) {
            if turn {
                world.update(database, number(dt));
            }
            if let Some(opened) = opened {
                opened.play.step(world, database, number(dt));
                opened.keep();
            }
        }
    } else if given(&step["cinematic"]).is_some() {
        if let Some(opened) = opened {
            let seconds = given(&step["seconds"]).map_or(f64::NAN, number);
            let id = integer(&step["cinematic"]);
            opened.play.start_cinematic_retreat(world, database, id, seconds);
        }
    } else {
        return false;
    }
    true
}

/// A player's command to retreat asks the battle, as the world's commands hand it on (`world.retreat?.request`).
pub fn commanded(database: &Database, world: &mut World, step: &Value, opened: &mut Option<Opened>) {
    if text(&step["cmd"]["c"]) != "retreat" {
        return;
    }
    if let Some(opened) = opened
        && let Some(player) = player(world, &step["command"])
    {
        opened.play.request_retreat(world, database, player);
        opened.keep();
    }
}

/// A ship the galaxy sends, where the database has its type (the page drops the rest), with the company it names
/// where the database has that.
fn roster(database: &Database, value: &Value) -> Option<Roster> {
    let kind = database.object_type(text(&value["type"]))?.place();
    let company = given(&value["company"]).and_then(|name| database.object_type(text(name))).map(|kind| kind.place());
    Some(Roster {
        gid: text(&value["gid"]).to_owned(),
        kind,
        company,
        unit_name: given(&value["unitName"]).map(|name| text(name).to_owned()),
        pathfinder: flag(&value["pathfinder"]),
    })
}

/// An orbital structure, by its type's name alone or with the galaxy's name for it and its own.
fn orbital(value: &Value) -> Orbital {
    match value {
        Value::String(kind) => Orbital { kind: kind.clone(), gid: None, unit_name: None },
        _ => Orbital {
            kind: text(&value["type"]).to_owned(),
            gid: given(&value["gid"]).map(|gid| text(gid).to_owned()),
            unit_name: given(&value["unitName"]).map(|name| text(name).to_owned()),
        },
    }
}

fn side(database: &Database, value: &Value) -> CampaignSide {
    CampaignSide {
        team: integer(&value["team"]),
        units: list(&value["units"]).iter().filter_map(|unit| roster(database, unit)).collect(),
        station: given(&value["station"]).map(|name| text(name).to_owned()),
        orbital: given(&value["orbital"]).map(list).unwrap_or_default().iter().map(orbital).collect(),
    }
}

/// A number the map may leave out: not a number where it does.
fn place_number(values: &Value, at: usize) -> f64 {
    given(&values[at]).map_or(f64::NAN, number)
}

/// Sets the case's battle out where it has one.
pub fn open(database: &Database, world: &mut World, setup: &Value) -> Option<Opened> {
    let value = given(&setup["campaignBattle"])?;
    let upgrades = given(&value["upgrades"]).and_then(Value::as_object).map(|factions| {
        let names = |carried: &Value| {
            let space = given(&carried["space"]).map(list).unwrap_or_default();
            space.iter().map(|name| text(name).to_owned()).collect()
        };
        factions.iter().map(|(faction, carried)| (faction.clone(), names(carried))).collect()
    });
    let battle = CampaignBattle {
        planet: given(&value["planet"]).map(crate::cases::whole),
        attacker: side(database, &value["attacker"]),
        defender: side(database, &value["defender"]),
        linked: given(&value["linked"]).map(|linked| Linked {
            hero: text(&linked["hero"]).to_owned(),
            pathfinder: flag(&linked["pathfinder"]),
            cinematic: number(&linked["cinematic"]),
        }),
        upgrades: upgrades.unwrap_or_default(),
        planet_owner: given(&value["planetOwner"]).map(|owner| text(owner).to_owned()),
        planet_weapons: list(&value["planetWeapons"]).iter().map(|name| text(name).to_owned()).collect(),
    };
    let map: Vec<MapPlace> = list(&value["map"])
        .iter()
        .map(|place| MapPlace {
            kind: text(&place["type"]).to_owned(),
            position: [0, 1, 2].map(|at| place_number(&place["pos"], at)),
            rotation: [0, 1, 2].map(|at| place_number(&place["rot"], at)),
        })
        .collect();
    let book = world.open_campaign_battle(database, &battle, &map);
    let principals = given(&value["sides"]).map(|sides| list(sides).iter().map(|side| text(side).to_owned()).collect());
    let play = CampaignPlay::new(world, &battle, principals, flag(&value["skirmishRules"]));
    let human = given(&value["human"]).map(integer);
    Some(Opened {
        battle,
        book,
        winner: integer(&value["winner"]),
        from: world.events.len(),
        play,
        human,
        told: vec![],
    })
}

/// Numbers the reference may leave none: "null" where either has none, else each compared.
fn numbers(check: &mut Check<'_>, what: &str, port: Option<&[f64]>, reference: &Value) {
    match port.filter(|_| !reference.is_null()) {
        Some(port) => check.numbers(what, port, reference),
        None => check.text(what, if port.is_some() { "some" } else { "null" }, reference),
    }
}

/// Compares the battle after the steps, with what was built since it was set out noted in its book.
pub fn check(check: &mut Check<'_>, database: &Database, world: &World, opened: Option<Opened>, answer: &Value) {
    let Some(Opened { battle, mut book, winner, from, play, told, .. }) = opened else {
        check.text("campaign", "null", answer);
        return;
    };
    if answer.is_null() {
        check.text("campaign", "a battle", answer);
        return;
    }
    for event in &world.events[from..] {
        book.note_built(world, event);
    }
    let name = |kind: usize| type_name(database, kind);
    let entity: Vec<Value> = book.entity.iter().map(|(gid, id)| json!([gid, id])).collect();
    check.text("campaign entity", &Value::from(entity).to_string(), &answer["entity"]);
    let waiting = book
        .waiting
        .iter()
        .map(|waiting| json!([waiting.gid, name(waiting.kind), waiting.company.map(name), waiting.team]));
    check.text("campaign waiting", &Value::from(waiting.collect::<Vec<_>>()).to_string(), &answer["waiting"]);
    check.texts("campaign absent", &book.absent, &answer["absent"]);
    check.text("campaign station", &json!(book.station).to_string(), &answer["station"]);
    let orbital: Vec<Value> = book.orbital.iter().map(|(gid, made)| json!([gid, made])).collect();
    check.text("campaign orbital", &Value::from(orbital).to_string(), &answer["orbital"]);
    let called = book
        .called
        .iter()
        .map(|(team, made)| json!([team, made.iter().map(|&(id, kind)| json!([id, name(kind)])).collect::<Vec<_>>()]));
    check.text("campaign called", &Value::from(called.collect::<Vec<_>>()).to_string(), &answer["called"]);
    let standing = world.units.iter().map(|unit| unit.id).chain(world.squads.iter().map(|squad| squad.id));
    let flagships: Vec<u32> = standing.filter(|id| world.flagships.contains(id)).collect();
    check.text("campaign flagships", &json!(flagships).to_string(), &answer["flagships"]);
    let riders = world
        .flagship_riders
        .iter()
        .map(|(id, kinds)| json!([id, kinds.iter().map(|&kind| name(kind)).collect::<Vec<_>>()]));
    check.text("campaign riders", &Value::from(riders.collect::<Vec<_>>()).to_string(), &answer["riders"]);
    numbers(check, "campaign retreat", world.retreat_direction.as_ref().map(|way| &way[..]), &answer["retreat"]);
    numbers(check, "campaign marker", world.retreat_marker.as_ref().map(|at| &at[..]), &answer["marker"]);
    check.text("campaign hold", &world.hold_hyperspace.to_string(), &answer["hold"]);
    let beaten: Vec<bool> = world.teams.iter().map(|team| world.side_beaten(database, team.id)).collect();
    check.flags("campaign beaten", &beaten, &answer["beaten"]);
    retreat(check, world, &play, &told, answer);
    let result = world.battle_result(database, &book, &battle, winner);
    let reference = &answer["result"];
    check.text("result planet", &json!(result.planet).to_string(), &reference["planet"]);
    check.texts("result alive", &result.alive, &reference["alive"]);
    check.text("result station", &result.station.to_string(), &reference["station"]);
    match result.station_level.filter(|_| !reference["stationLevel"].is_null()) {
        Some(level) => check.number("result station level", level, &reference["stationLevel"]),
        None => check.text("result station level", &optional(result.station_level), &reference["stationLevel"]),
    }
    check.text("result station fought", &optional(result.station_fought.as_ref()), &reference["stationFought"]);
    check.texts("result orbital fought", &result.orbital_fought, &reference["orbitalFought"]);
    let won = if result.attacker_won { "attacker" } else { "defender" };
    check.text("result winner", won, &reference["winner"]);
    let linked = &reference["linkedStation"];
    match &result.linked_station {
        None => check.text("result linked station", "none", linked),
        Some(None) => check.text("result linked station", "null", linked),
        Some(Some((kind, level))) => {
            check.text("result linked station", kind, &linked[0]);
            check.number("result linked station level", *level, &linked[1]);
        }
    }
}

/// The battle as played: what it told, who won, each unit's and squadron's part in a retreat, the retreat under way
/// and whether a side has gone, and the cinematic's jumps.
fn retreat(check: &mut Check<'_>, world: &World, play: &CampaignPlay, told: &[Value], answer: &Value) {
    same(check.tally, check.case, "campaign told", &Value::from(told.to_vec()), &answer["told"]);
    let won = play.victory.winner().map(|win| json!([win.team, win.kind]));
    same(check.tally, check.case, "campaign won", &json!(won), &answer["won"]);
    let units = world.units.iter().map(|unit| {
        let flags = [unit.retreat_flight, world.retreated.contains_key(&unit.id), unit.hold_fire];
        json!([unit.id, flags[0], flags[1], flags[2], unit.targetable_unit, unit.retreat_target, unit.dead])
    });
    let squads = world
        .squads
        .iter()
        .map(|squad| json!([squad.id, false, world.retreated.contains_key(&squad.id), false, null, null, squad.dead]));
    let retreating: Vec<Value> = units.chain(squads).collect();
    same(check.tally, check.case, "campaign retreating", &Value::from(retreating), &answer["retreating"]);
    let state = world.retreat_state.as_ref().map(|state| {
        let phase = if state.phase == tactical::Phase::Flight { "flight" } else { "countdown" };
        json!([state.player, phase, state.list])
    });
    same(check.tally, check.case, "campaign retreat state", &json!(state), &answer["state"]);
    check.text("campaign retreat done", &play.retreat.done().to_string(), &answer["done"]);
    let jumps = play.jumps.iter().map(|jump| json!([jump.entity, encoded(jump.at), encoded(jump.left), jump.started]));
    same(check.tally, check.case, "campaign jumps", &Value::from(jumps.collect::<Vec<_>>()), &answer["jumps"]);
}
