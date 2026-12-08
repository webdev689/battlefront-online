//! What the Pathfinder reads of the game's data (`reference/paths/reading.mjs`): its constants, a type's layers, a
//! structure's obstacle offset and how far a ship or structure reaches, from files holding the same values.

use paths::{Body, Constants, layer_mask, obstacle_offset, path_extent, ring_step};
use serde_json::Value;
use xml::Database;

use crate::cases::{Tally, list, number, pair};

/// Each `[tag, text]` of a list as an element.
fn elements(value: &Value) -> String {
    let element = |pair: &Value| {
        let text = |value: &Value| value.as_str().unwrap_or_else(|| panic!("not a text: {value}")).to_owned();
        let (tag, text) = (text(&pair[0]), text(&pair[1]));
        format!("<{tag}>{text}</{tag}>")
    };
    list(value).iter().map(element).collect()
}

/// The case's constants and unit, and the type it is a variant of where it has one, as the game's files hold them.
fn database(case: &Value) -> Database {
    let base = &case["base"];
    let mut units = format!("<SpaceUnit Name=\"Unit\">{}", elements(&case["unit"]));
    if !base.is_null() {
        units += "<Variant_Of_Existing_Type>Base</Variant_Of_Existing_Type>";
    }
    units += "</SpaceUnit>";
    if !base.is_null() {
        units += &format!("<SpaceUnit Name=\"Base\">{}</SpaceUnit>", elements(base));
    }
    let files = [
        ("Data/XML/GameConstants.xml", format!("<GameConstants>{}</GameConstants>", elements(&case["constants"]))),
        ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("Data/XML/Units.xml", format!("<Units>{units}</Units>")),
    ];
    // The reference's texts are of windows-1252's characters at and above 160, where it agrees with Unicode.
    let bytes = |text: &String| {
        text.chars()
            .map(|character| u8::try_from(character).unwrap_or_else(|_| panic!("not windows-1252: {character}")))
            .collect()
    };
    let read = |path: &str| files.iter().find(|(name, _)| *name == path).map(|(_, text)| bytes(text));
    Database::load(&read).unwrap_or_else(|error| panic!("not loaded: {error}"))
}

fn body(value: &Value) -> Body {
    let model_box = &value["modelBox"];
    let collision_half = &value["collisionHalf"];
    Body {
        structure: value["structure"].as_bool().unwrap_or_else(|| panic!("not yes or no: {value}")),
        scale: number(&value["scale"]),
        model_box: (!model_box.is_null()).then(|| [pair(&model_box[0]), pair(&model_box[1])]),
        collision_half: (!collision_half.is_null()).then(|| pair(collision_half)),
        radius: number(&value["radius"]),
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(case);
        let out = &case["out"];
        let constants = Constants::read(&database.constants());
        let read = [
            constants.max_expansions,
            constants.coefficient,
            constants.min_obstacle,
            constants.expansion_distance,
            constants.rotations,
            constants.tries,
            constants.expansion_growth,
            constants.rotation_increment,
            constants.forward_increment,
            constants.occupation,
            constants.static_bonus,
            constants.wait_cost,
            constants.wait_distance,
            constants.slow,
            constants.cutoff,
            constants.off_map,
            constants.horizon,
            constants.align,
            constants.match_face,
            constants.penalty_180,
        ];
        for (port, reference) in read.into_iter().zip(list(&out["constants"])) {
            tally.number(index, "constant", port, number(reference));
        }
        tally.number(index, "ring step", ring_step(&database.constants()), number(&out["ringStep"]));
        let unit = database.object_type("Unit").unwrap_or_else(|| panic!("case {index}: no unit"));
        tally.number(index, "layer", f64::from(layer_mask(&unit)), number(&out["layer"]));
        let body = body(&case["body"]);
        let offset = obstacle_offset(&unit, body.scale);
        let reference = &out["offset"];
        tally.text(index, "offset given", &offset.is_some().to_string(), &(!reference.is_null()).to_string());
        if let (Some(offset), false) = (offset, reference.is_null()) {
            let reference = pair(reference);
            tally.number(index, "offset", offset[0], reference[0]);
            tally.number(index, "offset", offset[1], reference[1]);
        }
        let extent = path_extent(&body, &unit);
        let reference = list(&out["extent"]);
        tally.number(index, "extent", extent.long, number(&reference[0]));
        tally.number(index, "extent", extent.wide, number(&reference[1]));
        tally.number(index, "extent", extent.radius, number(&reference[2]));
    }
}
