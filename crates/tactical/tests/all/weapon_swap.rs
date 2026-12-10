//! Units that swap weapons, as the reference reads them.

use crate::database;
use tactical::{fire_number, fixed_muzzle, starting_weapon, swap_mode, swapped, thrown_reach};

const UNITS: &str = "<Projectile Name=\"Blaster\"><Projectile_Fire_Pulse_Count>3</Projectile_Fire_Pulse_Count>\
    </Projectile><Projectile Name=\"Thermal\"><Projectile_Category>grenade</Projectile_Category>\
    <Projectile_Grenade_Gravity>2</Projectile_Grenade_Gravity>\
    <Projectile_Grenade_Gravity_Lob_Mod>1.25</Projectile_Grenade_Gravity_Lob_Mod><Max_Speed>10</Max_Speed></Projectile>\
    <GroundInfantry Name=\"Trooper\"><Projectile_Types>Blaster, Thermal</Projectile_Types>\
    <Projectile_Fire_Pulse_Count>2</Projectile_Fire_Pulse_Count>\
    <Projectile_Fire_Recharge_Seconds>4</Projectile_Fire_Recharge_Seconds><Abilities>\
    <Permanent_Weapon_Swap_Ability Name=\"Off\"><Initially_Enabled>No</Initially_Enabled>\
    <Weapon_Index>1</Weapon_Index></Permanent_Weapon_Swap_Ability>\
    <Permanent_Weapon_Swap_Ability Name=\"Sniper_Swap\">\
    <Must_Be_Bought_On_Black_Market>Yes</Must_Be_Bought_On_Black_Market>\
    <Weapon_Index>3</Weapon_Index></Permanent_Weapon_Swap_Ability>\
    <Permanent_Weapon_Swap_Ability Name=\"Free\"><Initially_Enabled>TRUE</Initially_Enabled>\
    <Weapon_Index>2.7</Weapon_Index></Permanent_Weapon_Swap_Ability></Abilities></GroundInfantry>\
    <GroundInfantry Name=\"Plain\"><Projectile_Types>Blaster</Projectile_Types>\
    <Projectile_Fire_Pulse_Count>2</Projectile_Fire_Pulse_Count></GroundInfantry>";

#[test]
fn a_swapping_unit_fires_by_its_projectiles_and_starts_unlocked() {
    let database = database("", UNITS);
    let object = |name: &str| database.object_type(name).unwrap();
    let (trooper, plain, blaster, thermal) = (object("Trooper"), object("Plain"), object("Blaster"), object("Thermal"));
    assert!(swap_mode(&trooper) && !swap_mode(&plain));
    // Each tag: the trooper's with the blaster, with the grenade and with neither; the plain unit's with the blaster.
    let tags = [
        ("Projectile_Fire_Pulse_Count", [3.0, 1.0, 2.0, 2.0]),
        ("Projectile_Fire_Recharge_Seconds", [0.0, 0.0, 4.0, 7.0]),
        ("Projectile_Fire_Pulse_Delay_Seconds", [1.0, 1.0, 7.0, 7.0]),
        ("Other", [7.0; 4]),
    ];
    for (tag, expected) in tags {
        let fired = [
            fire_number(&trooper, Some(&blaster), tag, 7.0),
            fire_number(&trooper, Some(&thermal), tag, 7.0),
            fire_number(&trooper, None, tag, 7.0),
            fire_number(&plain, Some(&blaster), tag, 7.0),
        ];
        assert_eq!(fired, expected, "{tag}");
    }
    // The first is off; the second is the black market's, open outside a campaign or once bought.
    assert_eq!(starting_weapon(&trooper, |_, _| false), 3.0);
    assert_eq!(starting_weapon(&trooper, |must_buy, name| must_buy && name == "Sniper_Swap"), 2.0);
    assert_eq!(thrown_reach(&thermal), Some(40.0));
    assert_eq!(thrown_reach(&blaster), None);
    assert_eq!((fixed_muzzle(1, 2, 2), fixed_muzzle(1, 2, 1), fixed_muzzle(1, 1, 3)), (Some(1), None, None));
    assert_eq!((swapped(0, 2), swapped(2, 3), swapped(0, 1)), (1, 0, 0));
}
