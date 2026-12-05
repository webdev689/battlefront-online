//! Multiplayer map beacons (`beacons.js`): a player marks a place for allies, not more often than the constants
//! allow, and the mark lasts as long as its type says; a player's new beacon takes the place of their last.

use xml::{Database, Object};

use crate::Point;

/// The wait between one owner's beacons, in milliseconds, where the constants give none.
const PLACE_DELAY: f64 = 5000.0;
/// How long a beacon lasts, in seconds, where its type gives no time.
const LIFETIME: f64 = 10.0;

/// The type a faction's beacons are (`beaconType`).
#[must_use]
pub fn beacon_type<'a>(database: &'a Database, faction: &Object<'_>) -> Option<Object<'a>> {
    database.object_type(faction.str("Multiplayer_Beacon_Type"))
}

/// A beacon: whose, its type's place among the database's types, where, and when it goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beacon<O> {
    pub owner: O,
    pub kind: usize,
    pub at: Point,
    pub until: f64,
}

/// A battle's beacons (`Beacons`), and when each owner last placed one.
#[derive(Debug, Clone, PartialEq)]
pub struct Beacons<O> {
    list: Vec<Beacon<O>>,
    last: Vec<(O, f64)>,
    /// The wait between one owner's beacons, in seconds.
    delay: f64,
}

impl<O: Copy + PartialEq> Beacons<O> {
    /// None yet, with the wait BeaconPlaceDelay gives, read once for the battle.
    #[must_use]
    pub fn new(database: &Database) -> Self {
        let delay = database.constants().num("BeaconPlaceDelay").unwrap_or(PLACE_DELAY);
        Self { list: Vec::new(), last: Vec::new(), delay: js::max(0.0, delay) / 1000.0 }
    }

    /// Whether an owner may place a beacon now (`ready`): their first, or the wait since their last is over.
    #[must_use]
    pub fn ready(&self, owner: O, now: f64) -> bool {
        let last = self.last.iter().find(|(placed, _)| *placed == owner);
        last.is_none_or(|&(_, last)| now - last >= self.delay)
    }

    /// Places an owner's beacon of a type (`place`), where they are ready, dropping their last and every beacon gone.
    pub fn place(&mut self, owner: O, kind: &Object<'_>, at: Point, now: f64) -> Option<&Beacon<O>> {
        if !self.ready(owner, now) {
            return None;
        }
        let until = now + kind.num("Beacon_Lifetime_In_Secs").unwrap_or(LIFETIME);
        match self.last.iter_mut().find(|(placed, _)| *placed == owner) {
            Some(last) => last.1 = now,
            None => self.last.push((owner, now)),
        }
        self.list.retain(|beacon| beacon.owner != owner && beacon.until > now);
        self.list.push(Beacon { owner, kind: kind.place(), at, until });
        self.list.last()
    }

    /// The beacons still standing (`live`), oldest first.
    pub fn live(&self, now: f64) -> impl Iterator<Item = &Beacon<O>> {
        self.list.iter().filter(move |beacon| beacon.until > now)
    }
}
