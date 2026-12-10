//! What each team sees, on a database built here; every value expected is the reference's own `World`'s
//! `updateVisibility`, short of what its page is shown, and `firedOn`, on the same units. The Empire's team is bit 1,
//! the Rebels' bit 2.

use crate::unit_grid::{database_with, ship, world};
use space::{Reveal, SIGHT_EVERY, Sighting, Spotting, World};

const EMPIRE: i32 = 1;
const REBEL: i32 = 2;
const BOTH: i32 = EMPIRE | REBEL;

fn seen_by(world: &World, places: &[usize]) -> Vec<i32> {
    places.iter().map(|&place| world.units[place].seen_by).collect()
}

#[test]
fn a_unit_is_seen_by_its_team_and_by_a_team_whose_unit_sees_it_to_its_edge() {
    let database = database_with("");
    let mut world = world(&database);
    world.fog = true;
    // Seen within a reveal range of 600 and a hit radius of 20; the third is just beyond the Empire's sight.
    let viewer = ship(&mut world, &database, 1, [0.0, 0.0, 0.0]);
    let edge = ship(&mut world, &database, 2, [620.0, 0.0, 0.0]);
    let beyond = ship(&mut world, &database, 2, [620.000_000_1, 0.0, 0.0]);
    let neutral = ship(&mut world, &database, -1, [9000.0, 0.0, 0.0]);
    world.update_sight(&database);
    assert_eq!(seen_by(&world, &[viewer, edge, beyond, neutral]), [BOTH, BOTH, REBEL, BOTH]);
    // A cloaked unit is seen from 160.
    world.units[edge].cloaked = true;
    world.units[beyond].x = 160.0;
    world.units[beyond].cloaked = true;
    world.update_sight(&database);
    assert_eq!(seen_by(&world, &[edge, beyond]), [REBEL, BOTH]);
    // Without fog, every team sees every live unit.
    world.fog = false;
    world.units[viewer].dead = true;
    world.units[viewer].seen_by = 0;
    world.update_sight(&database);
    assert_eq!(seen_by(&world, &[viewer, edge, beyond, neutral]), [0, BOTH, BOTH, BOTH]);
}

#[test]
fn a_unit_with_a_wide_hit_circle_is_seen_from_as_far_as_it_reaches() {
    let database = database_with("");
    let mut world = world(&database);
    world.fog = true;
    let viewer = ship(&mut world, &database, 1, [0.0, 0.0, 0.0]);
    let wide = ship(&mut world, &database, 2, [2600.0, 0.0, 0.0]);
    world.units[wide].hit_radius = 2000.0;
    world.update_sight(&database);
    assert_eq!(seen_by(&world, &[viewer, wide]), [EMPIRE, BOTH]);
}

#[test]
fn revealed_places_and_lifted_fog_show_units_not_cloaked() {
    let database = database_with("");
    let mut world = world(&database);
    world.fog = true;
    let _ = ship(&mut world, &database, 1, [-9000.0, 0.0, 0.0]);
    let inside = ship(&mut world, &database, 2, [5099.0, 0.0, 0.0]);
    let edge = ship(&mut world, &database, 2, [5100.0, 0.0, 0.0]);
    let cloaked = ship(&mut world, &database, 2, [5000.0, 0.0, 0.0]);
    world.units[cloaked].cloaked = true;
    world.reveals.push(Reveal { team: 0, x: 5000.0, y: 0.0, reach: 100.0, until: 1.0 });
    world.update_sight(&database);
    assert_eq!(seen_by(&world, &[inside, edge, cloaked]), [BOTH, REBEL, REBEL]);
    world.reveals.clear();
    world.fog_lifted = EMPIRE;
    world.update_sight(&database);
    assert_eq!(seen_by(&world, &[inside, edge, cloaked]), [BOTH, BOTH, REBEL]);
}

#[test]
fn firing_shows_a_unit_to_the_team_it_fires_on_while_it_stays_in_its_fog_cell() {
    let database = database_with("");
    let mut world = world(&database);
    world.fog = true;
    world.time = 2.0;
    let target = ship(&mut world, &database, 1, [-9000.0, 0.0, 0.0]);
    let firing = ship(&mut world, &database, 2, [250.0, 50.0, 0.0]);
    let neutral = ship(&mut world, &database, -1, [0.0, 0.0, 0.0]);
    let ally = ship(&mut world, &database, 2, [0.0, 0.0, 0.0]);
    // Not on its own team, nor on the neutral side.
    world.fired_on(&database, firing, ally);
    world.fired_on(&database, firing, neutral);
    assert_eq!(world.units[firing].spotted, []);
    world.fired_on(&database, firing, target);
    let spotted = Spotting { team: 0, cell_x: 2.0, cell_y: 0.0, cells: 0.0, until: 8.0 };
    assert_eq!(world.units[firing].spotted, [spotted]);
    world.time = 3.0;
    world.fired_on(&database, firing, target);
    assert_eq!(world.units[firing].spotted, [Spotting { until: 9.0, ..spotted }]);
    world.update_sight(&database);
    assert_eq!(world.units[firing].seen_by, BOTH);
    world.units[firing].cloaked = true;
    world.update_sight(&database);
    assert_eq!(world.units[firing].seen_by, REBEL);
    world.units[firing].cloaked = false;
    world.units[firing].x = 300.0;
    world.update_sight(&database);
    assert_eq!(world.units[firing].seen_by, REBEL);
    // Nothing is shown without fog.
    world.fog = false;
    world.units[firing].spotted.clear();
    world.fired_on(&database, firing, target);
    assert_eq!(world.units[firing].spotted, []);
    // Out to its size in cells, here 10 over cells of 4.
    let small_cells = database_with("<DesiredSpaceFOWCellSize>4</DesiredSpaceFOWCellSize>");
    let mut world = self::world(&small_cells);
    (world.fog, world.time) = (true, 3.0);
    let target = ship(&mut world, &small_cells, 1, [-9000.0, 0.0, 0.0]);
    let firing = ship(&mut world, &small_cells, 2, [300.0, 50.0, 0.0]);
    world.fired_on(&small_cells, firing, target);
    let spotted = Spotting { team: 0, cell_x: 75.0, cell_y: 12.0, cells: 3.0, until: 9.0 };
    assert_eq!(world.units[firing].spotted, [spotted]);
    world.units[firing].x = 312.0;
    world.update_sight(&small_cells);
    assert_eq!(world.units[firing].seen_by, BOTH);
    world.units[firing].x = 316.0;
    world.update_sight(&small_cells);
    assert_eq!(world.units[firing].seen_by, REBEL);
}

#[test]
fn a_team_keeps_a_unit_it_lost_while_it_stays_in_its_fog_cell_for_the_regrow_time() {
    let database = database_with("");
    let mut world = world(&database);
    world.fog = true;
    let viewer = ship(&mut world, &database, 1, [0.0, 0.0, 0.0]);
    let seen = ship(&mut world, &database, 2, [350.0, 0.0, 0.0]);
    world.update_sight(&database);
    assert_eq!(world.units[seen].last_seen, [Sighting { team: 0, cell: 3.0 * 65536.0, at: 0.0 }]);
    world.units[viewer].x = -9000.0;
    world.time = 5.9;
    world.update_sight(&database);
    assert_eq!(world.units[seen].seen_by, BOTH);
    world.time = 6.0;
    world.update_sight(&database);
    assert_eq!(world.units[seen].seen_by, REBEL);
    // Not once it leaves the cell.
    world.time = 3.0;
    world.units[seen].x = 420.0;
    world.update_sight(&database);
    assert_eq!(world.units[seen].seen_by, REBEL);
    // A structure stays seen by every team that saw it.
    world.units[seen].is_structure = true;
    world.update_sight(&database);
    assert_eq!(world.units[seen].seen_by, BOTH);
}

#[test]
fn sight_is_worked_out_again_every_quarter_second() {
    let database = database_with("");
    let mut world = world(&database);
    world.fog = true;
    let _ = ship(&mut world, &database, 1, [0.0, 0.0, 0.0]);
    let enemy = ship(&mut world, &database, 2, [100.0, 0.0, 0.0]);
    world.look_about(&database, 0.0);
    assert_eq!((world.units[enemy].seen_by, world.sight_timer), (BOTH, SIGHT_EVERY));
    world.units[enemy].x = 9000.0;
    world.look_about(&database, 0.125);
    assert_eq!(world.units[enemy].seen_by, BOTH);
    world.look_about(&database, 0.125);
    assert_eq!((world.units[enemy].seen_by, world.sight_timer), (REBEL, SIGHT_EVERY));
}
