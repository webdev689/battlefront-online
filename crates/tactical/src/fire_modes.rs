//! Which ability modes let a hardpoint fire, and how they slow its weapon (`firemodes.js`). A hardpoint's modes are
//! bits: normal attack 1, power to weapons 2, rocket attack 4, turbo 8 and defend 16.

use xml::Object;

/// Every mode: a hardpoint that fires whatever its unit does.
pub const ALL_MODES: u32 = 31;
const ROCKET_ATTACK: u32 = 4;
/// The tags that may slow a hardpoint's weapon in a mode, in the reference's order.
const DELAY_TAGS: [(&str, &str); 4] = [
    ("DEFEND", "Defend_Mode_Weapon_Delay_Multiplier"),
    ("TURBO", "Turbo_Mode_Weapon_Delay_Multiplier"),
    ("POWER_TO_WEAPONS", "Power_To_Weapons_Mode_Weapon_Delay_Multiplier"),
    ("FULL_SALVO", "Full_Salvo_Weapon_Delay_Multiplier"),
];
/// Only a unit's first two abilities are modes.
const MODE_ABILITIES: usize = 2;

/// An ability of the unit, as a mode: whether it is on, and its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeAbility<'a> {
    pub active: bool,
    pub kind: &'a str,
}

/// A hardpoint's weapon delay multipliers that are not 1, by the kind of mode.
#[derive(Debug, Clone, PartialEq)]
pub struct ModeDelays(Vec<(&'static str, f64)>);

impl ModeDelays {
    /// Each kind of mode that slows the weapon, and by how much, in the reference's order.
    #[must_use]
    pub fn multipliers(&self) -> &[(&'static str, f64)] {
        &self.0
    }

    fn of(&self, kind: &str) -> Option<f64> {
        self.0.iter().find(|(delayed, _)| *delayed == kind).map(|&(_, multiplier)| multiplier)
    }
}

/// The modes a hardpoint fires in (`hardpointModes`), each yes unless it says no.
#[must_use]
pub fn hardpoint_modes(hardpoint: &Object<'_>) -> u32 {
    let tags = [
        "Fire_When_In_Normal_Attack_Mode",
        "Fire_When_In_Power_To_Weapons_Mode",
        "Fire_When_In_Rocket_Attack_Mode",
        "Fire_When_In_Turbo_Mode",
        "Fire_When_In_Defend_Mode",
    ];
    tags.iter().enumerate().filter(|(_, tag)| hardpoint.bool(tag).unwrap_or(true)).map(|(bit, _)| 1 << bit).sum()
}

/// A hardpoint's delay multipliers in modes (`hardpointDelays`), or none where each is 1.
#[must_use]
pub fn hardpoint_delays(hardpoint: &Object<'_>) -> Option<ModeDelays> {
    let delays: Vec<(&'static str, f64)> = DELAY_TAGS
        .iter()
        .map(|&(kind, tag)| (kind, hardpoint.num(tag).unwrap_or(1.0)))
        .filter(|&(_, multiplier)| multiplier != 1.0)
        .collect();
    (!delays.is_empty()).then_some(ModeDelays(delays))
}

fn mode_bit(kind: &str) -> Option<u32> {
    match kind {
        "POWER_TO_WEAPONS" => Some(2),
        "ROCKET_ATTACK" => Some(ROCKET_ATTACK),
        "TURBO" => Some(8),
        "DEFEND" => Some(16),
        _ => None,
    }
}

/// Whether a hardpoint fires with its unit's abilities as they are (`modeAllows`): every mode on must be one it fires
/// in, and it must fire in rocket attack where that is on, else in normal attack.
#[must_use]
pub fn mode_allows(modes: u32, abilities: &[ModeAbility<'_>]) -> bool {
    if modes == ALL_MODES {
        return true;
    }
    let mut rocket = false;
    for ability in abilities.iter().take(MODE_ABILITIES).filter(|ability| ability.active) {
        match mode_bit(ability.kind) {
            Some(ROCKET_ATTACK) => rocket = true,
            Some(bit) if modes & bit == 0 => return false,
            _ => {}
        }
    }
    modes & if rocket { ROCKET_ATTACK } else { 1 } != 0
}

/// How much the modes on slow a hardpoint's pulses (`modeDelay`): the product of its multipliers for them.
#[must_use]
pub fn mode_delay(delays: Option<&ModeDelays>, abilities: &[ModeAbility<'_>]) -> f64 {
    let Some(delays) = delays else { return 1.0 };
    let active = abilities.iter().take(MODE_ABILITIES).filter(|ability| ability.active);
    active.filter_map(|ability| delays.of(ability.kind)).fold(1.0, |product, multiplier| product * multiplier)
}

/// How much they slow its recharge (`rechargeDelay`): as its pulses, but never slower.
#[must_use]
pub fn recharge_delay(delays: Option<&ModeDelays>, abilities: &[ModeAbility<'_>]) -> f64 {
    js::min(1.0, mode_delay(delays, abilities))
}
