//! Arrivals from hyperspace (`sim.js`'s `HYPER`, `startHyperspace`, `updateHyper`, `arrivalFire` and `centerSquad`),
//! and the vulnerability of what is brought in (`elevatedVulnerability`, `elevateVulnerability`, `defenseOf`,
//! `reinforcementVulnerabilityOff`, `disablesReinforcementVulnerability`). A unit jumping in starts far behind where
//! it lands and flies there along its heading over 150 frames: out of the battle until it shows at frame 35, then
//! fighting while it finishes. Its look and sound are the client's.

use xml::{Database, Object};

use crate::numbers::{STEPS_PER_SECOND, truthy};
use crate::unit::Unit;
use crate::unit_type::number_or;
use crate::world::World;

/// The frames a jump takes, and the frame it shows at (`HYPER.frames`, `HYPER.show`).
const FRAMES: usize = 150;
const SHOW: f64 = 35.0;

/// The jump's easing (`HYPER`'s `ease`).
const fn ease(x: f64) -> f64 {
    if x <= 0.5 { (x * 4.0) / 3.0 } else { 2.0 / 3.0 + ((x - (x * x) / 2.0 - 0.5 + 0.125) * 4.0) / 3.0 / 0.5 }
}

/// How far a jump goes in a frame (`HYPER`'s `step`): nothing at first, then fast, slowing to a crawl and to a stop.
const fn frame_step(frame: f64) -> f64 {
    if frame < 25.0 {
        0.0
    } else if frame < 35.0 {
        750.0
    } else if frame < 45.0 {
        750.0 - ease((frame - 34.0) / 10.0) * 741.875
    } else if frame < 120.0 {
        8.125
    } else {
        8.125 - ease((frame - 119.0) / 30.0) * 8.125
    }
}

/// How far a jump has gone by each frame, and in all (`HYPER.gone`, `HYPER.far`).
const GONE: [f64; FRAMES + 1] = {
    let mut gone = [0.0; FRAMES + 1];
    let mut frame = 0;
    while frame < FRAMES {
        gone[frame + 1] = gone[frame] + frame_step(frame as f64);
        frame += 1;
    }
    gone
};
const FAR: f64 = GONE[FRAMES];

/// How far a jump has gone by a frame, between whole frames in a straight line; not a number off the table.
fn gone_by(frame: f64) -> f64 {
    let whole = frame.floor();
    if !(0.0..FRAMES as f64).contains(&whole) {
        return f64::NAN;
    }
    let at = whole as usize;
    GONE[at] + (GONE[at + 1] - GONE[at]) * (frame - whole)
}

/// A unit's jump in from hyperspace (`hyper`): the frames it has gone, where it lands and the way it flies, and whether
/// it shows yet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jump {
    pub frame: f64,
    pub to: [f64; 2],
    pub heading: f64,
    pub shown: bool,
}

/// Until when a unit brought in takes more damage, and its defense modifier (`vulnerable`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vulnerable {
    pub until: f64,
    pub factor: f64,
}

impl Unit {
    /// Whether it is still out in hyperspace (`inJump`): jumping in and not yet shown, so not in the battle.
    #[must_use]
    pub fn in_jump(&self) -> bool {
        self.hyper.is_some_and(|jump| !jump.shown)
    }
}

/// Whether a type gives up its side's arrival vulnerability (`disablesReinforcementVulnerability`): where one of its
/// battlefield modifier abilities says so, whether it is for its allies too, where any that says so says that.
fn spares_arrivals(kind: &Object<'_>) -> Option<bool> {
    let yes = |node: &xml::Node, tag: &str| {
        let text = node.val(tag).unwrap_or("");
        text.eq_ignore_ascii_case("yes") || text.eq_ignore_ascii_case("true")
    };
    let mut spares = None;
    let nodes = kind.sub("Abilities").iter().flat_map(|block| block.all("Battlefield_Modifier_Ability"));
    for node in nodes.filter(|node| yes(node, "Disable_Reinforcement_Vulnerability")) {
        spares = Some(spares == Some(true) || yes(node, "Apply_To_All_Allies"));
    }
    spares
}

impl World {
    /// Starts a unit, or each fighter of a squadron, jumping in to where it stands (`startHyperspace`): it is set back
    /// along its heading as far as the jump goes. A squadron counts the jump's seconds down and stands as one that has
    /// arrived; what jumps in is made vulnerable ([`World::elevate_vulnerability`]).
    pub fn start_hyperspace(&mut self, database: &Database, id: u32) {
        let squad = self.squad_place(id);
        let jumping = match squad {
            Some(squad) => self.squads[squad].fighters.clone(),
            None => vec![id],
        };
        let places: Vec<usize> = jumping.iter().filter_map(|&unit| self.place_of(unit)).collect();
        for place in places {
            let unit = &mut self.units[place];
            unit.hyper = Some(Jump { frame: 0.0, to: [unit.x, unit.y], heading: unit.heading, shown: false });
            unit.x -= libm::cos(unit.heading) * FAR;
            unit.y -= libm::sin(unit.heading) * FAR;
        }
        if let Some(squad) = squad {
            self.squads[squad].hyper = FRAMES as f64 / STEPS_PER_SECOND;
            self.squads[squad].alone = true;
        }
        self.elevate_vulnerability(database, id, &jumping);
    }

    /// A jumping unit's turn (`updateHyper`), unless the world holds jumps: it goes on by the step's frames along its
    /// way, landing at the jump's end, and shows from frame 35.
    pub(crate) fn update_hyper(&mut self, place: usize, dt: f64) {
        if self.hold_hyperspace {
            return;
        }
        let unit = &mut self.units[place];
        let Some(jump) = &mut unit.hyper else { return };
        jump.frame += dt * STEPS_PER_SECOND;
        if jump.frame >= FRAMES as f64 {
            [unit.x, unit.y] = jump.to;
            unit.hyper = None;
            return;
        }
        let left = FAR - gone_by(jump.frame);
        unit.x = jump.to[0] - libm::cos(jump.heading) * left;
        unit.y = jump.to[1] - libm::sin(jump.heading) * left;
        if !jump.shown && jump.frame >= SHOW {
            jump.shown = true;
        }
    }

    /// A ship that shows but is still jumping fires as it would on arrival (`arrivalFire`), where it has weapons: it
    /// scans when its timer runs out, drawing the next in 0.4 to 0.6 seconds, then fires and turns its turret.
    pub(crate) fn arrival_fire(&mut self, database: &Database, place: usize, dt: f64) {
        let unit = &mut self.units[place];
        if !(unit.has_weapons || unit.weapon.is_some()) {
            return;
        }
        unit.scan_timer -= dt;
        if unit.scan_timer <= 0.0 {
            unit.scan_timer = 0.4 + self.random.draw() * 0.2;
            self.scan(database, place);
        }
        self.update_weapons(database, place, dt);
        if self.units[place].weapon.is_some() {
            self.update_turret(database, place, dt);
        }
    }

    /// A squadron stands at the middle of its fighters, where it has any (`centerSquad`).
    pub(crate) fn center_squad(&mut self, place: usize) {
        let fighters = &self.squads[place].fighters;
        let [mut x, mut y] = [0.0; 2];
        for fighter in fighters.iter().filter_map(|&id| self.unit(id)) {
            x += fighter.x;
            y += fighter.y;
        }
        if !fighters.is_empty() {
            let count = fighters.len() as f64;
            let squad = &mut self.squads[place];
            (squad.x, squad.y) = (x / count, y / count);
        }
    }

    /// Makes what was just brought in more vulnerable (`elevateVulnerability`): each live unit of it takes the
    /// constants' arrival defense modifier for their time, where both are given and its player's side has no type
    /// that spares it ([`World::arrivals_spared`]).
    fn elevate_vulnerability(&mut self, database: &Database, id: u32, units: &[u32]) {
        let constants = database.constants();
        let duration = number_or(&constants, "Space_Elevated_Vulnerability_Duration", 15.0);
        let factor = number_or(&constants, "Space_Elevated_Vulnerability_Factor", -3.0);
        let player = self.squad(id).map(|squad| squad.player).or_else(|| self.unit(id).map(|unit| unit.player));
        if duration.is_nan()
            || duration <= 0.0
            || !truthy(factor)
            || player.is_some_and(|player| self.arrivals_spared(database, player))
        {
            return;
        }
        let until = self.time + duration;
        let places: Vec<usize> = units.iter().filter_map(|&unit| self.place_of(unit)).collect();
        for place in places {
            if !self.units[place].dead {
                self.units[place].vulnerable = Some(Vulnerable { until, factor });
            }
        }
    }

    /// The factor a unit's defense scales damage by, with its arrival vulnerability while that lasts (`defenseOf`):
    /// once it is over the unit forgets it.
    pub(crate) fn defense_of(&mut self, place: usize) -> f64 {
        let unit = &mut self.units[place];
        let Some(vulnerable) = unit.vulnerable else { return unit.bonus.defense };
        if self.time >= vulnerable.until {
            unit.vulnerable = None;
            return unit.bonus.defense;
        }
        unit.combat_mods.defense_with(0.0, vulnerable.factor, None)
    }

    /// Whether a player's arrivals are spared their vulnerability (`reinforcementVulnerabilityOff`): a live unit of
    /// their team is of a type that spares them, being theirs or sparing its allies.
    fn arrivals_spared(&self, database: &Database, player: i32) -> bool {
        let Some(team) = self.player(player).map(|owner| owner.team) else { return false };
        self.units.iter().filter(|unit| !unit.dead).any(|unit| {
            self.player(unit.player).is_some_and(|owner| owner.team == team)
                && database
                    .types
                    .at(unit.kind)
                    .and_then(|kind| spares_arrivals(&kind))
                    .is_some_and(|allies| unit.player == player || allies)
        })
    }
}
