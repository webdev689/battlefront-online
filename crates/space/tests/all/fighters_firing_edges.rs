//! Fighters firing at their edges, on the database of `fighters_firing`: pulse counts not whole, a wait to recharge
//! that is not a number, slower weapons and a faster fire rate, hardpoints in the modes their squadron's first
//! fighter's abilities allow, the hardpoint a squadron aims at, a squadron's aim kept from a ship it no longer attacks
//! or is moved off, the fighter nearest a muzzle rather than a centre, a dead gun, a bomb past a turret that cannot
//! bear, and a ship at the map's very centre. Every value expected is the reference's own, on the same units, but for
//! the two faults the port mends, whose values are the reference's with the same lines mended.

use std::f64::consts::PI;

use crate::fighters_firing::{Fired, database, fired, quiet, set_on, turns, weapon};
use crate::moving::{attack, moving_to, world};
use space::World;

/// Each of a fighter's hardpoints' waits to recharge, pulses left, waits to the next and targets.
fn hardpoints(world: &World, id: u32) -> Vec<([f64; 3], Option<u32>)> {
    let unit = &world.units[world.place_of(id).unwrap()];
    unit.hardpoints.iter().map(|hp| ([hp.cooldown, hp.pulses_left, hp.pulse_timer], hp.target)).collect()
}

/// Shots counted from the turn given on, those before none.
fn counted(count: usize, from: usize, after: &[usize]) -> Vec<usize> {
    let mut counts = vec![0; count];
    counts[from..].copy_from_slice(after);
    counts
}

/// The gnats' first volleys at the cruiser, each at the hardpoint given.
fn first_volleys(at: u32, hardpoint: usize) -> [Fired; 4] {
    [
        (Some(2), Some(at), Some(hardpoint), [288.386_994_993_840_06, -1.283_881_496_684_084_8, 58.135_686_091_395_49]),
        (Some(2), Some(at), Some(hardpoint), [318.385_220_012_883_96, -1.192_836_986_705_828_4, 58.459_803_862_103_64]),
        (Some(3), Some(at), Some(hardpoint), [303.876_376_453_435_85, 28.766_261_654_189_716, 45.692_466_527_867_6]),
        (Some(3), Some(at), Some(hardpoint), [333.734_057_775_045_6, 28.855_750_153_036_32, 45.807_759_424_640_544]),
    ]
}

/// The hornets' first volleys at the cruiser.
const HORNETS_FIRST: [Fired; 4] = [
    (Some(2), Some(4), Some(0), [295.386_745_352_249_36, -1.262_637_278_369_603_6, 58.204_282_427_717_416]),
    (Some(2), Some(4), Some(0), [325.385_102_891_845_6, -1.171_592_366_191_925_9, 58.502_674_533_597_54]),
    (Some(3), Some(4), Some(0), [310.801_212_742_086_25, 28.787_042_838_321_742, 45.716_610_535_506_945]),
    (Some(3), Some(4), Some(0), [340.674_846_972_545_2, 28.876_668_413_581_7, 45.822_884_981_881_25]),
];

#[test]
fn a_volley_of_pulses_not_whole_fires_while_any_is_left_and_a_hardpoints_then_never_recharges() {
    let database = database();
    let (mut world, _, _) = set_on(&database, "Stutter_Squadron", "Cruiser", [700.0, 0.0]);
    let counts = counted(40, 19, &[1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 4, 4, 4, 4, 4, 4]);
    assert_eq!(turns(&mut world, &database, 40, quiet), counts);
    let shots = [
        (Some(2), Some(3), Some(0), [288.386_994_993_840_06, -1.283_881_496_684_084_8, 58.135_686_091_395_49]),
        (Some(2), Some(3), Some(0), [318.385_220_012_883_96, -1.192_836_986_705_828_4, 58.459_803_862_103_64]),
        (Some(2), Some(3), Some(0), [481.770_461_756_713, -0.687_539_690_941_127_8, 41.135_633_740_188_42]),
        (Some(2), Some(3), Some(0), [511.251_147_996_140_7, -0.594_659_771_618_785_7, 35.578_610_060_824_92]),
    ];
    assert_eq!(fired(&world), shots);
    assert_eq!(weapon(&world, 2), [0.666_666_666_666_666_7, -0.5, 0.0]);
    // A hardpoint's pulses come to a half below none, never exactly none, so it fires again as soon as it may.
    let (mut world, _, _) = set_on(&database, "Drone_Squadron", "Cruiser", [700.0, 0.0]);
    let counts = counted(40, 20, &[1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10]);
    assert_eq!(turns(&mut world, &database, 40, quiet), counts);
    let starts = [
        [295.386_745_352_249_36, -1.262_637_278_369_603_6, 58.204_282_427_717_416],
        [325.385_102_891_845_6, -1.171_592_366_191_925_9, 58.502_674_533_597_54],
        [355.384_377_081_616_5, -1.080_544_671_984_113_9, 58.689_175_375_803_32],
        [385.384_009_368_373_8, -0.989_495_890_953_176_9, 58.805_738_208_671_28],
        [414.947_572_947_343_64, -0.898_067_508_071_769_7, 53.731_554_080_079_04],
        [444.428_259_186_771_3, -0.805_187_588_749_427_6, 48.174_530_400_715_53],
        [473.908_945_426_198_95, -0.712_307_669_427_085_7, 42.617_506_721_352_02],
        [503.389_631_665_626_6, -0.619_427_750_104_743_6, 37.060_483_041_988_52],
        [532.870_317_905_054_3, -0.526_547_830_782_401_6, 31.503_459_362_625_012],
        [562.351_004_144_482_1, -0.433_667_911_460_059_56, 25.946_435_683_261_505],
    ];
    assert_eq!(fired(&world), starts.map(|start| (Some(2), Some(3), Some(0), start)));
    assert_eq!(hardpoints(&world, 2), [([-2.190_860_724_775_121_5, 1.5, 0.0], Some(3))]);
}

#[test]
fn a_wait_to_recharge_not_a_number_lets_a_weapon_or_hardpoint_fire_whenever_it_may() {
    let database = database();
    let (mut world, _, _) = set_on(&database, "Gnat_Squadron", "Cruiser", [700.0, 0.0]);
    let unready = |world: &mut World, turn| {
        let place = world.place_of(2).unwrap();
        let unit = &mut world.units[place];
        if turn == 0 {
            let own = unit.weapon.unwrap();
            unit.weapons.as_mut().unwrap()[own].as_mut().unwrap().cooldown = f64::NAN;
        }
    };
    let counts = counted(30, 19, &[1, 1, 2, 3, 3, 4, 4, 4, 4, 4, 4]);
    assert_eq!(turns(&mut world, &database, 30, unready), counts);
    assert_eq!(fired(&world), first_volleys(4, 0));
    assert_eq!(
        [weapon(&world, 2), weapon(&world, 3)],
        [[0.466_666_666_666_666_56, 0.0, 0.0], [0.533_333_333_333_333_5, 0.0, 0.0]]
    );
    let (mut world, _, _) = set_on(&database, "Hornet_Squadron", "Cruiser", [700.0, 0.0]);
    let unready = |world: &mut World, turn| {
        let place = world.place_of(2).unwrap();
        if turn == 0 {
            world.units[place].hardpoints[0].cooldown = f64::NAN;
        }
    };
    let counts = counted(30, 20, &[1, 1, 2, 3, 3, 4, 4, 4, 4, 4]);
    assert_eq!(turns(&mut world, &database, 30, unready), counts);
    assert_eq!(fired(&world), HORNETS_FIRST);
    let after = [([1.037_812_489_038_332_7, 0.0, 0.2], Some(4))];
    assert_eq!(
        (hardpoints(&world, 2), hardpoints(&world, 3)),
        (after.to_vec(), vec![([0.748_094_717_646_017_6, 0.0, 0.2], Some(4))])
    );
}

#[test]
fn slower_weapons_and_a_faster_fire_rate_set_how_long_a_weapon_or_hardpoint_recharges() {
    let database = database();
    let slowed = |world: &mut World, _| {
        for id in [2, 3] {
            let place = world.place_of(id).unwrap();
            (world.units[place].mods.weapon_delay, world.units[place].bonus.fire_rate) = (2.0, 4.0);
        }
    };
    let (mut world, _, _) = set_on(&database, "Gnat_Squadron", "Cruiser", [700.0, 0.0]);
    let counts = counted(30, 19, &[1, 1, 2, 3, 3, 4, 4, 4, 4, 5, 5]);
    assert_eq!(turns(&mut world, &database, 30, slowed), counts);
    let again = (Some(2), Some(4), Some(0), [422.809_089_277_857_7, -0.873_299_529_585_811_8, 52.249_681_098_915_44]);
    assert_eq!(fired(&world), [&first_volleys(4, 0)[..], &[again]].concat());
    let waits = [[-0.066_666_666_666_666_65, 1.0, 0.1], [0.016_666_666_666_666_746, 0.0, 0.0]];
    assert_eq!([weapon(&world, 2), weapon(&world, 3)], waits);
    let (mut world, _, _) = set_on(&database, "Hornet_Squadron", "Cruiser", [700.0, 0.0]);
    let counts = counted(30, 20, &[1, 1, 2, 3, 3, 4, 4, 4, 4, 4]);
    assert_eq!(turns(&mut world, &database, 30, slowed), counts);
    assert_eq!(fired(&world), HORNETS_FIRST);
    let after =
        [vec![([0.168_906_244_519_166_78, 0.0, 0.2], Some(4))], vec![([0.174_047_358_823_008_9, 0.0, 0.2], Some(4))]];
    assert_eq!([hardpoints(&world, 2), hardpoints(&world, 3)], after);
}

#[test]
fn fighters_hardpoints_fire_in_the_modes_their_squadrons_first_fighters_abilities_allow() {
    let database = database();
    let (mut world, _, _) = set_on(&database, "Bee_Squadron", "Cruiser", [700.0, 0.0]);
    assert_eq!(
        [
            world.units[world.place_of(2).unwrap()].abilities.len(),
            world.units[world.place_of(3).unwrap()].abilities.len()
        ],
        [1, 1]
    );
    // The first fighter's turbo is on, the other's off: neither fires the hardpoint that holds its fire in turbo, and
    // both fire the other at half its delays.
    let turbo = |world: &mut World, _| {
        for (id, on) in [(2, true), (3, false)] {
            let place = world.place_of(id).unwrap();
            world.units[place].abilities[0].active = on;
        }
    };
    let counts = counted(40, 20, &[1, 2, 2, 3, 4, 4, 4, 4, 5, 6, 6, 7, 8, 8, 8, 8, 9, 10, 10, 11]);
    assert_eq!(turns(&mut world, &database, 40, turbo), counts);
    let starts: [(u32, [f64; 3]); 11] = [
        (2, [295.386_745_352_249_36, -1.262_637_278_369_603_6, 58.204_282_427_717_416]),
        (2, [310.385_750_565_706_7, -1.217_115_349_023_663_3, 58.370_926_841_447_56]),
        (3, [310.801_212_742_086_25, 28.787_042_838_321_742, 45.716_610_535_506_945]),
        (3, [325.734_156_867_587_67, 28.831_782_271_661_627, 45.775_963_017_354_59]),
        (2, [414.947_572_947_343_64, -0.898_067_508_071_769_7, 53.731_554_080_079_04]),
        (2, [429.687_916_067_057_5, -0.851_627_548_410_598_6, 50.953_042_240_397_29]),
        (3, [424.951_506_650_317_8, 29.135_046_215_724_643, 21.451_942_813_102_455]),
        (3, [439.320_509_874_525_84, 29.180_040_660_873_697, 17.366_485_816_245_42]),
        (2, [532.870_317_905_054_3, -0.526_547_830_782_401_6, 31.503_459_362_625_012]),
        (2, [547.610_661_024_768_2, -0.480_107_871_121_230_6, 28.724_947_522_943_26]),
        (3, [543.152_313_419_282, 29.506_251_073_765_33, 3.798_460_136_662_813_5]),
    ];
    assert_eq!(fired(&world), starts.map(|(from, start)| (Some(from), Some(4), Some(0), start)));
    let first = vec![([0.300_000_000_000_000_04, 0.0, 0.1], Some(4)), ([0.314_528_255_956_247_45, 0.0, 0.0], None)];
    let second = vec![([-0.099_999_999_999_999_98, 1.0, 0.1], Some(4)), ([0.190_012_068_254_873_16, 0.0, 0.0], None)];
    assert_eq!([hardpoints(&world, 2), hardpoints(&world, 3)], [first, second]);
}

#[test]
fn fighters_fire_at_the_hardpoint_their_squadron_aims_at_though_another_would_be_picked() {
    let database = database();
    let (mut world, squad, cruiser) = set_on(&database, "Gnat_Squadron", "Cruiser", [700.0, 0.0]);
    let aim = |world: &mut World, _| world.squads[squad].plan.aim_hp = Some((cruiser, 1));
    assert_eq!(turns(&mut world, &database, 25, aim), counted(25, 19, &[1, 1, 2, 3, 3, 4]));
    assert_eq!(fired(&world), first_volleys(4, 1));
}

#[test]
fn a_squadron_set_on_another_ship_fires_at_none_of_the_old_ones_hardpoints() {
    let database = database();
    let (mut world, squad, first) = set_on(&database, "Gnat_Squadron", "Cruiser", [700.0, 0.0]);
    let second = world.spawn(&database, &database.object_type("Cruiser").unwrap(), 2, [700.0, 150.0, PI]).unwrap();
    for unit in &mut world.units {
        unit.seen_by = 3;
    }
    assert_eq!((first, second), (4, 5));
    // From its first volley on, the squadron is set on the second ship but still aims at the first's second
    // hardpoint: the reference fires at the second ship and that hardpoint, the port at the second ship alone.
    let retarget = |world: &mut World, turn| {
        if turn == 19 {
            world.set_squad_order(squad, attack(second), false);
        }
        if turn >= 19 {
            world.squads[squad].plan.aim_hp = Some((first, 1));
        }
    };
    let counts = counted(30, 19, &[1, 1, 2, 2, 3, 3, 4, 4, 4, 4, 4]);
    assert_eq!(turns(&mut world, &database, 30, retarget), counts);
    let shots = [
        (Some(2), Some(4), Some(0), [288.386_994_993_840_06, -1.283_881_496_684_084_8, 58.135_686_091_395_49]),
        (Some(2), Some(5), Some(0), [316.677_627_262_140_1, 9.675_211_878_462_573, 58.459_803_762_428_79]),
        (Some(3), Some(5), Some(0), [313.023_942_806_657_03, 41.602_807_031_366_844, 45.760_754_676_277_884]),
        (Some(3), Some(5), Some(0), [339.372_067_958_510_46, 50.589_738_848_790_79, 45.849_674_418_457_816]),
    ];
    assert_eq!(fired(&world), shots);
}

#[test]
fn fighters_fire_at_a_ship_at_the_maps_very_centre() {
    let database = database();
    let mut world = world(&database);
    let spawn = |world: &mut World, name: &str, player: i32, at: [f64; 3]| {
        world.spawn(&database, &database.object_type(name).unwrap(), player, at).unwrap()
    };
    let squad = spawn(&mut world, "Gnat_Squadron", 1, [-700.0, 0.0, 0.0]);
    let cruiser = spawn(&mut world, "Cruiser", 2, [0.0, 0.0, PI]);
    for unit in &mut world.units {
        unit.seen_by = 3;
    }
    let place = world.squad_place(squad).unwrap();
    world.set_squad_order(place, attack(cruiser), false);
    // The reference fires none of these, refusing any aim at the centre.
    assert_eq!(turns(&mut world, &database, 30, quiet), counted(30, 19, &[1, 1, 2, 3, 3, 4, 4, 4, 4, 4, 4]));
    let shots = [
        (Some(2), Some(4), Some(0), [-411.613_005_006_159_94, -1.283_881_496_684_084_8, 58.135_686_091_395_49]),
        (Some(2), Some(4), Some(0), [-381.614_779_987_116_04, -1.192_836_986_705_828_4, 58.459_803_862_103_64]),
        (Some(3), Some(4), Some(0), [-396.123_623_546_564_15, 28.766_261_654_189_72, 45.692_466_527_867_6]),
        (Some(3), Some(4), Some(0), [-366.265_942_224_954_4, 28.855_750_153_036_32, 45.807_759_424_640_544]),
    ];
    assert_eq!(fired(&world), shots);
}

#[test]
fn a_squadron_moved_off_fires_at_what_it_picked_but_not_at_the_hardpoint_it_aimed_at() {
    let database = database();
    let (mut world, squad, cruiser) = set_on(&database, "Gnat_Squadron", "Cruiser", [700.0, 0.0]);
    // Mid-volley the squadron is moved off; still set to fire on the cruiser, it aims at none of its hardpoints.
    let moved = |world: &mut World, turn| {
        if turn == 20 {
            world.set_squad_order(squad, moving_to(700.0, 400.0), false);
        }
        if turn >= 20 {
            world.squads[squad].plan.aim_hp = Some((cruiser, 1));
        }
    };
    assert_eq!(turns(&mut world, &database, 30, moved), counted(30, 19, &[1, 1, 2, 3, 3, 4, 4, 4, 4, 4, 4]));
    let shots = [
        (Some(2), Some(4), Some(0), [288.386_994_993_840_06, -1.283_881_496_684_084_8, 58.135_686_091_395_49]),
        (Some(2), Some(4), Some(0), [317.868_135_865_426_95, 3.587_289_462_373_776, 58.459_803_862_103_64]),
        (Some(3), Some(4), Some(0), [302.490_152_761_504_2, 32.528_610_202_394_6, 45.696_315_590_434_5]),
        (Some(3), Some(4), Some(0), [323.653_876_550_826_96, 46.754_094_623_618_73, 45.814_898_703_855_81]),
    ];
    assert_eq!((fired(&world), world.squads[squad].target), (shots.to_vec(), None));
}

#[test]
fn a_fighters_dead_gun_never_fires() {
    let database = database();
    let (mut world, _, _) = set_on(&database, "Hornet_Squadron", "Cruiser", [700.0, 0.0]);
    let broken = |world: &mut World, turn| {
        if turn == 0 {
            let place = world.place_of(2).unwrap();
            world.units[place].hardpoints[0].alive = false;
        }
    };
    assert_eq!(turns(&mut world, &database, 30, broken), counted(30, 23, &[1, 1, 2, 2, 2, 2, 2]));
    assert_eq!(fired(&world), HORNETS_FIRST[2..]);
    let after = [vec![([0.618_278_550_449_758_8, 0.0, 0.0], None)], vec![([1.337_812_489_038_333, 0.0, 0.2], Some(4))]];
    assert_eq!([hardpoints(&world, 2), hardpoints(&world, 3)], after);
}

#[test]
fn a_bomb_drops_along_the_fighters_heading_though_its_turret_cannot_bear() {
    let database = database();
    let (mut world, _, _) = set_on(&database, "Dropper_Squadron", "Cruiser", [700.0, 0.0]);
    assert_eq!(turns(&mut world, &database, 40, quiet), counted(40, 19, &[1; 21]));
    let drop = (Some(2), Some(3), Some(0), [288.386_994_993_840_06, -1.283_881_496_684_084_8, 58.135_686_091_395_49]);
    let row = &world.shots[world.projectiles[0].row];
    assert_eq!(
        (fired(&world), [row.vx, row.vy, row.vz]),
        (vec![drop], [119.999_447_331_567_99, 0.364_197_910_810_670_9, 0.0])
    );
    assert_eq!(weapon(&world, 2), [0.066_666_666_666_666_15, 0.0, 0.0]);
}

#[test]
fn a_fighter_fires_at_the_squadrons_fighter_nearest_its_muzzle_not_its_centre() {
    let database = database();
    let (mut world, _, _) = set_on(&database, "Gnat_Squadron", "Moth_Squadron", [600.0, 0.0]);
    // As the first gnat fires its first pulse the first moth is 114 ahead of it and the second 110 to its side: the
    // second is nearer its centre, the first nearer its muzzle 8 ahead.
    let placed = |world: &mut World, turn| {
        if turn == 10 {
            let gnat = &world.units[world.place_of(2).unwrap()];
            let (x, y, z) = (gnat.x, gnat.y, gnat.z);
            for (id, [dx, dy]) in [(5, [132.5, 0.0]), (6, [15.0, 110.0]), (7, [2000.0, 0.0])] {
                let place = world.place_of(id).unwrap();
                let moth = &mut world.units[place];
                (moth.x, moth.y, moth.z) = (x + dx, y + dy, z);
            }
        }
    };
    assert_eq!(turns(&mut world, &database, 14, placed), counted(14, 10, &[2, 2, 4, 4]));
    let shots = [
        (Some(2), Some(5), None, [153.569_309_130_469_86, -1.830_017_607_401_705_6, 51.852_353_369_353_41]),
        (Some(3), Some(6), None, [125.081_811_543_494_41, 28.163_014_358_240_92, 40.837_679_460_306_084]),
        (Some(2), Some(5), None, [183.651_455_997_261_34, -1.725_233_726_257_871_2, 50.922_569_237_400_14]),
        (Some(3), Some(6), None, [154.773_595_129_800_8, 28.234_503_989_170_104, 42.781_381_144_059_55]),
    ];
    assert_eq!(fired(&world), shots);
}
