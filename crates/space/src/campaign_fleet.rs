//! How a campaign's battle lines up a side's fleet (`campaignbattle.js`): each ship's class, the flagship and the
//! companies that ride aboard it, the ships that fit under the side's cap, and where each stands about its anchor.
//! Until models, every ship is as large as the reference makes one without a model (`extentOf`, 30 each way).

use js::{max, min};
use tactical::CombatMods;
use xml::{Database, Object};

use crate::sides::Adjust;
use crate::tactical_superweapon::is_tactical_superweapon;
use crate::unit_type::{number_or, space_health_multiplier, space_pop};

/// A ship's half length and half beam without a model (`extentOf`).
const EXTENT: f64 = 30.0;

/// What a side fields, as a campaign's battle weighs it: the type it fights as, the company it carries, and whether
/// it leads its fleet (the fleet's pathfinder).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fielded {
    pub kind: usize,
    pub company: Option<usize>,
    pub pathfinder: bool,
}

/// A battle a story links to its campaign (`linked`): the hero it is fought for (a type's name, or none), whether the
/// fleet's pathfinder leads, and how it is shown (2 holds hyperspace).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Linked {
    pub hero: String,
    pub pathfinder: bool,
    pub cinematic: f64,
}

/// A ship's class (`shipClass`), by its Ship_Class, else its squadron's first fighter's: 0 a fighter, 1 a bomber, 2 a
/// transport, 3 a corvette, 4 a frigate (and any other), 5 a capital ship, 6 a super; a squadron whose first fighter
/// gives none is of fighters, and one the database lacks of frigates.
#[must_use]
pub fn ship_class(database: &Database, kind: &Object<'_>) -> u8 {
    if kind.has("Ship_Class") {
        return class_of(kind.str("Ship_Class"));
    }
    let first = kind.list("Squadron_Units").first().and_then(|name| database.object_type(name));
    first.map_or(4, |fighter| if fighter.has("Ship_Class") { class_of(fighter.str("Ship_Class")) } else { 0 })
}

fn class_of(text: &str) -> u8 {
    let text = text.to_lowercase();
    let starts = |start: &str| text.starts_with(start);
    if starts("fighter") {
        0
    } else if starts("bomber") {
        1
    } else if starts("transport") {
        2
    } else if starts("corvette") {
        3
    } else if starts("frigate") {
        4
    } else if starts("super") {
        6
    } else if starts("capital") {
        5
    } else {
        4
    }
}

/// Whether a company's unit rides aboard the flagship rather than fighting (`flagshipRider`): it says so, and has no
/// ship of its own or model in space.
#[must_use]
pub fn flagship_rider(kind: Option<&Object<'_>>) -> bool {
    kind.is_some_and(|kind| {
        kind.bool("Attach_To_Flagship_During_Space_Battle") == Some(true)
            && kind.str("Unique_Space_Unit").is_empty()
            && !kind.has("Space_Model_Name")
    })
}

/// Whether a whole company rides aboard the flagship (`ridesFlagship`): it has units, each a rider.
#[must_use]
pub fn rides_flagship(database: &Database, company: &Object<'_>) -> bool {
    let members = company.list("Company_Units");
    !members.is_empty() && members.iter().all(|name| flagship_rider(database.object_type(name).as_ref()))
}

/// How fit a ship is to lead (`flagshipScore`): its hull and shields, by its modifiers and its player's adjustment
/// where it is made; 0 for a squadron, a company or a super.
#[must_use]
pub fn flagship_score<S: Copy + PartialEq>(
    database: &Database,
    kind: &Object<'_>,
    mods: Option<&CombatMods<S>>,
    adjust: Option<Adjust>,
) -> f64 {
    let super_class = kind.list("CategoryMask").iter().any(|category| js::trim(category).eq_ignore_ascii_case("super"));
    if kind.has("Squadron_Units") || kind.has("Company_Units") || super_class {
        return 0.0;
    }
    let mods = mods.filter(|mods| !mods.is_empty());
    let factor = |which| mods.map_or(1.0, |mods| mods.factor(which, None));
    let hull = number_or(kind, "Tactical_Health", 0.0) * space_health_multiplier(database);
    hull * factor(tactical::Mod::Health) * adjust.map_or(1.0, |adjust| adjust.health)
        + number_or(kind, "Shield_Points", 0.0)
            * factor(tactical::Mod::Shield)
            * adjust.map_or(1.0, |adjust| adjust.shield)
}

/// The first of the best scores, above 0 (`flagshipRecord`, `pickFlagship`).
pub(crate) fn best_of(scores: impl IntoIterator<Item = f64>) -> Option<usize> {
    let (mut best, mut top) = (None, 0.0);
    for (at, score) in scores.into_iter().enumerate() {
        if score > top {
            (best, top) = (Some(at), score);
        }
    }
    best
}

/// Which of a side's ships take the field and which wait (`splitForCap`), by place. A linked battle fields the hero it
/// is fought for, else the fleet's pathfinder where it asks, with the tactical superweapons, the rest waiting; one
/// that finds neither is weighed under the cap with its superweapons fielded. Otherwise a fleet with a pathfinder
/// fields its pathfinders and superweapons alone. Under the cap (none at 0 or below), what costs less than 1 is
/// fielded, then one of each type in turn while it fits, then each type's share of the room left, then any that fit.
#[must_use]
pub fn split_for_cap(
    database: &Database,
    units: &[Fielded],
    cap: f64,
    linked: Option<&Linked>,
) -> (Vec<usize>, Vec<usize>) {
    let kind = |at: usize| database.types.at(units[at].kind);
    let superweapon = |at: usize| kind(at).is_some_and(|kind| is_tactical_superweapon(&kind));
    let pop = |at: usize| kind(at).map_or(f64::NAN, |kind| space_pop(&kind));
    let all = 0..units.len();
    if let Some(linked) = linked {
        let ordinary: Vec<usize> = all.clone().filter(|&at| !superweapon(at)).collect();
        let hero = linked.hero.to_uppercase();
        let named = |at: &usize| {
            let named = database.types.at(units[*at].company.unwrap_or(units[*at].kind));
            named.is_some_and(|named| named.name().to_uppercase() == hero)
        };
        let first = ordinary
            .iter()
            .copied()
            .find(|at| named(at))
            .or_else(|| ordinary.iter().copied().find(|&at| linked.pathfinder && units[at].pathfinder));
        if let Some(first) = first {
            let field = all.filter(|&at| at == first || superweapon(at)).collect();
            return (field, ordinary.into_iter().filter(|&at| at != first).collect());
        }
    } else if all.clone().any(|at| units[at].pathfinder && !superweapon(at)) {
        let field = all.clone().filter(|&at| units[at].pathfinder || superweapon(at)).collect();
        return (field, all.filter(|&at| !units[at].pathfinder && !superweapon(at)).collect());
    }
    let (mut field, mut rest): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
    for at in all {
        if pop(at) < 1.0 || (linked.is_some() && superweapon(at)) { &mut field } else { &mut rest }.push(at);
    }
    let mut left = if cap > 0.0 { cap } else { f64::INFINITY };
    let take = |at: usize, field: &mut Vec<usize>, rest: &mut Vec<usize>, left: &mut f64| {
        field.push(at);
        rest.retain(|&kept| kept != at);
        *left -= pop(at);
    };
    let types_of = |rest: &[usize]| {
        let mut types: Vec<usize> = Vec::new();
        for &at in rest {
            if !types.contains(&units[at].kind) {
                types.push(units[at].kind);
            }
        }
        types
    };
    for kind in types_of(&rest) {
        if let Some(at) = rest.iter().copied().find(|&at| units[at].kind == kind)
            && pop(at) <= left
        {
            take(at, &mut field, &mut rest, &mut left);
        }
    }
    let (total, room) = (rest.len() as f64, left);
    for kind in types_of(&rest) {
        let of: Vec<usize> = rest.iter().copied().filter(|&at| units[at].kind == kind).collect();
        let each = pop(of[0]);
        let count = ((of.len() as f64 / total * room + 0.5).floor() / max(1.0, each)).floor();
        // `slice(0, count)`: none where the count is not a number, all where it is past them.
        let limit = if count.is_nan() {
            0
        } else if count >= of.len() as f64 {
            of.len()
        } else {
            count as usize
        };
        for &at in &of[..limit] {
            if each <= left {
                take(at, &mut field, &mut rest, &mut left);
            }
        }
    }
    for at in rest.clone() {
        if pop(at) <= left {
            take(at, &mut field, &mut rest, &mut left);
        }
    }
    (field, rest)
}

/// Small craft in the order they fly (`smallCraftOrder`), by place: where there are both fighters and bombers,
/// bombers and fighters in pairs, the side with more putting its extra in the middle (bombers) or after the first
/// pairs (fighters); else as they are.
#[must_use]
pub fn small_craft_order(classes: &[u8]) -> Vec<usize> {
    let fighters: Vec<usize> = (0..classes.len()).filter(|&at| classes[at] == 0).collect();
    let bombers: Vec<usize> = (0..classes.len()).filter(|&at| classes[at] == 1).collect();
    if fighters.is_empty() || bombers.is_empty() {
        return (0..classes.len()).collect();
    }
    let mut out = Vec::new();
    if fighters.len() < bombers.len() {
        let extra = (bombers.len() - fighters.len()) / 2;
        out.extend(&bombers[..extra]);
        for (at, &fighter) in fighters.iter().enumerate() {
            out.extend([bombers[extra + at], fighter]);
        }
        out.extend(&bombers[extra + fighters.len()..]);
    } else {
        let half = bombers.len() / 2;
        let extra = fighters.len() - bombers.len();
        for at in 0..half {
            out.extend([bombers[at], fighters[at]]);
        }
        out.extend(&fighters[half..half + extra]);
        for at in 0..bombers.len() - half {
            out.extend([bombers[half + at], fighters[half + extra + at]]);
        }
    }
    out
}

/// The size of a group of ships or squadrons (`groupSize`): twice the widest half length and beam among them, a
/// squadron's over its fighters at their offsets.
pub(crate) fn group_size(database: &Database, kinds: &[usize]) -> [f64; 3] {
    let (mut across, mut along) = (0.0, 0.0);
    for kind in kinds.iter().filter_map(|&kind| database.types.at(kind)) {
        let members = if kind.has("Space_Model_Name") { Vec::new() } else { kind.list("Squadron_Units") };
        if members.is_empty() {
            (along, across) = (max(along, EXTENT), max(across, EXTENT));
            continue;
        }
        let offsets = kind.tuples("Squadron_Offsets");
        let (mut x0, mut x1, mut y0, mut y1) = (0.0, 0.0, 0.0, 0.0);
        for (at, name) in members.iter().enumerate() {
            if database.object_type(name).is_none() {
                continue;
            }
            let offset = offsets.get(at).map(|offset| offset.iter().map(|value| js::parse_float(value)).collect());
            let offset: Vec<f64> = offset.unwrap_or_else(|| vec![0.0, 0.0]);
            let first = offset.first().copied().unwrap_or(f64::NAN);
            let second = offset.get(1).copied().filter(|&value| value != 0.0 && !value.is_nan()).unwrap_or(0.0);
            (x0, x1) = (min(x0, first - EXTENT), max(x1, first + EXTENT));
            (y0, y1) = (min(y0, second - EXTENT), max(y1, second + EXTENT));
        }
        along = max(along, (x1 - x0) / 2.0);
        across = max(across, (y1 - y0) / 2.0);
    }
    [across * 2.0, along * 2.0, 0.0]
}
