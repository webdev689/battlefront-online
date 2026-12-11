//! Using a space unit's or a squadron's abilities (`abilities.js`'s `useAbility`, `recharge`, `retarget`, `start` and
//! `stop`): the checks before one starts, and what each kind does as it starts and stops. Moving into reach to use
//! one is in `ability_auto`; a spec's swarm comes with swarms: until then it starts and does nothing more. Its sounds,
//! animations and effects are the client's.

use std::f64::consts::TAU;

use tactical::{Mod, swapped};
use xml::Database;

use crate::abilities::{Ability, Target};
use crate::blast::Delayed;
use crate::events::{Event, Reveal};
use crate::fields::in_ion_storm;
use crate::hardpoint::Hardpoint;
use crate::launch::{Firing, Gun, Shooter};
use crate::numbers::{or_zero, truthy};
use crate::status::{Status, StatusSource, definitions};
use crate::unit::Unit;
use crate::unit_parts::{AbilityData, AbilityState, AbilityTarget};
use crate::unit_type::number_or;
use crate::world::World;

/// Why a unit's ability could not be used (`useAbility`'s answers), in the reference's words by
/// [`Refusal::message`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Refusal {
    NoSuchAbility,
    /// A campaign's black market holds it back.
    MustBeBought,
    /// A story switched it off.
    NotAvailable,
    GravityWellDestroyed,
    /// A nebula holds the unit's abilities, while it is in one and for a time after.
    InNebula,
    LeftNebula,
    /// A defence, while ions stun the unit or an ion storm holds its shields.
    IonStunned,
    InIonStorm,
    /// It recharges for so many whole seconds more.
    Recharging(f64),
    SelectEnemy,
    InvalidTarget,
    OutOfRange,
    SelectLocation,
    NotReady,
}

impl Refusal {
    #[must_use]
    pub fn message(self) -> String {
        let words = match self {
            Self::NoSuchAbility => "No such ability",
            Self::MustBeBought => "Must be bought on the Black Market",
            Self::NotAvailable => "Not available",
            Self::GravityWellDestroyed => "The gravity well is destroyed",
            Self::InNebula => "Abilities do not work inside a nebula",
            Self::LeftNebula => "Abilities are still recovering from the nebula",
            Self::IonStunned => "Disabled by an ion stun",
            Self::InIonStorm => "Shields do not work inside an ion storm",
            Self::Recharging(seconds) => return format!("Recharging ({}s)", seconds_text(seconds)),
            Self::SelectEnemy => "Select an enemy target",
            Self::InvalidTarget => "Cannot be used on that target",
            Self::OutOfRange => "Out of range",
            Self::SelectLocation => "Select a location",
            Self::NotReady => "Not ready",
        };
        words.to_owned()
    }
}

/// A whole number of seconds above 0 as JavaScript writes it: in full below 10²¹, else as a power of ten (`1e+21`);
/// `Infinity` past every number.
fn seconds_text(seconds: f64) -> String {
    if seconds.is_infinite() {
        "Infinity".to_owned()
    } else if seconds < 1e21 {
        format!("{seconds}")
    } else {
        format!("{seconds:e}").replacen('e', "e+", 1)
    }
}

/// An ability's state by its place among a unit's abilities, then among its automatic ones (`tickedAbilities`).
pub(crate) fn state_mut(unit: &mut Unit, index: usize) -> &mut AbilityState {
    let count = unit.abilities.len();
    if index < count { &mut unit.abilities[index] } else { &mut unit.passives[index - count] }
}

/// A number an ability's spec gives, or what it means where it has none or that number.
pub(crate) fn spec_number(definition: &Ability<'_>, tag: &str, default: f64) -> f64 {
    definition.spec.and_then(|spec| spec.num(tag)).unwrap_or(default)
}

/// Whether a unit is within a reach of another, their hit radii added to it (`inRange`).
pub(crate) fn in_range(unit: &Unit, other: &Unit, reach: f64) -> bool {
    let (dx, dy) = (other.x - unit.x, other.y - unit.y);
    let reach = reach + or_zero(unit.hit_radius) + or_zero(other.hit_radius);
    dx * dx + dy * dy <= reach * reach
}

/// The names a spec lists, in capitals, split at spaces, commas and, where `bars`, bars.
fn names(spec: &xml::Node, tag: &str, bars: bool) -> Vec<String> {
    let split = |character: char| js::is_space(character) || character == ',' || (bars && character == '|');
    spec.val(tag).unwrap_or("").to_uppercase().split(split).filter(|name| !name.is_empty()).map(str::to_owned).collect()
}

/// Whether an ability's spec lets it be used on a unit (`validTarget`): any where it has no spec; never on a type it
/// leaves out; else on any where it names no category, `ALL` or the unit's type, or on one of a category it names.
pub(crate) fn valid_target(database: &Database, definition: &Ability<'_>, target: &Unit) -> bool {
    valid_kind(database, definition, target.kind)
}

/// Whether an ability's spec lets it be used on what is of a type, by its place ([`valid_target`]).
pub(crate) fn valid_kind(database: &Database, definition: &Ability<'_>, kind: usize) -> bool {
    let Some(spec) = definition.spec else { return true };
    let categories = names(spec, "Applicable_Unit_Categories", true);
    let Some(kind) = database.types.at(kind) else { return false };
    let name = kind.name().to_uppercase();
    if names(spec, "Excluded_Unit_Types", false).contains(&name) {
        return false;
    }
    let all = categories.iter().any(|category| category == "ALL");
    if categories.is_empty() || all || names(spec, "Applicable_Unit_Types", false).contains(&name) {
        return true;
    }
    let own = database.categories(&kind);
    categories.iter().any(|category| own.contains(category))
}

/// Starts an ability's recharge (`recharge`): its recharge by its owner's recharge modifier where it holds any, none
/// where that is not above 0.
fn recharge(unit: &mut Unit, index: usize, definition: &Ability<'_>) {
    let factor = if unit.combat_mods.is_empty() { 1.0 } else { unit.combat_mods.factor(Mod::Recharge, None) };
    let seconds = definition.recharge * factor;
    let seconds = if seconds > 0.0 { seconds } else { 0.0 };
    let state = state_mut(unit, index);
    state.cooldown = seconds;
    state.span = Some(seconds);
}

/// Turns a unit to its other weapon of its own (`swapWeapon`), the weapon it fires only where that one is a weapon.
fn swap_weapon(unit: &mut Unit) {
    let Some(weapons) = &unit.weapons else { return };
    unit.weapon_index = swapped(unit.weapon_index, weapons.len());
    if weapons.get(unit.weapon_index).is_some_and(Option::is_some) {
        unit.weapon = Some(unit.weapon_index);
    }
}

impl World {
    /// A unit's team, by its player.
    pub(crate) fn team_of(&self, unit: &Unit) -> Option<i32> {
        self.player(unit.player).map(|player| player.team)
    }

    /// Whether another unit is one's enemy (`hostile`): a player's, of another team.
    pub(crate) fn hostile(&self, unit: &Unit, other: &Unit) -> bool {
        other.player >= 0 && self.team_of(unit) != self.team_of(other)
    }

    /// Uses the ability of a kind of a unit or of a squadron's fighters, on or off, at a target (`useAbility`). The
    /// unit, or the squadron's first fighter, is checked. To start, it may not be held back by a campaign's black
    /// market, switched off by a story nor held by a nebula; one in play that runs for a time and needs no new target
    /// is left as it is; a defence works neither while ions stun the unit nor in an ion storm; an interdiction needs
    /// its gravity well, and one recharging waits. Its target is checked as its kind needs
    /// ([`World::aim`]). Then, for each, one in play takes a new target where the checked one's runs for a time; else
    /// it starts, or stops, where not already so (that one's timed) and not recharging. Not ready where none did.
    pub fn use_ability(
        &mut self,
        database: &Database,
        user: u32,
        kind: &str,
        on: bool,
        target: Option<AbilityTarget>,
    ) -> Result<(), Refusal> {
        let (members, squad) = match self.place_of(user) {
            Some(place) => (vec![place], None),
            None => {
                let squad = self.squad(user).ok_or(Refusal::NoSuchAbility)?;
                let fighters = squad.fighters.iter().filter_map(|&fighter| self.place_of(fighter)).collect();
                (fighters, Some(squad))
            }
        };
        let from = squad.map(|squad| [squad.x, squad.y]);
        let squad_kind = squad.map(|squad| squad.kind);
        let &lead = members.first().ok_or(Refusal::NoSuchAbility)?;
        let definitions = definitions(database, &self.units[lead]);
        let index = definitions.iter().position(|definition| definition.kind == kind).ok_or(Refusal::NoSuchAbility)?;
        let definition = &definitions[index];
        let state = self.units[lead].abilities[index];
        let timed = definition.toggle || definition.duration > 0.0;
        let mut target = target;
        if on {
            self.allowed(database, lead, squad_kind, definition)?;
            let fields = self.units[lead].fields;
            if fields.locked(self.time) {
                return Err(if fields.nebula { Refusal::InNebula } else { Refusal::LeftNebula });
            }
            if state.active && timed && (definition.target == Target::None || target.is_none()) {
                return Ok(());
            }
            if kind == "DEFEND" && self.units[lead].ion_until > self.time {
                return Err(Refusal::IonStunned);
            }
            if kind == "DEFEND" && in_ion_storm(database, self.time, &self.units[lead]) {
                return Err(Refusal::InIonStorm);
            }
            let fallen = |hardpoint: &Hardpoint| hardpoint.kind == "HARD_POINT_GRAVITY_WELL" && !hardpoint.alive;
            if kind == "INTERDICT" && self.units[lead].hardpoints.iter().any(fallen) {
                return Err(Refusal::GravityWellDestroyed);
            }
            if state.cooldown > 0.0 {
                return Err(Refusal::Recharging(state.cooldown.ceil()));
            }
            target = self.aim(database, lead, from, definition, target)?;
        }
        let aimed = definition.target != Target::None && target.is_some();
        // Whether each one's runs for a time is the checked one's to say; each starts or stops by its own.
        let lasting = !definition.toggle && definition.duration > 0.0;
        let mut any = false;
        for place in members {
            let definitions = crate::status::definitions(database, &self.units[place]);
            let Some(index) = definitions.iter().position(|definition| definition.kind == kind) else { continue };
            let (own, state) = (&definitions[index], self.units[place].abilities[index]);
            if on && state.active && kind == "SUPER_LASER" {
                continue;
            }
            if on && state.active && lasting && aimed {
                self.retarget(place, index, own, target);
                any = true;
                continue;
            }
            if state.active == on && timed {
                continue;
            }
            if on {
                if state.cooldown > 0.0 {
                    continue;
                }
                self.start(database, place, index, &definitions, target);
            } else if state.active {
                self.stop(database, place, index, &definitions);
            }
            any = true;
        }
        if any { Ok(()) } else { Err(Refusal::NotReady) }
    }

    /// Whether a unit may use an ability at all: not where a campaign's black market holds it back from the unit's
    /// faction, nor where a story switched it off for the faction's units of its type or of its squadron's.
    fn allowed(
        &self,
        database: &Database,
        place: usize,
        squad: Option<usize>,
        definition: &Ability<'_>,
    ) -> Result<(), Refusal> {
        let unit = &self.units[place];
        let faction = self.player(unit.player).map_or("", |player| player.faction_name.as_str());
        let name = js::trim(definition.gui).to_uppercase();
        let held = self.held_back.get(faction).is_some_and(|held| held.contains(&name));
        if self.campaign && definition.must_buy && !definition.gui.is_empty() && held {
            return Err(Refusal::MustBeBought);
        }
        let off = |kind: usize| {
            database.types.at(kind).is_some_and(|kind| self.powers.switched_off(faction, kind.name(), definition.gui))
        };
        if squad.is_some_and(off) || off(unit.kind) {
            return Err(Refusal::NotAvailable);
        }
        Ok(())
    }

    /// The target an ability is used at, as its kind needs it (`useAbility`'s checks): a live enemy unit its spec
    /// allows (a squadron's first fighter), in reach where it has one; or a point, a unit's or squadron's where given
    /// one, in reach of the user (a squadron's own place) where it has one (a barrage's its owner's longest reach and
    /// more) but for a reveal. A kind aimed at nothing takes what it is given.
    fn aim(
        &self,
        database: &Database,
        place: usize,
        from: Option<[f64; 2]>,
        definition: &Ability<'_>,
        target: Option<AbilityTarget>,
    ) -> Result<Option<AbilityTarget>, Refusal> {
        let unit = &self.units[place];
        let [from_x, from_y] = from.unwrap_or([unit.x, unit.y]);
        match definition.target {
            Target::None => Ok(target),
            Target::Unit => {
                let found = match target {
                    Some(AbilityTarget::Unit(id)) => self.unit(id).or_else(|| {
                        let first = self.squad(id).and_then(|squad| squad.fighters.first().copied());
                        first.and_then(|first| self.unit(first))
                    }),
                    _ => None,
                };
                let other = found.filter(|other| !other.dead).ok_or(Refusal::SelectEnemy)?;
                if !self.hostile(unit, other) {
                    return Err(Refusal::SelectEnemy);
                }
                if !valid_target(database, definition, other) {
                    return Err(Refusal::InvalidTarget);
                }
                if truthy(definition.range) && !in_range(unit, other, definition.range) {
                    return Err(Refusal::OutOfRange);
                }
                Ok(Some(AbilityTarget::Unit(other.id)))
            }
            Target::Point => {
                let point = match target {
                    Some(AbilityTarget::Point { x, y }) => Some((x, y)),
                    Some(AbilityTarget::Unit(id)) => match self.unit(id) {
                        Some(other) => Some((other.x, other.y)),
                        None => self.squad(id).map(|squad| (squad.x, squad.y)),
                    },
                    None => None,
                };
                let (x, y) = point.ok_or(Refusal::SelectLocation)?;
                let reach = if definition.kind == "BARRAGE" { unit.max_range * 1.15 } else { definition.range };
                let far = js::hypot(&[x - from_x, y - from_y]) > reach;
                if truthy(reach) && definition.kind != "FOW_REVEAL_PING" && far {
                    return Err(Refusal::OutOfRange);
                }
                Ok(Some(AbilityTarget::Point { x, y }))
            }
        }
    }

    /// Sets an ability in play on a new target (`retarget`), keeping how long it has run; a beam's owner is set on it,
    /// where in no squadron.
    fn retarget(&mut self, place: usize, index: usize, definition: &Ability<'_>, target: Option<AbilityTarget>) {
        let unit = &mut self.units[place];
        let state = state_mut(unit, index);
        let time = state.data.map_or(0.0, |data| data.time);
        state.data = Some(AbilityData { target, time, fired: false });
        let beam = matches!(definition.kind.as_str(), "TRACTOR_BEAM" | "ENERGY_WEAPON" | "LEECH_SHIELDS");
        if beam
            && unit.wing.is_none()
            && let Some(AbilityTarget::Unit(id)) = target
        {
            unit.target = Some(id);
        }
    }

    /// Starts one of a unit's abilities, by its place among `definitions` (`start`): one that runs for a time or is
    /// switched comes into play, any other recharges. Interdicting tells the room; one aimed at something ends a
    /// stealth of the unit's; a swap turns to the other weapon. Then its kind acts ([`World::act`]), and the unit's
    /// mods are scaled again.
    pub(crate) fn start(
        &mut self,
        database: &Database,
        place: usize,
        index: usize,
        definitions: &[Ability<'_>],
        target: Option<AbilityTarget>,
    ) {
        let definition = &definitions[index];
        let kind = definition.kind.as_str();
        let unit = &mut self.units[place];
        let id = unit.id;
        let state = state_mut(unit, index);
        state.data = Some(AbilityData { target, time: 0.0, fired: false });
        state.accumulated = 0.0;
        if definition.toggle || definition.duration > 0.0 {
            state.active = true;
            state.timer = definition.duration;
        } else {
            recharge(unit, index, definition);
        }
        if kind == "INTERDICT" {
            self.events.push(Event::Interdict { unit: id, on: true });
        }
        if kind != "STEALTH" && definition.target != Target::None {
            let mut states = self.units[place].abilities.iter().zip(definitions);
            if let Some(stealth) = states.position(|(state, other)| state.active && other.kind == "STEALTH") {
                self.stop(database, place, stealth, definitions);
            }
        }
        if kind == "SWAP_WEAPONS" {
            swap_weapon(&mut self.units[place]);
        }
        self.act(database, place, index, definition, target);
        self.units[place].refresh_mods(definitions);
    }

    /// What an ability's kind does as it starts: a reveal shows its point to the team; a weakening and a focus of fire
    /// put their statuses on the enemies about the point and on the target, a focus then recharging; a corruption
    /// drains the target's shields; buzz droids go to the nearest enemy a shot can hit about the point, from the unit's
    /// squadron where it has one; an ion cannon shot and a lucky shot (a squadron leader's alone, by its own
    /// multiplier) launch their projectile at the target; a beam's and a super laser's owner in no squadron is set on
    /// its target; deploying launches what the unit keeps, or recharges at once where none launched; a cluster bomb
    /// drops its bombs about the point; any other kind sets off its blast where the unit (a squadron's leader alone)
    /// stands, after its countdown (a harmonic bomb's 1.5 seconds where none).
    fn act(
        &mut self,
        database: &Database,
        place: usize,
        index: usize,
        definition: &Ability<'_>,
        target: Option<AbilityTarget>,
    ) {
        let unit = &self.units[place];
        let (id, owner, team) = (unit.id, unit.player, self.team_of(unit).unwrap_or(-1));
        let (squad, leads) = (unit.wing.map(|wing| wing.squad), self.leads(place));
        let (point, aimed) = match target {
            Some(AbilityTarget::Point { x, y }) => (Some((x, y)), None),
            Some(AbilityTarget::Unit(aimed)) => (None, Some(aimed)),
            None => (None, None),
        };
        let spawned = || database.object_type(definition.node.val("Spawned_Object_Type").unwrap_or(""));
        match definition.kind.as_str() {
            "FOW_REVEAL_PING" => {
                let Some((x, y)) = point else { return };
                let reach = spawned().map_or(1000.0, |object| number_or(&object, "Space_FOW_Reveal_Range", 1000.0));
                self.reveals.push(Reveal { team, x, y, reach, until: self.time + 15.0 });
            }
            "WEAKEN_ENEMY" => {
                let Some((x, y)) = point else { return };
                let object = spawned();
                let number =
                    |tag: &str, default: f64| object.map_or(default, |object| number_or(&object, tag, default));
                let reach = number("Projectile_Weaken_Enemy_Radius", 300.0);
                let mut status = Status::new(
                    "WEAKEN",
                    StatusSource::Team(team),
                    number("Projectile_Weaken_Enemy_Duration_Seconds", 15.0),
                );
                status.damage_taken = 1.0 + number("Projectile_Weaken_Enemy_Take_Damage_Increase_Percent", 0.0);
                status.damage_dealt = 1.0 - number("Projectile_Weaken_Enemy_Cause_Damage_Reduction_Percent", 0.2);
                let unit = &self.units[place];
                let near = |other: &&Unit| {
                    let far = js::hypot(&[other.x - x, other.y - y]) > reach + other.hit_radius;
                    !other.dead && self.hostile(unit, other) && !far
                };
                let weakened: Vec<u32> = self.units.iter().filter(near).map(|other| other.id).collect();
                for other in weakened {
                    self.add_status(database, other, status);
                }
            }
            "CONCENTRATE_FIRE" => {
                let duration = definition.node.num("Expiration_Seconds").unwrap_or(15.0);
                let mut status = Status::new("CONCENTRATE", StatusSource::Team(team), duration);
                status.damage_taken = 1.0 + spec_number(definition, "Target_Damage_Increase_Percent", 0.5);
                status.mark = true;
                if let Some(aimed) = aimed {
                    self.add_status(database, aimed, status);
                }
                let unit = &mut self.units[place];
                state_mut(unit, index).active = false;
                recharge(unit, index, definition);
            }
            "CORRUPT_SYSTEMS" => {
                let duration = spec_number(definition, "Duration_In_Seconds", 12.0);
                let mut status = Status::new("CORRUPT", StatusSource::Unit(id), duration);
                status.shield_drain = spec_number(definition, "Shield_Drain_Per_Second", 60.0);
                status.damage_dealt = 0.6;
                if let Some(aimed) = aimed {
                    self.add_status(database, aimed, status);
                }
            }
            "BUZZ_DROIDS" => {
                let swarm =
                    definition.spec.and_then(|spec| database.object_type(spec.val("Object_Type").unwrap_or("")));
                let Some((x, y)) = point.filter(|_| swarm.is_none()) else { return };
                let unit = &self.units[place];
                let mut victim = None;
                let mut best = 200.0 * 200.0;
                for other in &self.units {
                    if other.dead || !other.targetable_unit || !self.hostile(unit, other) {
                        continue;
                    }
                    let distance = (other.x - x) * (other.x - x) + (other.y - y) * (other.y - y);
                    if distance < best {
                        best = distance;
                        victim = Some(other.id);
                    }
                }
                let mut status = Status::new("BUZZ", StatusSource::Unit(squad.unwrap_or(id)), 20.0);
                status.damage_per_second = 12.0;
                status.sparks = true;
                status.owner = Some(owner);
                if let Some(victim) = victim {
                    self.add_status(database, victim, status);
                }
            }
            "ION_CANNON_SHOT" | "LUCKY_SHOT" => {
                if definition.kind == "LUCKY_SHOT" && !leads {
                    return;
                }
                let projectile = database.object_type(definition.node.val("Projectile_Types_Override").unwrap_or(""));
                let Some((projectile, aimed)) = projectile.zip(aimed.and_then(|aimed| self.place_of(aimed))) else {
                    return;
                };
                let unit = &self.units[place];
                let lucky = definition.kind == "LUCKY_SHOT";
                let named = definition.mods.iter().find(|(name, _)| name == "CAUSE_DAMAGE_MULTIPLIER");
                let mult = if lucky { named.map_or(1.0, |&(_, mult)| mult) } else { 0.0 };
                let firing = Firing { mult, ..Firing::new(Gun::Ability, [unit.x, unit.y, unit.z]) };
                self.launch(database, &projectile, Shooter::Unit(place), aimed, firing);
            }
            "SUPER_LASER" | "TRACTOR_BEAM" | "ENERGY_WEAPON" | "LEECH_SHIELDS" if squad.is_none() => {
                self.units[place].target = aimed;
            }
            "SUPER_LASER" | "TRACTOR_BEAM" | "ENERGY_WEAPON" | "LEECH_SHIELDS" => {}
            "DEPLOY_SQUAD" => {
                if !self.deploy_squad(database, place) {
                    state_mut(&mut self.units[place], index).cooldown = 0.0;
                }
            }
            "CLUSTER_BOMB" => {
                // Its bombs (12 Proj_Cluster_Bomb where none are named), one by one from just above the unit, each
                // to a point drawn within 170 of the point.
                let Some((x, y)) = point else { return };
                let named = definition.spec.and_then(|spec| spec.val("Bomb_Type")).unwrap_or("");
                let bomb = database.object_type(named).or_else(|| database.object_type("Proj_Cluster_Bomb"));
                let Some(bomb) = bomb else { return };
                let count = spec_number(definition, "Number_Of_Bombs", 12.0);
                let mut dropped = 0.0;
                while dropped < count {
                    let angle = self.random.draw() * TAU;
                    let reach = self.random.draw().sqrt() * 170.0;
                    let unit = &self.units[place];
                    let from = [unit.x, unit.y, unit.z + 10.0];
                    let to = [x + libm::cos(angle) * reach, y + libm::sin(angle) * reach, 0.0];
                    self.launch_point(&bomb, place, from, to, dropped * 0.08);
                    dropped += 1.0;
                }
            }
            _ => {
                let Some(blast) = definition.blast.as_ref().filter(|_| leads) else { return };
                let bomb = definition.kind == "HARMONIC_BOMB";
                let countdown = definition.node.num("Bomb_Countdown_Seconds").unwrap_or(if bomb { 1.5 } else { 0.0 });
                let unit = &self.units[place];
                let at = [unit.x, unit.y, unit.z];
                if countdown > 0.0 {
                    self.delay(countdown, Delayed::Detonate { projectile: blast.place(), owner, at });
                } else {
                    self.detonate(database, blast, Some(owner), at, 1.0);
                }
            }
        }
    }

    /// Stops one of a unit's abilities, by its place among `definitions` (`stop`): it recharges; interdicting tells
    /// the room; a swap turns back; a tractor beam lets its live target go; and the unit's mods are scaled again.
    pub(crate) fn stop(&mut self, database: &Database, place: usize, index: usize, definitions: &[Ability<'_>]) {
        let definition = &definitions[index];
        let kind = definition.kind.as_str();
        let unit = &mut self.units[place];
        let id = unit.id;
        let state = state_mut(unit, index);
        state.active = false;
        let data = state.data.take();
        recharge(unit, index, definition);
        if kind == "INTERDICT" {
            self.events.push(Event::Interdict { unit: id, on: false });
        }
        if kind == "SWAP_WEAPONS" {
            swap_weapon(&mut self.units[place]);
        }
        let held = match data.and_then(|data| data.target) {
            Some(AbilityTarget::Unit(held)) => self.place_of(held).filter(|&held| !self.units[held].dead),
            _ => None,
        };
        if kind == "TRACTOR_BEAM"
            && let Some(held) = held
        {
            let tractor = |status: &Status| status.kind == "TRACTOR" && status.source == StatusSource::Unit(id);
            self.units[held].statuses.retain(|status| !tractor(status));
            self.refresh_mods(database, held);
        }
        self.units[place].refresh_mods(definitions);
    }

    /// Whether a unit's first ability of a kind is in play (`isActive`).
    pub(crate) fn is_active(&self, database: &Database, place: usize, kind: &str) -> bool {
        let unit = &self.units[place];
        let definitions = definitions(database, unit);
        let index = definitions.iter().take(unit.abilities.len()).position(|definition| definition.kind == kind);
        index.is_some_and(|index| unit.abilities[index].active)
    }

    /// Turns off those of a unit's abilities of some kinds that are on (`useAbility` with on false), in their order.
    pub(crate) fn switch_off(&mut self, database: &Database, place: usize, kinds: &[&str]) {
        if self.units[place].abilities.is_empty() {
            return;
        }
        let definitions = definitions(database, &self.units[place]);
        for (index, definition) in definitions.iter().enumerate() {
            if self.units[place].abilities[index].active && kinds.contains(&definition.kind.as_str()) {
                self.stop(database, place, index, &definitions);
            }
        }
    }
}
