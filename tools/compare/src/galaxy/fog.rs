//! The fog (`reference/galaxy/fog.mjs`): each viewer's fog stepped, the other humans', units, owners, incomes and
//! fleets in transit asked about, on a random galaxy changed between steps.

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Intel, Leg, Planet, Player, Route, Visibility, VisibilityModifier, connection_owner,
    display_income, display_owner, set_ability_override, step_other_visibility, step_visibility, unit_visible,
    visibility_level, visible_transit,
};
use indexmap::IndexMap;
use serde_json::{Value, json};
use xml::{CampaignData, Database};

use super::{database, encoded, name, optional, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn intel(held: &Value) -> Option<Intel> {
    if held.is_null() {
        return None;
    }
    let at = list(held);
    let bit = |place: usize| flag(&at[place]);
    Some(Intel {
        discovered: bit(0),
        reveal_frames: number(&at[1]),
        remembered_owner: owned(&at[2]),
        mask: whole(&at[3]) as u32,
        ground_blocked: bit(4),
        space_blocked: bit(5),
        ground_level: bit(6),
        space_level: bit(7),
        ground_contents: bit(8),
        ground_count: bit(9),
        fleet_contents: bit(10),
        fleet_count: bit(11),
        fleet_presence: bit(12),
        fleet_overlay: bit(13),
        income: bit(14),
        owner_known: bit(15),
    })
}

fn state(held: &Value) -> Visibility {
    Visibility {
        viewer: text(&held["viewer"]).to_owned(),
        clock: number(&held["clock"]),
        planets: list(&held["planets"]).iter().map(intel).collect(),
        revealed: flag(&held["revealed"]),
        reveal_pending: flag(&held["revealPending"]),
    }
}

fn unit(held: &Value, database: &Database) -> GalacticUnit {
    let kind = |name: &str| database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place();
    GalacticUnit {
        kind: kind(text(&held["type"])),
        owner: owned(&held["owner"]),
        carries: name(&held["carries"]).map(kind),
        stealth: (!held["stealth"].is_null()).then(|| flag(&held["stealth"])),
        ..GalacticUnit::default()
    }
}

fn galaxy(held: &Value, database: &Database, campaign: &CampaignData) -> Galaxy {
    let kind = |name: &str| database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place();
    let units = |value: &Value| list(value).iter().map(|each| unit(each, database)).collect::<Vec<_>>();
    let planets = list(&held["planets"]).iter().map(|planet| {
        let pos = list(&planet["pos"]).iter().map(number).collect::<Vec<_>>();
        Planet {
            index: whole(&planet["index"]),
            kind: kind(text(&planet["type"])),
            pos: [pos[0], pos[1], pos[2]],
            owner: owned(&planet["owner"]),
            political_owner: owned(&planet["politicalOwner"]),
            political_target_owner: owned(&planet["politicalTargetOwner"]),
            current_corruption: optional(&planet["corruption"]).map(|value| value as i32),
            station: flag(&planet["station"]).then(|| kind("Base")),
            station_owner: owned(&planet["stationOwner"]),
            space_level: number(&planet["spaceLevel"]),
            background: flag(&planet["background"]),
            destroyed: flag(&planet["destroyed"]),
            story_revealed: flag(&planet["storyRevealed"]),
            ground_structures: units(&planet["ground"]),
            orbital_structures: units(&planet["orbital"]),
            garrison: units(&planet["garrison"]),
            visibility_modifiers: list(&planet["modifiers"])
                .iter()
                .map(|modifier| VisibilityModifier {
                    owner: owned(&modifier["owner"]),
                    mask: whole(&modifier["mask"]) as u32,
                    expires: optional(&modifier["expires"]),
                    ..VisibilityModifier::default()
                })
                .collect(),
            ..Planet::default()
        }
    });
    let routes = list(&held["routes"]).iter().map(|route| Route {
        kind: campaign.routes.place(text(&route["name"])).expect("a route"),
        a: whole(&route["a"]),
        b: whole(&route["b"]),
    });
    let fleets = list(&held["fleets"]).iter().map(|fleet| {
        let pos = list(&fleet["pos"]).iter().map(number).collect::<Vec<_>>();
        let leg = &fleet["leg"];
        Fleet {
            owner: owned(&fleet["owner"]),
            planet: number(&fleet["planet"]) as i64,
            pos: Some([pos[0], pos[1], pos[2]]),
            leg: (!leg.is_null()).then(|| Leg { a: whole(&leg[0]), b: whole(&leg[1]), ..Leg::default() }),
            units: units(&fleet["units"]),
            ..Fleet::default()
        }
    });
    let by = &held["byFaction"];
    Galaxy {
        planets: planets.collect(),
        routes: routes.collect(),
        fleets: fleets.collect(),
        players: list(&held["players"])
            .iter()
            .map(|player| Player { faction: text(&player["faction"]).to_owned(), ..Player::default() })
            .collect(),
        humans: (!held["humans"].is_null())
            .then(|| list(&held["humans"]).iter().map(|faction| text(faction).to_owned()).collect()),
        visibility: (!held["visibility"].is_null()).then(|| state(&held["visibility"])),
        visibility_by_faction: (!by.is_null())
            .then(|| list(by).iter().map(|entry| (text(&entry[0]).to_owned(), state(&entry[1]))).collect()),
        observer: flag(&held["observer"]),
        auto_reveal: (!held["autoReveal"].is_null()).then(|| flag(&held["autoReveal"])),
        time: number(&held["time"]),
        ..Galaxy::default()
    }
}

fn intel_value(intel: Option<&Intel>) -> Value {
    intel.map_or(Value::Null, |intel| {
        json!([
            intel.discovered,
            encoded(intel.reveal_frames),
            intel.remembered_owner,
            intel.mask,
            intel.ground_blocked,
            intel.space_blocked,
            intel.ground_level,
            intel.space_level,
            intel.ground_contents,
            intel.ground_count,
            intel.fleet_contents,
            intel.fleet_count,
            intel.fleet_presence,
            intel.fleet_overlay,
            intel.income,
            intel.owner_known
        ])
    })
}

fn state_value(state: &Visibility) -> Value {
    let planets: Vec<Value> = state.planets.iter().map(|intel| intel_value(intel.as_ref())).collect();
    json!([state.viewer, encoded(state.clock), state.revealed, state.reveal_pending, planets])
}

fn dump(galaxy: &Galaxy) -> Value {
    let by: Option<Vec<Value>> = galaxy.visibility_by_faction.as_ref().map(|by: &IndexMap<String, Visibility>| {
        by.iter().map(|(key, state)| json!([key, state_value(state)])).collect()
    });
    json!({ "visibility": galaxy.visibility.as_ref().map(state_value), "byFaction": by })
}

fn step(galaxy: &mut Galaxy, data: (&Database, &CampaignData), step: &Value, tally: &mut Tally, index: usize) {
    let database = data.0;
    let answer = &step["answer"];
    let viewer = name(&step["viewer"]).unwrap_or_default();
    let planet = (!step["p"].is_null()).then(|| whole(&step["p"]));
    match text(&step["op"]) {
        "step" => {
            step_visibility(galaxy, database, viewer, number(&step["frames"]));
            same(tally, index, "step", &dump(galaxy), answer);
        }
        "others" => {
            step_other_visibility(galaxy, database, number(&step["frames"]));
            same(tally, index, "others", &dump(galaxy), answer);
        }
        "unit" => {
            let held = unit(&step["unit"], database);
            let owner = if flag(&step["defaulted"]) { held.owner.clone() } else { owned(&step["owner"]) };
            let place = planet.expect("a planet");
            let seen = unit_visible(
                galaxy,
                database,
                (&held, owner.as_deref()),
                Some(viewer),
                (place, flag(&step["ground"]), flag(&step["structure"])),
            );
            same(tally, index, "unit", &json!(seen), answer);
        }
        "owner" => {
            let place = planet.expect("a planet");
            let port = json!([
                display_owner(galaxy, database, place),
                encoded(display_income(galaxy, data, place, None)),
                connection_owner(galaxy, place)
            ]);
            same(tally, index, "owner", &port, answer);
        }
        "level" => same(tally, index, "level", &json!(visibility_level(name(&step["text"]))), answer),
        "transit" => {
            let seen: Vec<bool> =
                galaxy.fleets.iter().map(|fleet| visible_transit(galaxy, database, fleet, Some(viewer))).collect();
            same(tally, index, "transit", &json!(seen), answer);
        }
        "switch" => {
            let player = (!step["player"].is_null()).then(|| whole(&step["player"]));
            set_ability_override(galaxy, player, text(&step["type"]), "Cloak", flag(&step["disabled"]));
        }
        _ => change(galaxy, step),
    }
}

/// The reference's change to the galaxy between steps.
fn change(galaxy: &mut Galaxy, step: &Value) {
    let (planet, fleet, to) = (whole(&step["p"]), whole(&step["f"]), whole(&step["q"]));
    match whole(&step["kind"]) {
        0 => galaxy.planets[planet].owner = owned(&step["to"]),
        1 => galaxy.planets[planet].current_corruption = optional(&step["corruption"]).map(|value| value as i32),
        kind if !galaxy.fleets.is_empty() => {
            let moved = &mut galaxy.fleets[fleet];
            if kind == 2 {
                moved.planet = to as i64;
                moved.leg = None;
            } else {
                moved.planet = -1;
                moved.leg = Some(Leg { a: planet, b: to, ..Leg::default() });
            }
        }
        _ => {}
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let texts = &case["texts"];
        let database = database(texts);
        let bytes = |text: &str| -> Vec<u8> {
            text.chars().map(|character| u8::try_from(character).expect("windows-1252")).collect()
        };
        let campaign = CampaignData::load(&|path| texts.get(path).map(|text| bytes(self::text(text))));
        let mut galaxy = galaxy(&case["galaxy"], &database, &campaign);
        for each in list(&case["steps"]) {
            step(&mut galaxy, (&database, &campaign), each, tally, index);
        }
    }
}
