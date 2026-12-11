//! What a space unit takes of its combat modifiers and its player's adjustment (`sim.js`'s `Unit.applyBonuses` and
//! `rescaleHealth`).

use tactical::Mod;
use xml::Object;

use crate::numbers::truthy;
use crate::sides::Adjust;
use crate::unit::Unit;
use crate::unit_parts::Bonus;
use crate::unit_type::number_or;

impl Unit {
    /// Takes its combat modifiers and its player's adjustment (`applyBonuses`): a change in the health adjustment
    /// scales its hull and hardpoints alike, and a change in a modifier scales its health, shields, energy, sight or
    /// reach by the change.
    pub fn apply_bonuses(&mut self, kind: &Object<'_>, adjust: Option<Adjust>) {
        let factor = |kind: Mod| if self.combat_mods.is_empty() { 1.0 } else { self.combat_mods.factor(kind, None) };
        let old = self.bonus;
        let health_adjust = adjust.map_or(1.0, |adjust| adjust.health);
        let bonus = Bonus {
            damage: factor(Mod::Damage),
            defense: 2.0 - factor(Mod::Defense),
            speed: factor(Mod::Speed),
            health: factor(Mod::Health),
            shield: factor(Mod::Shield),
            energy: factor(Mod::Energy),
            range: factor(Mod::Range),
            health_adjust,
            fire_rate: factor(Mod::FireRate),
            sight: factor(Mod::Sight),
        };
        let was = if truthy(old.health_adjust) { old.health_adjust } else { 1.0 };
        if health_adjust != was {
            let ratio = health_adjust / was;
            self.max_health *= ratio;
            self.health *= ratio;
            for hardpoint in &mut self.hardpoints {
                hardpoint.max_health *= ratio;
                hardpoint.health *= ratio;
            }
        }
        if bonus.health != old.health {
            self.rescale_health(bonus.health / old.health);
        }
        let old_max = self.max_shield;
        let shield_adjust = adjust.map_or(1.0, |adjust| adjust.shield);
        self.max_shield = number_or(kind, "Shield_Points", 0.0) * bonus.shield * shield_adjust;
        if self.max_shield > old_max {
            self.shield += self.max_shield - old_max;
        } else if self.shield > self.max_shield {
            self.shield = self.max_shield;
        }
        if let Some(energy) = &mut self.energy
            && bonus.energy != old.energy
        {
            let cap = energy.cap * (bonus.energy / old.energy);
            if cap > energy.cap {
                energy.value += cap - energy.cap;
            }
            energy.cap = cap;
            if energy.value > cap {
                energy.value = cap;
            }
        }
        if bonus.sight != old.sight {
            self.reveal_range *= bonus.sight / old.sight;
        }
        if bonus.range != old.range {
            let ratio = bonus.range / old.range;
            self.attack_range *= ratio;
            for hardpoint in &mut self.hardpoints {
                hardpoint.range *= ratio;
            }
            for weapon in self.weapons.iter_mut().flatten().flatten() {
                weapon.range *= ratio;
            }
            self.max_range *= ratio;
            self.engage_range *= ratio;
        }
        self.bonus = bonus;
    }

    /// Scales its health and its hardpoints' by a change in its health modifier (`rescaleHealth`): raised, it gains
    /// what its limit gains, and its live hardpoints the same share; lowered, each is held to its new limit.
    fn rescale_health(&mut self, ratio: f64) {
        let raise = ratio > 1.0;
        let next = self.max_health * ratio;
        for hardpoint in &mut self.hardpoints {
            hardpoint.max_health *= ratio;
            if raise {
                if hardpoint.health > 0.0 && hardpoint.destroyable {
                    hardpoint.health = js::min(hardpoint.health * ratio, hardpoint.max_health);
                }
            } else if hardpoint.health > hardpoint.max_health {
                hardpoint.health = hardpoint.max_health;
            }
        }
        if raise {
            self.health = js::min(next, js::max(0.0, self.health + next - self.max_health));
        } else if self.health > next {
            self.health = next;
        }
        self.max_health = next;
    }
}
