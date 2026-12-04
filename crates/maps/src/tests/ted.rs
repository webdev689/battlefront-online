use super::{chunk, crc, database, floats, holder, mini, text, type_name, wide};
use crate::{Error, parse_ted};

/// An environment chunk, padded past the 100 bytes below which the reference passes one over.
fn environment(minis: &[Vec<u8>]) -> Vec<u8> {
    chunk(6, &[minis.concat(), mini(200, &[0; 100])].concat())
}

fn named(name: &str) -> Vec<u8> {
    environment(&[mini(0x14, &text(name))])
}

fn number(kind: u8, value: f32) -> Vec<u8> {
    mini(kind, &floats(&[value]))
}

fn placement(minis: &[Vec<u8>]) -> Vec<u8> {
    chunk(0x4b0, &minis.concat())
}

fn object(hints: &[&str], placements: &[Vec<u8>]) -> Vec<u8> {
    let hints: Vec<Vec<u8>> = hints.iter().map(|hint| chunk(0, &mini(1, &text(hint)))).collect();
    holder(0x44c, &[holder(0x482, &hints), holder(0x459, placements)])
}

#[test]
fn a_space_map_has_its_title_its_corners_and_the_corners_of_its_play() {
    let corners = [mini(4, &floats(&[-100.0, -200.0, 0.0])), mini(5, &floats(&[100.0, 200.0, 0.0]))];
    let play = mini(7, &floats(&[-50.0, -60.0, 0.0]));
    let bytes = [
        chunk(0, &[mini(8, &wide("TEXT_SPACE_KUAT")), mini(9, &wide("Kuat"))].concat()),
        holder(1, &[chunk(0x103, &[corners.concat(), play].concat())]),
    ]
    .concat();
    let map = parse_ted(&bytes, &database()).unwrap();
    assert_eq!((map.text_id.as_str(), map.planet.as_str()), ("TEXT_SPACE_KUAT", "Kuat"));
    assert_eq!((map.min, map.max), ([-100.0, -200.0], [100.0, 200.0]));
    assert_eq!((map.play_min, map.play_max), ([-50.0, -60.0], [100.0, 200.0]));
    assert!(map.terrain.is_none() && map.zones.is_empty());
    let bare = parse_ted(&[], &database()).unwrap();
    assert_eq!(
        (bare.min, bare.max, bare.play_min, bare.play_max),
        ([-5000.0; 2], [5000.0; 2], [-5000.0; 2], [5000.0; 2])
    );
}

#[test]
fn environments_are_read_two_chunks_down_or_deeper_and_in_space_the_first_is_the_one_used() {
    let bytes = holder(
        1,
        &[
            named("Shallow"),
            holder(0x100, &[named("Day"), chunk(6, &mini(0x14, &text("Small"))), holder(0x100, &[named("Night")])]),
            holder(0x100, &[chunk(8, &mini(37, &1_i32.to_le_bytes()))]),
        ],
    );
    let map = parse_ted(&bytes, &database()).unwrap();
    let names: Vec<&str> = map.environments.iter().map(|found| found.name.as_str()).collect();
    assert_eq!(names, ["Day", "Night"]);
    assert_eq!(map.active_environment, Some(0));
    assert_eq!(map.environment().unwrap().name, "Day");
    assert_eq!(parse_ted(&[], &database()).unwrap().active_environment, None);
}

#[test]
fn an_environment_has_its_lights_fog_weather_and_skies() {
    let database = database();
    let bytes = holder(
        1,
        &[holder(
            0x100,
            &[environment(&[
                mini(0x14, &text("Dusk")),
                mini(0, &floats(&[1.0, 0.5, 0.0])),
                number(5, 2.0),
                number(8, 0.0),
                number(11, 0.0),
                mini(16, &[1]),
                number(17, 10.0),
                number(18, 20.0),
                mini(41, &text("RAIN")),
                mini(25, &text("stars")),
                number(29, 0.5),
                number(31, 0.25),
                mini(50, &text(" clouds ")),
                mini(51, &text("Trooper")),
            ])],
        )],
    );
    let map = parse_ted(&bytes, &database).unwrap();
    let dusk = &map.environments[0];
    assert_eq!((dusk.name.as_str(), dusk.weather.as_str()), ("Dusk", "RAIN"));
    let sun = &dusk.lights[0];
    assert_eq!((sun.color, sun.intensity, sun.specular), ([2.0, 1.0, 0.0], 2.0, [1.0; 3]));
    assert_eq!((sun.direction, sun.native_direction), ([1.0, 0.0, 0.0], [0.0, -1.0, 0.0]));
    // A light the file leaves out is white at half strength, tilted 0.7 up.
    let fill = &dusk.lights[1];
    assert_eq!((fill.color, fill.intensity), ([0.5; 3], 0.5));
    assert_eq!(fill.direction, [libm::cos(0.7), 0.0, libm::sin(0.7)]);
    assert_eq!((dusk.ambient, dusk.shadow), ([0.0; 3], [0.5; 3]));
    assert!(dusk.fog.on);
    assert_eq!((dusk.fog.start, dusk.fog.end, dusk.fog.color), (10.0, 20.0, [0.8; 3]));
    // Every text naming a sky counts, the one giving a sky's angles too.
    let names = |places: &[usize]| places.iter().map(|&at| type_name(&database, at)).collect::<Vec<_>>();
    assert_eq!(names(&dusk.skydomes), ["Stars"]);
    assert_eq!(names(&dusk.land_skies), ["Clouds"]);
    assert_eq!(dusk.sky_angles.get("STARS"), Some(&[0.5, 0.25]));
}

#[test]
fn an_object_has_the_type_its_crc_names_the_values_of_its_first_placement_and_its_last_hint() {
    let database = database();
    let trooper = placement(&[
        mini(0, &5_u32.to_le_bytes()),
        mini(1, &crc("Trooper").to_le_bytes()),
        mini(2, &1_i32.to_le_bytes()),
        number(3, 2.0),
        mini(4, &floats(&[1.0, 2.0, 3.0])),
        mini(5, &floats(&[0.0, 0.0, 1.5])),
    ]);
    let stars = placement(&[mini(1, &crc("Stars").to_le_bytes())]);
    let unknown = placement(&[mini(1, &crc("Nobody").to_le_bytes())]);
    let bytes = [
        object(&[], std::slice::from_ref(&stars)),
        holder(1, &[holder(9, &[object(&["Gate", "Bridge"], &[trooper, stars]), object(&["Lost"], &[unknown])])]),
    ]
    .concat();
    let map = parse_ted(&bytes, &database).unwrap();
    assert_eq!(map.objects.len(), 2);
    let (first, second) = (&map.objects[0], &map.objects[1]);
    assert_eq!((type_name(&database, first.object_type), first.owner, first.scale), ("Stars", -1, 1.0));
    assert_eq!((first.id, first.hint.as_str()), (0, ""));
    assert_eq!((type_name(&database, second.object_type), second.id, second.owner), ("Trooper", 5, 1));
    assert_eq!((second.position, second.rotation, second.scale), ([1.0, 2.0, 3.0], [0.0, 0.0, 1.5], 2.0));
    assert_eq!((second.crc, second.hint.as_str()), (crc("Trooper"), "Bridge"));
}

#[test]
fn a_value_running_past_the_end_of_the_file_is_refused() {
    let bytes = chunk(0, &[8, 10, b'a', 0]);
    assert_eq!(parse_ted(&bytes, &database()), Err(Error::Read(models::chunks::Error::PastEnd)));
    // Within the file, a value runs on past its chunk into the next.
    let bytes = [chunk(0, &[9, 4, b'O', 0]), chunk(b'k'.into(), &[])].concat();
    assert_eq!(parse_ted(&bytes, &database()).unwrap().planet, "Ok");
}

#[test]
fn chunks_are_read_however_deeply_they_nest() {
    let depth = 100_000;
    let inner = object(&["Deep"], &[placement(&[mini(1, &crc("Trooper").to_le_bytes())])]);
    let mut bytes = Vec::with_capacity(depth * 8 + inner.len());
    for level in 0..depth {
        let size = u32::try_from(inner.len() + (depth - 1 - level) * 8).unwrap();
        bytes.extend(0x100_u32.to_le_bytes());
        bytes.extend((size | 0x8000_0000).to_le_bytes());
    }
    bytes.extend(inner);
    let map = parse_ted(&bytes, &database()).unwrap();
    assert_eq!(map.objects[0].hint, "Deep");
}
