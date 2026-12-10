//! Projectile mods put on units, refreshed and taken off, as the reference does.

use crate::database;
use tactical::{Mod, ProjectileMods, Struck};

const THINGS: &str = "<Projectile Name=\"Ion\"><Projectile_Combat_Mod>Combat_Mod_Speed</Projectile_Combat_Mod>\
    <Projectile_Combat_Mod_Duration>5</Projectile_Combat_Mod_Duration>\
    <Projectile_Combat_Mod_Value>-0.5</Projectile_Combat_Mod_Value>\
    <Projectile_Combat_Mod_Effect>Sparks</Projectile_Combat_Mod_Effect>\
    <Projectile_Combat_Mod_Category_Mask>Fighter | Bomber</Projectile_Combat_Mod_Category_Mask></Projectile>\
    <Projectile Name=\"Plain\"/>\
    <Projectile Name=\"Tag\"><Projectile_Combat_Mod>Combat_Mod_Range</Projectile_Combat_Mod>\
    <Projectile_Combat_Mod_Duration>2</Projectile_Combat_Mod_Duration>\
    <Projectile_Combat_Mod_Value>0.25</Projectile_Combat_Mod_Value></Projectile>\
    <Effect Name=\"Sparks\"><Land_Model_Name>Sparks.alo</Land_Model_Name></Effect>\
    <SpaceUnit Name=\"X_Wing\"><CategoryMask>Fighter</CategoryMask></SpaceUnit>\
    <SpaceUnit Name=\"Frigate\"><CategoryMask>Frigate</CategoryMask></SpaceUnit>";

#[test]
fn hits_put_mods_on_and_time_takes_them_off() {
    let database = database("", THINGS);
    let kind = |name: &str| database.object_type(name).unwrap();
    let (ion, tag, plain, fighter, frigate) =
        (kind("Ion"), kind("Tag"), kind("Plain"), kind("X_Wing"), kind("Frigate"));
    let mut mods = ProjectileMods::new();
    assert_eq!(mods.of(&database, &plain), None);
    let mut apply = |time: f64, projectile, unit: char, dead: bool| {
        let kind = if unit == 'a' { &fighter } else { &frigate };
        mods.apply(time, &database, projectile, Struck { unit, dead, kind }).map(|(made, fresh)| (made.key, fresh))
    };
    // Keys follow the order kinds of projectile are first met.
    assert_eq!(apply(0.0, &tag, 'a', false), Some((1_000_001.0, true)));
    assert_eq!(apply(1.0, &ion, 'a', false), Some((1_000_002.0, true)));
    assert_eq!(apply(1.0, &ion, 'b', false), None, "a frigate is of no category it names");
    assert_eq!(apply(2.0, &tag, 'b', false), Some((1_000_001.0, true)));
    assert_eq!(apply(3.0, &ion, 'a', false), Some((1_000_002.0, false)), "made to last longer");
    assert_eq!(apply(3.0, &tag, 'a', true), None, "the dead take nothing");
    let ended = |mods: &mut ProjectileMods<char>, time: f64| -> Vec<(char, f64)> {
        mods.tick(time, |_| false).into_iter().map(|(unit, made)| (unit, made.key)).collect()
    };
    assert_eq!(ended(&mut mods, 4.0), [('a', 1_000_001.0), ('b', 1_000_001.0)]);
    assert_eq!(ended(&mut mods, 7.9), []);
    assert_eq!(ended(&mut mods, 8.0), [('a', 1_000_002.0)]);
    let made = mods.of(&database, &ion).unwrap();
    assert_eq!((made.kind, made.value, made.duration, made.effect.as_str()), (Mod::Speed, -0.5, 5.0, "Sparks"));
    assert_eq!((made.space_effect.as_str(), made.land_effect.as_str()), ("Sparks.alo", "Sparks.alo"));
}

#[test]
fn mods_on_the_dead_go_without_being_given_back() {
    let database = database("", THINGS);
    let (tag, fighter) = (database.object_type("Tag").unwrap(), database.object_type("X_Wing").unwrap());
    let mut mods = ProjectileMods::new();
    mods.apply(0.0, &database, &tag, Struck { unit: 1, dead: false, kind: &fighter });
    mods.apply(0.0, &database, &tag, Struck { unit: 2, dead: false, kind: &fighter });
    let ended: Vec<u8> = mods.tick(5.0, |unit| unit == 1).into_iter().map(|(unit, _)| unit).collect();
    assert_eq!(ended, [2]);
    assert!(mods.tick(10.0, |_| false).is_empty());
}
