use super::{chunk, database, floats, holder, mini, text};
use crate::{Map, OUTSIDE_MAP, ZoneLink, parse_ted};

/// A terrain's head: its width and depth in cells, then any other values.
fn head(width: u32, depth: u32, values: &[Vec<u8>]) -> Vec<u8> {
    chunk(0, &[mini(0, &width.to_le_bytes()), mini(1, &depth.to_le_bytes()), values.concat()].concat())
}

/// A grid of cells, row by row along x: each a height in 512ths of 25, a texture layer and a shade.
fn grid(cells: &[(i16, u8, u8)]) -> Vec<u8> {
    let bytes: Vec<u8> = cells
        .iter()
        .flat_map(|&(height, layer, shade)| {
            let [low, high] = height.to_le_bytes();
            [low, high, layer, shade]
        })
        .collect();
    chunk(5, &bytes)
}

/// A map of the given chunks, which lie one chunk down.
fn land(parts: &[Vec<u8>]) -> Map {
    parse_ted(&holder(1, parts), &database()).unwrap()
}

/// A plain terrain of a width and depth; a depth of 0 is the width.
fn terrain(width: u32, depth: u32) -> Vec<u8> {
    let laid = if depth == 0 { width } else { depth };
    let cells = vec![(0, 0, 0); (width * laid) as usize];
    holder(0x101, &[head(width, depth, &[]), grid(&cells)])
}

fn passability(values: &[u32]) -> Vec<u8> {
    chunk(0x10a, &values.iter().flat_map(|value| value.to_le_bytes()).collect::<Vec<_>>())
}

#[test]
fn a_terrain_that_is_not_square_is_laid_into_a_square_of_its_longer_side() {
    let cells = [(512, 0, 0), (1024, 1, 255), (-512, 2, 0), (0, 0, 0), (0, 1, 0), (5120, 3, 255)];
    let map = land(&[holder(0x101, &[head(3, 2, &[]), grid(&cells)])]);
    let terrain = map.terrain.unwrap();
    assert_eq!((terrain.size, terrain.width, terrain.depth), (3, 3, 2));
    assert_eq!(terrain.heights, [25.0, 50.0, -25.0, 0.0, 0.0, 250.0, 0.0, 0.0, 250.0]);
    assert_eq!(terrain.layer_index, [0, 1, 2, 0, 1, 3, 0, 1, 3]);
    // A grid shaded only 0 and 255 is shaded 254 throughout; any other shade keeps the grid's own.
    assert_eq!(terrain.shade, [254; 9]);
    let shaded = land(&[holder(0x101, &[head(1, 1, &[]), grid(&[(0, 0, 128)])])]);
    assert_eq!(shaded.terrain.unwrap().shade, [128]);
    // The map spans its grid from 0, 20 to a cell, and is played all over.
    assert_eq!((map.min, map.max, map.play_min, map.play_max), ([0.0; 2], [40.0; 2], [0.0; 2], [40.0; 2]));
}

#[test]
fn a_terrain_without_a_grid_a_width_or_enough_cells_is_none() {
    let short = holder(0x101, &[head(2, 2, &[]), grid(&[(0, 0, 0); 3])]);
    let no_width = holder(0x101, &[head(0, 2, &[]), grid(&[(0, 0, 0); 4])]);
    let no_grid = holder(0x101, &[head(2, 2, &[])]);
    for parts in [short, no_width, no_grid] {
        let map = land(&[parts]);
        assert!(map.terrain.is_none());
        assert_eq!(map.max, [5000.0; 2]);
    }
    // The last terrain counts, though it is none.
    assert!(land(&[terrain(2, 2), holder(0x101, &[])]).terrain.is_none());
}

#[test]
fn passability_is_stored_a_column_at_a_time_and_cells_past_the_shorter_side_are_outside() {
    let map = land(&[terrain(3, 2), passability(&[1, 2, 3, 4, 5, 6])]);
    let found = map.terrain.unwrap().passability.unwrap();
    assert_eq!(found, [1, 3, 5, 2, 4, 6, OUTSIDE_MAP, OUTSIDE_MAP, OUTSIDE_MAP]);
    assert!(land(&[terrain(3, 2), passability(&[1, 2, 3])]).terrain.unwrap().passability.is_none());
    // A depth of 0 makes the grid square, and its passability, of no cells, leaves every cell outside.
    let square = land(&[terrain(2, 0), passability(&[])]).terrain.unwrap();
    assert_eq!((square.size, square.depth), (2, 0));
    assert_eq!(square.passability.unwrap(), [OUTSIDE_MAP; 4]);
}

#[test]
fn on_a_land_map_the_play_area_is_its_land_corners_and_the_environment_the_active_one() {
    let corners = [mini(5, &floats(&[10.0, 20.0, 0.0])), mini(6, &floats(&[30.0, 40.0, 0.0]))].concat();
    let named = |name: &str| chunk(6, &[mini(0x14, &text(name)), mini(200, &[0; 100])].concat());
    let active = |at: i32| chunk(8, &mini(37, &at.to_le_bytes()));
    let parts = |chosen: i32| {
        vec![terrain(3, 3), chunk(0x103, &corners), holder(0x100, &[named("Day"), named("Night"), active(chosen)])]
    };
    let map = land(&parts(1));
    assert_eq!((map.play_min, map.play_max), ([10.0, 20.0], [30.0, 40.0]));
    assert_eq!(map.environment().unwrap().name, "Night");
    assert_eq!(land(&parts(9)).active_environment, Some(0));
    let space: Vec<Vec<u8>> = parts(1).into_iter().skip(1).collect();
    assert_eq!(land(&space).active_environment, Some(0));
}

#[test]
fn a_terrain_has_its_water_clouds_ripples_and_texture_layers() {
    let values = [
        mini(22, &1_u32.to_le_bytes()),
        mini(21, &floats(&[3.5])),
        mini(29, &text("water.dds")),
        mini(31, &text("abc")),
        mini(14, &text("clouds.dds")),
    ];
    let ripple = |tile: f32| chunk(0, &mini(0, &floats(&[tile])));
    let layer = holder(2, &[chunk(3, &[mini(12, &text("grass.dds")), mini(35, &[1])].concat()), chunk(4, &[])]);
    let map = land(&[holder(
        0x101,
        &[head(1, 1, &values), grid(&[(0, 0, 0)]), holder(7, &[ripple(100.0)]), holder(8, &[ripple(200.0)]), layer],
    )]);
    let terrain = map.terrain.unwrap();
    let water = terrain.water.unwrap();
    assert!(water.on());
    assert_eq!((water.level, water.reflect, water.fade, water.tint), (3.5, 0.5, 10.0, [1.0; 3]));
    // The third texture is read only when its value is longer than four bytes.
    assert_eq!(water.textures, ["water.dds", "", ""]);
    let tiles: Vec<f64> = water.ripples.iter().map(|ripple| ripple.tile).collect();
    assert_eq!(tiles, [100.0, 200.0]);
    assert_eq!((water.ripples[0].speed, water.ripples[0].turn), (0.05, 0.0));
    let clouds = terrain.clouds.unwrap();
    assert_eq!((clouds.texture.as_str(), clouds.tile, clouds.drift), ("clouds.dds", 500.0, [5.0, 5.0, 0.0]));
    assert_eq!(terrain.layers.len(), 1);
    let grass = &terrain.layers[0];
    assert_eq!((grass.texture.as_str(), grass.hole, grass.tile, grass.shininess), ("grass.dds", true, 215.0, 64.0));
}

/// A zone of an id with its values, cells and links (each to an id, with flags).
fn zone(id: u32, values: &[Vec<u8>], cells: &[u32], links: &[(u32, u32)]) -> Vec<u8> {
    let cells: Vec<Vec<u8>> = cells.iter().map(|cell| chunk(0, &mini(1, &cell.to_le_bytes()))).collect();
    let links: Vec<Vec<u8>> = links
        .iter()
        .map(|(to, flags)| chunk(0, &[mini(1, &to.to_le_bytes()), mini(2, &flags.to_le_bytes())].concat()))
        .collect();
    let head = chunk(0, &[mini(2, &id.to_le_bytes()), values.concat()].concat());
    holder(0, &[head, holder(7, &cells), holder(0xe, &links)])
}

fn prop(name: &str, value: i32) -> Vec<u8> {
    [mini(8, &text(name)), mini(9, &value.to_le_bytes())].concat()
}

#[test]
fn zones_link_by_id_to_a_zone_number_and_keep_their_values_in_javascript_order() {
    let north = zone(
        10,
        &[
            mini(1, &text("North")),
            mini(5, &floats(&[1.0, 2.0, 3.0])),
            prop("b", 1),
            prop("2", 2),
            prop("a", 3),
            prop("__proto__", 4),
            prop("10", 5),
            prop("b", 6),
        ],
        &[4, 5],
        &[(11, 1), (12, 1), (99, 1)],
    );
    let south = zone(11, &[mini(0xd, &7_i32.to_le_bytes())], &[6], &[(10, 2)]);
    let lost = zone(12, &[mini(0xd, &(-1_i32).to_le_bytes())], &[], &[]);
    let map = land(&[holder(0x10b, &[north, chunk(0, &[]), south, lost])]);
    let [north, south, lost] = &map.zones[..] else { panic!("three zones, not {}", map.zones.len()) };
    assert_eq!((north.index, north.name.as_str(), [north.x, north.y, north.z]), (0, "North", [1.0, 2.0, 3.0]));
    assert_eq!(north.cells, [4, 5]);
    let props: Vec<(&str, i32)> = north.props.iter().map(|(name, &value)| (name.as_str(), value)).collect();
    assert_eq!(props, [("2", 2), ("10", 5), ("b", 6), ("a", 3)]);
    // A link leads to its zone's number; to a zone below 0, or to no zone, it is dropped.
    assert_eq!(north.links, [ZoneLink { to: 7, flags: 1 }]);
    assert_eq!((south.index, &south.links[..]), (7, &[ZoneLink { to: 0, flags: 2 }][..]));
    assert_eq!(lost.index, -1);
}
