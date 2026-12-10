//! Squadrons in flight, a world's turns at a time: a squadron decided as one and flown, a fighter looping round to
//! what is behind it, two squadrons set on each other meeting in a dogfight, their fighters pairing off and tailing,
//! and one losing the fighter it tails, the history fighters keep of where they were, and the units fighters steer
//! round filed by cell. Every value expected is the reference's own: its `World`'s turns as the comparison takes them
//! (`updateSome`, `moveFighters` but the firing, `updateSquad`), on the same units.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use xml::Database;

use crate::moving::{attack, moving_to, world};
use crate::squads_turn::squadron;
use space::{FighterState, SquadronMode, World};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Dart"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed><Min_Speed>2</Min_Speed>
<Max_Rate_Of_Turn>4</Max_Rate_Of_Turn><OverrideAcceleration>0.2</OverrideAcceleration><Max_Lift>3</Max_Lift>
<Max_Thrust>0.2</Max_Thrust><Bank_Turn_Angle>30</Bank_Turn_Angle><Max_Rate_Of_Roll>3</Max_Rate_Of_Roll>
<Targeting_Max_Attack_Distance>600</Targeting_Max_Attack_Distance><Strafe_Distance>300</Strafe_Distance>
<Minimum_Follow_Distance>150</Minimum_Follow_Distance></SpaceUnit>
<Squadron Name="Dart_Squadron"><Squadron_Units>Dart, Dart</Squadron_Units><Squadron_Offsets>0, 0</Squadron_Offsets>
<Squadron_Offsets>-30, 30</Squadron_Offsets></Squadron>
<SpaceUnit Name="Wasp"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed><Min_Speed>2</Min_Speed>
<Max_Rate_Of_Turn>4</Max_Rate_Of_Turn><OverrideAcceleration>0.2</OverrideAcceleration><Max_Lift>3</Max_Lift>
<Max_Thrust>0.2</Max_Thrust><Bank_Turn_Angle>30</Bank_Turn_Angle><Max_Rate_Of_Roll>3</Max_Rate_Of_Roll>
<Targeting_Max_Attack_Distance>600</Targeting_Max_Attack_Distance><Strafe_Distance>300</Strafe_Distance></SpaceUnit>
<Squadron Name="Mixed_Squadron"><Squadron_Units>Dart, Wasp</Squadron_Units><Squadron_Offsets>0, 0</Squadron_Offsets>
<Squadron_Offsets>-30, 30</Squadron_Offsets></Squadron>
<SpaceUnit Name="Lancer"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed><Min_Speed>2</Min_Speed>
<Max_Rate_Of_Turn>4</Max_Rate_Of_Turn><OverrideAcceleration>0.2</OverrideAcceleration><Max_Lift>3</Max_Lift>
<Targeting_Max_Attack_Distance>600</Targeting_Max_Attack_Distance><Strafe_Distance>300</Strafe_Distance>
<Keep_Moving_In_Battle>Yes</Keep_Moving_In_Battle></SpaceUnit>
<Squadron Name="Lancer_Squadron"><Squadron_Units>Lancer, Lancer</Squadron_Units>
<Squadron_Offsets>0, 0</Squadron_Offsets><Squadron_Offsets>-30, 30</Squadron_Offsets></Squadron>
<SpaceUnit Name="Skiff"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Max_Rate_Of_Turn>4</Max_Rate_Of_Turn><OverrideAcceleration>0.2</OverrideAcceleration><OverrideDeceleration>0.005</OverrideDeceleration></SpaceUnit>
<Squadron Name="Skiff_Squadron"><Squadron_Units>Skiff</Squadron_Units></Squadron>
<SpaceUnit Name="Glider"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>4</Max_Speed>
<Max_Rate_Of_Turn>2</Max_Rate_Of_Turn></SpaceUnit>
<Squadron Name="Glider_Squadron"><Squadron_Units>Glider</Squadron_Units></Squadron>
<SpaceUnit Name="Looper"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>4</Max_Speed>
<Max_Rate_Of_Turn>0.5</Max_Rate_Of_Turn><Max_Lift>3</Max_Lift></SpaceUnit>
<Squadron Name="Looper_Squadron"><Squadron_Units>Looper</Squadron_Units></Squadron>
<Squadron Name="Hollow_Squadron"><Squadron_Units>Missing</Squadron_Units></Squadron>
<SpaceUnit Name="Cruiser"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Space_Layer>Capital</Space_Layer>
<Custom_Hard_XExtent>200</Custom_Hard_XExtent><Custom_Hard_YExtent>60</Custom_Hard_YExtent></SpaceUnit>
<SpaceUnit Name="Field"><Is_Asteroid_Field>Yes</Is_Asteroid_Field><Space_Layer>Capital</Space_Layer></SpaceUnit>
<SpaceUnit Name="Picket"><Space_Layer>Fighter,Frigate</Space_Layer></SpaceUnit>
<SpaceUnit Name="Tender"><Space_Layer>Fighter Corvette</Space_Layer></SpaceUnit>
<SpaceUnit Name="Hulk"><Space_Layer>supercapital</Space_Layer></SpaceUnit>
<SpaceUnit Name="Pylon"><Space_Layer>Fighter|StaticObject</Space_Layer></SpaceUnit>
<SpaceUnit Name="Buoy"><Space_Layer>Fighter</Space_Layer><Custom_Hard_XExtent>50</Custom_Hard_XExtent></SpaceUnit>
</Units>"#;

pub(super) fn database() -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", "<GameConstants/>"),
        (
            "Factions.xml",
            r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#,
        ),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>"),
        ("Units.xml", UNITS),
        ("HardPoints.xml", "<HardPoints/>"),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.as_bytes().to_vec()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// A turn of the world of a tenth of a second, as the comparison takes one.
pub(super) fn turn(world: &mut World, database: &Database) {
    turn_between(world, database, world.time + 0.1, |_| {});
}

/// A turn of a tenth of a second that the world's clock reads as the time given, with what is done between the
/// units' turns and the fighters'.
pub(super) fn turn_between(world: &mut World, database: &Database, at: f64, between: impl FnOnce(&mut World)) {
    world.time = at;
    world.interdictors.clear();
    world.begin_turns(database, 0.1);
    world.update_units(database, 0.1);
    between(world);
    world.end_turns(database, 0.1);
}

pub(super) fn known(value: f64) -> Option<f64> {
    (!value.is_nan()).then_some(value)
}

/// Where a fighter is and how it flies: its place, heading, pitch, roll and speed.
fn flying(world: &World, id: u32) -> [f64; 7] {
    let unit = &world.units[world.place_of(id).unwrap()];
    [unit.x, unit.y, unit.z, unit.heading, unit.pitch, unit.roll, unit.speed]
}

/// What a fighter keeps as it flies: the fighter it tails and until when, whether it attacks and what it fires at,
/// the way it loops and how long it steers clear, and how fast it turns.
pub(super) type Kept = (Option<u32>, f64, bool, Option<u32>, Option<f64>, Option<f64>, f64);

pub(super) fn kept(world: &World, id: u32) -> Kept {
    let FighterState { partner, lock, attacking, fire_at, looping, avoiding, yaw_rate, .. } = state(world, id);
    (partner, lock, attacking, fire_at, known(looping), known(avoiding), yaw_rate)
}

pub(super) fn state(world: &World, id: u32) -> FighterState {
    world.units[world.place_of(id).unwrap()].wing.as_ref().unwrap().flight
}

/// The course a fighter asked for: its goal on the plane and its height (none where it set none), the height to fly
/// at then, the speed it wants and once an obstacle is ahead, how much harder it may turn, whether it may loop, and
/// whether it leads.
pub(super) type Asked = ([f64; 2], Option<f64>, f64, f64, Option<f64>, f64, bool, bool);

pub(super) fn asked(world: &World, id: u32) -> Option<Asked> {
    state(world, id).course.map(|course| {
        let [x, y, z] = course.goal;
        let (want, turn) = (course.want, course.turn_factor);
        (
            [x, y],
            known(z),
            course.goal_height,
            want,
            known(course.want_if_hit),
            turn,
            course.loop_allowed,
            course.leader,
        )
    })
}

/// Where a unit was at its last two turns.
fn history(world: &World, id: u32) -> Option<[[f64; 3]; 2]> {
    world.units[world.place_of(id).unwrap()].history
}

#[test]
fn a_squadron_moved_is_decided_as_one_and_flown_its_fighters_keeping_where_they_were() {
    let database = database();
    let mut world = world(&database);
    let squad = squadron(&mut world, &database, "Dart_Squadron", 1, [0.0; 3]);
    assert_eq!((world.squads[squad].id, world.squads[squad].fighters.as_slice()), (1, &[2, 3][..]));
    world.set_squad_order(squad, moving_to(2000.0, 500.0), false);
    for _ in 0..5 {
        turn(&mut world, &database);
    }
    let flown = [
        [
            58.173_170_761_050_415,
            6.777_366_496_686_883,
            27.045_829_440_691_676,
            0.248_593_081_371_372_7,
            0.500_243_952_980_038_3,
            -0.000_008_547_510_262_524_316,
            150.0,
        ],
        [
            26.061_014_066_324_567,
            32.492_652_163_938_38,
            22.614_658_579_478_263,
            0.193_604_595_929_436_27,
            0.394_214_561_050_338_7,
            0.048_224_426_204_067_17,
            145.964_646_933_675_94,
        ],
    ];
    assert_eq!([flying(&world, 2), flying(&world, 3)], flown);
    let kept_after = [(None, 0.0, false, None, None, None, 0.0), (None, 0.0, false, None, None, None, 0.0)];
    assert_eq!([kept(&world, 2), kept(&world, 3)], kept_after);
    let courses = [
        Some(([114.833_967_609_112_35, 21.160_359_012_637_93], None, 59.0, 150.0, Some(60.0), 1.0, true, true)),
        Some((
            [76.507_049_080_578_07, 42.383_120_234_544_535],
            None,
            46.0,
            145.964_646_933_675_94,
            Some(60.0),
            1.0,
            true,
            false,
        )),
    ];
    assert_eq!([asked(&world, 2), asked(&world, 3)], courses);
    let were = [
        [
            [45.415_792_517_883_09, 3.538_985_005_394_662_8, 19.851_235_242_433_035],
            [33.294_144_333_373_57, 0.461_869_367_516_440_5, 11.568_904_372_315_469],
        ],
        [
            [12.835_907_283_887_503, 29.899_732_892_382_3, 17.008_402_985_139_302],
            [1.320_189_552_207_141_4, 28.213_680_663_975_857, 10.518_071_548_942_128],
        ],
    ];
    assert_eq!([history(&world, 2), history(&world, 3)], were.map(Some));
    assert_eq!((world.squads[squad].plan.travel, world.squads[squad].plan.mode), (150.0, Some(SquadronMode::Move)));
}

#[test]
fn a_fighter_set_on_what_is_behind_it_loops_over_and_one_that_cannot_lift_turns_round() {
    let database = database();
    let mut world = world(&database);
    let looper = squadron(&mut world, &database, "Looper_Squadron", 1, [0.0, -500.0, 0.0]);
    let glider = squadron(&mut world, &database, "Glider_Squadron", 1, [0.0, 500.0, 0.0]);
    assert_eq!(
        (world.squads[looper].fighters.as_slice(), world.squads[glider].fighters.as_slice()),
        (&[2][..], &[4][..])
    );
    world.set_squad_order(looper, moving_to(-3000.0, -500.0), false);
    world.set_squad_order(glider, moving_to(-3000.0, 500.0), false);
    let mut seen = Vec::new();
    for at in 0..25 {
        turn(&mut world, &database);
        if [1, 2, 18, 19, 24].contains(&at) {
            seen.push((kept(&world, 2).4, flying(&world, 2)));
        }
    }
    let looping = [
        (
            Some(-1.0),
            [
                18.364_377_293_849_028,
                -500.480_888_143_483_7,
                1.389_138_049_557_25,
                -0.026_179_938_779_914_94,
                0.0,
                0.0,
                96.0,
            ],
        ),
        (
            Some(-1.0),
            [
                28.553_828_101_567_895,
                -500.747_708_303_167_7,
                -0.225_265_629_657_932_73,
                -0.026_179_938_779_914_94,
                -0.157_079_632_679_489_66,
                0.0,
                103.2,
            ],
        ),
        (
            None,
            [
                23.910_535_446_737_626,
                -502.168_751_535_142_1,
                -133.390_363_095_981_43,
                3.141_382_570_413_526_3,
                -0.261_799_387_799_149_35,
                1.308_996_938_995_746,
                120.0,
            ],
        ),
        (
            None,
            [
                11.976_272_965_394_69,
                -502.166_245_693_092_26,
                -134.644_704_655_193_27,
                3.141_382_683_177_549_8,
                -0.104_719_755_119_659_7,
                1.047_197_551_196_596_5,
                120.0,
            ],
        ),
        (
            None,
            [
                -45.220_976_901_320_4,
                -502.154_255_293_358_6,
                -118.282_365_430_584_4,
                3.141_383_245_772_489,
                0.377_414_553_896_406_77,
                0.0,
                120.0,
            ],
        ),
    ];
    assert_eq!(seen, looping);
    assert_eq!(
        flying(&world, 4),
        [37.914_170_401_546_9, 285.219_417_836_955_7, 72.677_764_195_409_52, -2.617_993_877_991_494_4, 0.0, 0.0, 120.0]
    );
    assert_eq!(kept(&world, 4), (None, 0.0, false, None, None, None, 0.0));
    assert_eq!(
        asked(&world, 4),
        Some(([-66.282_942_091_912_63, 298.179_441_275_341_45], None, 83.0, 120.0, None, 1.0, true, true))
    );
}

/// Each fighter of two squadrons, the first's then the second's, as it keeps and as it asks to fly.
fn dogfighters(world: &World) -> (Vec<Kept>, Vec<Option<Asked>>) {
    let fighters =
        [2, 3, 5, 6].into_iter().filter(|&id| world.place_of(id).is_some_and(|place| !world.units[place].dead));
    fighters.map(|id| (kept(world, id), asked(world, id))).unzip()
}

/// Two squadrons' dogfight cells, modes and whether they close out of formation.
fn dogs(world: &World, first: usize, second: usize) -> ([f64; 2], [Option<SquadronMode>; 2], [bool; 2]) {
    let [one, other] = [&world.squads[first].plan, &world.squads[second].plan];
    ([one.dog_key, other.dog_key], [one.mode, other.mode], [one.approach, other.approach])
}

#[test]
fn two_squadrons_set_on_each_other_meet_in_a_dogfight_and_pair_off_their_fighters_tailing() {
    let database = database();
    let mut world = world(&database);
    let first = squadron(&mut world, &database, "Dart_Squadron", 1, [0.0; 3]);
    let second = squadron(&mut world, &database, "Dart_Squadron", 2, [250.0, 0.0, PI]);
    for unit in &mut world.units {
        unit.seen_by = 3;
    }
    let ids = (world.squads[first].id, world.squads[second].id);
    assert_eq!((ids, world.squads[second].fighters.as_slice()), ((1, 4), &[5, 6][..]));
    world.set_squad_order(first, attack(4), false);
    world.set_squad_order(second, attack(1), false);
    let combat = [Some(SquadronMode::Combat); 2];
    turn(&mut world, &database);
    assert_eq!(dogs(&world, first, second), ([-1.0; 2], combat, [false; 2]));
    assert_eq!(
        dogfighters(&world),
        (
            [
                (None, 0.0, false, None, None, None, 0.0),
                (None, 0.0, false, None, None, None, 0.0),
                (None, 0.0, false, None, None, None, 0.0),
                (None, 0.0, false, None, None, None, 0.0)
            ]
            .to_vec(),
            [
                Some((
                    [-50.344_291_744_587_146, -32.641_266_653_362_19],
                    None,
                    59.0,
                    60.0,
                    Some(60.0),
                    1.0,
                    false,
                    true
                )),
                Some(([137.5, 22.5], None, 46.0, 60.0, Some(60.0), 1.0, false, false)),
                Some((
                    [199.655_708_255_412_86, -32.641_266_653_362_19],
                    None,
                    70.0,
                    60.0,
                    Some(60.0),
                    1.0,
                    false,
                    true
                )),
                Some(([112.5, -22.499_999_999_999_982], None, 57.0, 60.0, Some(60.0), 1.0, false, false))
            ]
            .to_vec()
        )
    );
    turn(&mut world, &database);
    assert_eq!(dogs(&world, first, second), ([204_850.0; 2], combat, [false; 2]));
    assert_eq!(
        dogfighters(&world),
        (
            [
                (None, 0.0, true, Some(4), None, None, 0.0),
                (None, 0.0, true, Some(4), None, None, 0.0),
                (None, 0.0, true, Some(1), None, None, 0.0),
                (None, 0.0, true, Some(1), None, None, 0.0)
            ]
            .to_vec(),
            [
                Some((
                    [240.145_729_197_615_94, -2.094_589_919_520_044_6],
                    Some(1.595_631_543_410_355),
                    1.595_631_543_410_355,
                    150.0,
                    Some(60.0),
                    1.0,
                    true,
                    true
                )),
                Some((
                    [38.537_081_463_588_656, 22.478_908_313_252_933],
                    None,
                    46.0,
                    110.891_738_233_361_98,
                    Some(60.0),
                    1.0,
                    true,
                    false
                )),
                Some(([200.0, 200.0], None, 70.0, 150.0, Some(60.0), 1.0, true, true)),
                Some((
                    [228.090_338_070_702_44, -35.327_260_252_994_95],
                    None,
                    57.0,
                    98.262_717_789_553_34,
                    Some(60.0),
                    1.0,
                    true,
                    false
                ))
            ]
            .to_vec()
        )
    );
    turn(&mut world, &database);
    assert_eq!(
        dogfighters(&world),
        (
            [
                (Some(5), 10.3, true, Some(4), None, None, 0.0),
                (Some(6), 10.3, true, Some(4), None, None, 0.0),
                (None, 10.3, true, Some(1), None, None, 0.0),
                (None, 10.3, true, Some(1), None, None, 0.0)
            ]
            .to_vec(),
            [
                Some((
                    [228.733_051_002_074_1, -2.094_589_919_520_046],
                    Some(5.303_835_475_909_723_5),
                    5.303_835_475_909_723_5,
                    120.0,
                    Some(60.0),
                    1.0,
                    true,
                    true
                )),
                Some((
                    [260.678_155_557_896_56, -30.827_612_474_093_296],
                    Some(4.632_116_514_454_5),
                    4.632_116_514_454_5,
                    98.262_717_789_553_34,
                    Some(60.0),
                    1.0,
                    true,
                    false
                )),
                Some(([200.0, 200.0], None, 70.0, 150.0, Some(60.0), 1.0, true, true)),
                Some((
                    [200.116_962_345_569_33, -32.094_589_919_520_05],
                    None,
                    57.0,
                    122.765_249_003_628_92,
                    Some(60.0),
                    1.0,
                    true,
                    false
                ))
            ]
            .to_vec()
        )
    );
    turn(&mut world, &database);
    turn(&mut world, &database);
    assert_eq!(
        dogfighters(&world).1,
        [
            Some((
                [202.749_771_432_602_53, 6.479_976_375_441_998],
                Some(13.818_320_041_177_87),
                13.818_320_041_177_87,
                150.0,
                Some(60.0),
                1.0,
                true,
                true
            )),
            Some((
                [238.797_669_004_035_13, -29.494_316_461_632_348],
                Some(16.623_561_793_612_375),
                16.623_561_793_612_375,
                134.262_717_789_553_34,
                Some(60.0),
                1.0,
                true,
                false
            )),
            Some(([200.0, 200.0], None, 70.0, 150.0, Some(60.0), 1.0, true, true)),
            Some((
                [145.827_256_918_645_96, -1.015_575_678_234_455_4],
                None,
                57.0,
                165.357_915_495_637_31,
                Some(60.0),
                1.102_386_103_304_248_8,
                true,
                false
            ))
        ]
        .to_vec()
    );
    for _ in 0..3 {
        turn(&mut world, &database);
    }
    assert_eq!(dogs(&world, first, second), ([204_850.0; 2], combat, [false; 2]));
    assert_eq!(
        dogfighters(&world),
        (
            [
                (Some(5), 10.3, true, Some(4), None, None, 0.0),
                (Some(6), 10.3, true, Some(4), None, None, 0.0),
                (None, 10.3, true, Some(1), None, None, 0.0),
                (None, 10.3, true, Some(1), None, None, 0.0)
            ]
            .to_vec(),
            [
                Some((
                    [174.197_771_404_308_4, 38.209_845_314_114_97],
                    Some(26.010_664_228_638_802),
                    26.010_664_228_638_802,
                    60.0,
                    Some(60.0),
                    1.0,
                    true,
                    true
                )),
                Some((
                    [197.626_682_403_150_82, -8.745_322_603_268_368],
                    Some(32.370_905_942_032_714),
                    32.370_905_942_032_714,
                    60.0,
                    Some(60.0),
                    1.0,
                    true,
                    false
                )),
                Some(([200.0, 200.0], None, 70.0, 150.0, Some(60.0), 1.0, true, true)),
                Some((
                    [122.835_673_570_144_14, 67.171_608_346_210_82],
                    None,
                    57.0,
                    169.111_799_318_541_24,
                    Some(60.0),
                    1.127_411_995_456_941_7,
                    true,
                    false
                ))
            ]
            .to_vec()
        )
    );
    let flown = [
        [
            95.283_425_564_951_26,
            6.638_097_649_828_402,
            8.651_565_820_809_518,
            0.380_572_021_952_355_84,
            0.201_464_625_852_820_77,
            0.147_382_100_186_652_38,
            96.0,
        ],
        [
            70.283_176_376_659_47,
            11.468_435_008_532_763,
            12.548_694_403_761_21,
            -0.157_420_723_198_518_66,
            0.152_540_393_742_241_35,
            0.046_204_531_625_400_946,
            150.382_083_977_034_6,
        ],
        [
            169.721_074_084_910_36,
            51.987_702_954_942_92,
            29.900_371_150_705_464,
            1.884_955_592_153_876_5,
            0.262_311_625_556_477_8,
            -0.523_598_775_598_298_8,
            150.0,
        ],
        [
            186.063_133_771_075_34,
            2.992_306_514_588_886_3,
            36.178_846_647_033_32,
            2.348_723_741_329_801_7,
            0.227_120_567_375_833_47,
            -0.169_692_606_389_236_1,
            169.111_799_318_541_24,
        ],
    ];
    assert_eq!([2, 3, 5, 6].map(|id| flying(&world, id)), flown);
    // The fighter tailed killed: the one tailing it keeps to its lock with none, and its leader goes back to the cell.
    world.kill(&database, 5, None);
    turn(&mut world, &database);
    assert_eq!(world.squads[second].fighters, [6]);
    assert_eq!(
        dogfighters(&world),
        (
            [
                (None, 10.3, true, Some(4), None, None, 0.0),
                (Some(6), 10.3, true, Some(4), None, None, 0.0),
                (None, 10.3, true, Some(1), None, None, 0.0)
            ]
            .to_vec(),
            [
                Some(([200.0, 200.0], None, 59.0, 150.0, Some(60.0), 1.0, true, true)),
                Some((
                    [186.063_133_771_075_34, 2.992_306_514_588_886_3],
                    Some(36.178_846_647_033_32),
                    36.178_846_647_033_32,
                    60.0,
                    Some(60.0),
                    1.0,
                    true,
                    false
                )),
                Some(([200.0, 200.0], None, 57.0, 150.0, Some(60.0), 1.0, true, true))
            ]
            .to_vec()
        )
    );
}

#[test]
fn fighters_steer_round_the_live_ships_of_a_steering_layer_filed_by_every_cell_their_reach_meets() {
    let database = database();
    let mut world = world(&database);
    let unit = |world: &mut World, name: &str, player: i32, at: [f64; 3]| {
        let kind = database.object_type(name).unwrap();
        world.spawn(&database, &kind, player, at).unwrap()
    };
    let ids = [
        unit(&mut world, "Cruiser", 1, [1000.0, 1000.0, 0.5]),
        unit(&mut world, "Field", -1, [0.0; 3]),
        unit(&mut world, "Cruiser", 2, [-500.0, 300.0, 0.0]),
        unit(&mut world, "Buoy", 1, [50.0, 50.0, 0.0]),
        unit(&mut world, "Cruiser", 2, [3000.0, -2048.0, 0.0]),
    ];
    assert_eq!(ids, [1, 2, 3, 4, 5]);
    world.kill(&database, 3, None);
    turn(&mut world, &database);
    let obstacles: Vec<u32> = world.obstacles.iter().map(|&place| world.units[place].id).collect();
    assert_eq!(obstacles, [1, 5]);
    let filed = |x: f64, y: f64| world.probe_grid.filed(x, y).to_vec();
    let cells = [[0.0, 0.0], [0.0, 1.0], [1.0, 0.0], [1.0, 1.0], [2.0, -3.0], [2.0, -2.0], [3.0, -3.0], [3.0, -2.0]];
    assert_eq!(cells.map(|[x, y]| filed(x, y)), [[0], [0], [0], [0], [1], [1], [1], [1]].map(Vec::from));
    assert_eq!(
        [filed(-1.0, 0.0), filed(2.0, -1.0), filed(4.0, -2.0), filed(0.0, 2.0)],
        [vec![], vec![], vec![], vec![]]
    );
}

#[test]
fn a_first_fighter_flying_at_a_squadron_with_no_fighters_has_no_height_to_fly_at_and_flies_level() {
    let database = database();
    let mut world = world(&database);
    let squad = squadron(&mut world, &database, "Dart_Squadron", 1, [0.0; 3]);
    let hollow = squadron(&mut world, &database, "Hollow_Squadron", 2, [250.0, 0.0, 0.0]);
    let enemy = &world.squads[hollow];
    assert_eq!((enemy.id, enemy.fighters.len(), enemy.dead, enemy.x, enemy.y), (4, 0, false, 250.0, 0.0));
    world.set_squad_order(squad, attack(4), false);
    turn(&mut world, &database);
    turn(&mut world, &database);
    assert_eq!(dogs(&world, squad, hollow), ([204_850.0, -1.0], [Some(SquadronMode::Combat), None], [false; 2]));
    let course = state(&world, 2).course.unwrap();
    let (goal, height) = (course.goal, course.goal_height);
    assert_eq!(([goal[0], goal[1]], goal[2].is_nan(), height.is_nan(), course.want), ([250.0, 0.0], true, true, 150.0));
    assert_eq!(
        flying(&world, 2),
        [21.854_270_802_384_058, -2.094_589_919_520_044_6, 1.595_631_543_410_355, 0.0, 0.0, 0.0, 120.0]
    );
    let wingman = Some((
        [38.537_081_463_588_656, 22.478_908_313_252_933],
        None,
        46.0,
        110.891_738_233_361_98,
        Some(60.0),
        1.0,
        true,
        false,
    ));
    assert_eq!(asked(&world, 3), wingman);
    turn(&mut world, &database);
    let flown = [
        [
            35.653_689_241_794_076,
            -1.967_898_427_813_921,
            1.595_631_543_410_355,
            0.009_180_671_841_794_769,
            0.0,
            0.009_180_671_841_794_769,
            138.0,
        ],
        [
            1.384_405_177_101_225_3,
            28.214_363_344_024_1,
            10.550_788_144_562_254,
            -0.006_355_335_316_054_95,
            0.471_238_898_038_468_97,
            0.081_491_353_058_864_18,
            121.773_769_260_256_33,
        ],
    ];
    assert_eq!([flying(&world, 2), flying(&world, 3)], flown);
}
