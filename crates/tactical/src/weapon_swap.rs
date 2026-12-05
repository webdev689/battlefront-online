//! Units that swap between weapons (`weaponswap.js`): whether a unit's fire timings are its projectiles', the weapon
//! it starts with, how far a grenade is thrown, and which muzzle and weapon a swap picks.

use xml::Object;

const SWAP_WEAPONS: &str = "SWAP_WEAPONS";
/// Only a unit's first two abilities can make it swap.
const SWAP_ABILITIES: usize = 2;
/// The fire timings a swapping unit's projectile gives where it names none, in place of the caller's default.
const PROJECTILE_DEFAULTS: [(&str, f64); 3] = [
    ("Projectile_Fire_Recharge_Seconds", 0.0),
    ("Projectile_Fire_Pulse_Count", 1.0),
    ("Projectile_Fire_Pulse_Delay_Seconds", 1.0),
];

/// `yes`, `true` or `1` in any case.
fn yes(text: &str) -> bool {
    matches!(text.to_lowercase().as_str(), "yes" | "true" | "1")
}

/// Whether a unit's fire timings are its projectiles' (`swapMode`): it names more than one projectile, or one of its
/// first two abilities swaps weapons.
#[must_use]
pub fn swap_mode(object: &Object<'_>) -> bool {
    let abilities = object.sub("Unit_Abilities_Data").iter().flat_map(|block| block.all("Unit_Ability"));
    object.list("Projectile_Types").len() > 1
        || abilities
            .take(SWAP_ABILITIES)
            .any(|ability| ability.val("Type").unwrap_or("").to_uppercase() == SWAP_WEAPONS)
}

/// One of a unit's fire timings (`fireNum`): a swapping unit's from the projectile it fires, with the projectile's own
/// defaults; any other's from the unit, else the default.
#[must_use]
pub fn fire_number(object: &Object<'_>, projectile: Option<&Object<'_>>, tag: &str, default: f64) -> f64 {
    match projectile.filter(|_| swap_mode(object)) {
        Some(projectile) => projectile.num(tag).unwrap_or_else(|| {
            let own = PROJECTILE_DEFAULTS.iter().find(|(named, _)| *named == tag);
            own.map_or(default, |&(_, value)| value)
        }),
        None => object.num(tag).unwrap_or(default),
    }
}

/// The weapon a unit starts with (`startingWeapon`): the index its first permanent weapon swap ability gives, whole
/// and not below 0, of those that start on (or do not say) and are not locked; else the first. `locked` is the black
/// market's say on an ability, from whether it must be bought and its name.
#[must_use]
pub fn starting_weapon(object: &Object<'_>, locked: impl Fn(bool, &str) -> bool) -> f64 {
    let abilities = object.sub("Abilities").iter().flat_map(|block| block.all("Permanent_Weapon_Swap_Ability"));
    for ability in abilities {
        let enabled = ability.val("Initially_Enabled").unwrap_or("");
        if !enabled.is_empty() && !yes(enabled) {
            continue;
        }
        let must_buy = yes(ability.val("Must_Be_Bought_On_Black_Market").unwrap_or(""));
        if locked(must_buy, ability.attr("Name").unwrap_or("")) {
            continue;
        }
        return js::max(0.0, ability.num("Weapon_Index").unwrap_or(0.0).floor());
    }
    0.0
}

/// How far a grenade can be thrown (`thrownReach`): its speed squared over its gravity, where both are above 0; none
/// for any other projectile.
#[must_use]
pub fn thrown_reach(projectile: &Object<'_>) -> Option<f64> {
    if !projectile.str("Projectile_Category").eq_ignore_ascii_case("GRENADE") {
        return None;
    }
    let gravity = projectile.num("Projectile_Grenade_Gravity").unwrap_or(0.0)
        * projectile.num("Projectile_Grenade_Gravity_Lob_Mod").unwrap_or(1.0);
    let speed = projectile.num("Max_Speed").unwrap_or(0.0);
    (gravity > 0.0 && speed > 0.0).then(|| speed * speed / gravity)
}

/// The muzzle a weapon fires from (`fixedMuzzle`): its own, where a unit with more than one weapon has a muzzle for
/// each; none, so any, otherwise.
#[must_use]
pub const fn fixed_muzzle(weapon: usize, weapons: usize, muzzles: usize) -> Option<usize> {
    if weapons > 1 && muzzles >= 2 { Some(weapon) } else { None }
}

/// The weapon a swap turns to (`swapped`): the other of two, the first from any but the first; the same where there is
/// only one.
#[must_use]
pub const fn swapped(weapon: usize, weapons: usize) -> usize {
    if weapons <= 1 {
        weapon
    } else if weapon == 0 {
        1
    } else {
        0
    }
}
