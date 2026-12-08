//! A space unit's abilities as its type gives them (`abilities.js`'s `parseAbilities` and `autoSpecials`): what each
//! does, at what, for how long and how far. Its icon, sounds, owner particles and text are the client's, read from
//! the same elements ([[Space]]).

use js::trim;
use xml::{Database, Node, Object};

/// What an ability is aimed at: nothing (its owner, or no one), a point, or a unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    None,
    Point,
    Unit,
}

/// An ability as a type gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Ability<'a> {
    /// Its Type, in capitals.
    pub kind: String,
    /// Each modifier it multiplies, in capitals, and by how much, in the order first written; a repeat keeps its
    /// place and takes the later value.
    pub mods: Vec<(String, f64)>,
    /// Whether a Mod_Flag turns diminishing firepower off for its targets.
    pub no_diminish: bool,
    /// The element it is read from: a Unit_Ability, or an automatic Laser_Defense_Ability.
    pub node: &'a Node,
    /// The type's ability its GUI_Activated_Ability_Name names, which some kinds read more from.
    pub spec: Option<&'a Node>,
    /// The projectile it sets off on its owner, for a kind with no handler of its own.
    pub blast: Option<Object<'a>>,
    pub target: Target,
    pub duration: f64,
    pub must_buy: bool,
    /// Its GUI_Activated_Ability_Name, trimmed.
    pub gui: &'a str,
    pub recharge: f64,
    pub by_default: bool,
    pub toggle: bool,
    pub range: f64,
    pub immobile: bool,
    pub autofire: bool,
    /// Whether it is one of the type's automatic abilities, always on.
    pub passive: bool,
}

/// The kinds aimed at a point or a unit; any other is aimed at nothing.
const TARGETS: [(&str, Target); 13] = [
    ("BARRAGE", Target::Point),
    ("CLUSTER_BOMB", Target::Point),
    ("FOW_REVEAL_PING", Target::Point),
    ("WEAKEN_ENEMY", Target::Point),
    ("BUZZ_DROIDS", Target::Point),
    ("CONCENTRATE_FIRE", Target::Unit),
    ("CORRUPT_SYSTEMS", Target::Unit),
    ("ENERGY_WEAPON", Target::Unit),
    ("ION_CANNON_SHOT", Target::Unit),
    ("LEECH_SHIELDS", Target::Unit),
    ("TRACTOR_BEAM", Target::Unit),
    ("LUCKY_SHOT", Target::Unit),
    ("SUPER_LASER", Target::Unit),
];

/// The kinds that act on their owner (the reference's `SELF`).
const ON_OWNER: [&str; 13] = [
    "SWAP_WEAPONS",
    "HUNT",
    "BLAST",
    "HARMONIC_BOMB",
    "INTERDICT",
    "LASER_DEFENSE",
    "LURE",
    "MISSILE_SHIELD",
    "SELF_DESTRUCT",
    "SENSOR_JAMMING",
    "STEALTH",
    "FULL_SALVO",
    "DEPLOY_SQUAD",
];

/// The kinds switched on and off.
const TOGGLES: [&str; 6] = ["HUNT", "SPOILER_LOCK", "INTERDICT", "LURE", "MISSILE_SHIELD", "SWAP_WEAPONS"];

const AUTOMATIC_STYLES: [&str; 4] = ["GLOBAL_AUTOMATIC", "COMBAT_AUTOMATIC", "SPACE_AUTOMATIC", "SKIRMISH_AUTOMATIC"];

fn value<'a>(node: &'a Node, tag: &str) -> &'a str {
    node.val(tag).unwrap_or("")
}

/// Whether a value is one of some words, in any case.
fn says(node: &Node, tag: &str, words: &[&str]) -> bool {
    let text = value(node, tag);
    words.iter().any(|word| text.eq_ignore_ascii_case(word))
}

fn on_owner(kind: &str) -> bool {
    ON_OWNER.contains(&kind)
}

/// The ability of the type's Abilities, its own or any parent's, that a name names, trimmed and in any case.
fn named_spec<'a>(object: &Object<'a>, name: &str) -> Option<&'a Node> {
    let name = trim(name).to_uppercase();
    if name.is_empty() {
        return None;
    }
    let mut holder = Some(*object);
    while let Some(found) = holder {
        let mut abilities = found.record().own_blocks("Abilities").iter().flat_map(|block| &block.children);
        let named = |ability: &&Node| trim(ability.attr("Name").unwrap_or("")).to_uppercase() == name;
        if let Some(ability) = abilities.find(named) {
            return Some(ability);
        }
        holder = found.parent();
    }
    None
}

/// The projectile a kind with no handler of its own sets off on its owner (`blastOf`): its Spawned_Object_Type,
/// where that is a projectile.
fn blast_of<'a>(database: &'a Database, node: &Node, kind: &str, target: Target) -> Option<Object<'a>> {
    if target != Target::None || (on_owner(kind) && kind != "HARMONIC_BOMB") {
        return None;
    }
    let object = database.object_type(value(node, "Spawned_Object_Type"))?;
    object.tag().eq_ignore_ascii_case("projectile").then_some(object)
}

/// Each Mod_Multiplier's modifier and number, where it names one and the number is finite.
fn multipliers(node: &Node) -> Vec<(String, f64)> {
    let mut mods: Vec<(String, f64)> = Vec::new();
    for multiplier in node.all("Mod_Multiplier") {
        let mut parts = multiplier.text.split(',').map(trim);
        let name = parts.next().unwrap_or("");
        let Some(number) = parts.next().map(js::parse_float).and_then(js::finite) else { continue };
        if name.is_empty() {
            continue;
        }
        let name = name.to_uppercase();
        match mods.iter_mut().find(|(named, _)| *named == name) {
            Some(found) => found.1 = number,
            None => mods.push((name, number)),
        }
    }
    mods
}

/// Whether a Mod_Flag turns diminishing firepower for targets off: the flag named, with no yes after it.
fn no_diminish(node: &Node) -> bool {
    node.all("Mod_Flag").any(|flag| {
        let mut parts = flag.text.split(',');
        let name = trim(parts.next().unwrap_or(""));
        let setting = trim(parts.next().unwrap_or(""));
        let named = ["ALLOW_TARGET_DIMINISHING_FIREPOWER", "ALLOW_TARGET_DIMINISHING_FIREPOWER_FLAG"]
            .iter()
            .any(|flag_name| name.eq_ignore_ascii_case(flag_name));
        named && !["yes", "true", "1"].iter().any(|word| setting.eq_ignore_ascii_case(word))
    })
}

/// How long a kind lasts once started, from its Expiration_Seconds or what its spec gives.
fn duration(node: &Node, kind: &str, spec_number: impl Fn(&str, f64) -> f64) -> f64 {
    let seconds = node.num("Expiration_Seconds").unwrap_or(0.0);
    match kind {
        "BLAST" => spec_number("Charge_Up_Seconds", 5.0) + 3.0,
        "LASER_DEFENSE" => spec_number("Defense_Duration_In_Secs", 30.0),
        "LEECH_SHIELDS" => spec_number("Duration_In_Secs", 25.0),
        "CORRUPT_SYSTEMS" | "LUCKY_SHOT" | "DEPLOY_SQUAD" => 0.0,
        "TRACTOR_BEAM" => 20.0,
        "FULL_SALVO" if seconds == 0.0 => 7.0,
        "SELF_DESTRUCT" if seconds == 0.0 => 3.5,
        "SUPER_LASER" => spec_number("Fire_Frame", 60.0) / 30.0 + if seconds == 0.0 { 2.0 } else { seconds },
        _ => seconds,
    }
}

/// The type's abilities, one of each kind (`parseAbilities`): every Unit_Ability that modifies, aims, acts on its
/// owner or sets off a projectile. A type takes its parent's Unit_Abilities_Data where it has none.
#[must_use]
pub fn abilities<'a>(database: &'a Database, object: &Object<'a>) -> Vec<Ability<'a>> {
    let mut found: Vec<Ability<'a>> = Vec::new();
    for node in object.sub("Unit_Abilities_Data").iter().flat_map(|block| block.all("Unit_Ability")) {
        let kind = value(node, "Type").to_uppercase();
        if kind.is_empty() || found.iter().any(|ability| ability.kind == kind) {
            continue;
        }
        let mods = multipliers(node);
        let target = TARGETS.iter().find(|(named, _)| *named == kind).map_or(Target::None, |&(_, target)| target);
        let blast = blast_of(database, node, &kind, target);
        if mods.is_empty() && target == Target::None && !on_owner(&kind) && blast.is_none() {
            continue;
        }
        let gui = value(node, "GUI_Activated_Ability_Name");
        let spec = named_spec(object, gui);
        let spec_number = |tag: &str, default: f64| spec.and_then(|spec| spec.num(tag)).unwrap_or(default);
        let duration = duration(node, &kind, spec_number);
        let lucky = kind == "LUCKY_SHOT";
        let shot = lucky.then(|| database.object_type(value(node, "Projectile_Types_Override"))).flatten();
        let reach = match kind.as_str() {
            "ION_CANNON_SHOT" | "BUZZ_DROIDS" => 700.0,
            _ => 0.0,
        };
        let flight = shot.map_or(0.0, |shot| shot.num("Projectile_Max_Flight_Distance").unwrap_or(1800.0) * 0.9);
        let ranges = [spec_number("Activation_Max_Range", 0.0), node.num("Effective_Radius").unwrap_or(0.0), reach];
        let yes = ["yes", "true", "1"];
        let toggle = TOGGLES.contains(&kind.as_str())
            || (!mods.is_empty() && duration == 0.0 && target == Target::None && !on_owner(&kind) && blast.is_none());
        found.push(Ability {
            kind,
            mods,
            no_diminish: no_diminish(node),
            node,
            spec,
            blast,
            target,
            duration,
            must_buy: says(node, "Must_Be_Bought_On_Black_Market", &yes)
                || spec.is_some_and(|spec| says(spec, "Must_Be_Bought_On_Black_Market", &yes)),
            gui,
            recharge: node.num("Recharge_Seconds").unwrap_or(0.0),
            by_default: says(node, "Active_By_Default", &yes),
            toggle,
            range: ranges.into_iter().find(|&range| range != 0.0).unwrap_or(flight),
            immobile: says(node, "Disable_Movement", &["yes", "true"]),
            autofire: says(node, "Supports_Autofire", &["yes", "true"]),
            passive: false,
        });
    }
    found
}

/// The type's automatic laser defences (`autoSpecials`): each Laser_Defense_Ability of its Abilities in an
/// automatic style, not switched off at the start, and not named by any Unit_Ability's GUI_Activated_Ability_Name
/// (a Unit_Ability that names none passes over every one with no name).
#[must_use]
pub fn automatic_abilities<'a>(object: &Object<'a>) -> Vec<Ability<'a>> {
    let unit_abilities = object.sub("Unit_Abilities_Data").iter().flat_map(|block| block.all("Unit_Ability"));
    let named: Vec<&str> = unit_abilities.map(|node| value(node, "GUI_Activated_Ability_Name")).collect();
    let specs = object.sub("Abilities").iter().flat_map(|block| block.all("Laser_Defense_Ability"));
    let automatic = |spec: &&Node| {
        AUTOMATIC_STYLES.iter().any(|style| value(spec, "Activation_Style").eq_ignore_ascii_case(style))
            && !named.contains(&trim(spec.attr("Name").unwrap_or("")))
            && !says(spec, "Initially_Enabled", &["no", "false", "0"])
    };
    let ability = |spec: &'a Node| Ability {
        kind: "LASER_DEFENSE".to_owned(),
        mods: Vec::new(),
        no_diminish: false,
        node: spec,
        spec: Some(spec),
        blast: None,
        target: Target::None,
        duration: spec.num("Defense_Duration_In_Secs").unwrap_or(30.0),
        must_buy: false,
        gui: "",
        recharge: 0.0,
        by_default: true,
        toggle: false,
        range: 0.0,
        immobile: false,
        autofire: false,
        passive: true,
    };
    specs.filter(automatic).map(ability).collect()
}
