use crate::{chunk, floats, holder, mini, text};
use models::{Error, Group, SAMPLES, parse_particles};

/// A file of one particle system holding these emitters.
fn system(name: &str, leave: u8, emitters: &[Vec<u8>]) -> Vec<u8> {
    holder(0x900, &[chunk(0, &text(name)), chunk(2, &[leave]), holder(0x800, emitters)])
}

fn emitter(parts: &[Vec<u8>]) -> Vec<u8> {
    holder(0x700, parts)
}

fn settings(minis: &[Vec<u8>]) -> Vec<u8> {
    chunk(0x02, &minis.concat())
}

fn number(value: u32) -> Vec<u8> {
    value.to_le_bytes().to_vec()
}

/// A group holding one shape: its kind, then fifteen values, the ninth and eleventh read as flags by their first byte.
fn group(kind: u32, values: [f32; 15]) -> Vec<u8> {
    holder(0x1100, &[chunk(0x1101, &[number(kind), floats(&values)].concat())])
}

fn groups(velocity: Vec<u8>, position: Vec<u8>) -> Vec<u8> {
    holder(0x29, &[velocity, group(0, [0.0; 15]), position])
}

/// A track's first and last values and how to go between them, then its keys of a value and a time.
fn track(ends: &[Vec<u8>], keys: &[(Vec<u8>, f32)]) -> [Vec<u8>; 2] {
    let keys = keys.iter().map(|(value, time)| mini(5, &[value.clone(), floats(&[*time])].concat()));
    [chunk(0, &ends.concat()), chunk(1, &keys.collect::<Vec<_>>().concat())]
}

#[test]
fn reads_an_emitter_and_works_out_its_grid_interval_and_speed() {
    let spark = emitter(&[
        chunk(0x03, &text("Data\\Art/Textures\\SPARK.TGA")),
        chunk(0x16, &text("Sparks")),
        settings(&[
            mini(0x07, &[1]),
            mini(0x10, &number(17)),
            mini(0x17, &floats(&[2.5])),
            mini(0x24, &floats(&[1.0])),
            mini(0x25, &floats(&[0.5])),
            mini(0x27, &number(8)),
            mini(0x0a, &floats(&[3.0, 4.0, 0.0])),
            mini(0x0c, &floats(&[-1.0])),
        ]),
        groups(group(3, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -4.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]), Vec::new()),
    ]);
    let system = parse_particles(&system("Effect", 0, &[spark])).unwrap().unwrap();
    assert_eq!((system.name.as_str(), system.leave), ("Effect", false));
    let spark = &system.emitters[0];
    assert_eq!((spark.name.as_str(), spark.texture.as_str()), ("Sparks", "SPARK.TGA"));
    assert_eq!((spark.random_rotation, spark.grid, spark.interval), (1.0, 4, 0.5));
    // The burst ends at 1 + 8 × 0.5 = 5 seconds, which is still short; the sphere's radius counts as it is.
    assert!(spark.short_effect);
    assert_eq!(spark.velocity.speed(), -4.0);
    assert_eq!(spark.max_speed, 5.0 - 4.0 - 1.0);
    assert_eq!((spark.position, spark.per_second, spark.blend), (Group::default(), 5, 1));
}

#[test]
fn bakes_tracks_in_a_line_along_a_cosine_or_held() {
    let line = track(&[mini(2, &[0]), mini(3, &[255])], &[]);
    let cosine =
        track(&[mini(2, &floats(&[1.0])), mini(3, &floats(&[1.0])), mini(4, &number(1))], &[(floats(&[9.0]), 0.5)]);
    let held = track(&[mini(2, &floats(&[3.0])), mini(3, &floats(&[7.0]))], &[]);
    let none = track(&[], &[]);
    let pairs = [line, none.clone(), none.clone(), none, cosine, held].concat();
    let file = system("", 1, &[emitter(&[holder(0x01, &pairs)])]);
    let tracks = parse_particles(&file).unwrap().unwrap().emitters[0].tracks;
    assert_eq!((tracks[0][16], tracks[0][31]), (127.5, 247.031_25));
    assert_eq!(tracks[1], [255.0; SAMPLES]);
    // A quarter through, halfway to the key along the cosine, which falls just short of 5 before it is a 32-bit float.
    assert_eq!((tracks[4][0], tracks[4][8], tracks[4][16], tracks[4][24]), (1.0, 5.0, 9.0, 5.0));
    assert_eq!(tracks[5], [3.0; SAMPLES]);
    assert_eq!(tracks[6], [0.0; SAMPLES]);
}

#[test]
fn links_trails_to_the_last_emitter_of_an_index_and_marks_those_started() {
    let leader = emitter(&[chunk(0x36, &[mini(0x37, &number(2)), mini(0x39, &number(5))].concat())]);
    let indexed = |index: u32| emitter(&[settings(&[mini(0x14, &number(index))])]);
    let file = system("", 1, &[leader, indexed(5), indexed(5), indexed(2)]);
    let system = parse_particles(&file).unwrap().unwrap();
    let slaves = system.emitters.iter().map(|emitter| emitter.slave).collect::<Vec<_>>();
    assert_eq!((system.emitters[0].trail, slaves), (Some(2), vec![false, false, true, true]));
}

#[test]
fn weather_falls_in_its_cube_and_is_listed_only_where_every_emitter_is_weather() {
    let weather = emitter(&[settings(&[mini(0x3d, &[1]), mini(0x3e, &floats(&[300.0])), mini(0x07, &[1])])]);
    let alone = parse_particles(&system("", 1, std::slice::from_ref(&weather))).unwrap().unwrap();
    let rain = &alone.emitters[0];
    assert_eq!((rain.position.kind, rain.position.cube, rain.burst), (2, 150.0, false));
    assert_eq!(alone.listed().count(), 1);
    let mixed = parse_particles(&system("", 1, &[weather, emitter(&[])])).unwrap().unwrap();
    assert_eq!((mixed.emitters.len(), mixed.listed().count()), (2, 1));
    assert!(!mixed.listed().next().unwrap().weather);
}

#[test]
fn reach_is_the_farthest_listed_emitter_and_at_most_50000() {
    let near = emitter(&[
        settings(&[
            mini(0x0f, &floats(&[2.0])),
            mini(0x13, &floats(&[-0.5])),
            mini(0x09, &floats(&[1.0])),
            mini(0x0a, &floats(&[3.0, 4.0, 0.0])),
            mini(0x0c, &floats(&[-1.0])),
        ]),
        groups(
            group(3, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -4.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
            group(2, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
        ),
    ]);
    let far_weather = emitter(&[settings(&[mini(0x3d, &[1]), mini(0x3e, &floats(&[1e6]))])]);
    let mixed = parse_particles(&system("", 1, &[near.clone(), far_weather])).unwrap().unwrap();
    // Life 3, speed 4 + 1, pushes 5 + 1, size half the default 5, from a cube's corner at √3.
    assert_eq!(mixed.reach(), 3.0_f64.sqrt() + 5.0 * 3.0 + 0.5 * 6.0 * 3.0 * 3.0 + 2.5);
    let far = emitter(&[settings(&[mini(0x0f, &floats(&[1e6])), mini(0x09, &floats(&[1.0]))])]);
    assert_eq!(parse_particles(&system("", 1, &[near, far])).unwrap().unwrap().reach(), 50_000.0);
}

#[test]
fn a_value_past_the_end_reads_no_system_and_a_file_without_emitters_has_none() {
    let cut = system("", 1, &[emitter(&[chunk(0x02, &[0x0c, 4, 0, 0])])]);
    assert_eq!(parse_particles(&cut), Err(Error::PastEnd));
    assert_eq!(parse_particles(&system("", 1, &[])), Ok(None));
    assert_eq!(parse_particles(&chunk(0x200, &[])), Ok(None));
}
