use maps::{Dig, Ground, Terrain, Tops, height_at};

/// A square terrain of the heights given, row by row.
fn flat_terrain(size: usize, heights: &[f32]) -> Terrain {
    Terrain {
        size,
        width: 0,
        depth: 0,
        heights: heights.to_vec(),
        layer_index: vec![0; heights.len()],
        shade: vec![0; heights.len()],
        layers: Vec::new(),
        water: None,
        clouds: None,
        passability: None,
    }
}

const SLOPE: [f32; 4] = [0.0, 10.0, 20.0, 30.0];

#[test]
fn the_height_is_found_between_the_four_points_round_a_place() {
    let terrain = flat_terrain(2, &SLOPE);
    let ground = Ground::default();
    assert_eq!(height_at(&terrain, &ground, 0.0, 0.0), 0.0);
    assert_eq!(height_at(&terrain, &ground, 10.0, 10.0), 15.0);
    assert_eq!(height_at(&terrain, &ground, 10.0, 0.0), 5.0);
}

#[test]
fn a_place_off_the_grid_takes_the_height_at_its_edge_just_inside() {
    let terrain = flat_terrain(2, &SLOPE);
    let ground = Ground::default();
    let edge = height_at(&terrain, &ground, 1_000.0, -50.0);
    assert!((edge - 9.99).abs() < 1e-9, "{edge}");
}

#[test]
fn a_grid_of_one_point_and_a_place_not_a_number_have_no_height() {
    let ground = Ground::default();
    assert!(height_at(&flat_terrain(1, &[5.0]), &ground, 0.0, 0.0).is_nan());
    assert!(height_at(&flat_terrain(2, &SLOPE), &ground, f64::NAN, 0.0).is_nan());
}

#[test]
fn craters_change_the_height_on_a_finer_grid() {
    let terrain = flat_terrain(2, &[10.0; 4]);
    let mut heights = vec![0.0; 36];
    heights[0] = -4.0;
    let ground = Ground { dig: Some(Dig { cell: 4.0, size: 6, heights }), ..Ground::default() };
    assert_eq!(height_at(&terrain, &ground, 0.0, 0.0), 6.0);
    assert_eq!(height_at(&terrain, &ground, 2.0, 0.0), 8.0);
    assert_eq!(height_at(&terrain, &ground, 4.0, 4.0), 10.0);
}

#[test]
fn the_ground_rises_to_a_pad_or_a_rock_above_it_but_not_below_it() {
    let terrain = flat_terrain(2, &[10.0; 4]);
    let tops =
        |top: f32| Some(Tops { cell: 10.0, size: 2, tops: vec![top, f32::NEG_INFINITY, f32::NEG_INFINITY, 4.0] });
    let pads = Ground { pad_tops: tops(25.0), ..Ground::default() };
    assert_eq!(height_at(&terrain, &pads, 5.0, 5.0), 25.0);
    assert_eq!(height_at(&terrain, &pads, 15.0, 5.0), 10.0);
    assert_eq!(height_at(&terrain, &pads, 15.0, 15.0), 10.0);
    assert_eq!(height_at(&terrain, &pads, -1.0, 5.0), 10.0);
    let rocks = Ground { rock_tops: tops(12.0), pad_tops: tops(25.0), ..Ground::default() };
    assert_eq!(height_at(&terrain, &rocks, 5.0, 5.0), 25.0);
}
