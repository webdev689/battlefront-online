//! Bounties (`reference/tactical/bounty.mjs`): what killing each type is worth, a bounty book's run replayed event for
//! event, and numbers rounded away from zero, on databases read from the case's own files.

use serde_json::Value;
use tactical::{BountyBook, bounty_value, round_away};
use xml::{Database, Node};

use crate::cases::{Tally, flag, list, number, whole};

pub(crate) fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("not a text: {value}"))
}

/// The case's files as the game holds them, in windows-1252.
pub(crate) fn database(files: &Value) -> Database {
    let files: Vec<(&str, Vec<u8>)> = files
        .as_object()
        .unwrap_or_else(|| panic!("not files: {files}"))
        .iter()
        .map(|(path, value)| {
            let bytes = text(value)
                .chars()
                .map(|character| u8::try_from(character).unwrap_or_else(|_| panic!("not windows-1252: {character}")))
                .collect();
            (path.as_str(), bytes)
        })
        .collect();
    let read = |path: &str| files.iter().find(|(name, _)| *name == path).map(|(_, bytes)| bytes.clone());
    Database::load(&read).unwrap_or_else(|error| panic!("not loaded: {error}"))
}

/// The bounty ability a type's Abilities hold under a mark.
fn ability<'a>(database: &'a Database, holder: &str, mark: &str) -> &'a Node {
    let object = database.object_type(holder).unwrap_or_else(|| panic!("no type {holder}"));
    let mut nodes = object.sub("Abilities").iter().flat_map(|block| &block.children);
    nodes.find(|node| node.attr("Mark") == Some(mark)).unwrap_or_else(|| panic!("no ability {mark}"))
}

fn players(value: &Value) -> Vec<usize> {
    list(value).iter().map(whole).collect()
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["files"]);
        for worth in list(&case["worths"]) {
            let object = database.object_type(text(&worth["name"])).unwrap_or_else(|| panic!("no type"));
            let expected = list(&worth["worth"]);
            tally.number(index, "worth", bounty_value(&database, &object, false), number(&expected[0]));
            tally.number(index, "worth in multiplayer", bounty_value(&database, &object, true), number(&expected[1]));
        }
        let teams = players(&case["teams"]);
        let everyone: Vec<usize> = (0..teams.len()).collect();
        let mut book = BountyBook::new();
        for event in list(&case["events"]) {
            match text(&event["kind"]) {
                "add" => {
                    let node = ability(&database, text(&event["holder"]), text(&event["mark"]));
                    book.add(whole(&event["owner"]), node, text(&event["source"]), &players(&event["allies"]));
                }
                "ask" => {
                    for (player, shares) in everyone.iter().zip(list(&event["shares"])) {
                        for (faction, share) in list(&case["asked"]).iter().zip(list(shares)) {
                            tally.number(index, "share", book.percent(player, text(faction)), number(share));
                        }
                    }
                }
                "pay" => {
                    let killer = event["killer"].as_u64().map(|killer| killer as usize);
                    let allied = |one: &usize, other: &usize| teams[*one] == teams[*other];
                    let worth = number(&event["worth"]);
                    let paid = book.payouts(&everyone, killer.as_ref(), text(&event["faction"]), worth, allied);
                    let expected = list(&event["paid"]);
                    tally.number(index, "payees", paid.len() as f64, expected.len() as f64);
                    for ((player, amount), expected) in paid.iter().zip(expected) {
                        tally.number(index, "payee", *player as f64, number(&expected[0]));
                        tally.number(index, "paid", *amount, number(&expected[1]));
                    }
                }
                "switch" => book.enabled = flag(&event["enabled"]),
                other => panic!("no event {other}"),
            }
        }
        for pair in list(&case["rounded"]) {
            tally.number(index, "rounded", round_away(number(&pair[0])), number(&pair[1]));
        }
    }
}
