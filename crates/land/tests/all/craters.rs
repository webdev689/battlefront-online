use land::{CraterKind, add_crater, crater_for, dig_grid};
use maps::{Ground, Terrain, height_at};

fn level_terrain(size: usize, height: f32) -> Terrain {
    let heights = vec![height; size * size];
    Terrain {
        size,
        width: 0,
        depth: 0,
        layer_index: vec![0; heights.len()],
        shade: vec![0; heights.len()],
        heights,
        layers: Vec::new(),
        water: None,
        clouds: None,
        passability: None,
    }
}

#[test]
fn a_blast_s_crater_is_kept_between_its_least_and_most_radius() {
    assert_eq!(crater_for(100.0, CraterKind::Blast), Some([42.0, 10.5]));
    assert_eq!(crater_for(200.0, CraterKind::Blast), Some([48.0, 12.0]));
    assert_eq!(crater_for(1.0, CraterKind::Blast), Some([5.0, 1.25]));
    assert_eq!(crater_for(200.0, CraterKind::Laser), Some([48.0 * 0.7, 48.0 * 0.7 * 0.125]));
}

#[test]
fn a_crater_too_shallow_or_of_no_blast_is_none() {
    assert_eq!(crater_for(1.0, CraterKind::Laser), None);
    assert_eq!(crater_for(0.0, CraterKind::Blast), None);
    assert_eq!(crater_for(f64::NAN, CraterKind::Blast), None);
}

#[test]
fn the_dig_grid_has_five_points_to_a_cell_and_starts_flat() {
    let terrain = level_terrain(3, 0.0);
    let mut ground = Ground::default();
    let dig = dig_grid(&terrain, &mut ground);
    assert_eq!((dig.cell, dig.size), (4.0, 11));
    assert!(dig.heights.iter().all(|&height| height == 0.0));
}

#[test]
fn a_crater_is_a_bowl_its_depth_deep_at_its_centre_with_a_rim_round_it() {
    let terrain = level_terrain(3, 10.0);
    let mut ground = Ground::default();
    let touched = add_crater(&terrain, &mut ground, 20.0, 20.0, 8.0, 4.0);
    assert_eq!(touched, [8.0, 8.0, 32.0, 32.0]);
    let centre = height_at(&terrain, &ground, 20.0, 20.0);
    let rim_at = |out: f64| 4.0 * 0.24 * libm::exp(-((out - 0.95) / 0.2) * ((out - 0.95) / 0.2));
    assert_eq!(centre as f32, (10.0 - 4.0 + rim_at(0.0)) as f32);
    let rim = rim_at(1.0);
    assert!(height_at(&terrain, &ground, 28.0, 20.0) > 10.0 + rim * 0.9);
    assert_eq!(height_at(&terrain, &ground, 36.0, 20.0), 10.0);
}

#[test]
fn craters_dug_again_and_again_stop_at_the_floor() {
    let terrain = level_terrain(3, 0.0);
    let mut ground = Ground::default();
    for _ in 0..10 {
        add_crater(&terrain, &mut ground, 20.0, 20.0, 20.0, 12.0);
    }
    assert_eq!(height_at(&terrain, &ground, 20.0, 20.0), -26.0);
}
