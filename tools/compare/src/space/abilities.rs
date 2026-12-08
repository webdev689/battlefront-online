//! A space unit's abilities (`reference/space/abilities.mjs`): every type of each case's unit file, its abilities and
//! its automatic ones, read from the same file.

use serde_json::Value;
use space::{Ability, Target, abilities, automatic_abilities};
use xml::Database;

use crate::cases::{Tally, flag, list, number};

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("not a text: {value}"))
}

/// The case's unit file, with the lists that name it, as the game's files hold them.
fn database(units: &str) -> Database {
    let files = [
        ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        ("Data/XML/GameConstants.xml", "<GameConstants></GameConstants>"),
        ("Data/XML/Units.xml", units),
    ];
    // The reference's texts are of windows-1252's characters at and above 160, where it agrees with Unicode.
    let bytes = |text: &str| {
        text.chars()
            .map(|character| u8::try_from(character).unwrap_or_else(|_| panic!("not windows-1252: {character}")))
            .collect()
    };
    let read = |path: &str| files.iter().find(|(name, _)| *name == path).map(|(_, text)| bytes(text));
    Database::load(&read).unwrap_or_else(|error| panic!("not loaded: {error}"))
}

fn target(target: Target) -> &'static str {
    match target {
        Target::None => "none",
        Target::Point => "point",
        Target::Unit => "unit",
    }
}

fn compare_one(index: usize, port: &Ability<'_>, reference: &Value, tally: &mut Tally) {
    tally.text(index, "kind", &port.kind, text(&reference["kind"]));
    let mods = list(&reference["mods"]);
    tally.number(index, "modifiers", port.mods.len() as f64, mods.len() as f64);
    for ((name, value), reference) in port.mods.iter().zip(mods) {
        tally.text(index, "modifier", name, text(&reference[0]));
        tally.number(index, "modifier's number", *value, number(&reference[1]));
    }
    let mark = |node: Option<&xml::Node>| node.and_then(|node| node.attr("Mark")).unwrap_or("none").to_owned();
    let named = |value: &Value| value.as_str().unwrap_or("none").to_owned();
    tally.text(index, "node", &mark(Some(port.node)), &named(&reference["node"]));
    tally.text(index, "spec", &mark(port.spec), &named(&reference["spec"]));
    tally.text(index, "blast", port.blast.map_or("none", |blast| blast.name()), &named(&reference["blast"]));
    tally.text(index, "target", target(port.target), text(&reference["target"]));
    tally.text(index, "gui", port.gui, text(&reference["gui"]));
    let numbers = [("duration", port.duration), ("recharge", port.recharge), ("range", port.range)];
    for (what, value) in numbers {
        tally.number(index, what, value, number(&reference[what]));
    }
    let flags = [
        ("noDiminish", port.no_diminish),
        ("mustBuy", port.must_buy),
        ("byDefault", port.by_default),
        ("toggle", port.toggle),
        ("immobile", port.immobile),
        ("autofire", port.autofire),
        ("passive", port.passive),
    ];
    for (what, value) in flags {
        tally.text(index, what, &value.to_string(), &flag(&reference[what]).to_string());
    }
}

fn compare_all(index: usize, what: &str, port: &[Ability<'_>], reference: &Value, tally: &mut Tally) {
    let reference = list(reference);
    tally.number(index, what, port.len() as f64, reference.len() as f64);
    for (ability, reference) in port.iter().zip(reference) {
        compare_one(index, ability, reference, tally);
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(text(&case["units"]));
        for reference in list(&case["types"]) {
            let name = text(&reference["name"]);
            let Some(object) = database.object_type(name) else {
                tally.text(index, "type", "none", name);
                continue;
            };
            compare_all(index, "abilities", &abilities(&database, &object), &reference["abilities"], tally);
            compare_all(index, "automatic abilities", &automatic_abilities(&object), &reference["automatic"], tally);
        }
    }
}
