//! The space search's core over a scene, from the reference's `PathCore` in `pathcore.js`: which fields a ship
//! steers round (`hazardsFor`, `fieldsAvoidedOn`) and the free place nearest a goal (`slot`).

use crate::geometry::Extent;
use crate::scene::{Constants, Field, Scene, Ship, Still, StillCells};
use crate::sweep::{Leg, STILL, Scope};
use core::f64::consts::TAU;
use libm::{atan2, cos, sin};

/// Rings round a goal looked through for a free place, each a ring step further out.
const SLOT_RINGS: u32 = 40;

/// The search's core: its constants, how far apart the rings round a taken goal are, the states a search may spend,
/// and the scene it looks through, its still ships filed by cell.
#[derive(Clone, Debug, Default)]
pub struct PathCore {
    pub(crate) constants: Constants,
    pub(crate) ring_step: f64,
    pub(crate) budget: f64,
    pub(crate) scene: Scene,
    pub(crate) cells: StillCells,
}

/// What kinds a field is, as bits: asteroid, ion, nebula.
fn kinds(field: &Field) -> u8 {
    u8::from(field.asteroid) | u8::from(field.ion) << 1 | u8::from(field.nebula) << 2
}

/// Whether an order to fly through fields of the kinds `through` names lets a ship through a field, any of whose
/// kinds it names (`fieldPassed` in `orders.js`).
fn passed(field: &Field, through: u32) -> bool {
    through != 0
        && ((field.asteroid && through & 4 != 0)
            || (field.ion && through & 8 != 0)
            || (field.nebula && through & 16 != 0))
}

/// Whether a ship steers round a still one: never itself; a structure always; another ship only where it is in every
/// layer the ship is in (`sees`).
pub(crate) fn sees(ship: &Ship, still: &Still) -> bool {
    still.id != ship.id && (still.structure || still.layer & ship.layer == ship.layer)
}

impl PathCore {
    pub fn new(constants: Constants, ring_step: f64) -> Self {
        Self { constants, ring_step, budget: f64::INFINITY, ..Self::default() }
    }

    /// Takes the battle as it now is, filing its still ships by cell (`pathworker.js`'s `world`).
    pub fn set_scene(&mut self, scene: Scene) {
        self.cells = StillCells::file(&scene.still);
        self.scene = scene;
    }

    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    pub fn constants(&self) -> &Constants {
        &self.constants
    }

    /// A ship's extent against still ships: wider by the static obstacle bonus, where there is one (`stillQ`).
    pub(crate) fn still_extent(&self, extent: &Extent) -> Extent {
        let bonus = crate::scene::or(self.constants.static_bonus, 0.0);
        if bonus > 0.0 {
            let wide = extent.wide + bonus;
            Extent { long: extent.long, wide, radius: js::max(extent.long, wide) }
        } else {
            *extent
        }
    }

    /// The fields that harm a ship, in the scene's order: asteroid fields where asteroids damage it, ion fields where
    /// it has shields, but those of a kind its order lets it fly through (`hazardsFor`, the world's `hazardous`).
    pub fn hazards_for(&self, ship: &Ship) -> Vec<usize> {
        let fields = self.scene.fields.iter().enumerate();
        let harms = |field: &Field| (field.asteroid && ship.asteroid_damage) || (field.ion && ship.shielded);
        fields.filter(|(_, field)| harms(field) && !passed(field, ship.through)).map(|(index, _)| index).collect()
    }

    /// The fields a ship steers round on the way to a goal: its hazards, but those of any kind it or the goal is
    /// already in, reach and all, as it could not keep out of them (`fieldsAvoidedOn`).
    pub fn fields_avoided_on(&self, ship: &Ship, goal: [f64; 2]) -> Vec<usize> {
        let reach = ship.extent.radius;
        let touches = |x: f64, y: f64, field: &Field| {
            let gap = field.radius + reach;
            (x - field.x) * (x - field.x) + (y - field.y) * (y - field.y) < gap * gap
        };
        let hazards = self.hazards_for(ship);
        let mut touched = 0;
        for &index in &hazards {
            let field = &self.scene.fields[index];
            if touches(ship.x, ship.y, field) || touches(goal[0], goal[1], field) {
                touched |= kinds(field);
            }
        }
        if touched == 0 {
            return hazards;
        }
        hazards.into_iter().filter(|&index| kinds(&self.scene.fields[index]) & touched == 0).collect()
    }

    /// Where a ship can stop nearest a goal that a still ship or an avoided field takes: none where the goal is free,
    /// else the first free place on the rings round it, from the side the ship comes from, within the map (`slot`).
    pub fn slot(&self, ship: &Ship, goal: [f64; 2]) -> Option<[f64; 2]> {
        let avoided = self.fields_avoided_on(ship, goal);
        let reach = ship.extent.radius;
        let free = |x: f64, y: f64| {
            let leg = Leg { from: [x, y], to: [x, y], start: 0.0, end: 0.0 };
            self.sweep(ship, &leg, true, Scope::Plain(Some(&avoided))) & STILL == 0
                && !avoided.iter().any(|&index| {
                    let field = &self.scene.fields[index];
                    let gap = field.radius + reach;
                    (field.x - x) * (field.x - x) + (field.y - y) * (field.y - y) < gap * gap
                })
        };
        if free(goal[0], goal[1]) {
            return None;
        }
        let back = atan2(ship.y - goal[1], ship.x - goal[0]);
        let [min, max] = [self.scene.min, self.scene.max];
        for ring in 1..=SLOT_RINGS {
            let radius = f64::from(ring) * self.ring_step;
            let count = js::max(8.0, js::round(radius / 40.0));
            let mut step = 0.0;
            while step < count {
                let side = if step % 2.0 == 0.0 { -1.0 } else { 1.0 };
                let angle = back + side * (step / 2.0).ceil() * (TAU / count);
                let x = goal[0] + cos(angle) * radius;
                let y = goal[1] + sin(angle) * radius;
                step += 1.0;
                if x < min[0] || y < min[1] || x > max[0] || y > max[1] {
                    continue;
                }
                if free(x, y) {
                    return Some([x, y]);
                }
            }
        }
        None
    }
}
