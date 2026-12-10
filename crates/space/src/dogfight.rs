//! The dogfight grid (`sim.js`'s `dogGrid` and the calls about it): the map's play area in rows of square cells, each
//! odd row set half a cell over, where squadrons that meet fight it out, and the automatic attack a squadron answers
//! one with (`dogAnswer`, `autoAttack`, `attackOver`). Who flies to a cell and tails whom comes with the fighters.

use std::collections::HashMap;

use xml::Database;

use crate::numbers::clamp;
use crate::orders::{Order, OrderKind};
use crate::world::World;

/// The size of a dogfight cell (`DOG_CELL`).
pub(crate) const DOG_CELL: f64 = 400.0;
/// How many keys a row of cells takes.
const ROW: f64 = 4096.0;

/// The squadrons fighting in each dogfight cell (`dogs.cells`), by number, in the order they joined, by their
/// cell's key.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DogCells {
    cells: HashMap<u64, Vec<u32>>,
}

impl DogCells {
    /// The squadrons in a cell.
    #[must_use]
    pub fn in_cell(&self, key: f64) -> &[u32] {
        self.cells.get(&bits(key)).map_or(&[], Vec::as_slice)
    }
}

/// A key as a map holds it: -0 as 0, every NaN as one.
fn bits(key: f64) -> u64 {
    if key.is_nan() { f64::NAN.to_bits() } else { (key + 0.0).to_bits() }
}

/// Whether a row is odd, as the reference reads a number's lowest bit.
pub(crate) fn odd(row: f64) -> bool {
    crate::numbers::to_int32(row) & 1 == 1
}

impl World {
    /// How many columns and rows the dogfight grid has: 1 at least.
    fn dog_size(&self) -> [f64; 2] {
        let count = |axis: usize| js::max(1.0, ((self.max[axis] - self.min[axis]) / DOG_CELL).floor());
        [count(0), count(1)]
    }

    /// The middle of a dogfight cell (`dogCentre`).
    #[must_use]
    pub fn dog_centre(&self, key: f64) -> [f64; 2] {
        let column = key % ROW;
        let row = (key - column) / ROW;
        let shift = if odd(row) { DOG_CELL / 2.0 } else { 0.0 };
        [self.min[0] + column * DOG_CELL + DOG_CELL / 2.0 + shift, self.min[1] + row * DOG_CELL + DOG_CELL / 2.0]
    }

    /// The cell a dogfight about a point is fought in (`dogChoose`): of the point's cell and those about it, the
    /// first one fought in already, else the empty one whose middle is nearest; the point's own where none is.
    #[must_use]
    pub fn dog_choose(&self, x: f64, y: f64) -> f64 {
        let [columns, rows] = self.dog_size();
        let first_row = clamp(((y - self.min[1]) / DOG_CELL).floor(), 0.0, rows - 1.0);
        let shift = if odd(first_row) { DOG_CELL / 2.0 } else { 0.0 };
        let first_column = clamp(((x - self.min[0] - shift) / DOG_CELL).floor(), 0.0, columns - 1.0);
        let (mut best, mut best_distance) = (first_row * ROW + first_column, f64::INFINITY);
        let mut row = js::max(0.0, first_row - 1.0);
        while row <= js::min(rows - 1.0, first_row + 1.0) {
            let mut column = js::max(0.0, first_column - 1.0);
            while column <= js::min(columns - 1.0, first_column + 1.0) {
                let key = row * ROW + column;
                let mut distance = 0.0;
                if self.dog_cells.in_cell(key).is_empty() {
                    let [centre_x, centre_y] = self.dog_centre(key);
                    distance = (centre_x - x) * (centre_x - x) + (centre_y - y) * (centre_y - y);
                }
                if distance < best_distance {
                    (best, best_distance) = (key, distance);
                }
                column += 1.0;
            }
            row += 1.0;
        }
        best
    }

    /// Takes a squadron out of its dogfight cell (`dogRemove`).
    pub fn dog_remove(&mut self, place: usize) {
        let squad = &mut self.squads[place];
        let key = squad.plan.dog_key;
        if key < 0.0 {
            return;
        }
        if let Some(list) = self.dog_cells.cells.get_mut(&bits(key))
            && let Some(at) = list.iter().position(|&id| id == squad.id)
        {
            list.remove(at);
        }
        squad.plan.dog_key = -1.0;
    }

    /// Puts a squadron in a dogfight cell (`dogAdd`), once.
    fn dog_add(&mut self, place: usize, key: f64) {
        let squad = &mut self.squads[place];
        let list = self.dog_cells.cells.entry(bits(key)).or_default();
        if !list.contains(&squad.id) {
            list.push(squad.id);
        }
        squad.plan.dog_key = key;
    }

    /// Has a squadron fight in a dogfight cell (`dogJoin`), out of any other.
    pub fn dog_join(&mut self, place: usize, key: f64) {
        let squad = &self.squads[place];
        if squad.plan.dog_key == key && self.dog_cells.in_cell(key).contains(&squad.id) {
            return;
        }
        self.dog_remove(place);
        self.dog_add(place, key);
    }

    /// The first squadron in a squadron's dogfight cell it may fight (`dogEnemy`): live, with fighters, of another
    /// team, and neither held from opening fire, nor its first fighter; none where the squadron or its first fighter
    /// is so held.
    #[must_use]
    pub fn dog_enemy(&self, place: usize) -> Option<u32> {
        let squad = &self.squads[place];
        let held = |squad: &crate::squad::Squad| {
            squad.no_opportunity
                || squad.fighters.first().and_then(|&id| self.unit(id)).is_some_and(|fighter| fighter.no_opportunity)
        };
        if held(squad) {
            return None;
        }
        let team = self.team_and_bit(squad.player).0;
        self.dog_cells.in_cell(squad.plan.dog_key).iter().copied().find(|&id| {
            self.squad(id).is_some_and(|other| {
                !other.dead && !other.fighters.is_empty() && self.team_and_bit(other.player).0 != team && !held(other)
            })
        })
    }

    /// A squadron set upon in a dogfight answers (`dogAnswer`): unless it has no fighters, is held from opening fire
    /// (or its first fighter is), moves, or plays an ion cannon shot or lucky shot, or already fights a live
    /// squadron (its target, else what it fires on), it attacks the one that set upon it.
    pub fn dog_answer(&mut self, database: &Database, place: usize, by: u32) {
        let squad = &self.squads[place];
        let Some(first) = squad.fighters.first().and_then(|&id| self.place_of(id)) else { return };
        if squad.no_opportunity
            || self.units[first].no_opportunity
            || squad.order.kind == OrderKind::Move
            || self.active(database, first, "ION_CANNON_SHOT")
            || self.active(database, first, "LUCKY_SHOT")
        {
            return;
        }
        let fighting = squad.target.or(squad.plan.fire_target);
        if fighting.is_some_and(|id| self.squad(id).is_some_and(|other| !other.dead)) {
            return;
        }
        self.auto_attack(place, by);
    }

    /// A squadron attacks of itself (`autoAttack`), keeping its queue, to go back after to what it was doing: the
    /// order an attack it was on would go back to, else its order; and whether it stood as one that has arrived.
    pub fn auto_attack(&mut self, place: usize, enemy: u32) {
        let squad = &self.squads[place];
        let (order, on) = (squad.order, squad.order.kind == OrderKind::Attack);
        let resume = if on { squad.plan.resume.filter(|_| order.auto) } else { Some(order) };
        let was_alone = if on { order.was_alone } else { squad.alone };
        let attack = Order { target: Some(enemy), auto: true, was_alone, ..Order::of(OrderKind::Attack) };
        self.set_squad_order(place, attack, true);
        self.squads[place].plan.resume = resume;
    }

    /// A squadron's attack is over (`attackOver`): it looks again at once and forgets where it idled; an automatic
    /// attack goes back to the order it broke off, unless that was an attack, standing as one that has arrived where
    /// that idled or where it so stood before; else its move is over.
    pub fn attack_over(&mut self, place: usize) {
        let squad = &mut self.squads[place];
        squad.scan_timer = 0.0;
        squad.plan.home_of = None;
        let order = squad.order;
        let resume = squad.plan.resume.filter(|_| order.auto);
        match resume {
            Some(resume) if resume.kind != OrderKind::Attack => {
                self.resume_squad_order(place, resume);
                self.squads[place].alone = resume.kind == OrderKind::Idle || order.was_alone;
            }
            _ => self.squad_arrived(place),
        }
    }
}
