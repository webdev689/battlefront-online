//! The parts of a space unit its type gives it as `sim.js`'s `Unit.setup` makes them: its own weapons where no
//! hardpoint fires, its energy, its income, its heals, the units its station keeps, its capture point, its abilities'
//! states and its bonuses.

use game::Random;
use tactical::{fire_number, fixed_muzzle, swap_mode};
use xml::{Node, Object};

use crate::abilities::Ability;
use crate::bonuses::Giver;
use crate::numbers::{STEPS_PER_SECOND, rand};
use crate::unit_type::{inaccuracy, number_or};

/// One of a unit's own weapons, where none of its hardpoints fires (`weapons`' rows).
#[derive(Debug, Clone, PartialEq)]
pub struct Weapon {
    /// The projectile type it fires, by its place in the database's types.
    pub projectile: usize,
    pub pulses: f64,
    pub pulse_delay: f64,
    pub recharge: f64,
    pub energy: f64,
    pub cooldown: f64,
    pub pulses_left: f64,
    pub pulse_timer: f64,
    pub range: f64,
    pub damage_type: String,
    pub damage: f64,
    /// How far its shots stray by target category: the unit's own, and the projectile's where weapons swap.
    pub inaccuracy: Vec<Vec<(String, f64)>>,
    pub muzzle_index: usize,
    /// The muzzle it always fires from, where it has one ([`fixed_muzzle`]).
    pub fixed: Option<usize>,
}

/// A unit's own weapons (`weapons`): one for each name of its Projectile_Types, none where the name is no type; the
/// first wait to fire of each drawn in whole steps, in their order. `muzzles` is how many its model has.
pub fn weapons(
    kind: &Object<'_>,
    projectiles: &[Option<Object<'_>>],
    attack_range: f64,
    muzzles: usize,
    random: &mut Random,
) -> Vec<Option<Weapon>> {
    let swap = swap_mode(kind);
    let own = inaccuracy(kind, "Targeting_Fire_Inaccuracy");
    let mut made: Vec<Option<Weapon>> = projectiles
        .iter()
        .map(|projectile| {
            let projectile = projectile.as_ref()?;
            let recharge = fire_number(kind, Some(projectile), "Projectile_Fire_Recharge_Seconds", 2.0);
            let pulses = fire_number(kind, Some(projectile), "Projectile_Fire_Pulse_Count", 1.0);
            let pulse_delay = fire_number(kind, Some(projectile), "Projectile_Fire_Pulse_Delay_Seconds", 0.1);
            let cooldown = rand(random, 0.0, recharge * STEPS_PER_SECOND + 1.0).floor() / STEPS_PER_SECOND;
            let own_damage = kind.str("Damage_Type");
            let damage_type = if own_damage.is_empty() { projectile.str("Damage_Type") } else { own_damage };
            let mut strays = vec![own.clone()];
            if swap {
                strays.push(inaccuracy(projectile, "Targeting_Fire_Inaccuracy"));
            }
            Some(Weapon {
                projectile: projectile.place(),
                pulses: js::max(1.0, pulses),
                pulse_delay,
                recharge,
                energy: number_or(projectile, "Projectile_Energy_Per_Shot", 0.0),
                cooldown,
                pulses_left: 0.0,
                pulse_timer: 0.0,
                range: js::min(attack_range, number_or(projectile, "Projectile_Max_Flight_Distance", 600.0)),
                damage_type: damage_type.to_owned(),
                damage: number_or(kind, "Projectile_Damage", 0.0),
                inaccuracy: strays,
                muzzle_index: 0,
                fixed: None,
            })
        })
        .collect();
    let count = made.len();
    for (index, weapon) in made.iter_mut().enumerate() {
        if let Some(weapon) = weapon {
            weapon.fixed = fixed_muzzle(index, count, muzzles);
        }
    }
    made
}

/// The energy a powered unit fires its weapons with (`energy`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Energy {
    pub value: f64,
    pub cap: f64,
    pub refill: f64,
    pub tick: f64,
    /// Seconds between refills.
    pub every: f64,
}

/// The credits a unit earns its player (`income`), from its type's first income stream ability.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Income {
    pub value: f64,
    pub interval: f64,
    pub timer: f64,
    /// Whether it pays only in a skirmish (its Activation_Style is `Skirmish_Automatic`).
    pub skirmish: bool,
    /// What it earns a second with its side's modifiers, as its last turn found it; none before its first.
    pub rate: Option<f64>,
}

impl Income {
    #[must_use]
    pub fn new(ability: &Node) -> Self {
        let style = ability.val("Activation_Style").unwrap_or("");
        Self {
            value: ability.num("Base_Income_Value").unwrap_or(0.0),
            interval: ability.num("Base_Interval_In_Secs").unwrap_or(10.0),
            timer: 0.0,
            skirmish: style.eq_ignore_ascii_case("skirmish_automatic"),
            rate: None,
        }
    }
}

/// A healing ability's reach and pace (`heals`' rows). How it looks and sounds is the client's.
#[derive(Debug, Clone, PartialEq)]
pub struct Heal {
    pub range: f64,
    pub percent: f64,
    pub amount: f64,
    pub interval: f64,
    /// Whether it heals one unit at a time.
    pub single: bool,
    /// The categories and types it heals, and the types it leaves, in capitals.
    pub categories: Vec<String>,
    pub types: Vec<String>,
    pub excluded: Vec<String>,
    pub timer: f64,
}

impl Heal {
    #[must_use]
    pub fn new(ability: &Node) -> Self {
        let names = |tag: &str| -> Vec<String> {
            let text = ability.val(tag).unwrap_or("");
            let split = |character: char| js::is_space(character) || matches!(character, ',' | '|');
            text.split(split).filter(|word| !word.is_empty()).map(str::to_uppercase).collect()
        };
        let single = ability.val("Single_Target_Heal").unwrap_or("Yes");
        Self {
            range: ability.num("Heal_Range").unwrap_or(0.0),
            percent: ability.num("Heal_Percent").unwrap_or(0.0),
            amount: ability.num("Heal_Amount").unwrap_or(0.0),
            interval: js::max(0.1, ability.num("Heal_Interval_In_Secs").unwrap_or(1.0)),
            single: !(single.eq_ignore_ascii_case("no") || single.eq_ignore_ascii_case("false")),
            categories: names("Applicable_Unit_Categories"),
            types: names("Applicable_Unit_Types"),
            excluded: names("Excluded_Unit_Types"),
            timer: 1.0,
        }
    }
}

/// A kind of unit a unit keeps in the field (`garrison`'s rows): how many it wants out and how many it can still send,
/// -1 without end.
#[derive(Debug, Clone, PartialEq)]
pub struct Garrison {
    pub kind: usize,
    pub want: f64,
    pub remaining: f64,
    /// How many it launched (`spawned`), and those it launched still alive, units or squadrons by number.
    pub spawned: f64,
    pub live: Vec<u32>,
}

/// A point a side takes by holding it (`capture`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Capture {
    pub radius: f64,
    pub time: f64,
    pub progress: f64,
    /// The player taking it, by number.
    pub by: Option<i32>,
}

/// What an ability is used at: a unit by its number, or a point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AbilityTarget {
    Unit(u32),
    Point { x: f64, y: f64 },
}

/// What an ability in play was used at, how long it has run, and whether a blast has fired (`data`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AbilityData {
    pub target: Option<AbilityTarget>,
    pub time: f64,
    pub fired: bool,
}

/// An ability's state on a unit (`abilities`' and `passives`' rows), its definition by its place among the type's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AbilityState {
    pub active: bool,
    pub timer: f64,
    pub cooldown: f64,
    /// The length of its last recharge (`span`), none before its first.
    pub span: Option<f64>,
    pub accumulated: f64,
    /// Whether it fires by itself.
    pub auto: bool,
    /// Whether it waits to be turned on.
    pub pending: bool,
    /// What it was last started at, none before it is and once it stops.
    pub data: Option<AbilityData>,
}

/// A unit's abilities' states and its automatic abilities' (`attachAbilities`). `auto` is whether its player's
/// abilities fire by themselves.
#[must_use]
pub fn attach_abilities(abilities: &[Ability<'_>], passives: &[Ability<'_>], auto: bool) -> [Vec<AbilityState>; 2] {
    let state = |auto: bool, pending: bool| AbilityState {
        active: false,
        timer: 0.0,
        cooldown: 0.0,
        span: None,
        accumulated: 0.0,
        auto,
        pending,
        data: None,
    };
    [
        abilities.iter().map(|ability| state(auto && ability.autofire, ability.by_default)).collect(),
        passives.iter().map(|_| state(false, true)).collect(),
    ]
}

/// What a unit's combat modifiers and its player's adjustment multiply (`bonus`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bonus {
    pub damage: f64,
    pub defense: f64,
    pub speed: f64,
    pub health: f64,
    pub shield: f64,
    pub energy: f64,
    pub range: f64,
    /// Its player's health adjustment.
    pub health_adjust: f64,
    pub fire_rate: f64,
    pub sight: f64,
}

impl Default for Bonus {
    fn default() -> Self {
        Self {
            damage: 1.0,
            defense: 1.0,
            speed: 1.0,
            health: 1.0,
            shield: 1.0,
            energy: 1.0,
            range: 1.0,
            health_adjust: 1.0,
            fire_rate: 1.0,
            sight: 1.0,
        }
    }
}

/// What a unit's abilities and statuses scale (`mods`): all 1, and its normal hits diminishing, until they say
/// otherwise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mods {
    pub weapon_delay: f64,
    pub shield_regen: f64,
    pub shield_interval: f64,
    pub energy_regen: f64,
    pub energy_interval: f64,
    pub speed: f64,
    pub damage_taken: f64,
    pub damage_dealt: f64,
    pub diminish: bool,
}

impl Default for Mods {
    fn default() -> Self {
        Self {
            weapon_delay: 1.0,
            shield_regen: 1.0,
            shield_interval: 1.0,
            energy_regen: 1.0,
            energy_interval: 1.0,
            speed: 1.0,
            damage_taken: 1.0,
            damage_dealt: 1.0,
            diminish: true,
        }
    }
}

/// Who gives a unit a combat modifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModSource {
    /// A projectile's hit, by the projectile type's place: each kind of projectile has one mod at most.
    Projectile(usize),
    /// A bonus source: whose it is, the type that offers it by its place, its ability's place among the type's and
    /// its own among the type's sources.
    Bonus { giver: Giver, kind: usize, ability: usize, place: usize },
}

/// How much one unit has hurt another (`hurtBy`'s records): the damage, fading by a factor of e every 6 seconds from
/// when last hurt, and what the step's threat decay has yet to take away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hurt {
    pub from: u32,
    pub value: f64,
    pub at: f64,
    pub tracked: f64,
}
