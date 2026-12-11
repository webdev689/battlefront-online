//! Abilities that wait for their target and those used by themselves: `abilities.js`'s `useAbility` closing on a
//! target out of reach (`approach`), `sim.js`'s `checkPending`, and `abilities.js`'s `aiUseAbilities` with its
//! `blastUseful`, `hurtAlly` and `supportSwarm`, which the step runs for automatic abilities alone.

use std::cmp::Ordering;

use xml::{Database, Object};

use crate::abilities::{Ability, Target};
use crate::ability_refusals::Refusal;
use crate::ability_use::{in_range, valid_kind};
use crate::numbers::{or_zero, truthy};
use crate::orders::{Order, OrderKind};
use crate::status::definitions;
use crate::unit_parts::AbilityTarget;
use crate::unit_type::number_or;
use crate::world::World;

/// An ability a unit or squadron closes on a target to use (`pendingAbility`): its kind, the unit it is for, by
/// number, and the time it gives up at.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingAbility {
    pub kind: String,
    pub target: u32,
    pub until: f64,
}

/// How long an ability waits to come within reach of its target, in seconds.
const PENDING_FOR: f64 = 90.0;

/// What an automatic ability is aimed at (`posOf`'s): a unit, or a squadron with no fighters, which stands for itself
/// with no hit radius.
struct Victim {
    id: u32,
    x: f64,
    y: f64,
    kind: usize,
    player: i32,
    hit_radius: f64,
}

/// Whether an ability sends a swarm that helps (`supportSwarm`): buzz droids whose spec names what they make and
/// gives them no damage to enemies.
fn support_swarm(definition: &Ability<'_>) -> bool {
    let Some(spec) = definition.spec.filter(|_| definition.kind == "BUZZ_DROIDS") else { return false };
    let named = spec.val("Object_Type").is_some_and(|name| !name.is_empty());
    named && spec.num("Enemy_Damage_Per_Second").unwrap_or(0.0) <= 0.0
}

/// The chance an ability's spec gives it of being used (`Activation_Chance`): 1 where it names none, or no number.
fn activation_chance(definition: &Ability<'_>) -> f64 {
    let Some(spec) = definition.spec else { return 1.0 };
    match spec.val("Activation_Chance") {
        None | Some("") => 1.0,
        Some(_) => spec.num("Activation_Chance").unwrap_or(1.0),
    }
}

impl World {
    /// The unit that leads a unit's or squadron's abilities, by place (`posOf`): the unit, or the squadron's first
    /// fighter; and whether it is a squadron's.
    fn ability_lead(&self, user: u32) -> Option<(usize, bool)> {
        if let Some(place) = self.place_of(user) {
            return Some((place, false));
        }
        let first = self.squad(user)?.fighters.first().copied()?;
        Some((self.place_of(first)?, true))
    }

    /// Uses an ability at a target as a player's command does (`useAbility` with `approach`): as
    /// [`World::use_ability`], but where the unit it is aimed at stands out of its reach, a squadron or a unit that
    /// moves is ordered to attack it (its squadron, where it is in one), closing to 0.85 of the reach and its own hit
    /// radius, and waits for 90 seconds to use the ability once there ([`World::check_pending`]).
    pub fn use_ability_closing(
        &mut self,
        database: &Database,
        user: u32,
        kind: &str,
        target: Option<AbilityTarget>,
    ) -> Result<(), Refusal> {
        let used = self.use_ability(database, user, kind, true, target);
        let (Err(Refusal::OutOfRange), Some(AbilityTarget::Unit(aimed))) = (used, target) else { return used };
        let Some((lead, squad)) = self.ability_lead(user) else { return used };
        let definitions = definitions(database, &self.units[lead]);
        let Some(definition) = definitions.iter().find(|definition| definition.kind == kind) else { return used };
        if definition.target != Target::Unit || !(squad || self.units[lead].is_mobile) {
            return used;
        }
        let first = self.squad(aimed).and_then(|squad| squad.fighters.first().copied());
        let Some(unit) = self.unit(first.unwrap_or(aimed)) else { return used };
        let on = unit.wing.map_or(aimed, |wing| wing.squad);
        let reach = definition.range * 0.85 + or_zero(self.units[lead].hit_radius);
        let pending = PendingAbility { kind: kind.to_owned(), target: unit.id, until: self.time + PENDING_FOR };
        let order = Order { target: Some(on), reach, ..Order::of(OrderKind::Attack) };
        if squad {
            let Some(place) = self.squad_place(user) else { return used };
            self.set_squad_order(place, order, false);
            self.squads[place].pending_ability = Some(pending);
        } else {
            self.set_order(lead, order, false);
            self.units[lead].pending_ability = Some(pending);
        }
        Ok(())
    }

    /// An ability a unit or squadron waits to use takes its turn (`checkPending`): given up where it leads no
    /// fighter, its target is dead, its time is up, it no longer attacks that target (or its squadron) closing to a
    /// reach, or it lacks the ability; else, once the target is within the ability's reach, used on it, the attack
    /// now closing to its weapons' reach.
    pub fn check_pending(&mut self, database: &Database, user: u32) {
        let squad = self.place_of(user).is_none().then(|| self.squad_place(user)).flatten();
        let (pending, order) = match squad {
            Some(place) => (self.squads[place].pending_ability.clone(), self.squads[place].order),
            None => match self.place_of(user) {
                Some(place) => (self.units[place].pending_ability.clone(), self.units[place].order),
                None => return,
            },
        };
        let Some(pending) = pending else { return };
        let lead = self.ability_lead(user).map(|(lead, _)| lead);
        let target = self.unit(pending.target).filter(|target| !target.dead);
        // An order names no target where it lacks one, which is no unit's squadron: a unit outside one has none.
        let squadron = target.and_then(|target| target.wing).map(|wing| wing.squad);
        let same = order.kind == OrderKind::Attack
            && truthy(order.reach)
            && (order.target == Some(pending.target)
                || squadron.is_some_and(|squadron| order.target == Some(squadron)));
        let ability = lead.and_then(|lead| {
            let definitions = definitions(database, &self.units[lead]);
            definitions.iter().find(|definition| definition.kind == pending.kind).map(|definition| definition.range)
        });
        let (Some(lead), Some(target), Some(range)) = (lead, target, ability) else {
            return self.set_pending(user, squad, None);
        };
        if self.time > pending.until || !same {
            return self.set_pending(user, squad, None);
        }
        if !in_range(&self.units[lead], target, range) {
            return;
        }
        self.set_pending(user, squad, None);
        match squad {
            Some(place) => self.squads[place].order.reach = 0.0,
            None => self.units[lead].order.reach = 0.0,
        }
        let target = Some(AbilityTarget::Unit(pending.target));
        let _ = self.use_ability(database, user, &pending.kind, true, target);
    }

    /// Sets what a unit, or a squadron by its place, waits to use.
    fn set_pending(&mut self, user: u32, squad: Option<usize>, pending: Option<PendingAbility>) {
        if let Some(place) = squad {
            self.squads[place].pending_ability = pending;
        } else if let Some(place) = self.place_of(user) {
            self.units[place].pending_ability = pending;
        }
    }

    /// Whether a player sees a unit, by its place (`canSee`): always without fog, for the neutral side and for a
    /// player the world lacks.
    pub(crate) fn can_see(&self, player: i32, place: usize) -> bool {
        let bit =
            self.player(player).filter(|_| player >= 0).and_then(|owner| self.team(owner.team)).map(|team| team.bit);
        match bit {
            Some(bit) if self.fog => self.units[place].seen_by & bit != 0,
            _ => true,
        }
    }

    /// A unit or squadron uses its abilities as the AI would (`aiUseAbilities`), only those set to fire by themselves
    /// where `only_auto`. First, any ready that sets off a blast about its lead, where that would be of use and no
    /// nebula holds the lead's abilities; then, at
    /// the unit its lead is set on (a squadron's target, or that squadron's first fighter), one drawn among those ready
    /// with a spec, that may be used on it and reach it, each first passing its activation chance: help swarming to the
    /// most hurt ally in reach, else used at that unit or where it stands.
    pub fn ai_use_abilities(&mut self, database: &Database, user: u32, only_auto: bool) {
        let Some((lead, _)) = self.ability_lead(user) else { return };
        let definitions = definitions(database, &self.units[lead]);
        let count = self.units[lead].abilities.len().min(definitions.len());
        for (index, definition) in definitions.iter().enumerate().take(count) {
            let state = self.units[lead].abilities[index];
            let Some(blast) = &definition.blast else { continue };
            let locked = self.units[lead].fields.locked(self.time);
            if (only_auto && !state.auto) || state.active || state.cooldown > 0.0 || locked {
                continue;
            }
            let kind = &definition.kind;
            if self.blast_useful(database, lead, blast) && self.use_ability(database, user, kind, true, None).is_ok() {
                return;
            }
        }
        let Some(victim) = self.victim(user, lead) else { return };
        let mut ready = Vec::new();
        for (index, definition) in definitions.iter().enumerate().take(count) {
            let state = self.units[lead].abilities[index];
            let unready =
                state.active || state.cooldown > 0.0 || definition.spec.is_none() || definition.blast.is_some();
            if (only_auto && !state.auto) || unready {
                continue;
            }
            let unit = &self.units[lead];
            let hostile =
                victim.player >= 0 && self.team_of(unit) != self.player(victim.player).map(|owner| owner.team);
            if definition.target == Target::Unit && (!hostile || !valid_kind(database, definition, victim.kind)) {
                continue;
            }
            let (dx, dy) = (victim.x - unit.x, victim.y - unit.y);
            let reach = definition.range + or_zero(unit.hit_radius) + victim.hit_radius;
            let within =
                matches!((dx * dx + dy * dy).partial_cmp(&(reach * reach)), Some(Ordering::Less | Ordering::Equal));
            if definition.target != Target::None && truthy(definition.range) && !within {
                continue;
            }
            let chance = activation_chance(definition);
            if chance.partial_cmp(&0.0) != Some(Ordering::Greater) || self.random.draw() > chance {
                continue;
            }
            ready.push(index);
        }
        if ready.is_empty() {
            return;
        }
        let definition = &definitions[ready[(self.random.draw() * ready.len() as f64) as usize]];
        if support_swarm(definition) {
            if let Some(ally) = self.hurt_ally(lead, definition.range) {
                let at = Some(AbilityTarget::Point { x: self.units[ally].x, y: self.units[ally].y });
                let _ = self.use_ability(database, user, &definition.kind, true, at);
            }
            return;
        }
        let target = match definition.target {
            Target::Unit => Some(AbilityTarget::Unit(victim.id)),
            Target::Point => Some(AbilityTarget::Point { x: victim.x, y: victim.y }),
            Target::None => None,
        };
        let _ = self.use_ability(database, user, &definition.kind, true, target);
    }

    /// What a unit's or squadron's abilities are aimed at: a squadron's live target (its first fighter, where it is
    /// a squadron that has any), else its lead's live target.
    fn victim(&self, user: u32, lead: usize) -> Option<Victim> {
        let of_unit = |id: u32| {
            let unit = self.unit(id)?;
            Some(Victim {
                id,
                x: unit.x,
                y: unit.y,
                kind: unit.kind,
                player: unit.player,
                hit_radius: or_zero(unit.hit_radius),
            })
        };
        let Some(squad) = self.squad(user) else {
            return self.units[lead]
                .target
                .filter(|&id| self.unit(id).is_some_and(|unit| !unit.dead))
                .and_then(of_unit);
        };
        let target = squad.target?;
        if let Some(aimed) = self.squad(target) {
            if aimed.dead {
                return None;
            }
            return match aimed.fighters.first() {
                Some(&first) => of_unit(first),
                None => Some(Victim {
                    id: target,
                    x: aimed.x,
                    y: aimed.y,
                    kind: aimed.kind,
                    player: aimed.player,
                    hit_radius: 0.0,
                }),
            };
        }
        self.unit(target).filter(|unit| !unit.dead).and_then(|_| of_unit(target))
    }

    /// Whether a blast set off about a unit would be of use (`blastUseful`): one that heals, where it would mend one
    /// of the unit's side; any other, where an enemy it sees, out of hyperspace and targetable, stands within 0.8 of
    /// its blast's range (150 where unset).
    fn blast_useful(&mut self, database: &Database, lead: usize, blast: &Object<'_>) -> bool {
        let unit = &self.units[lead];
        if blast.bool("Projectile_Instant_Heal_On_Detonation").unwrap_or(false) {
            return self.instant_heal(database, blast, unit.player, [unit.x, unit.y, unit.z], true);
        }
        let reach = number_or(blast, "Projectile_Blast_Area_Range", 150.0) * 0.8;
        (0..self.units.len()).any(|place| {
            let other = &self.units[place];
            !other.dead
                && other.hyper.is_none()
                && other.targetable_unit
                && self.hostile(unit, other)
                && self.can_see(unit.player, place)
                && in_range(unit, other, reach)
        })
    }

    /// The most hurt live unit of a unit's side, out of hyperspace, no swarm and no fighter, within a reach of it
    /// (any where none), whose share of health is below 0.9 (`hurtAlly`): of equals, the first.
    fn hurt_ally(&self, lead: usize, range: f64) -> Option<usize> {
        let unit = &self.units[lead];
        let team = self.team_of(unit);
        let (mut best, mut lowest) = (None, 0.9);
        for (place, other) in self.units.iter().enumerate() {
            if other.dead
                || other.hyper.is_some()
                || other.swarm.is_some()
                || other.is_fighter
                || self.team_of(other) != team
                || other.player < 0
            {
                continue;
            }
            if truthy(range) && js::hypot(&[other.x - unit.x, other.y - unit.y]) > range + or_zero(other.hit_radius) {
                continue;
            }
            let share = other.health_fraction();
            if share < lowest {
                (best, lowest) = (Some(place), share);
            }
        }
        best
    }
}
