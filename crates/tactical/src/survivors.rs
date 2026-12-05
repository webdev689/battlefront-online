//! The survivors a dying object leaves (`survivors.js`), drawn from its Destruction_Survivors table of types and
//! chances with the room's stream.

use std::cmp::Ordering;

use game::Random;
use js::parse_float;
use xml::{Database, Object};

/// An object's table: each type that exists with the sum of the chances up to it, all chances' sum, and how many to
/// draw.
struct Table<'a> {
    rows: Vec<(Object<'a>, f64)>,
    total: f64,
    least: f64,
    most: f64,
}

fn table<'a>(database: &'a Database, object: &Object<'a>) -> Table<'a> {
    let list = object.list("Destruction_Survivors");
    let (mut rows, mut total) = (Vec::new(), 0.0);
    for pair in list.chunks_exact(2) {
        let chance = parse_float(pair[1]);
        // `!(chance > 0)`: a chance not a number is left out too.
        if chance.partial_cmp(&0.0) != Some(Ordering::Greater) {
            continue;
        }
        total += chance;
        if let Some(kind) = database.object_type(pair[0]) {
            rows.push((kind, total));
        }
    }
    let least = js::max(0.0, object.num("Minimum_Destruction_Survivor_Count").unwrap_or(1.0).trunc());
    let most = js::max(least, object.num("Maximum_Destruction_Survivor_Count").unwrap_or(least).trunc());
    Table { rows, total, least, most }
}

/// The types of the survivors a dying object leaves (`survivorPicks`): a count from its least to its most, then for
/// each a draw that picks the first type whose sum of chances it does not pass, or none where it passes them all.
/// An object without a type that exists draws nothing.
pub fn survivor_picks<'a>(database: &'a Database, object: &Object<'a>, random: &mut Random) -> Vec<Object<'a>> {
    let table = table(database, object);
    let Some(&(last, _)) = table.rows.last() else { return Vec::new() };
    let count = table.least + (random.draw() * (table.most - table.least + 1.0)).floor();
    let mut picks = Vec::new();
    let mut drawn = 0.0;
    while drawn < count {
        drawn += 1.0;
        let draw = random.draw();
        if draw > table.total {
            continue;
        }
        picks.push(table.rows.iter().find(|&&(_, sum)| draw <= sum).map_or(last, |&(kind, _)| kind));
    }
    picks
}
