//! Players' orders as the room runs them (`reference/galaxy/orders.mjs`): each order run for its seat, with its answer,
//! what it told and the game after.

use galaxy::{
    Answer, BattlePath, Choice, Engagement, FleetRef, Game, MarketItem, MarketRow, Order, PanelPick, PanelRows,
    ProductionItem, QueueKind, RecordRef, Seat, Setup, Side, SideKind, SliceRow, UnitPlace, stamp_ids,
};
use serde_json::{Value, json};
use xml::{CampaignData, Database};

use super::fight::{dump, galaxy, given};
use super::turn::Recorder;
use super::{database, encoded, owned, same, text};
use crate::cases::{Tally, list, number, whole};

fn request(engagement: Option<&Engagement>) -> Value {
    engagement.map_or(Value::Null, |engaged| {
        json!([engaged.planet, engaged.attacker, engaged.defender, if engaged.land { "land" } else { "space" }])
    })
}

fn type_name(database: &Database, kind: usize) -> Value {
    database.types.at(kind).map_or(Value::Null, |kind| json!(kind.name()))
}

fn state(database: &Database, game: &Game) -> Value {
    let galaxy = &game.galaxy;
    let fleets: Vec<Value> = galaxy
        .fleets
        .iter()
        .map(|fleet| {
            let units: Vec<Value> = fleet
                .units
                .iter()
                .map(|unit| json!([unit.id, unit.pathfinder, unit.pending_ability, unit.marker_id]))
                .collect();
            json!([fleet.id, fleet.slot, fleet.raid, fleet.land_on, fleet.destination_slot, units])
        })
        .collect();
    let item = |item: &ProductionItem| json!([type_name(database, item.kind), item.owner, encoded(item.cost)]);
    let planets: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|planet| {
            let markers: Vec<Value> = planet.garrison.iter().map(|unit| json!(unit.marker_id)).collect();
            let space: Vec<Value> = planet.production.space.iter().map(item).collect();
            let ground: Vec<Value> = planet.production.ground.iter().map(item).collect();
            json!([markers, space, ground])
        })
        .collect();
    let players: Vec<Value> = galaxy
        .players
        .iter()
        .map(|player| json!([player.unlocked_types, player.black_market, encoded(player.tech), player.ai]))
        .collect();
    let worlds: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|planet| {
            let killed: Vec<Value> =
                planet.killed_heroes.iter().map(|hero| json!([hero.kind, hero.owner, encoded(hero.due)])).collect();
            json!([
                planet.current_corruption,
                planet.corruption_pending,
                encoded(planet.sabotage_count),
                planet.destroyed,
                killed
            ])
        })
        .collect();
    let holds: Vec<Value> = game.dialogs.iter().map(|(id, seats)| json!([id, seats])).collect();
    let left: Vec<bool> = game.setup.seats.iter().map(|seat| seat.left).collect();
    json!({
        "galaxy": dump(database, galaxy, &game.battles),
        "waiting": request(game.waiting.as_ref()),
        "battle": request(game.battle.as_ref()),
        "fleets": fleets,
        "planets": planets,
        "caps": [encoded(galaxy.land_pop_cap), encoded(galaxy.space_pop_cap)],
        "players": players,
        "worlds": worlds,
        "offers": offers(game),
        "holds": holds,
        "humans": galaxy.humans,
        "left": left,
    })
}

/// The offers made, by the heroes' ids, in the order made.
fn offers(game: &Game) -> Value {
    game.panels.iter().map(|(id, offer)| json!([id, offer.kind, offer.planet, offer.owner])).collect()
}

fn int(value: &Value) -> Option<i64> {
    value.as_f64().map(|number| number as i64)
}

fn fleet_ref(value: &Value) -> Option<FleetRef> {
    match value {
        Value::Array(pair) => Some(FleetRef::Id(int(&pair[1])?)),
        other => int(other).map(FleetRef::Index),
    }
}

fn record_ref(value: &Value) -> Option<RecordRef> {
    let parts = value.as_array()?;
    let (a, b) = (int(&parts[1])?, parts.get(2).and_then(int).unwrap_or(0));
    Some(match text(&parts[0]) {
        "n" => RecordRef::Id(a),
        "f" => RecordRef::Fleet(a, b),
        "g" => RecordRef::Garrison(a, b),
        "s" => RecordRef::GroundStructure(a, b),
        _ => RecordRef::OrbitalStructure(a, b),
    })
}

fn records(value: &Value) -> Option<Vec<RecordRef>> {
    value.as_array().map(|items| items.iter().filter_map(record_ref).collect())
}

fn path(value: &Value) -> Option<Vec<i64>> {
    value.as_array().map(|items| items.iter().filter_map(int).collect())
}

/// A number given, null read as not a number.
fn cap(value: &Value) -> Option<f64> {
    match value {
        Value::Null => Some(f64::NAN),
        other => other.as_f64(),
    }
}

fn side(value: &Value) -> Option<Side> {
    value.as_object()?;
    Some(Side {
        kind: if text(&value["kind"]) == "fleet" { SideKind::Fleet } else { SideKind::Ground },
        planet: int(&value["planet"])?,
        fleet: fleet_ref(&value["fleet"]),
        records: records(&value["recs"]),
        slot: int(&value["slot"]),
        pathfinder: given(&value["pf"]),
    })
}

/// The order a command reads as, as the protocol would give it.
fn order(cmd: &Value) -> Order {
    let flag = |name: &str| given(&cmd[name]);
    let at = |name: &str| int(&cmd[name]);
    match text(&cmd["c"]) {
        "move" => Order::Move {
            fleet: fleet_ref(&cmd["f"]),
            to: at("to"),
            slot: at("slot"),
            raid: flag("raid"),
            ability: record_ref(&cmd["ability"]),
            path: path(&cmd["path"]),
        },
        "transfer" => Order::Transfer {
            fleet: fleet_ref(&cmd["f"]),
            slot: at("slot"),
            records: records(&cmd["recs"]),
            target: fleet_ref(&cmd["tf"]),
        },
        "embark" => Order::Embark {
            planet: at("p"),
            records: records(&cmd["recs"]),
            target: fleet_ref(&cmd["tf"]),
            slot: at("slot"),
            fresh: flag("fresh"),
            to: at("to"),
            path: path(&cmd["path"]),
            land_on: flag("landOn"),
        },
        "land" => Order::Land {
            fleet: fleet_ref(&cmd["f"]),
            planet: at("p"),
            records: records(&cmd["recs"]),
            raid: flag("raid"),
        },
        "drop" => Order::Drop { source: side(&cmd["s"]), target: side(&cmd["t"]) },
        "build" => Order::Build { planet: at("p"), kind: text(&cmd["type"]).to_owned() },
        "cancel" => Order::Cancel {
            planet: at("p"),
            queue: match cmd["q"].as_str() {
                Some("space") => Some(QueueKind::Space),
                Some("ground") => Some(QueueKind::Ground),
                _ => None,
            },
            at: at("i"),
            kind: text(&cmd["type"]).to_owned(),
        },
        "slot" => Order::Slot { record: record_ref(&cmd["rec"]), planet: at("p") },
        "marker" => Order::Marker { record: record_ref(&cmd["rec"]), planet: at("p"), id: at("id").unwrap_or(0) },
        "layoutEmbark" => Order::LayoutEmbark { planet: at("p"), record: record_ref(&cmd["rec"]) },
        "layoutLand" => Order::LayoutLand {
            planet: at("p"),
            fleet: fleet_ref(&cmd["f"]),
            unit: record_ref(&cmd["unit"]),
            id: at("id").unwrap_or(0),
            marker: text(&cmd["marker"]).to_owned(),
        },
        "sell" => Order::Sell { record: record_ref(&cmd["rec"]) },
        "battle" => Order::Battle {
            id: at("id").unwrap_or(0),
            choice: match cmd["choice"].as_str() {
                Some("fight") => Some(Choice::Fight),
                Some("resolve") => Some(Choice::Resolve),
                _ => None,
            },
        },
        "left" => Order::Left,
        "panel" => Order::Panel { record: record_ref(&cmd["rec"]), planet: at("p"), pick: pick(cmd) },
        "select" => Order::Select { planet: at("p") },
        "zoom" => Order::Zoom { planet: at("p"), out: flag("out") },
        "ui" => Order::Ui { name: words(&cmd["name"]), native: flag("native") },
        "dialog" => Order::Dialog { id: cmd["id"].as_i64() },
        "choice" => Order::Choice {
            id: at("id").unwrap_or(0),
            index: at("index").unwrap_or(0),
            gui: cmd["gui"].as_str().map(str::to_owned),
        },
        _ => Order::PopCaps { land: cap_given(cmd, "land"), space: cap_given(cmd, "space") },
    }
}

/// A text given, none as empty.
fn words(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// A panel's pick, by its kind.
fn pick(cmd: &Value) -> PanelPick {
    match text(&cmd["kind"]) {
        "corruption" => PanelPick::Corruption { slot: int(&cmd["slot"]) },
        "slice" => PanelPick::Slice { kind: words(&cmd["type"]) },
        "hack" => PanelPick::Hack,
        "sabotage" => PanelPick::Sabotage { structure: record_ref(&cmd["s"]) },
        "market" => PanelPick::Market { item: words(&cmd["item"]) },
        _ => PanelPick::None,
    }
}

/// The unit with an id.
fn unit_with(game: &Game, id: i64) -> Option<UnitPlace> {
    let is = |unit: &galaxy::GalacticUnit| unit.id.is_some_and(|own| i64::from(own) == id);
    for (fleet, at) in game.galaxy.fleets.iter().enumerate() {
        if let Some(unit) = at.units.iter().position(is) {
            return Some(UnitPlace::Fleet { fleet, unit });
        }
    }
    for (planet, at) in game.galaxy.planets.iter().enumerate() {
        if let Some(unit) = at.garrison.iter().position(is) {
            return Some(UnitPlace::Garrison { planet, unit });
        }
        if let Some(unit) = at.ground_structures.iter().position(is) {
            return Some(UnitPlace::GroundStructure { planet, unit });
        }
        if let Some(unit) = at.orbital_structures.iter().position(is) {
            return Some(UnitPlace::OrbitalStructure { planet, unit });
        }
    }
    None
}

/// The offer `orders.mjs` made, made again.
fn offer(database: &Database, game: &mut Game, made: &Value) {
    let Some(record) = made["rec"].as_array().and_then(|parts| unit_with(game, int(&parts[1])?)) else { return };
    let rows = list(&made["rows"]);
    let respawn = number(&made["respawn"]);
    let offered = match text(&made["kind"]) {
        "corruption" => PanelRows::Corruption,
        "hack" => PanelRows::Hack,
        "slice" => PanelRows::Slice {
            rows: rows
                .iter()
                .map(|row| SliceRow {
                    kind: database.types.place(text(&row[0])).expect("a type"),
                    cost: number(&row[1]),
                    chance: number(&row[2]),
                })
                .collect(),
            respawn,
            only: given(&made["only"]),
        },
        "sabotage" => PanelRows::Sabotage(
            rows.iter().map(|row| (u32::try_from(whole(&row[0])).expect("an id"), number(&row[1]))).collect(),
        ),
        _ => PanelRows::Market {
            items: rows
                .iter()
                .map(|row| MarketItem { name: text(&row[0]).to_owned(), ..MarketItem::default() })
                .collect(),
            rows: (0..rows.len())
                .map(|item| MarketRow { item, price: number(&rows[item][1]), bought: false })
                .collect(),
            respawn,
        },
    };
    let owner = owned(&made["owner"]);
    game.offer_panel(record, whole(&made["planet"]), owner.as_deref(), offered);
}

fn cap_given(cmd: &Value, name: &str) -> Option<f64> {
    cmd.get(name).and_then(cap)
}

fn answered(database: &Database, answer: &Answer) -> Value {
    match answer {
        Answer::Nothing => Value::Null,
        Answer::Refused(why) => json!(["why", why]),
        Answer::Done => json!("done"),
        Answer::Built(kind) | Answer::Cancelled(kind) => json!(["type", type_name(database, *kind)]),
    }
}

/// The case's queues, as `orders.mjs` fills them.
fn fill_queues(database: &Database, game: &mut Game, queues: &Value) {
    for (planet, queues) in game.galaxy.planets.iter_mut().zip(list(queues)) {
        let items = |queue: &Value| -> Vec<ProductionItem> {
            list(queue)
                .iter()
                .map(|item| ProductionItem {
                    kind: database.types.place(text(&item[0])).expect("a type"),
                    owner: owned(&item[1]),
                    cost: number(&item[2]),
                    total: 10.0,
                    left: 5.0,
                    pay_as_you_go: given(&item[3]),
                    paid: number(&item[4]),
                    ..ProductionItem::default()
                })
                .collect()
        };
        planet.production.space = items(&queues[0]);
        planet.production.ground = items(&queues[1]);
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let campaign = CampaignData::load(&|_| None);
        let (held, start) = (&case["galaxy"], &case["start"]);
        let mut galaxy = galaxy(&database, held);
        galaxy.active = text(&held["active"]).to_owned();
        for (fleet, flags) in galaxy.fleets.iter_mut().zip(list(&held["pathfinders"])) {
            for (unit, flag) in fleet.units.iter_mut().zip(list(flags)) {
                unit.pathfinder = given(flag);
            }
        }
        for player in &mut galaxy.players {
            player.max_tech = 5.0;
        }
        for planet in &mut galaxy.planets {
            planet.name = type_name(&database, planet.kind).as_str().unwrap_or_default().to_owned();
        }
        stamp_ids(&mut galaxy);
        let humans: Vec<String> = list(&held["humans"]).iter().map(|faction| text(faction).to_owned()).collect();
        let seats = list(&start["seats"])
            .iter()
            .map(|faction| Seat {
                faction: text(faction).to_owned(),
                human: humans.iter().any(|human| human == text(faction)),
                left: false,
            })
            .collect();
        let net = given(&held["net"]);
        let setup = Setup {
            seats,
            single_player_campaign: false,
            net,
            lone_human: BattlePath::Prompt,
            auto_resolve: None,
            auto_resolve_option: given(&start["autoResolveOption"]),
        };
        let main = database.object_type("Main").expect("the campaign");
        let mut game = Game::new(galaxy, &database, &main, setup, game::UnitNames::default());
        game.battles.dirty.clear();
        game.host = usize::try_from(int(&start["host"]).unwrap_or(-1)).ok();
        fill_queues(&database, &mut game, &held["queues"]);
        let hooks = Recorder::new(&database, case, given(&held["story"]), Vec::new());
        let data = (&database, &campaign);
        for step in list(&case["steps"]) {
            hooks.calls.borrow_mut().clear();
            let op = text(&step["op"]);
            match op {
                "battle" => {
                    game.battle = step["battle"].as_array().map(|battle| Engagement {
                        planet: whole(&battle[0]),
                        attacker: owned(&battle[1]),
                        defender: owned(&battle[2]),
                        ..Engagement::default()
                    });
                }
                "over" => game.over = given(&step["on"]),
                "locked" => hooks.locked.set(given(&step["on"])),
                "offer" => offer(&database, &mut game, &step["offer"]),
                "hold" => game.hold_for_dialog(int(&step["hold"]["id"]).unwrap_or(0), step["hold"]["owner"].as_str()),
                _ => {
                    let cmd = &step["cmd"];
                    let seat = whole(&step["pid"]);
                    let leaving = text(&cmd["c"]) == "left";
                    let gone = leaving && game.setup.seats[seat].left;
                    if leaving && !gone {
                        let taken = game.take_over(&database, &hooks, seat);
                        hooks.calls.borrow_mut().push(json!(["takeover", taken]));
                    }
                    let answer = if gone { Answer::Nothing } else { game.execute(data, &hooks, seat, order(cmd)) };
                    let what = format!("{} answer", text(&cmd["c"]));
                    same(tally, index, &what, &answered(&database, &answer), &step["answer"]);
                }
            }
            game.presented();
            let what = if op == "order" { text(&step["cmd"]["c"]) } else { op };
            same(tally, index, &format!("{what} calls"), &hooks.heard(), &step["calls"]);
            same(tally, index, &format!("{what} after"), &state(&database, &game), &step["after"]);
        }
    }
}
