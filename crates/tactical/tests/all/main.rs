//! Each rule through its public functions, on databases built in memory; the expected values are the reference's own.

#![cfg(test)]

mod battle_powers;
mod beacons;
mod bounty;
mod build_costs;
mod combat;
mod flight;
mod losing_bonus;
mod priorities;
mod projectile_mods;
mod retreat;
mod victory;
mod weapon_swap;

use std::collections::BTreeMap;

use game::Random;
use xml::Database;

use tactical::{
    ALL_MODES, DiminishingFirepower, ModeAbility, hardpoint_delays, hardpoint_modes, mode_allows, mode_delay,
    normal_damage, recharge_delay, survivor_picks,
};

/// A database of the constants and one object file.
pub(crate) fn database(constants: &str, objects: &str) -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("Units.xml", format!("<Units>{objects}</Units>")),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

const CURVE: &str = "<Diminishing_Firepower>8, 1  0,0.25 4 0.9 2 ,0.5 7</Diminishing_Firepower>";

#[test]
fn firepower_follows_the_curve_sorted() {
    let database = database(CURVE, "");
    let curve = DiminishingFirepower::new(&database.constants());
    let seconds = [-1.0, 0.0, 1.0, 2.0, 3.0, 5.0, 8.0, 9.0, f64::NAN];
    let expected =
        [0.25, 0.25, 0.354_619_565_217_391_3, 0.5, 0.704_891_304_347_826, 1.013_451_086_956_521_9, 1.0, 1.0, 1.0];
    for (time, worth) in seconds.into_iter().zip(expected) {
        assert_eq!(curve.at(time).to_bits(), f64::to_bits(worth), "at {time}");
    }
    assert_eq!(DiminishingFirepower::new(&self::database("", "").constants()).at(0.0).to_bits(), 1.0f64.to_bits());
}

#[test]
fn a_hit_is_worth_the_time_since_the_last() {
    let database = database(CURVE, "");
    let curve = DiminishingFirepower::new(&database.constants());
    let mut last = None;
    let worth: Vec<f64> = [10.0, 11.0, 11.5, 20.0].into_iter().map(|now| curve.hit(&mut last, now)).collect();
    assert_eq!(worth, [1.0, 0.354_619_565_217_391_3, 0.299_762_228_260_869_57, 1.0]);
    assert_eq!(last, Some(20.0));
    // A last hit below 0 is none.
    assert_eq!(curve.hit(&mut Some(-1.0), 0.5).to_bits(), 1.0f64.to_bits());
    assert_eq!(curve.hit(&mut Some(0.0), 0.0).to_bits(), 0.25f64.to_bits());
}

#[test]
fn normal_damage_is_any_but_a_named_kind() {
    let database = database(
        "",
        "<Projectile Name=\"None\"/>\
         <Projectile Name=\"Normal\"><Internal_Damage_Type> damage_normal </Internal_Damage_Type></Projectile>\
         <Projectile Name=\"Fire\"><Internal_Damage_Type>Fire</Internal_Damage_Type></Projectile>\
         <Projectile Name=\"Ion\"><Internal_Damage_Type>Damage_Ion</Internal_Damage_Type></Projectile>",
    );
    let normal = |name: &str| normal_damage(&database.object_type(name).unwrap());
    assert_eq!([normal("None"), normal("Normal"), normal("Fire"), normal("Ion")], [true, true, true, false]);
}

const fn on(kind: &str) -> ModeAbility<'_> {
    ModeAbility { active: true, kind }
}

#[test]
fn a_hardpoint_fires_in_the_modes_it_allows() {
    let database = database(
        "",
        "<HardPoint Name=\"Any\"/>\
         <HardPoint Name=\"Rockets\"><Fire_When_In_Normal_Attack_Mode>No</Fire_When_In_Normal_Attack_Mode>\
         <Fire_When_In_Turbo_Mode>false</Fire_When_In_Turbo_Mode></HardPoint>",
    );
    assert_eq!(hardpoint_modes(&database.object_type("Any").unwrap()), ALL_MODES);
    let rockets = hardpoint_modes(&database.object_type("Rockets").unwrap());
    assert_eq!(rockets, 2 | 4 | 16);
    assert!(!mode_allows(rockets, &[]), "normal attack");
    assert!(mode_allows(rockets, &[on("ROCKET_ATTACK")]));
    assert!(mode_allows(rockets, &[on("DEFEND"), on("ROCKET_ATTACK"), on("TURBO")]), "a third ability is no mode");
    assert!(!mode_allows(rockets, &[on("TURBO"), on("ROCKET_ATTACK")]));
    let off = ModeAbility { active: false, kind: "TURBO" };
    assert!(mode_allows(rockets, &[off, on("ROCKET_ATTACK")]));
    assert!(mode_allows(ALL_MODES, &[on("TURBO")]));
}

#[test]
fn modes_slow_a_hardpoint() {
    let database = database(
        "",
        "<HardPoint Name=\"Plain\"><Turbo_Mode_Weapon_Delay_Multiplier>1.0</Turbo_Mode_Weapon_Delay_Multiplier></HardPoint>\
         <HardPoint Name=\"Slowed\"><Turbo_Mode_Weapon_Delay_Multiplier>2</Turbo_Mode_Weapon_Delay_Multiplier>\
         <Full_Salvo_Weapon_Delay_Multiplier>0.25</Full_Salvo_Weapon_Delay_Multiplier></HardPoint>",
    );
    assert_eq!(hardpoint_delays(&database.object_type("Plain").unwrap()), None);
    let delays = hardpoint_delays(&database.object_type("Slowed").unwrap());
    let both = [on("TURBO"), on("FULL_SALVO")];
    assert_eq!(mode_delay(delays.as_ref(), &both), 0.5);
    assert_eq!(mode_delay(delays.as_ref(), &[on("TURBO"), on("DEFEND"), on("FULL_SALVO")]), 2.0);
    assert_eq!(recharge_delay(delays.as_ref(), &[on("TURBO")]), 1.0);
    assert_eq!(recharge_delay(delays.as_ref(), &both), 0.5);
    assert_eq!(mode_delay(None, &both), 1.0);
}

/// The cases of the reference's `tools/test-fire-modes.mjs`, its hardpoints from the game written out with only the
/// tags it reads.
#[test]
fn every_mode_on_must_allow_a_weapon_and_each_slows_it_by_its_own() {
    let database = database(
        "",
        "<HardPoint Name=\"Tank_Rockets\"><Fire_When_In_Normal_Attack_Mode>No</Fire_When_In_Normal_Attack_Mode></HardPoint>\
         <HardPoint Name=\"Bomber_Ion\"><Fire_When_In_Rocket_Attack_Mode>No</Fire_When_In_Rocket_Attack_Mode></HardPoint>\
         <HardPoint Name=\"Thrawn\"><Power_To_Weapons_Mode_Weapon_Delay_Multiplier>0.5\
         </Power_To_Weapons_Mode_Weapon_Delay_Multiplier></HardPoint>\
         <HardPoint Name=\"Interceptor\"><Full_Salvo_Weapon_Delay_Multiplier>0.18</Full_Salvo_Weapon_Delay_Multiplier>\
         </HardPoint>\
         <HardPoint Name=\"Turbo\"><Turbo_Mode_Weapon_Delay_Multiplier>2</Turbo_Mode_Weapon_Delay_Multiplier></HardPoint>",
    );
    let hardpoint = |name: &str| database.object_type(name).unwrap();
    let (rockets, ion) = (hardpoint_modes(&hardpoint("Tank_Rockets")), hardpoint_modes(&hardpoint("Bomber_Ion")));
    assert_eq!([rockets, ion, hardpoint_modes(&hardpoint("Thrawn"))], [4 | 2 | 8 | 16, 1 | 2 | 8 | 16, ALL_MODES]);
    assert!(!mode_allows(rockets, &[]));
    assert!(mode_allows(rockets, &[on("ROCKET_ATTACK")]));
    assert!(!mode_allows(ion, &[on("ROCKET_ATTACK")]));
    assert!(mode_allows(ion, &[]));
    assert!(!mode_allows(1 | 4, &[on("POWER_TO_WEAPONS"), on("ROCKET_ATTACK")]));
    assert!(mode_allows(1 | 2, &[on("POWER_TO_WEAPONS")]), "with rocket attack off, normal attack holds");
    assert!(!mode_allows(2 | 4, &[on("POWER_TO_WEAPONS")]));
    let off = |kind| ModeAbility { active: false, kind };
    assert!(mode_allows(1, &[off("X"), off("Y"), on("TURBO")]), "only the first two abilities are modes");

    let salvo = hardpoint_delays(&hardpoint("Interceptor"));
    assert_eq!(salvo.as_ref().map(|delays| delays.multipliers().to_vec()), Some(vec![("FULL_SALVO", 0.18)]));
    let thrawn = hardpoint_delays(&hardpoint("Thrawn")).map(|delays| delays.multipliers().to_vec());
    assert_eq!(thrawn, Some(vec![("POWER_TO_WEAPONS", 0.5)]));
    assert_eq!(hardpoint_delays(&hardpoint("Tank_Rockets")), None);
    assert_eq!([mode_delay(salvo.as_ref(), &[on("FULL_SALVO")]), mode_delay(salvo.as_ref(), &[])], [0.18, 1.0]);
    let turbo = hardpoint_delays(&hardpoint("Turbo"));
    assert_eq!(recharge_delay(turbo.as_ref(), &[on("TURBO")]), 1.0, "a multiplier above 1 leaves the recharge");
    assert_eq!(mode_delay(turbo.as_ref(), &[on("TURBO")]), 2.0);
}

const SURVIVORS: &str = "<SpaceUnit Name=\"Escape_Pod\"/><SpaceUnit Name=\"Debris\"/>\
    <SpaceUnit Name=\"Frigate\"><Destruction_Survivors>Escape_Pod, 0.25, Missing, 0.25, debris, 0.3</Destruction_Survivors>\
    <Minimum_Destruction_Survivor_Count>1</Minimum_Destruction_Survivor_Count>\
    <Maximum_Destruction_Survivor_Count>4.9</Maximum_Destruction_Survivor_Count></SpaceUnit>\
    <SpaceUnit Name=\"Tie_Half\"><Destruction_Survivors>Escape_Pod, 0.5, Debris, 0.5</Destruction_Survivors></SpaceUnit>\
    <SpaceUnit Name=\"Tie_Total\"><Destruction_Survivors>Escape_Pod, 0.5</Destruction_Survivors></SpaceUnit>\
    <SpaceUnit Name=\"Lost\"><Destruction_Survivors>Missing, 1</Destruction_Survivors></SpaceUnit>";

fn picks(database: &Database, name: &str, random: &mut Random) -> Vec<String> {
    let object = database.object_type(name).unwrap();
    survivor_picks(database, &object, random).iter().map(|kind| kind.name().to_owned()).collect()
}

#[test]
fn survivors_are_drawn_from_the_room_stream() {
    let database = database("", SURVIVORS);
    let mut random = Random::seeded(7);
    let drawn: Vec<Vec<String>> = (0..4).map(|_| picks(&database, "Frigate", &mut random)).collect();
    let expected: [&[&str]; 4] = [&[], &["Debris", "Escape_Pod"], &["Escape_Pod"; 3], &["Debris", "Debris"]];
    assert_eq!(drawn, expected);
    assert_eq!(random.state(), [3_362_419_146, 1_568_610_084, 2_641_881_410, 35]);
    let before = random.state();
    assert!(picks(&database, "Lost", &mut random).is_empty());
    assert_eq!(random.state(), before, "a table of no types draws nothing");
}

#[test]
fn a_draw_on_a_sum_takes_its_type() {
    // This state's second draw is exactly 0.5.
    let database = database("", SURVIVORS);
    for name in ["Tie_Half", "Tie_Total"] {
        let mut random = Random::seeded(0);
        random.set_state([0, 0, 0, 0x7fff_ffff]);
        assert_eq!(picks(&database, name, &mut random), ["Escape_Pod"], "{name}");
        assert_eq!(random.state(), [0, 2_147_483_639, 2_146_435_071, 2_147_483_649]);
    }
}
