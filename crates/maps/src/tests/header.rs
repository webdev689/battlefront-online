use super::{chunk, crc, database, floats, holder, mini, type_name, wide};
use crate::{Marker, parse_map_header, parse_map_layout_header, parse_map_marker_header, parse_map_players};

fn header(minis: &[Vec<u8>]) -> Vec<u8> {
    chunk(0, &minis.concat())
}

#[test]
fn a_header_gives_the_kind_players_title_planet_tag_and_whose_map_it_is() {
    let bytes = header(&[
        mini(1, &2_i32.to_le_bytes()),
        mini(2, &4_i32.to_le_bytes()),
        mini(3, &(-1_i32).to_le_bytes()),
        mini(8, &wide("TEXT_MAP_KUAT")),
        mini(9, &wide("Kuat")),
        mini(10, &wide("control_space")),
        mini(11, &[1]),
    ]);
    let found = parse_map_header(&bytes);
    assert_eq!((found.kind, found.players, found.third, found.custom), (2, 4, -1, 1));
    assert_eq!((found.text_id.as_str(), found.planet.as_str()), ("TEXT_MAP_KUAT", "Kuat"));
    assert_eq!(found.tag, "CONTROL_SPACE");
    assert_eq!(parse_map_players(&bytes), Some(4));
}

#[test]
fn a_file_that_does_not_start_with_a_header_reads_as_the_defaults() {
    let defaults = parse_map_header(&chunk(1, &mini(2, &4_i32.to_le_bytes())));
    assert_eq!((defaults.kind, defaults.players, defaults.third, defaults.custom), (-1, 1, 0, 0));
    assert_eq!(parse_map_players(&chunk(1, &mini(2, &4_i32.to_le_bytes()))), None);
    assert_eq!(parse_map_header(&[0, 0, 0]).players, 1);
    // Players of the wrong size are passed over; a value running past the header ends it.
    let bytes = header(&[mini(2, &[4, 0]), mini(1, &1_i32.to_le_bytes()), vec![2, 9, 1]]);
    assert_eq!(parse_map_header(&bytes).players, 1);
    assert_eq!(parse_map_header(&bytes).kind, 1);
    assert_eq!(parse_map_players(&bytes), None);
}

#[test]
fn a_header_size_with_its_top_bit_is_read_for_the_header_but_not_for_the_players() {
    let mut bytes = header(&[mini(2, &3_i32.to_le_bytes())]);
    bytes[7] |= 0x80;
    assert_eq!(parse_map_header(&bytes).players, 3);
    assert_eq!(parse_map_players(&bytes), None);
}

fn marker(minis: &[Vec<u8>]) -> Vec<u8> {
    chunk(0xb, &minis.concat())
}

fn placed(id: u32, name: &str, x: f32, y: f32) -> Vec<u8> {
    marker(&[
        mini(0xc, &id.to_le_bytes()),
        mini(0xd, &crc(name).to_le_bytes()),
        mini(0xe, &floats(&[x])),
        mini(0xf, &floats(&[y])),
    ])
}

#[test]
fn markers_need_an_id_a_type_in_the_database_and_a_finite_place() {
    let database = database();
    let without_id = marker(&[mini(0xd, &crc("Trooper").to_le_bytes())]);
    let bytes = [
        header(&[]),
        holder(
            2,
            &[
                placed(7, "trooper", 0.25, 0.5),
                placed(8, "Nobody", 0.1, 0.1),
                placed(9, "Trooper", f32::INFINITY, 0.1),
                without_id,
                chunk(0xa, &placed(10, "Trooper", 0.1, 0.1)),
            ],
        ),
    ]
    .concat();
    let markers = parse_map_marker_header(&bytes, &database).unwrap();
    assert_eq!(markers.len(), 1);
    let Marker { id, crc: named, object_type, x, y } = markers[0];
    assert_eq!((id, named, x, y), (7, crc("Trooper"), 0.25, 0.5));
    assert_eq!(type_name(&database, object_type), "Trooper");
}

#[test]
fn markers_are_read_until_a_chunk_of_another_kind() {
    let database = database();
    let markers = |kinds: &[u32]| {
        let parts: Vec<Vec<u8>> = kinds.iter().map(|&kind| chunk(kind, &[])).collect();
        let bytes = [parts.concat(), holder(2, &[placed(1, "Trooper", 0.0, 0.0)])].concat();
        parse_map_marker_header(&bytes, &database).unwrap().len()
    };
    assert_eq!(markers(&[0, 3]), 1);
    assert_eq!(markers(&[0x13]), 0);
    assert_eq!(markers(&[2]), 0);
}

#[test]
fn a_marker_value_running_past_the_file_is_refused() {
    let mut bytes = holder(2, &[marker(&[mini(0xc, &7_u32.to_le_bytes())])]);
    bytes.truncate(bytes.len() - 2);
    for at in [4, 12] {
        let size = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) - 2;
        bytes[at..at + 4].copy_from_slice(&size.to_le_bytes());
    }
    assert!(parse_map_marker_header(&bytes, &database()).is_err());
}

#[test]
fn the_layout_reaches_as_far_as_the_first_terrain_head_says() {
    let database = database();
    let terrain = |cells: u32| holder(0x101, &[chunk(0, &mini(0, &cells.to_le_bytes())), chunk(0, &mini(0, &[9; 4]))]);
    let bytes =
        [holder(2, &[placed(3, "Trooper", 0.5, 0.5)]), holder(1, &[chunk(0x101, &[]), terrain(65), terrain(129)])]
            .concat();
    let layout = parse_map_layout_header(&bytes, &database).unwrap();
    assert_eq!(layout.markers.len(), 1);
    assert_eq!(layout.extent, 129.0 * 20.0);
    assert_eq!(parse_map_layout_header(&header(&[]), &database).unwrap().extent, 0.0);
}
