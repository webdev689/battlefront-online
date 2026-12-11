//! Swarms (`sim.js`'s `spawnSwarm` and `updateSwarm`): buzz droids whose spec names the type they are made of come as
//! a unit of that type, made where they are sent, which each turn wears itself away, chases the nearest enemy within
//! its reach and stings every enemy within its damage radius. Where sparks fly from a sting is drawn as the reference
//! draws it; the sparks themselves are the client's.

use xml::{Database, Node, Object};

use crate::damage::Hit;
use crate::numbers::STEPS_PER_SECOND;
use crate::unit::Unit;
use crate::unit_type::number_or;
use crate::world::World;

/// What makes a unit a swarm (`swarm`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swarm {
    /// How near an enemy is chased, and how near past its hit radius it is stung.
    pub chase: f64,
    pub reach: f64,
    /// The damage a second each enemy stung takes, and the swarm itself.
    pub enemy_damage: f64,
    pub own_damage: f64,
    /// How far it flies in a second.
    pub speed: f64,
}

impl World {
    /// Makes a swarm of a type for a unit where it is sent, facing as the unit faces (`spawnSwarm`): the unit made
    /// takes its reach, damage radius and damages a second from the spec, and its speed from the type. A squadron, or
    /// nothing, is made as it is. Its number returned.
    pub(crate) fn spawn_swarm(
        &mut self,
        database: &Database,
        kind: &Object<'_>,
        from: usize,
        [x, y]: [f64; 2],
        spec: &Node,
    ) -> Option<u32> {
        let (player, heading) = (self.units[from].player, self.units[from].heading);
        let id = self.spawn(database, kind, player, [x, y, heading])?;
        if let Some(place) = self.place_of(id) {
            let speed_factor = number_or(&database.constants(), "Object_Max_Speed_Multiplier_Space", 1.0);
            self.units[place].swarm = Some(Swarm {
                chase: spec.num("Chase_Radius").unwrap_or(0.0),
                reach: spec.num("Damage_Radius").unwrap_or(0.0),
                enemy_damage: spec.num("Enemy_Damage_Per_Second").unwrap_or(0.0),
                own_damage: spec.num("Own_Damage_Per_Second").unwrap_or(0.0),
                speed: number_or(kind, "Max_Speed", 1.0) * STEPS_PER_SECOND * speed_factor,
            });
        }
        Some(id)
    }

    /// A swarm's turn (`updateSwarm`), at its place: it loses its own damage for the time, dying at none left; then,
    /// where it stings, it flies at the nearest enemy within its reach (the last of those as near) until within half
    /// its hit radius, and stings each enemy within its damage radius and their hit radius as `Damage_Default` past
    /// their shields, sparks flying where a draw falls below six times the time, at two points drawn.
    pub(crate) fn update_swarm(&mut self, database: &Database, place: usize, dt: f64) {
        let Some(swarm) = self.units[place].swarm else { return };
        if swarm.own_damage > 0.0 {
            let unit = &mut self.units[place];
            unit.health -= swarm.own_damage * dt;
            if unit.health <= 0.0 {
                let id = unit.id;
                self.kill(database, id, None);
                return;
            }
        }
        if swarm.enemy_damage > 0.0 {
            self.sting(database, place, swarm, dt);
        }
    }

    /// A swarm flying at its prey and stinging: see [`World::update_swarm`].
    fn sting(&mut self, database: &Database, place: usize, swarm: Swarm, dt: f64) {
        let unit = &self.units[place];
        let mut prey = None;
        let mut best = swarm.chase * swarm.chase;
        for (at, other) in self.units.iter().enumerate() {
            if !self.foe(unit, other) {
                continue;
            }
            let distance = (other.x - unit.x) * (other.x - unit.x) + (other.y - unit.y) * (other.y - unit.y);
            if distance <= best {
                best = distance;
                prey = Some(at);
            }
        }
        if let Some(prey) = prey {
            let (prey_x, prey_y, prey_radius) = (self.units[prey].x, self.units[prey].y, self.units[prey].hit_radius);
            let unit = &mut self.units[place];
            let (dx, dy) = (prey_x - unit.x, prey_y - unit.y);
            let distance = js::hypot(&[dx, dy]);
            let step = js::min(swarm.speed * dt, js::max(0.0, distance - prey_radius * 0.5));
            if distance > 0.0 {
                unit.heading = libm::atan2(dy, dx);
                unit.x += dx / distance * step;
                unit.y += dy / distance * step;
            }
        }
        let hit = Hit {
            damage_type: "Damage_Default".to_owned(),
            attacker: Some(self.units[place].player),
            shields: false,
            ..Hit::default()
        };
        // Units a sting's kill makes are stung too, as the reference's loop goes on over the units it adds.
        let mut at = 0;
        while at < self.units.len() {
            let (unit, other) = (&self.units[place], &self.units[at]);
            at += 1;
            let reach = swarm.reach + other.hit_radius;
            let distance = (other.x - unit.x) * (other.x - unit.x) + (other.y - unit.y) * (other.y - unit.y);
            if !self.foe(unit, other) || distance > reach * reach {
                continue;
            }
            let id = other.id;
            self.damage(database, id, swarm.enemy_damage * dt, &hit);
            if !self.units[at - 1].dead && self.random.draw() < dt * 6.0 {
                self.random.draw();
                self.random.draw();
            }
        }
    }

    /// Whether a unit is one a swarm goes for (`updateSwarm`'s `foe`): alive, out of hyperspace and limbo, one that
    /// may be targeted, and a player's of another team.
    fn foe(&self, swarm: &Unit, other: &Unit) -> bool {
        !other.dead && !other.in_jump() && !other.limbo && other.targetable_unit && self.hostile(swarm, other)
    }
}
