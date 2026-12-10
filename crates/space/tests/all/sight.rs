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

/// The next draw of the reference test's own generator, from 0 up to 1.
fn draw(seed: &mut u32) -> f64 {
    *seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
    f64::from(*seed) / 4_294_967_296.0
}

/// The reference's `tools/test-space-visibility.mjs`: on six random battles of 400 ships and 80 close groups of six
/// that share a reveal range, some of no range, cloaked or dead, each live unit is seen by just the teams a look from
/// every live unit gives: its own, and each one's whose reveal range and the unit's hit radius, or 160 where the unit
/// is cloaked, reach it.
#[test]
fn sight_worked_out_by_cells_is_a_look_from_every_unit() {
    let database = database_with("");
    let mut seed = 11;
    for round in 0..6 {
        let mut world = world(&database);
        (world.fog, world.time) = (true, f64::from(round));
        let add = |world: &mut World, seed: &mut u32, count: usize, x: f64, y: f64| {
            let place = ship(world, &database, [1, 2, 3][count % 3], [x, y, 0.0]);
            let unit = &mut world.units[place];
            unit.reveal_range = if draw(seed) < 0.02 { f64::NAN } else { 200.0 + draw(seed) * 1800.0 };
            unit.hit_radius = 5.0 + draw(seed) * 300.0;
            (unit.cloaked, unit.dead) = (draw(seed) < 0.05, draw(seed) < 0.03);
            place
        };
        for count in 0..400 {
            let (x, y) = (draw(&mut seed) * 30_000.0 - 15_000.0, draw(&mut seed) * 30_000.0 - 15_000.0);
            add(&mut world, &mut seed, count, x, y);
        }
        for count in 0..80 {
            let (x, y) = (draw(&mut seed) * 30_000.0 - 15_000.0, draw(&mut seed) * 30_000.0 - 15_000.0);
            let range = 300.0 + draw(&mut seed) * 900.0;
            for _ in 0..6 {
                let (dx, dy) = (draw(&mut seed) * 1200.0 - 600.0, draw(&mut seed) * 1200.0 - 600.0);
                let place = add(&mut world, &mut seed, count, x + dx, y + dy);
                world.units[place].reveal_range = range;
            }
        }
        world.update_sight(&database);
        let live: Vec<_> = world.units.iter().filter(|unit| !unit.dead).collect();
        let widest = live.iter().fold(f64::NEG_INFINITY, |widest, unit| js::max(widest, unit.hit_radius));
        let bit = |player: i32| if player == 2 { REBEL } else { EMPIRE };
        for unit in &live {
            let mut seen = bit(unit.player);
            for other in live.iter().filter(|other| js::max(other.reveal_range + widest, 160.0) >= 0.0) {
                let reach = if unit.cloaked { 160.0 } else { other.reveal_range + unit.hit_radius };
                let (dx, dy) = (unit.x - other.x, unit.y - other.y);
                if dx * dx + dy * dy <= reach * reach {
                    seen |= bit(other.player);
                }
            }
            assert_eq!(unit.seen_by, seen, "round {round}, unit {}", unit.id);
        }
    }
}
