//! The land world's constructor and squads (`reference/land/world.mjs`): each case's world made from its database,
//! terrain and setup, its sides, teams, caps and ground compared; what each side is missing; and squads made and
//! given members, their numbers and totals compared.

use land::{LandSetup, LandWorld, members};
use maps::{Layer, Terrain, Water};
use serde_json::Value;

use crate::cases::{Tally, flag, list, number, numbers, whole};
use crate::galaxy::{database, text};

pub fn layer(texture: &str) -> Layer {
    Layer {
        texture: texture.to_owned(),
        bump: String::new(),
        tile: 0.0,
        shininess: 0.0,
        turn: 0.0,
        tilt: 0.0,
        diffuse: [0.0; 3],
        specular: [0.0; 3],
        kind: 0,
        hole: false,
    }
}

fn water(mode: f64, level: f64) -> Water {
    Water {
        mode: mode as u32,
        level,
        reflect: 0.0,
        bend: 0.0,
        bend_under: 0.0,
        tint_alpha: 0.0,
        tint: [0.0; 3],
        glint: [0.0; 3],
        textures: Default::default(),
        fade: 0.0,
        least: 0.0,
        ripples: Vec::new(),
    }
}

fn terrain(value: &Value) -> Terrain {
    let heights: Vec<f32> = numbers(&value["heights"]).into_iter().map(|height| height as f32).collect();
    Terrain {
        size: whole(&value["size"]),
        width: 0,
        depth: 0,
        shade: vec![0; heights.len()],
        heights,
        layer_index: list(&value["layerIndex"]).iter().map(|layer| whole(layer) as u8).collect(),
        layers: list(&value["textures"]).iter().map(|texture| layer(text(texture))).collect(),
        water: (!value["water"].is_null()).then(|| {
            let given = numbers(&value["water"]);
            water(given[0], given[1])
        }),
        clouds: None,
        passability: (!value["passability"].is_null())
            .then(|| list(&value["passability"]).iter().map(|kind| number(kind) as u32).collect()),
    }
}

fn compare_list(index: usize, what: &str, port: &[f64], reference: &[f64], tally: &mut Tally) {
    tally.number(index, &format!("{what} length"), port.len() as f64, reference.len() as f64);
    for (port, reference) in port.iter().zip(reference) {
        tally.number(index, what, *port, *reference);
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["files"]);
        let given = &case["setup"];
        let setup = LandSetup {
            factions: list(&given["factions"]).iter().map(|faction| text(faction).to_owned()).collect(),
            teams: (!given["teams"].is_null())
                .then(|| numbers(&given["teams"]).into_iter().map(|team| team as i32).collect()),
            credits: number(&given["credits"]),
            pop_cap: number(&given["popCap"]),
            play_min: None,
            play_max: None,
        };
        let mut world = LandWorld::new(&database, &terrain(&case["terrain"]), &setup);
        for own in list(&case["owns"]) {
            world.own(whole(&own[0]), text(&own[1]));
        }
        let reference = &case["world"];
        let floats = |values: &[i32]| values.iter().map(|&value| f64::from(value)).collect::<Vec<_>>();
        compare_list(index, "team", &floats(&world.team), &numbers(&reference["team"]), tally);
        for (side, row) in list(&reference["owned"]).iter().enumerate() {
            for (other, shared) in list(row).iter().enumerate() {
                let port = world.owned_by_side[side] == world.owned_by_side[other];
                tally.number(index, "owned shared", f64::from(u8::from(port)), f64::from(u8::from(flag(shared))));
            }
        }
        compare_list(index, "credits", &world.credits, &numbers(&reference["credits"]), tally);
        tally.number(index, "wild", f64::from(world.wild), number(&reference["wild"]));
        tally.number(index, "pop override", world.pop_override, number(&reference["popOverride"]));
        compare_list(index, "pop limit", &world.pop_limits, &numbers(&reference["popLimits"]), tally);
        let cells = |values: &[u16]| values.iter().map(|&value| f64::from(value)).collect::<Vec<_>>();
        let bytes = |values: &[u8]| values.iter().map(|&value| f64::from(value)).collect::<Vec<_>>();
        compare_list(index, "kind", &cells(&world.ground.kind), &numbers(&reference["kind"]), tally);
        compare_list(index, "base kind", &cells(&world.ground.base_kind), &numbers(&reference["baseKind"]), tally);
        compare_list(index, "open", &bytes(&world.ground.open), &numbers(&reference["open"]), tally);
        compare_list(index, "wet", &bytes(&world.ground.wet), &numbers(&reference["wet"]), tally);
        for (side, by_type) in list(&case["missing"]).iter().enumerate() {
            for (name, reference) in ["U0", "U1", "U2", "U3", "U4", "U5"].iter().zip(list(by_type)) {
                let object = database.object_type(name).expect("a type of the case");
                let port: Vec<&str> =
                    world.missing_for(&database, side, &object).iter().map(xml::Object::name).collect();
                let reference: Vec<&str> = list(reference).iter().map(text).collect();
                tally.text(index, "missing", &port.join(","), &reference.join(","));
            }
        }
        for asked in list(&case["squads"]) {
            let place = |name: &Value| database.object_type(text(name)).expect("a type of the case").place();
            let mut squad = world.make_squad(place(&asked["type"]), number(&asked["side"]) as i32);
            squad.full = number(&asked["full"]);
            squad.forming = flag(&asked["forming"]);
            squad.script_position = (!asked["scriptPosition"].is_null())
                .then(|| numbers(&asked["scriptPosition"]).try_into().expect("a place of three numbers"));
            for member in list(&asked["members"]) {
                let id = world.add_unit(place(&member["type"]), squad.side);
                let unit = world.unit_mut(id).expect("the unit just made");
                (unit.x, unit.y, unit.z) = (number(&member["x"]), number(&member["y"]), number(&member["z"]));
                (unit.health, unit.max_health) = (number(&member["health"]), number(&member["maxHealth"]));
                (unit.shield, unit.max_shield) = (number(&member["shield"]), number(&member["maxShield"]));
                unit.hit_radius = number(&member["hitRadius"]);
                unit.base_range = (!member["range"].is_null()).then(|| number(&member["range"]));
                unit.squad = Some(squad.id);
                squad.members.push(id);
            }
            let units = world.members_of(&squad);
            let totals = members(&squad, &units);
            tally.number(index, "squad id", f64::from(squad.id), number(&asked["id"]));
            tally.number(index, "dead", f64::from(u8::from(squad.dead())), f64::from(u8::from(flag(&asked["dead"]))));
            tally.number(index, "health", totals.health(), number(&asked["health"]));
            tally.number(index, "most health", totals.max_health(), number(&asked["maxHealth"]));
            tally.number(index, "health share", totals.health_share(), number(&asked["share"]));
            tally.number(index, "shield", totals.shield(), number(&asked["shield"]));
            tally.number(index, "most shield", totals.max_shield(), number(&asked["maxShield"]));
            tally.number(index, "hit radius", totals.hit_radius(), number(&asked["hitRadius"]));
            tally.number(index, "most range", totals.max_range(), number(&asked["maxRange"]));
            compare_list(index, "place", &totals.place(), &numbers(&asked["place"]), tally);
            let hero = database.object_type(text(&asked["heroType"])).expect("a type of the case").place();
            tally.number(index, "hero type", totals.hero_type() as f64, hero as f64);
            world.squads.push(squad);
        }
    }
}
