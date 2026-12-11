//! Planets' political control (`galacticpolitics.js`): who holds a planet by presence, the control a holder works
//! towards and how fast, the effects abilities put on it, and a planet changing hands.

use indexmap::IndexMap;
use js::{parse_int, trim};
use xml::{CampaignData, Database, Node, Object};

use crate::economy::adjust_credits;
use crate::owner::ship_owner;
use crate::record::{GalacticUnit, Galaxy, Planet, PoliticalEffect, given, key, text_or};
use crate::stats::planet_politics;

/// What holds a planet by presence, and by what (`presenceController`'s `by`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Base,
    Troops,
    Starbase,
    Production,
    Orbit,
    Residual,
    Leaning,
    Neutral,
}

/// The faction a planet's presence gives it, and by what.
#[derive(Debug, Clone, PartialEq)]
pub struct Claim {
    pub owner: Option<String>,
    pub by: Presence,
}

/// The control a planet's owner works towards, how slowly (1 normal), and whether it is kept from falling.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Goal {
    pub target: f64,
    pub rate: f64,
    pub protect: bool,
}

/// A planet that changed hands as politics stepped: its place, its owner before, and the presence that took it.
#[derive(Debug, Clone, PartialEq)]
pub struct Capture {
    pub planet: usize,
    pub old: Option<String>,
    pub by: Presence,
}

fn number_or(object: &Object<'_>, key: &str, default: f64) -> f64 {
    object.num(key).unwrap_or(default)
}

fn same(a: Option<&str>, b: Option<&str>) -> bool {
    key(a) == key(b)
}

/// A type's abilities of a tag, each Abilities block's in turn.
fn abilities<'a>(object: Option<Object<'a>>, tag: &str) -> Vec<&'a Node> {
    object.map(|object| object.sub("Abilities").iter().flat_map(|block| block.all(tag)).collect()).unwrap_or_default()
}

fn max_control(database: &Database) -> f64 {
    number_or(&database.constants(), "MaximumPoliticalControl", 5.0)
}

/// How slowly control moves for an owner aligned with the planet's Force or against it (`aligned`).
fn aligned(database: &Database, owner: Option<&str>, kind: &Object<'_>) -> f64 {
    let faction = given(owner).and_then(|owner| database.faction(owner));
    let alignment = faction.map(|faction| text_or(&faction, "Force_Alignment", "Neutral").to_uppercase());
    let strength = number_or(kind, "Force_Strength", 0.0);
    let Some(alignment) = alignment.filter(|alignment| !alignment.is_empty() && alignment != "NEUTRAL") else {
        return 1.0;
    };
    if strength <= 0.0 {
        return 1.0;
    }
    let constants = database.constants();
    if alignment == text_or(kind, "The_Force", "Neutral").to_uppercase() {
        1.0 - strength * number_or(&constants, "MaxInfluenceTransitionAlignmentBonus", 0.5)
    } else {
        1.0 + strength * number_or(&constants, "MaxInfluenceTransitionAlignmentPenalty", 0.5)
    }
}

/// The types of an owner's presence at a planet: its structures and garrison, its station, its ships in orbit.
fn presence(galaxy: &Galaxy, planet: &Planet, owner: Option<&str>, orbit: &[usize]) -> Vec<usize> {
    let mut out = Vec::new();
    let units = planet.ground_structures.iter().chain(&planet.orbital_structures).chain(&planet.garrison);
    out.extend(units.filter(|unit| same(unit.owner.as_deref(), owner)).map(|unit| unit.kind));
    if let Some(station) = planet.station
        && same(given(planet.station_owner.as_deref()).or(planet.owner.as_deref()), owner)
    {
        out.push(station);
    }
    for fleet in orbit.iter().map(|&place| &galaxy.fleets[place]) {
        if same(fleet.owner.as_deref(), owner) {
            out.extend(fleet.units.iter().map(|unit| unit.carries.unwrap_or(unit.kind)));
        }
    }
    out
}

fn live(units: &[GalacticUnit]) -> Option<&GalacticUnit> {
    units.iter().find(|unit| !unit.dead)
}

/// Whether a planet's surface can be reached: not destroyed, and Planet_Surface_Accessible not no (`surfaceReachable`).
#[must_use]
pub fn surface_reachable(database: &Database, planet: &Planet) -> bool {
    !planet.destroyed
        && database.types.at(planet.kind).is_none_or(|kind| kind.bool("Planet_Surface_Accessible") != Some(false))
}

/// Whether a planet type keeps its owner's influence with nothing there (`retainsResidualInfluence`): unless it says
/// not.
#[must_use]
pub fn retains_residual_influence(kind: &Object<'_>) -> bool {
    kind.bool("Planet_Retains_Residual_Influence") != Some(false)
}

/// Who holds a planet by presence (`presenceController`): the owner of its first live ground structure, else of its
/// first live company, else its station's where it stands, else whoever queued its first space or ground production,
/// else on a planet whose surface cannot be reached the first fleet in orbit with an owner and a live unit, else its
/// owner where it keeps influence, else the faction it leans to, else the neutral faction.
#[must_use]
pub fn presence_controller(galaxy: &Galaxy, database: &Database, planet: &Planet, orbit: &[usize]) -> Claim {
    let claim = |owner: Option<&str>, by| Claim { owner: owner.map(str::to_owned), by };
    if let Some(base) = live(&planet.ground_structures) {
        return claim(base.owner.as_deref(), Presence::Base);
    }
    if let Some(troop) = live(&planet.garrison) {
        return claim(troop.owner.as_deref(), Presence::Troops);
    }
    if planet.station.is_some() && planet.space_level > 0.0 {
        return claim(given(planet.station_owner.as_deref()).or(planet.owner.as_deref()), Presence::Starbase);
    }
    for queue in [&planet.production.space, &planet.production.ground] {
        if let Some(owner) = queue.first().and_then(|item| given(item.owner.as_deref())) {
            return claim(Some(owner), Presence::Production);
        }
    }
    if !surface_reachable(database, planet) {
        for fleet in orbit.iter().map(|&place| &galaxy.fleets[place]) {
            if let Some(owner) = given(fleet.owner.as_deref())
                && live(&fleet.units).is_some()
            {
                return claim(Some(owner), Presence::Orbit);
            }
        }
    }
    let kind = database.types.at(planet.kind);
    if !planet.destroyed
        && kind.is_none_or(|kind| retains_residual_influence(&kind))
        && let Some(owner) = given(planet.owner.as_deref())
    {
        return claim(Some(owner), Presence::Residual);
    }
    let leaning = js::max(0.0, js::min(5.0, planet_politics(database, planet)));
    let faction = kind.and_then(|kind| database.faction(trim(kind.str("Political_Faction"))));
    if leaning > 0.0
        && let Some(faction) = faction
    {
        return claim(Some(faction.name()), Presence::Leaning);
    }
    let neutral = database.factions.iter().find(|faction| faction.bool("Is_Neutral") == Some(true));
    claim(neutral.map(|faction| faction.name()), Presence::Neutral)
}

fn strictly_yes(value: Option<&str>) -> bool {
    let value = trim(value.unwrap_or(""));
    ["yes", "true", "1"].iter().any(|word| value.eq_ignore_ascii_case(word))
}

fn ground_activated(ability: &Node) -> bool {
    trim(ability.val("Activation_Style").unwrap_or("")).eq_ignore_ascii_case("ground_activated")
}

/// The most control a faction may hold of a planet of a type (`factionPoliticalMax`): its row of
/// Planet_Max_Political_Control_For_Faction, as a whole number or 0, else 5.
#[must_use]
pub fn faction_political_max(kind: &Object<'_>, owner: Option<&str>) -> f64 {
    for row in kind.tuples("Planet_Max_Political_Control_For_Faction") {
        if same(Some(row[0]), owner) {
            let most = parse_int(row.get(1).copied().unwrap_or(""));
            return if most.is_nan() || most == 0.0 { 0.0 } else { most };
        }
    }
    5.0
}

/// A planet's effects from abilities still in force, those run out let go (`politicalEffects`).
pub fn political_effects(galaxy: &mut Galaxy, planet: usize) -> &mut Vec<PoliticalEffect> {
    let now = if galaxy.time.is_nan() { 0.0 } else { galaxy.time };
    let effects = &mut galaxy.planets[planet].political_effects;
    effects.retain(|effect| effect.until < 0.0 || effect.until >= now);
    effects
}

/// The effects heroes at a planet bring by themselves (`automaticEffects`): each live company in its garrison and unit
/// in orbit, and the members its type names, with Political Control Bonus abilities on for the planet's owner (group
/// 3) and Sabotage Political Control abilities on against it (group 14), neither ground activated.
fn automatic_effects(galaxy: &Galaxy, database: &Database, planet: usize, orbit: &[usize]) -> Vec<PoliticalEffect> {
    let at = &galaxy.planets[planet];
    let mut heroes: Vec<(Option<&str>, usize)> = Vec::new();
    heroes.extend(
        at.garrison
            .iter()
            .filter(|unit| !unit.dead)
            .map(|unit| (unit.owner.as_deref(), unit.carries.unwrap_or(unit.kind))),
    );
    for fleet in orbit.iter().map(|&place| &galaxy.fleets[place]) {
        let live = fleet.units.iter().filter(|unit| !unit.dead);
        heroes.extend(live.map(|unit| (fleet.owner.as_deref(), unit.carries.unwrap_or(unit.kind))));
    }
    let mut out = Vec::new();
    for (owner, kind) in heroes {
        let Some(object) = database.types.at(kind) else { continue };
        let members = object.list("Company_Units").into_iter().filter_map(|name| database.object_type(name));
        for member in std::iter::once(object).chain(members) {
            let source = |ability: &Node| {
                key(Some(ability.attr("Name").filter(|name| !name.is_empty()).unwrap_or(member.name())))
            };
            let on = |ability: &&Node| {
                strictly_yes(Some(ability.val("Initially_Enabled").unwrap_or("Yes"))) && !ground_activated(ability)
            };
            let ours = same(owner, at.owner.as_deref());
            for ability in abilities(Some(member), "Political_Control_Bonus_Ability").into_iter().filter(on) {
                if ours {
                    let value = ability.num("Political_Change").unwrap_or(1.0);
                    out.push(PoliticalEffect { group: 3, value, until: 0.0, source: source(ability) });
                }
            }
            for ability in abilities(Some(member), "Sabotage_Political_Control_Ability").into_iter().filter(on) {
                if !ours {
                    let value = -js::max(1.0, ability.num("Political_Change").unwrap_or(1.0));
                    out.push(PoliticalEffect { group: 14, value, until: 0.0, source: source(ability) });
                }
            }
        }
    }
    out
}

/// The strongest effect on a planet of each group, in the order groups first come (`politicalGroups`).
pub fn political_groups(
    galaxy: &mut Galaxy,
    database: &Database,
    planet: usize,
    orbit: &[usize],
) -> IndexMap<i32, f64> {
    let mut groups: IndexMap<i32, f64> = IndexMap::new();
    let lasting = political_effects(galaxy, planet).clone();
    for effect in lasting.into_iter().chain(automatic_effects(galaxy, database, planet, orbit)) {
        let strongest = groups.get(&effect.group).copied().unwrap_or(f64::NEG_INFINITY);
        groups.insert(effect.group, js::max(strongest, effect.value));
    }
    groups
}

/// Puts an ability's effect on a planet (`addPoliticalEffect`): its Political_Change, against the planet at least 1,
/// for its Change_Duration_In_Seconds or for good, in place of the same group's from the same source (the ability's
/// name, or its user's type's), so the planet is looked at again. A second sabotage is refused.
pub fn add_political_effect(
    galaxy: &mut Galaxy,
    database: &Database,
    planet: usize,
    ability: &Node,
    actor: Option<usize>,
    (group, sign): (i32, f64),
) -> bool {
    let now = if galaxy.time.is_nan() { 0.0 } else { galaxy.time };
    let effects = political_effects(galaxy, planet);
    if group == 14 && effects.iter().any(|effect| effect.group == 14) {
        return false;
    }
    let change = ability.num("Political_Change").unwrap_or(1.0);
    let value = if sign < 0.0 { -js::max(1.0, change) } else { change };
    let duration = ability.num("Change_Duration_In_Seconds").unwrap_or(-1.0);
    let actor_name = actor.and_then(|kind| database.types.at(kind)).map(|object| object.name());
    let source = key(ability.attr("Name").filter(|name| !name.is_empty()).or(actor_name));
    let until = if duration > 0.0 { now + duration } else { -1.0 };
    match effects.iter_mut().find(|effect| effect.group == group && effect.source == source) {
        Some(old) => {
            old.value = value;
            old.until = until;
        }
        None => effects.push(PoliticalEffect { group, value, until, source }),
    }
    galaxy.planets[planet].political_checked = Some(-1.0);
    true
}

/// The control a planet's owner works towards, how slowly, and whether it is kept from falling (`politicalGoal`).
/// `by` is what holds it by presence, where known: a holder by presence, or else a faction not neutral, is held to at
/// least 1, and to at most its faction's most.
pub fn political_goal(
    galaxy: &mut Galaxy,
    data: (&Database, &CampaignData),
    planet: usize,
    orbit: &[usize],
    by: Option<Presence>,
) -> Goal {
    let (database, campaign) = data;
    let at = &galaxy.planets[planet];
    let owner = at.owner.clone();
    let owner = owner.as_deref();
    let neutral = given(owner)
        .and_then(|owner| database.faction(owner))
        .is_some_and(|faction| faction.bool("Is_Neutral") == Some(true));
    let have = match by {
        Some(by) => !matches!(by, Presence::Leaning | Presence::Neutral),
        None => given(owner).is_some() && !neutral,
    };
    if given(owner).is_none() {
        return Goal { target: 0.0, rate: 1.0, protect: false };
    }
    let Some(kind) = database.types.at(at.kind) else { return Goal { target: 0.0, rate: 1.0, protect: false } };
    let here = presence(galaxy, at, owner, orbit);
    let top = max_control(database);
    let type_politics = js::max(0.0, js::min(top, planet_politics(database, at)));
    let faction = trim(kind.str("Political_Faction"));
    let mut sum = if !faction.is_empty() && !same(Some(faction), owner) { -type_politics } else { type_politics };
    let mut ships = 0.0;
    for fleet in orbit.iter().map(|&place| &galaxy.fleets[place]) {
        for unit in &fleet.units {
            let value = database
                .types
                .at(unit.carries.unwrap_or(unit.kind))
                .map_or(0.0, |kind| number_or(&kind, "Political_Control", 0.0));
            ships += if same(ship_owner(unit, fleet), owner) { value } else { -value };
        }
    }
    let ours = |unit: &&GalacticUnit| same(unit.owner.as_deref(), owner);
    #[expect(clippy::cast_precision_loss, reason = "a planet's structures are far fewer than 2^52")]
    let structures = at.ground_structures.iter().filter(ours).count() as f64;
    let station_holder = given(at.station_owner.as_deref()).or(at.owner.as_deref());
    let station = if at.station.is_some() && same(station_holder, owner) { or_zero(at.space_level) } else { 0.0 };
    let flag = |held: bool| if held { 1.0 } else { 0.0 };
    let level = [
        js::min(5.0, structures),
        flag(at.garrison.iter().any(|unit| ours(&unit))),
        station,
        flag(by == Some(Presence::Orbit)),
        flag(ships > 0.0),
        flag(by == Some(Presence::Residual)),
    ]
    .into_iter()
    .fold(f64::NEG_INFINITY, js::max);
    sum += level + if ships < 0.0 { -1.0 } else { 0.0 };
    for unit in at.ground_structures.iter().chain(&at.orbital_structures).filter(ours) {
        sum += database.types.at(unit.kind).map_or(0.0, |kind| number_or(&kind, "Political_Control", 0.0));
    }
    for route in &galaxy.routes {
        if route.a != at.index && route.b != at.index {
            continue;
        }
        let gain = campaign.routes.at(route.kind).map_or(0.0, |kind| number_or(&kind, "Political_Control_Gain", 0.0));
        if gain == 0.0 {
            continue;
        }
        let other = &galaxy.planets[if route.a == at.index { route.b } else { route.a }];
        if at.political_value.unwrap_or(top) >= 1.0
            && other.political_value.unwrap_or(top) >= 1.0
            && same(other.owner.as_deref(), owner)
        {
            sum += gain;
        }
    }
    let rate = aligned(database, owner, &kind);
    let floor = if have { 1.0 } else { 0.0 };
    let mut ceiling = if have { faction_political_max(&kind, owner) } else { 5.0 };
    for value in political_groups(galaxy, database, planet, orbit).values() {
        sum += value;
    }
    if ceiling < floor {
        ceiling = 5.0;
    }
    let target = js::max(floor, js::min(ceiling, sum));
    let mut protect = false;
    let mut by_category: Vec<(f64, f64)> = Vec::new();
    for kind in here {
        for ability in abilities(database.types.at(kind), "Political_Transition_Bonus_Ability") {
            let category = ability.num("Stacking_Category").unwrap_or(0.0);
            let reduction = ability.num("Time_Reduction_Percentage").unwrap_or(1.0);
            match by_category.iter_mut().find(|(known, _)| *known == category) {
                Some((_, least)) => *least = js::min(*least, reduction),
                None => by_category.push((category, js::min(f64::INFINITY, reduction))),
            }
        }
        protect |= !abilities(database.types.at(kind), "Political_Control_Protection_Ability").is_empty();
    }
    let rate = by_category.iter().fold(rate, |rate, (_, reduction)| rate * reduction);
    Goal { target, rate, protect }
}

fn or_zero(value: f64) -> f64 {
    if value.is_nan() { 0.0 } else { value }
}

/// A planet taken: its control starts again from nothing (`politicalFlip`).
pub fn political_flip(planet: &mut Planet) {
    planet.political_value = Some(0.0);
    planet.political_checked = Some(-1.0);
}

/// What `change_controller` did: the owner before, whether it changed, and the credits its taker was paid.
#[derive(Debug, Clone, PartialEq)]
pub struct Handover {
    pub old: Option<String>,
    pub changed: bool,
    pub bonus: f64,
}

/// Gives a planet to a faction (`changeController`), unless it holds it, named in any case: its structures left from
/// battles that are not the faction's go, its political holders are forgotten and its control starts again. Where
/// `reward`, as the reference does when it is given the galaxy, a playable faction is paid the planet's
/// Planet_Capture_Bonus_Reward the first time it takes the planet. The turn tells the story and the players.
pub fn change_controller(
    galaxy: &mut Galaxy,
    database: &Database,
    planet: usize,
    faction: &str,
    reward: bool,
) -> Handover {
    let at = &mut galaxy.planets[planet];
    let old = at.owner.clone();
    if same(old.as_deref(), Some(faction)) {
        return Handover { old, changed: false, bonus: 0.0 };
    }
    at.owner = Some(faction.to_owned());
    at.tactical_structures.retain(|unit| unit.owner.as_deref() == Some(faction));
    at.political_owner = None;
    at.political_target_owner = None;
    political_flip(at);
    let bonus = if reward { capture_bonus(galaxy, database, planet, faction) } else { 0.0 };
    Handover { old, changed: true, bonus }
}

fn capture_bonus(galaxy: &mut Galaxy, database: &Database, planet: usize, faction: &str) -> f64 {
    let Some(player) = galaxy.players.iter().position(|player| player.faction == faction) else { return 0.0 };
    if database.faction(faction).is_none_or(|faction| faction.bool("Is_Playable") != Some(true)) {
        return 0.0;
    }
    let Some(kind) = database.types.at(galaxy.planets[planet].kind) else { return 0.0 };
    let rewarded = &mut galaxy.players[player].capture_rewards;
    if rewarded.iter().any(|name| name == kind.name()) {
        return 0.0;
    }
    rewarded.push(kind.name().to_owned());
    let amount = number_or(&kind, "Planet_Capture_Bonus_Reward", 0.0).trunc();
    if amount != 0.0 {
        adjust_credits(galaxy, database, faction, amount);
    }
    amount
}

/// Whether a planet's holder holds it politically: control above 0, or none yet (`politicallyHeld`).
#[must_use]
pub fn politically_held(planet: &Planet) -> bool {
    planet.political_value.unwrap_or(1.0) > 0.0
}

/// Politics' step (`stepPolitics`): each planet not in the background is looked at again every quarter second (or
/// when something asked, or time ran back): whoever holds it by presence takes it, at once where politics has not
/// yet run there, else as a capture; and its owner's goal is set, control starting there. Then control moves towards
/// the goal by `seconds` over Political_Control_Change_Time_Seconds (7 where none) times its rate, unless protected
/// from falling. The planets captured, in order.
pub fn step_politics(galaxy: &mut Galaxy, data: (&Database, &CampaignData), seconds: f64) -> Vec<Capture> {
    let mut captured = Vec::new();
    step_politics_with(galaxy, data, seconds, &mut |_, capture| captured.push(capture.clone()));
    captured
}

fn orbits_of(galaxy: &Galaxy) -> IndexMap<usize, Vec<usize>> {
    let mut orbits: IndexMap<usize, Vec<usize>> = IndexMap::new();
    for (place, fleet) in galaxy.fleets.iter().enumerate() {
        if let Ok(planet) = usize::try_from(fleet.planet)
            && fleet.leg.is_none()
            && !fleet.units.is_empty()
        {
            orbits.entry(planet).or_default().push(place);
        }
    }
    orbits
}

/// Politics' step as [`step_politics`], each capture told to `listener` as it happens (the `captured` callback). The
/// fleets in orbit are found again after it, as it may merge them.
pub fn step_politics_with(
    galaxy: &mut Galaxy,
    data: (&Database, &CampaignData),
    seconds: f64,
    listener: &mut dyn FnMut(&mut Galaxy, &Capture),
) {
    let database = data.0;
    if seconds.is_nan() || seconds <= 0.0 {
        return;
    }
    let top = max_control(database);
    let change = js::max(1e-3, number_or(&database.constants(), "Political_Control_Change_Time_Seconds", 7.0));
    let now = or_zero(galaxy.time);
    let mut orbits = orbits_of(galaxy);
    for planet in 0..galaxy.planets.len() {
        if galaxy.planets[planet].background {
            continue;
        }
        let checked = galaxy.planets[planet].political_checked;
        let due = checked.is_none_or(|checked| checked < 0.0 || now - checked >= 0.25 || now < checked);
        if due {
            let index = galaxy.planets[planet].index;
            let mut orbit = orbits.get(&index).cloned().unwrap_or_default();
            let claim = presence_controller(galaxy, database, &galaxy.planets[planet], &orbit);
            let at = &galaxy.planets[planet];
            if let Some(owner) = given(claim.owner.as_deref())
                && !same(Some(owner), at.owner.as_deref())
            {
                if at.political_value.is_none() {
                    galaxy.planets[planet].owner = Some(owner.to_owned());
                } else {
                    let handover = change_controller(galaxy, database, planet, owner, true);
                    listener(galaxy, &Capture { planet, old: handover.old, by: claim.by });
                    orbits = orbits_of(galaxy);
                    orbit = orbits.get(&index).cloned().unwrap_or_default();
                }
            }
            if given(galaxy.planets[planet].owner.as_deref()).is_none() {
                continue;
            }
            let goal = political_goal(galaxy, data, planet, &orbit, Some(claim.by));
            let at = &mut galaxy.planets[planet];
            at.political_target = Some(js::min(top, goal.target));
            at.political_rate = Some(goal.rate);
            at.political_protected = goal.protect;
            at.political_checked = Some(now);
            if at.political_value.is_none() {
                at.political_value = at.political_target;
            }
        }
        let at = &mut galaxy.planets[planet];
        let (value, target) = (at.political_value.unwrap_or(f64::NAN), at.political_target.unwrap_or(f64::NAN));
        if at.political_value.is_none() && at.political_target.is_none() || value == target {
            continue;
        }
        if at.political_protected && target < value {
            continue;
        }
        let step = seconds / js::max(1e-6, at.political_rate.unwrap_or(f64::NAN) * change);
        at.political_value =
            Some(if value < target { js::min(target, value + step) } else { js::max(target, value - step) });
    }
}
