//! The surface under each unit each step (`land.js`'s `tickSurfaces`): what it gives the unit as combat modifiers,
//! and the damage burning ground does. How a surface is shown, its icon and tint, is the client's.

use maps::{Ground, Terrain};
use xml::Database;

use crate::combat::ModSource;
use crate::surfaces::{SurfaceEffect, surface_at, surface_effect};
use crate::world::LandWorld;

/// The stacking category surfaces give their modifiers in (`SURFACE_KEY`).
const SURFACE_KEY: f64 = 0.0;

/// What a unit last read of the surface under it: where it stood and the surface found there (`surfX`, `surfY`,
/// `surfAt`), the surface it is on (`surface`), what that does to it (`surf`), and when it next burns (`burnAt`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Standing {
    pub read_at: Option<[f64; 2]>,
    pub found: i32,
    pub surface: Option<i32>,
    pub effect: SurfaceEffect,
    pub burn_at: f64,
}

/// Damage burning ground deals a unit, which the step deals as damage of no attacker (`hurt`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Burn {
    pub unit: u32,
    pub damage: f64,
}

fn is_none(effect: &SurfaceEffect) -> bool {
    effect.mods.is_empty() && effect.damage == 0.0
}

impl LandWorld {
    /// The step's turn for the surface under each unit (`tickSurfaces`), once the battle gives the tables. A unit not
    /// dead and not inside another reads the surface where it stands again when it has moved; any other is on none
    /// (-1). On a surface changed, the modifiers of the one it left are taken away and those of the new one given, and
    /// it burns next after the new one's delay; on the same surface, burning ground burns it each delay. Gives back
    /// the burns, in order.
    pub fn tick_surfaces(&mut self, database: &Database, terrain: &Terrain, ground: &Ground) -> Vec<Burn> {
        let mut burns = Vec::new();
        let Some(tables) = self.tables.take() else { return burns };
        for place in 0..self.units.len() {
            let unit = &mut self.units[place];
            let mut surface = -1;
            if !(unit.dead || unit.inside) {
                if unit.standing.read_at.is_none_or(|[x, y]| unit.x != x || unit.y != y) {
                    unit.standing.read_at = Some([unit.x, unit.y]);
                    unit.standing.found = surface_at(terrain, ground, unit.x, unit.y);
                }
                surface = unit.standing.found;
            }
            if unit.standing.surface == Some(surface) {
                if unit.standing.effect.damage > 0.0 && self.time >= unit.standing.burn_at {
                    unit.standing.burn_at += unit.standing.effect.delay;
                    burns.push(Burn { unit: unit.id, damage: unit.standing.effect.damage });
                }
                continue;
            }
            unit.standing.surface = Some(surface);
            let groups =
                database.types.at(unit.object_type).map(|kind| kind.list("SurfaceFX_Name")).unwrap_or_default();
            let now = surface_effect(&tables, &groups, surface);
            let was = std::mem::take(&mut unit.standing.effect);
            let id = unit.id;
            if !(is_none(&was) && is_none(&now)) {
                for (_, source, _) in &was.mods {
                    self.drop_combat_mod(id, &ModSource::Surface(source.clone()));
                }
                let unit = &mut self.units[place];
                for (kind, source, value) in &now.mods {
                    unit.combat_mods.add(*kind, SURFACE_KEY, ModSource::Surface(source.clone()), *value);
                }
            }
            let unit = &mut self.units[place];
            unit.standing.burn_at = self.time + now.delay;
            unit.standing.effect = now;
        }
        self.tables = Some(tables);
        burns
    }
}
