//! How projectiles fly, against the reference's values with `libm`'s sine, cosine and arc tangent.

use game::Random;

use crate::database;
use tactical::{
    Category, Track, aims_off, boomerang_path, category_of, inaccuracy, intercept, lead_circle, lead_turning,
    rocket_path, sweep, sweep_box, turn_toward,
};

const PROJECTILES: &str = "<Projectile Name=\"Rocket\"><Projectile_Category>Rocket</Projectile_Category>\
    <Projectile_Rocket_Straight_Distance>50</Projectile_Rocket_Straight_Distance>\
    <Projectile_Rocket_Curve_Distance>100</Projectile_Rocket_Curve_Distance>\
    <Projectile_Rocket_Curve_Offset>20</Projectile_Rocket_Curve_Offset>\
    <Projectile_Max_Flight_Distance>1500</Projectile_Max_Flight_Distance></Projectile>\
    <Projectile Name=\"Saber\"><Projectile_Category> light_saber </Projectile_Category>\
    <Projectile_Rocket_Curve_Offset>10</Projectile_Rocket_Curve_Offset>\
    <Projectile_Target_Point_On_Terrain>Yes</Projectile_Target_Point_On_Terrain></Projectile>";

#[test]
fn categories_and_which_stray() {
    let database = database("", PROJECTILES);
    let rocket = category_of(&database.object_type("Rocket").unwrap());
    let saber = category_of(&database.object_type("Saber").unwrap());
    assert_eq!((rocket, saber), (Category::Rocket, Category::LightSaber));
    assert_eq!([aims_off(rocket), aims_off(saber), aims_off(Category::Missile)], [true, false, false]);
}

#[test]
fn shots_lead_their_targets() {
    assert_eq!(intercept([0.0; 3], [100.0, 0.0, 0.0], [0.0, 10.0, 0.0], 20.0), [100.0, 57.735_026_918_962_575, 0.0]);
    assert_eq!(intercept([0.0; 3], [100.0, 0.0, 0.0], [30.0, 0.0, 0.0], 20.0), [100.0, 0.0, 0.0], "out of reach");
    let turning = lead_turning([0.0; 3], [500.0, 0.0, 0.0], [0.0, 100.0, 0.0], 0.2, 400.0);
    assert_eq!(turning, [484.455_267_070_016, 123.705_675_731_226_96, 0.0]);
    let straight = lead_turning([0.0; 3], [500.0, 0.0, 0.0], [0.0, 100.0, 0.0], 0.0, 400.0);
    assert_eq!(straight, [500.0, 129.099_444_873_580_55, 0.0]);
}

#[test]
fn a_circling_target_is_led_round_its_circle() {
    let track = Track {
        now: [200.0, 0.0, 0.0],
        last: [199.000_833_055_605_17, -19.966_683_329_365_63, 0.0],
        before: [196.013_315_568_248_32, -39.733_866_159_012_244, 0.0],
    };
    let led = lead_circle([-300.0, 0.0, 0.0], &track, [0.0, 0.0, 1.0], 600.0);
    assert_eq!(led, Some([-24.868_061_801_077_62, 198.447_926_424_681_27, 1.0]));
    let line = Track { now: [0.0; 3], last: [-3.0, -4.0, 0.0], before: [-6.0, -8.0, 0.0] };
    let led = lead_circle([500.0, 0.0, 0.0], &line, [0.0; 3], 300.0);
    assert_eq!(led, Some([123.303_027_798_233_59, 164.404_037_064_311_44, 0.0]));
    assert_eq!(lead_circle([500.0, 0.0, 0.0], &line, [0.0; 3], 100.0), None, "too slow to catch it");
}

#[test]
fn shots_stray_by_the_room_stream() {
    let mut random = Random::seeded(5);
    let spread = inaccuracy(&mut random, 400.0, 20.0, 800.0, 0.0, true);
    assert_eq!(spread, [2.905_697_915_703_058_2, 0.649_504_377_506_673_3, 0.916_133_322_753_012_2]);
    let fixed = inaccuracy(&mut random, 400.0, 20.0, 800.0, 3.0, false);
    assert_eq!(fixed, [-2.047_816_250_938_922, 2.336_448_024_027_049_5, 0.0]);
    assert_eq!(inaccuracy(&mut random, 0.0, 20.0, 800.0, 0.0, true), [0.0; 3]);
    assert_eq!(random.state(), [2_083_053_351, 4_155_702_140, 3_074_549_706, 25]);
}

#[test]
fn homing_shots_turn_a_step_at_a_time() {
    let turned = turn_toward([1.0, 0.0, 0.0], [0.0, 1.0, 0.5], 0.25);
    assert_eq!(turned, [0.938_791_280_945_186_3, 0.239_712_769_302_101_5, 0.247_403_959_254_522_94]);
}

#[test]
fn steps_meet_bodies() {
    let (along, inside, beside) = ([-100.0, 0.0, 0.0], [0.0; 3], [-100.0, 50.0, 0.0]);
    let radii = [20.0, 10.0, 10.0];
    assert_eq!(sweep(along, [100.0, 0.0, 0.0], [0.0; 3], 0.5, radii), 0.423_066_601_045_146_26);
    assert_eq!(sweep(inside, [100.0, 0.0, 0.0], [0.0; 3], 0.0, radii), 0.0);
    assert_eq!(sweep(beside, [100.0, 50.0, 0.0], [0.0; 3], 0.0, radii), -1.0);
    assert_eq!(sweep_box(along, [100.0, 0.0, 0.0], [0.0; 3], 0.5, radii), 0.395_708_517_853_325_6);
    assert_eq!(sweep_box(beside, [100.0, 50.0, 0.0], [0.0; 3], 0.0, radii), -1.0);
}

#[test]
fn a_rocket_curves_to_its_aim_and_flies_on() {
    let database = database("", PROJECTILES);
    let mut random = Random::seeded(9);
    let path = rocket_path(
        &database.object_type("Rocket").unwrap(),
        [0.0; 3],
        [1.0, 0.0, 0.0],
        [1000.0, 300.0, 0.0],
        None,
        &mut random,
    );
    assert_eq!(path.total(), 1_505.625_603_895_018_2);
    let start = path.at(0.0);
    assert_eq!(start.0, [0.0; 3]);
    assert_eq!(start.1, [0.951_689_206_658_062_1, -0.303_085_668_001_116_25, 0.049_261_869_461_736_864]);
    let middle = path.at(500.0);
    assert_eq!(middle.0, [472.020_229_023_504_4, 129.154_127_720_452_04, -12.151_712_151_672_278]);
    assert_eq!(middle.1, [0.908_034_421_412_374_8, 0.336_585_836_792_518_4, 0.249_366_124_405_408_84]);
    assert_eq!(path.at(path.total()).0, [1_420.255_884_786_371, 421.279_986_023_335_94, 35.515_925_570_550_2]);
    assert_eq!(random.state(), [2_688_390_017, 3_107_930_371, 1_848_905_219, 48]);
}

#[test]
fn a_boomerang_comes_back_to_the_ground() {
    let database = database("", PROJECTILES);
    let mut random = Random::seeded(9);
    let ground = |x: f64, _: f64| 0.5 * x;
    let saber = database.object_type("Saber").unwrap();
    let path =
        boomerang_path(&saber, [0.0, 0.0, 10.0], [300.0, 0.0, 10.0], [0.0, 50.0, 10.0], Some(&ground), &mut random);
    assert_eq!(path.total(), 671.866_903_431_379_6);
    let middle = path.at(250.0);
    assert_eq!(middle.0, [231.963_598_596_402_16, -5.022_078_887_107_964_5, 124.518_671_355_656_78]);
    let end = path.at(1e9);
    assert_eq!(end.0, [0.0, 50.0, 0.0], "its last point on the ground");
    assert_eq!(end.1, [-0.872_156_091_905_150_6, 0.123_991_784_531_354_27, -0.473_254_465_083_494_56]);
    assert_eq!(random.state(), [3_357_557_723, 3_853_331_792, 3_509_059_190, 32]);
}
