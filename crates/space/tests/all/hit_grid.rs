//! Units filed by the cells their reach touches, and found again, as the reference files and finds them.

use space::{HitGrid, Hitter};

/// Units of no team, at their centres with their reaches.
fn units(places: &[(f64, f64, f64)]) -> impl Iterator<Item = Hitter> {
    places.iter().map(|&(x, y, reach)| Hitter { x, y, reach, own: None })
}

fn found(grid: &HitGrid, cell_x: f64, cell_y: f64, list: usize) -> Vec<usize> {
    grid.find(cell_x, cell_y, list).collect()
}

/// Cells of 10 over an area of four cells across and three down.
const FROM: [f64; 2] = [0.0, 0.0];
const TO: [f64; 2] = [39.0, 29.0];
/// Reaching one cell; four; one with none; none, with a reach below 0; four, two of them off the area.
const PLACES: [(f64, f64, f64); 5] =
    [(5.0, 5.0, 3.0), (10.0, 10.0, 1.0), (25.0, 15.0, 0.0), (30.0, 20.0, -1.0), (12.0, 3.0, 5.0)];

#[test]
fn units_are_found_in_each_cell_their_reach_touches_in_their_order() {
    let mut grid = HitGrid::new(10.0);
    grid.build(units(&PLACES), 1, FROM, TO);
    assert_eq!(found(&grid, 0.0, 0.0, 0), [0, 1, 4]);
    assert_eq!(found(&grid, 1.0, 1.0, 0), [1]);
    assert_eq!(found(&grid, 2.0, 1.0, 0), [2]);
    assert_eq!(found(&grid, 3.0, 2.0, 0), [0; 0]);
    // Off the area.
    assert_eq!(found(&grid, 1.0, -1.0, 0), [4]);
    assert_eq!(found(&grid, 0.0, -1.0, 0), [4]);
    assert_eq!(found(&grid, 5.0, 5.0, 0), [0; 0]);
    assert_eq!([grid.cell(-0.5), grid.cell(10.0), grid.cell(19.9)], [-1.0, 1.0, 1.0]);
}

#[test]
fn a_team_list_holds_what_that_teams_shots_can_hit() {
    let mut grid = HitGrid::new(10.0);
    let hitters = [Some(0), Some(1), None].map(|own| Hitter { x: 5.0, y: 5.0, reach: 0.0, own });
    grid.build(hitters, 2, FROM, TO);
    assert_eq!(found(&grid, 0.0, 0.0, 0), [1, 2]);
    assert_eq!(found(&grid, 0.0, 0.0, 1), [0, 2]);
    assert_eq!(found(&grid, 0.0, 0.0, 2), [0; 0]);
}

#[test]
fn filing_again_forgets_what_was_filed() {
    let mut grid = HitGrid::new(10.0);
    grid.build(units(&PLACES), 1, FROM, TO);
    grid.build(units(&[(5.0, 5.0, 0.0); 3]), 1, [-5.0, -5.0], TO);
    assert_eq!(found(&grid, 0.0, 0.0, 0), [0, 1, 2]);
    assert_eq!(found(&grid, 1.0, 1.0, 0), [0; 0]);
    assert_eq!(found(&grid, 0.0, -1.0, 0), [0; 0]);
}

/// A departure: the reference counts such a unit nowhere, then files it in the cell (0, 0) over the next unit's place.
#[test]
fn a_unit_whose_place_is_not_a_number_is_filed_nowhere() {
    let mut grid = HitGrid::new(10.0);
    grid.build(units(&[(f64::NAN, 5.0, 0.0), (5.0, 5.0, 0.0), (5.0, f64::NAN, 0.0)]), 1, FROM, TO);
    assert_eq!(found(&grid, 0.0, 0.0, 0), [1]);
    assert_eq!(found(&grid, -1.0, 0.0, 0), [0; 0]);
}

/// A departure: the reference files such a unit in every cell its reach touches, off the area too, and never ends.
#[test]
fn a_unit_reaching_without_end_is_found_in_every_cell_in_its_order() {
    let mut grid = HitGrid::new(10.0);
    grid.build(units(&[(5.0, 5.0, 0.0), (5.0, 5.0, f64::INFINITY), (5.0, 5.0, 1e12), (5.0, 5.0, 0.0)]), 1, FROM, TO);
    assert_eq!(found(&grid, 0.0, 0.0, 0), [0, 1, 2, 3]);
    assert_eq!(found(&grid, 3.0, 2.0, 0), [1, 2]);
    assert_eq!(found(&grid, 1e6, -1e6, 0), [1, 2]);
    assert_eq!(found(&grid, 1e12, 0.0, 0), [1]);
}

/// A departure: the reference makes a block over any area, and fails where it cannot.
#[test]
fn an_area_too_large_for_one_block_finds_the_same_units() {
    let mut grid = HitGrid::new(10.0);
    for to in [[1e12, 1e12], [f64::INFINITY, 29.0], [f64::NAN, 29.0]] {
        grid.build(units(&PLACES), 1, FROM, to);
        assert_eq!(found(&grid, 0.0, 0.0, 0), [0, 1, 4]);
        assert_eq!(found(&grid, 1.0, -1.0, 0), [4]);
        assert_eq!(found(&grid, 3.0, 2.0, 0), [0; 0]);
    }
}
