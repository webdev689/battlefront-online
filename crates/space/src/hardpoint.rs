//! A unit's hardpoint as its definition makes it (`sim.js`'s `Hardpoint`): its health, how it fires, and its first
//! wait to fire, drawn from the battle's stream. Where it sits on the model comes with the unit's model.

use game::Random;
use tactical::{ModeDelays, hardpoint_delays, hardpoint_modes};
use xml::{Database, Object};

use crate::numbers::{clamp, rand};
use crate::unit_type::{inaccuracy, number_or, space_health_multiplier};

const DEGREE: f64 = std::f64::consts::PI / 180.0;

/// A hardpoint (`Hardpoint`).
#[derive(Debug, Clone, PartialEq)]
pub struct Hardpoint {
    /// Its definition's place in the database's hardpoints.
    pub definition: usize,
    /// Its Type, in capitals.
    pub kind: String,
    pub max_health: f64,
    pub health: f64,
    pub alive: bool,
    /// Its collision mesh's name, trimmed and in capitals.
    pub mesh: String,
    /// The unit's first hardpoint of the same collision mesh, by its place, where it has a mesh (`route`).
    pub route: Option<usize>,
    pub targetable: bool,
    pub destroyable: bool,
    /// The projectile type it fires, by its place in the database's types; a weapon where it has one.
    pub projectile: Option<usize>,
    pub range: f64,
    pub min_range: f64,
    /// The modes it fires in, and its weapon delays by mode ([`hardpoint_modes`], [`hardpoint_delays`]).
    pub modes: u32,
    pub delays: Option<ModeDelays>,
    pub cone_width: f64,
    /// Half its fire cone, across and up, in radians.
    pub cone_half: f64,
    pub cone_up: f64,
    /// How far a turret turns either way, in radians; below 0 where it is no turret.
    pub turret: f64,
    pub recharge_min: f64,
    pub recharge_max: f64,
    pub pulses: f64,
    pub pulse_delay: f64,
    pub damage_type: String,
    pub projectile_damage: f64,
    /// How far its shots stray, by target category in capitals, a category given again keeping its first place.
    pub inaccuracy: Vec<(String, f64)>,
    /// The categories it may fire at, in capitals, each once, in the order first named.
    pub restrict: Vec<String>,
    pub cooldown: f64,
    pub pulses_left: f64,
    pub pulse_timer: f64,
    pub fire_index: usize,
    pub forward: bool,
    pub random_between_bones: bool,
    /// The way it faces, and the way it fires, from its model's bones (`fireYaw`), in radians: 0 until models come
    /// with their slice.
    pub facing: f64,
    pub fire_yaw: f64,
    /// Where it sits on its unit, forward, left and up (`local`): at the centre until models come with their slice.
    pub local: [f64; 3],
    /// The unit it aims at, and the hardpoint of that unit, by number and place (`target`, `targetHp`).
    pub target: Option<u32>,
    pub target_hardpoint: Option<(u32, usize)>,
    /// The unit it fires at only, where it fires only where set (`manual`), and the player who set it there
    /// (`manualBy`), by number: commands, and a player's wait to set another, come with their slice.
    pub manual: Option<u32>,
    pub manual_by: Option<i32>,
    /// When it fires at will, as first needed (`rules`), and when it next looks for a target of its own (`lookAt`).
    pub rules: Option<FireRules>,
    pub look_at: Option<f64>,
    /// The players paying to repair it, in the order they asked (`repairers`); none while it is not repaired.
    pub repairers: Option<Vec<i32>>,
}

/// When a hardpoint fires at will (`rules`): whether only where a player sets it, and whether at what it meets while
/// its unit is idle, and while it attacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FireRules {
    pub manual: bool,
    pub idle: bool,
    pub busy: bool,
}

impl FireRules {
    /// A hardpoint definition's (`Requires_Manual_Target_Assignment`, `Allow_Opportunity_Fire_When_Idle`,
    /// `Allow_Opportunity_Fire_When_Targeting`).
    #[must_use]
    pub fn of(definition: &Object<'_>) -> Self {
        Self {
            manual: definition.bool("Requires_Manual_Target_Assignment").unwrap_or(false),
            idle: definition.bool("Allow_Opportunity_Fire_When_Idle").unwrap_or(true),
            busy: definition.bool("Allow_Opportunity_Fire_When_Targeting").unwrap_or(true),
        }
    }
}

impl Hardpoint {
    /// A hardpoint of a definition, its first wait to fire drawn between 0 and its longest recharge.
    #[must_use]
    pub fn new(database: &Database, definition: &Object<'_>, random: &mut Random) -> Self {
        let max_health = number_or(definition, "Health", 100.0) * space_health_multiplier(database);
        let projectile = database.object_type(definition.str("Fire_Projectile_Type"));
        let cone_width = clamp(number_or(definition, "Fire_Cone_Width", 0.0), 0.0, 360.0);
        let turret = if definition.bool("Is_Turret") == Some(true) {
            number_or(definition, "Turret_Rotate_Extent_Degrees", 180.0) * DEGREE
        } else {
            -1.0
        };
        let recharge_min = number_or(definition, "Fire_Min_Recharge_Seconds", 2.0);
        let recharge_max = number_or(definition, "Fire_Max_Recharge_Seconds", recharge_min);
        let own_damage = definition.str("Damage_Type");
        let damage_type = match projectile {
            _ if !own_damage.is_empty() => own_damage,
            Some(projectile) => projectile.str("Damage_Type"),
            None => "Damage_Default",
        };
        let mut restrict: Vec<String> = Vec::new();
        for category in definition.list("Fire_Category_Restrictions") {
            let category = category.to_uppercase();
            if !restrict.contains(&category) {
                restrict.push(category);
            }
        }
        let cooldown = rand(random, 0.0, recharge_max);
        Self {
            definition: definition.place(),
            kind: definition.str("Type").to_uppercase(),
            max_health,
            health: max_health,
            alive: true,
            mesh: js::trim(definition.str("Collision_Mesh")).to_uppercase(),
            route: None,
            targetable: definition.bool("Is_Targetable").unwrap_or(true),
            destroyable: definition.bool("Is_Destroyable").unwrap_or(true),
            projectile: projectile.map(|projectile| projectile.place()),
            range: number_or(definition, "Fire_Range_Distance", 0.0),
            min_range: number_or(definition, "Fire_Min_Range_Distance", 0.0),
            modes: hardpoint_modes(definition),
            delays: hardpoint_delays(definition),
            cone_width,
            cone_half: js::min(180.0, cone_width / 2.0) * DEGREE,
            cone_up: js::max(0.0, number_or(definition, "Fire_Cone_Height", 0.0) / 2.0) * DEGREE,
            turret,
            recharge_min,
            recharge_max,
            pulses: js::max(1.0, number_or(definition, "Fire_Pulse_Count", 1.0)),
            pulse_delay: number_or(definition, "Fire_Pulse_Delay_Seconds", 0.0),
            damage_type: damage_type.to_owned(),
            projectile_damage: number_or(definition, "Projectile_Damage", 0.0),
            inaccuracy: inaccuracy(definition, "Fire_Inaccuracy_Distance"),
            restrict,
            cooldown,
            pulses_left: 0.0,
            pulse_timer: 0.0,
            fire_index: 0,
            forward: definition.bool("Fires_Forward").unwrap_or(false),
            random_between_bones: definition.bool("Randomize_Between_Fire_Bones").unwrap_or(true),
            facing: 0.0,
            fire_yaw: 0.0,
            local: [0.0; 3],
            target: None,
            target_hardpoint: None,
            manual: None,
            manual_by: None,
            rules: None,
            look_at: None,
            repairers: None,
        }
    }

    /// Whether it fires a projectile (`isWeapon`).
    #[must_use]
    pub const fn is_weapon(&self) -> bool {
        self.projectile.is_some()
    }
}
