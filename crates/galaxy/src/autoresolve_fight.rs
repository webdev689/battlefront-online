//! Fighting an auto-resolved battle (`galacticautoresolve.js`'s `buckets`, `subtractForces`, `casualties`,
//! `overrunSide` and `resolveAutoBattle`): each side's power by the contrast table's categories, what each side's
//! units take from the other's, who wins, and who of each side lives.

use xml::Database;

use crate::autoresolve::{
    Combatant, Contrast, contrast_weight, mask, matches, single, special_combatant, type_mask, words,
};
use crate::forces::{ForceKind, force_kind};
use crate::strategic::{StrategicCache, strategic_power};

/// A side's power in a category of the contrast table, the first row its whole power (`buckets`' rows).
#[derive(Debug, Clone, PartialEq)]
pub struct Bucket {
    pub category: Option<String>,
    pub power: f64,
}

/// Who of a side lives, in the order found, and the type each station left stands as, by place in the side.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Survivors {
    pub alive: Vec<usize>,
    pub stations: Vec<(usize, usize)>,
}

/// An auto-resolved battle's result: the winner (0 the attacker), each side's power before and after, who lives, and,
/// where the battle was fought, whether the loser retreats and the loser's superweapon was destroyed.
#[derive(Debug, Clone, PartialEq)]
pub struct AutoBattle {
    pub winner: usize,
    pub initial: [Vec<Bucket>; 2],
    pub remaining: [Vec<Bucket>; 2],
    pub sides: [Survivors; 2],
    pub retreat: Option<bool>,
    pub superweapon_destroyed: Option<bool>,
}

/// How a battle is auto-resolved: in space or on land, the bomber the attacker calls on land, and what its survivors'
/// budgets are scaled by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoOptions {
    pub space: bool,
    pub bombardment: Option<usize>,
    pub scale: f64,
}

impl Default for AutoOptions {
    fn default() -> Self {
        Self { space: true, bombardment: None, scale: 1.0 }
    }
}

type Data<'a> = (&'a Database, &'a StrategicCache);

/// A side's power, whole and by each category of the contrast table its types are of first (`buckets`).
fn buckets((database, cache): Data<'_>, roster: &[Combatant], contrast: &Contrast) -> Vec<Bucket> {
    let mut out = vec![Bucket { category: None, power: 0.0 }];
    out.extend(contrast.iter().map(|(category, _)| Bucket { category: Some(category.clone()), power: 0.0 }));
    let mut add = |kind: usize, power: f64| {
        out[0].power += power;
        let row =
            (1..out.len()).find(|&row| matches(database, cache, kind, out[row].category.as_deref().unwrap_or("")));
        if let Some(row) = row {
            out[row].power += power;
        }
    };
    for unit in roster {
        for &kind in &unit.parts {
            add(kind, strategic_power(database, cache, kind));
        }
        for spawn in &unit.spawns {
            add(spawn.kind, single(strategic_power(database, cache, spawn.kind) * spawn.count));
        }
    }
    out
}

/// The bonuses a side's units' abilities give each category bit (`Unit_Strength_Category`, `Unit_Strength_Factor`):
/// the most any gives, its factor less 1.
fn bonuses(database: &Database, roster: &[Combatant]) -> [f64; 32] {
    let mut bonuses = [0.0; 32];
    for unit in roster {
        let first = |tag: &str| {
            database
                .types
                .at(unit.kind)
                .and_then(|object| object.list(tag).first().and_then(|name| database.object_type(name)))
        };
        let Some(object) =
            first("Company_Units").or_else(|| first("Squadron_Units")).or_else(|| database.types.at(unit.kind))
        else {
            continue;
        };
        for ability in object.sub("Abilities").iter().flat_map(|root| &root.children) {
            let categories = mask(database, &words(ability.val("Unit_Strength_Category").unwrap_or_default()));
            let bonus = single(ability.num("Unit_Strength_Factor").unwrap_or(1.0) - 1.0);
            for (bit, held) in bonuses.iter_mut().enumerate() {
                if categories & (1 << bit) != 0 {
                    *held = js::max(*held, bonus);
                }
            }
        }
    }
    bonuses
}

/// What a side's units take from the other's power (`subtractForces`): each unit, those that only attack first, by
/// its first spawn or part, strengthened by its side's best bonus for its categories, strikes the category it best
/// contrasts with, closest in power, at the contrast's weight; the whole power loses what it struck and what was left
/// of its blow, or all of it where it contrasts with none.
fn subtract_forces(
    (database, cache): Data<'_>,
    (roster, attack_only): (&[Combatant], &[usize]),
    initial: &[Bucket],
    contrast: &Contrast,
    scale: f64,
) -> Vec<Bucket> {
    let mut out = initial.to_vec();
    let bonuses = bonuses(database, roster);
    let strikers = attack_only.iter().map(|&kind| (kind, 1.0)).chain(roster.iter().filter_map(|unit| {
        unit.spawns
            .first()
            .map(|spawn| (spawn.kind, spawn.count))
            .or_else(|| unit.parts.first().map(|&kind| (kind, 1.0)))
    }));
    for (kind, count) in strikers {
        let original = single(single(strategic_power(database, cache, kind) * count) * scale);
        if !above(original, 0.0) {
            continue;
        }
        let mut factor = 0.0;
        let categories = type_mask(database, cache, kind);
        for (bit, &bonus) in bonuses.iter().enumerate() {
            if categories & (1 << bit) != 0 && bonus > factor {
                factor = single(bonus + 1.0);
            }
        }
        let power = single(original * if factor == 0.0 { 1.0 } else { factor });
        let (mut chosen, mut best, mut weight) = (0, 0.0, 0.0);
        for (row, bucket) in out.iter().enumerate().skip(1) {
            if !above(bucket.power, 0.0) {
                continue;
            }
            let list = contrast.iter().find(|(name, _)| Some(name) == bucket.category.as_ref()).map(|(_, list)| list);
            let weighed = contrast_weight(database, cache, kind, list);
            if !above(weighed, 0.0) {
                continue;
            }
            let (struck, held) = (original * weighed, bucket.power);
            let gap = (held - struck) / js::max(held, struck);
            let score = weighed * js::max(0.0, 1.0 - gap * gap);
            if score > best {
                best = score;
                chosen = row;
                weight = single(weighed);
            }
        }
        if chosen == 0 {
            out[0].power -= power;
            continue;
        }
        let blow = single(power * weight);
        let damage = js::min(single(out[chosen].power), blow);
        let remaining = single(single(1.0 - single(damage / blow)) * original);
        out[chosen].power -= damage;
        out[0].power -= single(damage + remaining);
    }
    out
}

/// Whether the first is above the second, neither being not a number.
fn above(first: f64, second: f64) -> bool {
    first.partial_cmp(&second) == Some(core::cmp::Ordering::Greater)
}

fn positive_total(rows: &[Bucket]) -> f64 {
    rows.iter().fold(0.0, |sum, row| sum + js::max(0.0, row.power))
}

/// The type a station falls back to (`downgrade`): the type named as its own but for its last letter one less, until
/// one whose power, by the allowance, fits the budget; none where the names loop or run out.
fn downgrade(
    database: &Database,
    cache: &StrategicCache,
    kind: usize,
    (budget, allowance): (f64, f64),
) -> Option<usize> {
    let budget = single(budget);
    let mut seen = Vec::new();
    let mut kind = Some(kind);
    while let Some(current) = kind {
        if !above(single(strategic_power(database, cache, current) * allowance), budget) {
            break;
        }
        if seen.contains(&current) {
            return None;
        }
        seen.push(current);
        let mut name: Vec<u16> =
            database.types.at(current).map(|object| object.name().encode_utf16().collect()).unwrap_or_default();
        let last = name.pop().map_or(0, |unit| unit.wrapping_sub(1));
        name.push(last);
        kind = database.object_type(&String::from_utf16_lossy(&name)).map(|object| object.place());
    }
    kind
}

/// What a battle's settings and side give a side's casualties.
struct Losses {
    budget: f64,
    won: bool,
    playable: bool,
    enemy_killer: bool,
    allowance: f64,
    transport_losses: f64,
}

/// Who of a side lives (`casualties`): its transports, heroes first, all where it won, else where it is playable
/// and has more than one, its share by AutoResolveTransportLosses; then its others, heroes and ground structures
/// first, else at random, each paying from the budget, by the allowance, what it spawns and is: a ground base lives
/// where it won; a superweapon where it won or, playable, the enemy has no killer; a station, where it won, as the
/// first type down from it that fits. A winner with none left keeps its weakest.
fn casualties(
    (database, cache): Data<'_>,
    roster: &[Combatant],
    mut losses: Losses,
    draw: &mut dyn FnMut() -> f64,
) -> Survivors {
    let mut out = Survivors::default();
    let live = |out: &mut Survivors, unit: usize| {
        if !out.alive.contains(&unit) {
            out.alive.push(unit);
        }
    };
    let station =
        |out: &mut Survivors, unit: usize, kind: usize| match out.stations.iter_mut().find(|(at, _)| *at == unit) {
            Some(entry) => entry.1 = kind,
            None => out.stations.push((unit, kind)),
        };
    let transports: Vec<usize> = (0..roster.len()).filter(|&unit| roster[unit].transport).collect();
    let mut pending: Vec<usize> = (0..roster.len()).filter(|&unit| !roster[unit].transport).collect();
    let mut quota = if losses.won {
        transports.len() as f64
    } else if losses.playable && transports.len() > 1 {
        (single(single(single(1.0 - losses.transport_losses) * transports.len() as f64) + 0.5)).floor()
    } else {
        0.0
    };
    let heroes = transports.iter().filter(|&&unit| roster[unit].hero);
    for &unit in heroes.chain(transports.iter().filter(|&&unit| !roster[unit].hero)) {
        if quota > 0.0 {
            live(&mut out, unit);
        }
        quota -= 1.0;
    }
    let smallest = (0..roster.len()).filter(|&unit| !roster[unit].transport && !roster[unit].ground_base).fold(
        None,
        |least: Option<usize>, unit| match least {
            Some(least) if !above(roster[least].power, roster[unit].power) => Some(least),
            _ => Some(unit),
        },
    );
    let structure = |unit: usize| {
        database.types.at(roster[unit].original).and_then(|object| force_kind(&object))
            == Some(ForceKind::GroundStructure)
    };
    while !pending.is_empty() {
        let first = pending.iter().position(|&unit| roster[unit].hero || structure(unit));
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a draw's place in the list")]
        let index = first.unwrap_or_else(|| (pending.len() - 1).min((draw() * pending.len() as f64).floor() as usize));
        let unit = pending.remove(index);
        let at = &roster[unit];
        if at.spawn_power != 0.0 && !at.spawn_power.is_nan() {
            losses.budget = js::max(0.0, losses.budget - at.spawn_power);
        }
        if at.ground_base {
            if losses.won {
                live(&mut out, unit);
            }
            continue;
        }
        if matches(database, cache, at.kind, "SUPER") {
            if losses.won || (losses.playable && !losses.enemy_killer) {
                live(&mut out, unit);
                if at.station {
                    station(&mut out, unit, at.original);
                }
            }
            continue;
        }
        if at.station {
            let kind = if losses.won {
                downgrade(database, cache, at.original, (losses.budget, losses.allowance))
            } else {
                None
            };
            if let Some(kind) = kind {
                live(&mut out, unit);
                station(&mut out, unit, kind);
                losses.budget = js::max(0.0, losses.budget - strategic_power(database, cache, kind));
            }
        } else if losses.budget - single(at.power * losses.allowance) > 0.0 {
            live(&mut out, unit);
            losses.budget = js::max(0.0, losses.budget - at.power);
        }
    }
    if losses.won
        && out.alive.is_empty()
        && let Some(smallest) = smallest
    {
        live(&mut out, smallest);
        if roster[smallest].station {
            station(&mut out, smallest, roster[smallest].original);
        }
    }
    out
}

fn overrun_multiple(database: &Database) -> f64 {
    single(database.constants().num("Overrun_Auto_Resolve_Multiple").unwrap_or(0.0))
}

/// The weaker side where it is overrun (`overrunSide`): where Overrun_Auto_Resolve_Multiple is above 0, the weaker
/// side's whole power by it is below the stronger's, and the weaker has no hero.
#[must_use]
pub fn overrun_side(
    data: Data<'_>,
    (attacker, defender): (&[Combatant], &[Combatant]),
    contrast: &Contrast,
) -> Option<usize> {
    let multiple = overrun_multiple(data.0);
    if !above(multiple, 0.0) {
        return None;
    }
    let raw = [buckets(data, attacker, contrast)[0].power, buckets(data, defender, contrast)[0].power];
    let weak = usize::from(!above(raw[1], raw[0]));
    let hero = [attacker, defender][weak].iter().any(|unit| unit.hero);
    (js::min(raw[0], raw[1]) * multiple < js::max(raw[0], raw[1]) && !hero).then_some(weak)
}

/// Auto-resolves a battle (`resolveAutoBattle`).
#[must_use]
pub fn resolve_auto_battle(
    data: Data<'_>,
    (attacker, defender): (&[Combatant], &[Combatant]),
    contrast: &Contrast,
    options: AutoOptions,
    draw: &mut dyn FnMut() -> f64,
) -> AutoBattle {
    let (database, cache) = data;
    let constants = database.constants();
    let allowance = single(constants.num("AutoResolveAttritionAllowanceFactor").unwrap_or(0.333_333));
    let transport_losses = single(constants.num("AutoResolveTransportLosses").unwrap_or(0.333_333));
    let initial = [buckets(data, attacker, contrast), buckets(data, defender, contrast)];
    let bombardment: Vec<usize> = options.bombardment.filter(|_| !options.space).into_iter().collect();
    let remaining = [
        subtract_forces(data, (defender, &[]), &initial[0], contrast, 1.0),
        subtract_forces(data, (attacker, &bombardment), &initial[1], contrast, 1.0),
    ];
    let rosters = [attacker, defender];
    let playable = rosters.map(|roster| {
        let owner = roster.first().and_then(|unit| unit.owner.as_deref());
        owner.and_then(|owner| database.faction(owner)).is_some_and(|faction| faction.bool("Is_Playable") == Some(true))
    });
    let totals = [positive_total(&remaining[0]), positive_total(&remaining[1])];
    let mut winner = usize::from(!above(totals[0], totals[1]));
    if totals[0] > 0.0 && totals[1] > 0.0 && playable[0] != playable[1] {
        winner = if playable[0] { 0 } else { 1 };
    }
    let special =
        rosters.map(|roster| roster.iter().map(|unit| special_combatant(database, cache, unit)).collect::<Vec<_>>());
    let supers = [0, 1].map(|side| special[side].iter().any(|(is_super, _)| *is_super));
    let killers = [0, 1].map(|side| special[side].iter().any(|(_, killer)| *killer));
    if initial[0][0].power <= 0.0 && initial[1][0].power <= 0.0 && options.space && !supers.iter().any(|&is| is) {
        let all = |roster: &[Combatant]| Survivors {
            alive: (0..roster.len()).collect(),
            stations: (0..roster.len())
                .filter(|&unit| roster[unit].station)
                .map(|unit| (unit, roster[unit].original))
                .collect(),
        };
        let winner = usize::from(attacker.len() <= defender.len());
        return AutoBattle {
            winner,
            initial,
            remaining,
            sides: [all(attacker), all(defender)],
            retreat: None,
            superweapon_destroyed: None,
        };
    }
    let raw = [initial[0][0].power, initial[1][0].power];
    let weak = usize::from(!above(raw[1], raw[0]));
    let multiple = overrun_multiple(database);
    let overrun = multiple > 0.0
        && js::min(raw[0], raw[1]) * multiple < js::max(raw[0], raw[1])
        && !rosters[weak].iter().any(|unit| unit.hero);
    let mut retreat = overrun;
    if overrun {
        winner = 1 - weak;
    }
    if supers[1] && !killers[0] {
        winner = 1;
        retreat = true;
    } else if supers[0] && !killers[1] {
        winner = 0;
        retreat = true;
    }
    let mut sides = [Survivors::default(), Survivors::default()];
    for side in [1, 0] {
        let won = side == winner;
        let name = format!(
            "{}{}",
            if overrun { "Retreat" } else { "" },
            if won { "AutoResolveWinnerAttrition" } else { "AutoResolveLoserAttrition" }
        );
        let fallback = match (overrun, won) {
            (true, true) => 0.5,
            (true, false) => 0.65,
            (false, true) => 0.75,
            (false, false) => 0.8,
        };
        let attrition = constants.num(&name).unwrap_or(fallback);
        let (now, before) = (remaining[side][0].power, initial[side][0].power);
        let budget = if !won && !playable[side] {
            0.0
        } else {
            single((now + (before - now) * single(1.0 - single(attrition))) * options.scale)
        };
        let losses = Losses {
            budget,
            won,
            playable: playable[side],
            enemy_killer: killers[1 - side],
            allowance,
            transport_losses,
        };
        sides[side] = casualties(data, rosters[side], losses, draw);
    }
    let superweapon_destroyed = supers[1 - winner] && killers[winner];
    AutoBattle {
        winner,
        initial,
        remaining,
        sides,
        retreat: Some(retreat),
        superweapon_destroyed: Some(superweapon_destroyed),
    }
}
