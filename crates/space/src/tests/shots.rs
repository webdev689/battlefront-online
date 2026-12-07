//! Rows given to shots and given again, as the reference's shot store gives them.

use crate::{Launch, STEPS_BEFORE_REUSE, ShotKind, ShotStore};

/// A plain bolt of team 1 at x = id, flying along x.
fn bolt(id: u64, homing: bool, life: f64) -> Launch<u8> {
    let (x, vx) = (id as f64, 1.0);
    Launch {
        id,
        x,
        y: 0.0,
        z: 0.0,
        vx,
        vy: 0.0,
        vz: 0.0,
        speed: 1.0,
        reach: 0.0,
        life,
        kind: ShotKind::Plain,
        team: Some(1),
        homing,
    }
}

#[test]
fn a_row_is_given_again_four_steps_after_its_shot_ended_the_last_freed_first() {
    let mut store = ShotStore::new();
    let rows: Vec<usize> = (1..=3).map(|id| store.take(bolt(id, id == 2, 0.0))).collect();
    assert_eq!((rows.as_slice(), store.homing()), ([0, 1, 2].as_slice(), 1));
    store.release(0);
    store.release(1);
    assert_eq!(store.homing(), 0);
    // An ended shot's row keeps its last place, and no team.
    assert_eq!((store[1].x, store[1].team, store[1].homing()), (2.0, None, false));
    for _ in 1..STEPS_BEFORE_REUSE {
        store.next_step();
    }
    assert_eq!(store.take(bolt(4, false, 0.0)), 3);
    store.next_step();
    let given: Vec<usize> = (5..=7).map(|id| store.take(bolt(id, false, 0.0))).collect();
    assert_eq!(given, [1, 0, 4]);
}

#[test]
fn a_row_starts_as_its_shot_is_launched() {
    let mut store = ShotStore::new();
    let lives = [-1.0, f64::NAN, 2.5, 0.0].map(|life| {
        let row = store.take(bolt(9, false, life));
        store[row].life
    });
    assert_eq!(lives, [0.0, 0.0, 2.5, 0.0]);
    let row = store.take(bolt(10, true, 0.0));
    store[row].age = 3.0;
    store[row].dead = true;
    let shot = store[row];
    assert_eq!(
        (shot.id, shot.x, shot.vx, shot.flown, shot.kind, shot.team),
        (10, 10.0, 1.0, 0.0, ShotKind::Plain, Some(1))
    );
    assert_eq!((shot.age, shot.dead, shot.hidden, shot.homing(), store.homing()), (3.0, true, false, true, 1));
}

/// A departure: the reference ends a shot as often as it is told, and its row is then given to two shots at once.
#[test]
fn a_shot_ends_once() {
    let mut store = ShotStore::new();
    let row = store.take(bolt(1, true, 0.0));
    store.release(row);
    store.release(row);
    store.release(7);
    assert_eq!(store.homing(), 0);
    for _ in 0..STEPS_BEFORE_REUSE {
        store.next_step();
    }
    assert_eq!([store.take(bolt(2, false, 0.0)), store.take(bolt(3, false, 0.0))], [0, 1]);
}
