//! Shots in flight (`shots.js`'s `ShotStore`, and the row a `Shot` reads and writes): what changes every step (where
//! a shot is, where it is going, how long and how far it has flown) in a row of its own, so that the many plain bolts
//! of a big battle are stepped from their rows alone. A row is given again only some steps after its shot ended.

use std::collections::VecDeque;
use std::ops::{Index, IndexMut};

/// The steps after its shot ended before a row is given to a new one, so that what still holds the ended shot for a
/// moment (an effect following it, a frame being drawn) reads that shot's last place, not another's.
pub const STEPS_BEFORE_REUSE: u64 = 4;

/// The kinds of shot the step tells apart from their rows alone (`SHOT_GENERAL`, `SHOT_PLAIN`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotKind {
    /// Anything with behaviour of its own: homing, a path, a point to reach, a delay, a bomb.
    General,
    /// Flies straight, and can hit.
    Plain,
}

/// A new shot's row, as `World.launch` and `World.launchPoint` make it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Launch<T> {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub speed: f64,
    /// How far it flies; none at 0.
    pub reach: f64,
    /// How long it flies, in seconds, where it has no reach; none at 0 or less.
    pub life: f64,
    pub kind: ShotKind,
    pub team: Option<T>,
    pub homing: bool,
}

/// A shot's row: as launched, with how long and how far it has flown and whether it is dead or hidden. Once its shot
/// ended it keeps the shot's last place, and no team, until it is given again.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShotRow<T> {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub age: f64,
    pub flown: f64,
    pub speed: f64,
    pub reach: f64,
    pub life: f64,
    pub kind: ShotKind,
    pub dead: bool,
    pub hidden: bool,
    pub team: Option<T>,
    homing: bool,
    in_use: bool,
}

impl<T> ShotRow<T> {
    /// Whether its shot homes, while the shot flies.
    #[must_use]
    pub const fn homing(&self) -> bool {
        self.homing
    }
}

/// The rows of a battle's shots (`ShotStore`), and how many of the shots flying home.
#[derive(Debug, Clone)]
pub struct ShotStore<T> {
    rows: Vec<ShotRow<T>>,
    homing: usize,
    /// Rows to give, the last freed given first.
    free: Vec<usize>,
    /// Rows whose shots ended, with the step each ended in, oldest first.
    ended: VecDeque<(usize, u64)>,
    step: u64,
}

impl<T> Default for ShotStore<T> {
    fn default() -> Self {
        Self { rows: Vec::new(), homing: 0, free: Vec::new(), ended: VecDeque::new(), step: 0 }
    }
}

impl<T> ShotStore<T> {
    /// None yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A row for a new shot (`take` and the `Shot` it is for): a free one, else a new one after the last.
    pub fn take(&mut self, launch: Launch<T>) -> usize {
        let row = ShotRow {
            id: launch.id,
            x: launch.x,
            y: launch.y,
            z: launch.z,
            vx: launch.vx,
            vy: launch.vy,
            vz: launch.vz,
            age: 0.0,
            flown: 0.0,
            speed: launch.speed,
            reach: launch.reach,
            life: if launch.life > 0.0 { launch.life } else { 0.0 },
            kind: launch.kind,
            dead: false,
            hidden: false,
            team: launch.team,
            homing: launch.homing,
            in_use: true,
        };
        self.homing += usize::from(launch.homing);
        if let Some(place) = self.free.pop() {
            self.rows[place] = row;
            place
        } else {
            self.rows.push(row);
            self.rows.len() - 1
        }
    }

    /// The shot of this row ended (`release`); the row is given again a few steps later. A row not in use is left.
    pub fn release(&mut self, row: usize) {
        let Some(shot) = self.rows.get_mut(row).filter(|shot| shot.in_use) else {
            return;
        };
        self.homing -= usize::from(shot.homing);
        shot.homing = false;
        shot.team = None;
        shot.in_use = false;
        self.ended.push_back((row, self.step));
    }

    /// Once a step (`nextStep`): rows whose shots ended long enough ago are free again.
    pub fn next_step(&mut self) {
        self.step += 1;
        while let Some(&(row, ended)) = self.ended.front()
            && self.step - ended >= STEPS_BEFORE_REUSE
        {
            self.free.push(row);
            self.ended.pop_front();
        }
    }

    /// How many of the shots in flight home.
    #[must_use]
    pub const fn homing(&self) -> usize {
        self.homing
    }
}

impl<T> Index<usize> for ShotStore<T> {
    type Output = ShotRow<T>;

    fn index(&self, row: usize) -> &ShotRow<T> {
        &self.rows[row]
    }
}

impl<T> IndexMut<usize> for ShotStore<T> {
    fn index_mut(&mut self, row: usize) -> &mut ShotRow<T> {
        &mut self.rows[row]
    }
}
