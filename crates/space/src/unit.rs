//! A space unit as its type makes it (`sim.js`'s `Unit` constructor and `setup`), without a model: what it is, how it
//! moves, its hull, shields and energy, its hardpoints and weapons, what it earns, heals, builds and keeps, and the
//! first numbers it draws from the battle's stream, in the reference's order. Its model's shape comes with models.

use game::{Random, RuleMode, UnitNames};
use tactical::{CombatMods, Mod, starting_weapon};
use xml::{Database, Object};

use crate::abilities::{abilities, automatic_abilities};
use crate::ability_auto::PendingAbility;
use crate::build::Building;
use crate::hardpoint::Hardpoint;
use crate::hyperspace::{Jump, Vulnerable};
use crate::income::IncomeModAbility;
use crate::numbers::{STEPS_PER_SECOND, truthy};
use crate::orders::Order;
use crate::sides::{Adjust, Player};
use crate::sight::{Sighting, Spotting};
use crate::squad::Wing;
use crate::status::Status;
use crate::unit_parts::{
    AbilityState, Bonus, Capture, Energy, Garrison, Heal, Hurt, Income, ModSource, Mods, Weapon, attach_abilities,
    weapons,
};
use crate::unit_type::{
    build_list_for, craft_scale_for, is_build_pad_type, is_field_type, number_or, size_class, space_hull_health,
    space_pop, text_or,
};

const DEGREE: f64 = std::f64::consts::PI / 180.0;
/// A unit's size before its model gives it one.
const RADIUS: f64 = 30.0;
const HIT_RADIUS: f64 = 20.0;
const HEIGHT: f64 = 20.0;

/// What the world tells a unit as it is made.
#[derive(Debug)]
pub struct Making<'w> {
    pub id: u32,
    pub player: &'w Player,
    /// Its player's tech level now ([`crate::World::tech_level`]).
    pub tech_level: f64,
    pub rules: RuleMode,
    /// Whether the battle is a campaign's, and the abilities its player's black market still holds back, by name in
    /// capitals.
    pub campaign: bool,
    pub held_back: &'w [String],
    /// Whether human players' abilities fire by themselves, where their own setting does not say.
    pub autofire: Option<bool>,
    /// How many times their size fighters and bombers are made (`craftScale`).
    pub craft_scale: f64,
    pub random: &'w mut Random,
    pub names: Option<&'w mut UnitNames>,
}

/// A space unit (`Unit`).
#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    /// Its number among everything the battle makes, from 1.
    pub id: u32,
    /// Its type's place in the database's types.
    pub kind: usize,
    pub unit_name: Option<String>,
    /// Its player's number, -1 for the neutral side.
    pub player: i32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub heading: f64,
    pub roll: f64,
    pub pitch: f64,
    pub speed: f64,
    pub dead: bool,
    pub reveals_firing: bool,
    pub is_fighter: bool,
    pub is_mobile: bool,
    pub is_pad: bool,
    pub is_station: bool,
    pub is_structure: bool,
    /// Its space layers as bits ([`paths::layer_mask`]).
    pub layer: u32,
    pub attack_move_stops: bool,
    pub asteroid_damage: bool,
    pub under_construction: bool,
    pub selectable: bool,
    pub targetable_unit: bool,
    pub size_class: &'static str,
    pub scale: f64,
    pub armor: String,
    pub shield_armor: String,
    pub max_speed: f64,
    pub min_speed: f64,
    pub turn_rate: f64,
    pub bank_angle: f64,
    pub roll_rate: f64,
    pub acceleration: f64,
    pub max_shield: f64,
    pub shield: f64,
    pub shield_rate: f64,
    pub energy: Option<Energy>,
    pub attack_range: f64,
    pub pop: f64,
    pub hardpoints: Vec<Hardpoint>,
    pub base_health: f64,
    pub max_health: f64,
    pub health: f64,
    pub scan_timer: f64,
    pub radius: f64,
    pub hit_radius: f64,
    pub height: f64,
    pub reveal_range: f64,
    pub visual_radius: f64,
    /// Its selection ring's size, 0 for none, and height.
    pub ring_size: f64,
    pub ring_z: f64,
    pub select_scale: f64,
    /// Whether its hardpoints carry its health, and whether it dies with the last of them.
    pub hardpoints_driven: bool,
    pub hardpoints_kill: bool,
    /// Its own weapons, where its type names projectiles and no hardpoint fires; the one in use by its place.
    pub weapons: Option<Vec<Option<Weapon>>>,
    pub weapon_index: usize,
    pub weapon: Option<usize>,
    pub max_range: f64,
    pub engage_range: f64,
    pub has_weapons: bool,
    pub income: Option<Income>,
    /// Whether its type modifies its side's income (`modsIncome`).
    pub modifies_income: bool,
    pub heals: Vec<Heal>,
    /// The types it builds, by their places.
    pub build_list: Vec<usize>,
    /// What it keeps, whether those it starts with are set down (`startingPlaced`), and its wait to launch.
    pub garrison: Vec<Garrison>,
    pub garrison_placed: bool,
    pub spawn_delay: Option<f64>,
    pub spawn_timer: f64,
    pub capture: Option<Capture>,
    /// Its abilities' states and its automatic abilities', in the order of [`abilities`] and
    /// [`automatic_abilities`].
    pub abilities: Vec<AbilityState>,
    pub passives: Vec<AbilityState>,
    pub bonus: Bonus,
    /// What its abilities and statuses scale, and the combat modifiers it holds.
    pub mods: Mods,
    pub combat_mods: CombatMods<ModSource>,
    /// The timed changes put on it, in the order put on, and whether a stealth of its own hides it.
    pub statuses: Vec<Status>,
    pub cloaked: bool,
    /// The unit its scan or an ability of its own set it on (`target`), by number; what it is ordered to do, and the
    /// orders to take once that is over (`queue`); the ability it closes on a target to use (`pendingAbility`); and the
    /// enemies its last scan listed, by number, and when it may next pick a target (`pickAt`).
    pub target: Option<u32>,
    pub order: Order,
    pub queue: Vec<Order>,
    pub pending_ability: Option<PendingAbility>,
    pub enemies: Vec<u32>,
    pub pick_at: Option<f64>,
    /// Whether a script keeps it from opening fire and others from picking it (`noOpportunity`).
    pub no_opportunity: bool,
    /// The teams that see it now and those that ever have, as bits; when each other team last saw it, in the order
    /// first seen; and the teams its firing showed it to (`seenBy`, `everSeenBy`, `lastSeen`, `spotted`).
    pub seen_by: i32,
    pub ever_seen_by: i32,
    pub last_seen: Vec<Sighting>,
    pub spotted: Vec<Spotting>,
    /// When an enemy's sensor jamming last reached it, -1 before any did (`jammedAt`); until when ions stun it, its
    /// shields held (`ionUntil`); and where it stands among the fields.
    pub jammed_at: f64,
    pub ion_until: f64,
    pub fields: crate::fields::InFields,
    /// Its place among the map's objects, where the map placed it.
    pub map_index: Option<usize>,
    /// Seconds until its shields come back after falling, 0 while they are up, and the time gathered towards their
    /// next recharge.
    pub shield_down_timer: f64,
    pub shield_tick: f64,
    /// When it last took a normal hit, which diminishes the next (`lastNormalHit`).
    pub last_normal_hit: Option<f64>,
    /// The damage it was taking when last hit, by the second, which fades by a factor of e every 2 seconds.
    pub loss_rate: f64,
    pub loss_at: f64,
    /// Who has hurt it, in the order first hurt, and when the step next fades their records (`hurtByNext`).
    pub hurt_by: Vec<Hurt>,
    pub hurt_by_next: Option<f64>,
    /// When it was last hit, for the room's clients.
    pub last_hit_time: f64,
    /// What scripts make of it: whether damage passes it by, whether it is out of the battle for now, and whether it
    /// cannot die.
    pub invulnerable: bool,
    pub limbo: bool,
    pub cannot_die: bool,
    /// Its jump in from hyperspace while it lasts, and its arrival vulnerability while that does.
    pub hyper: Option<Jump>,
    pub vulnerable: Option<Vulnerable>,
    /// A station's level as its fallen hardpoints last left it (`stationLevel`), none until one falls.
    pub station_level: Option<f64>,
    /// Whether its type sounds as it flies by (`flyBy`), and the seconds until it next may, drawn on its first turn.
    pub flies_by: bool,
    pub fly_timer: Option<f64>,
    /// The player holding it, where it is a build pad (`padOwner`), and the type's income modifiers it gives its side
    /// ([`IncomeModAbility`]).
    pub pad_owner: Option<i32>,
    pub income_mod_abilities: Vec<IncomeModAbility>,
    /// What it builds and is built as ([`Building`]).
    pub building: Building,
    /// How it moves under its orders ([`World::update_ship`](crate::World::update_ship)): where it stood when its idle
    /// order found it, by the order's number (`home`, `homeOf`); the way it is turning to face where it stands
    /// (`tip`); whether it is under way (`going`); the speed it may go at, 0 until it first moves (`cruise`); the unit
    /// it follows on guard (`guardFollow`), and the spot it guards by and the unit it was set by (`guardAt`,
    /// `guardOf`); and the seconds until its hunt next looks for prey (`huntTimer`).
    pub home: [f64; 2],
    pub home_of: Option<u64>,
    pub tip: Option<f64>,
    pub going: bool,
    pub cruise: f64,
    pub guard_follow: Option<u32>,
    pub guard_at: Option<[f64; 2]>,
    pub guard_of: Option<u32>,
    pub hunt_timer: f64,
    /// How much of its firepower bears ahead, to port, to starboard and astern, as first worked out (`sides`), and
    /// whether its type's own AI turns it to bring its broadsides to bear (`UNIT_AI`).
    pub sides: Option<[f64; 4]>,
    pub unit_ai: bool,
    /// Whether ships pass through it, as fields and structures that are no obstacle (`isField`), and how far it
    /// reaches and where its obstacle stands off its centre for the path finder, as first worked out (`pathExt`,
    /// `pathOff`).
    pub flown_through: bool,
    pub path_extent: Option<paths::Extent>,
    pub path_offset: Option<[f64; 2]>,
    /// Where it stood as each of the last two steps began, the latest first, which leading it reads; none before its
    /// first turn (`l1`, `l2`).
    pub history: Option<[[f64; 3]; 2]>,
    /// Whether its player holds its fire (`holdFire`); the hardpoint its attack aims at, by its unit's number and its
    /// place, as picked (`orderHp`) and as ordered (`targetHp`); and the way its own weapon last aimed (`aim`).
    pub hold_fire: bool,
    pub order_hardpoint: Option<(u32, usize)>,
    pub target_hp: Option<(u32, usize)>,
    pub aim: Option<f64>,
    /// A fighter's place in its squadron, and the unit that launched it, by number.
    pub wing: Option<Wing>,
    pub carrier: Option<u32>,
}

impl Unit {
    /// A unit of a type for a player, where they stand and face.
    #[must_use]
    pub fn new(database: &Database, kind: &Object<'_>, making: Making<'_>, place: [f64; 3]) -> Self {
        let Making { id, player, tech_level, rules, campaign, held_back, autofire, craft_scale, random, names } =
            making;
        let unit_name = names.and_then(|names| names.name_for(kind.name(), random));
        let behaviors = kind.behaviors();
        let behaves = |name: &str| behaviors.iter().any(|behavior| behavior == name);
        let is_fighter = behaves("FIGHTER_LOCOMOTOR");
        let is_pad = is_build_pad_type(database, kind, &behaviors);
        let is_mobile =
            is_fighter || behaves("SIMPLE_SPACE_LOCOMOTOR") || behaves("STARSHIP_LOCOMOTOR") || behaves("BUZZ_DROIDS");
        let layer = paths::layer_mask(kind);
        let constants = database.constants();
        let speed_factor = number_or(&constants, "Object_Max_Speed_Multiplier_Space", 1.0);
        let max_speed = number_or(kind, "Max_Speed", 0.0) * STEPS_PER_SECOND * speed_factor;
        let acceleration =
            number_or(kind, "OverrideAcceleration", 0.0) * STEPS_PER_SECOND * STEPS_PER_SECOND * speed_factor;
        let max_shield = number_or(kind, "Shield_Points", 0.0);
        let capacity = if behaves("POWERED") { number_or(kind, "Energy_Capacity", 0.0) } else { 0.0 };
        let energy = (capacity > 0.0).then(|| Energy {
            value: capacity,
            cap: capacity,
            refill: number_or(kind, "Energy_Refresh_Rate", 0.0),
            tick: 0.0,
            every: js::max(0.05, number_or(&constants, "EnergyRechargeIntervalInSecs", 5.0)),
        });
        let base_health = space_hull_health(database, kind);
        let scan_timer = random.draw() * 0.5;
        let mut unit = Self {
            id,
            kind: kind.place(),
            unit_name,
            player: player.id,
            x: place[0],
            y: place[1],
            z: number_or(kind, "Layer_Z_Adjust", 0.0),
            heading: place[2],
            roll: 0.0,
            pitch: 0.0,
            speed: 0.0,
            dead: false,
            reveals_firing: behaves("REVEAL"),
            is_fighter,
            is_mobile,
            is_pad,
            is_station: kind.tag().eq_ignore_ascii_case("starbase"),
            is_structure: !is_mobile,
            layer,
            attack_move_stops: js::trim(kind.str("Space_Layer")).is_empty()
                || kind.bool("Disregard_Space_Layer_For_Guard_Attack_Move").unwrap_or(false),
            asteroid_damage: behaves("ASTEROID_FIELD_DAMAGE") && paths::ASTEROID_LAYERS.contains(&layer),
            under_construction: behaves("TACTICAL_UNDER_CONSTRUCTION"),
            selectable: behaves("SELECTABLE") || is_pad || kind.has("Tactical_Buildable_Objects_Multiplayer"),
            targetable_unit: !is_pad
                && kind.bool("Collidable_By_Projectile_Living").unwrap_or(true)
                && kind.bool("Is_Valid_Target").unwrap_or(true),
            size_class: size_class(database, kind),
            scale: number_or(kind, "Scale_Factor", 1.0) * craft_scale_for(database, kind, &behaviors, craft_scale),
            armor: text_or(kind, "Armor_Type", "Armor_Default").to_owned(),
            shield_armor: text_or(kind, "Shield_Armor_Type", "Shield_Default").to_owned(),
            max_speed,
            min_speed: number_or(kind, "Min_Speed", 0.0) * STEPS_PER_SECOND * speed_factor,
            turn_rate: number_or(kind, "Max_Rate_Of_Turn", 1.0) * STEPS_PER_SECOND * DEGREE * speed_factor,
            bank_angle: number_or(kind, "Bank_Turn_Angle", 0.0) * DEGREE,
            roll_rate: number_or(kind, "Max_Rate_Of_Roll", 0.0) * STEPS_PER_SECOND * DEGREE * speed_factor,
            acceleration: if truthy(acceleration) { acceleration } else { js::max(10.0, max_speed * 0.6) },
            max_shield,
            shield: max_shield,
            shield_rate: number_or(kind, "Shield_Refresh_Rate", 0.0)
                / number_or(&constants, "ShieldRechargeIntervalInSecs", 3.0),
            energy,
            attack_range: number_or(kind, "Targeting_Max_Attack_Distance", 800.0),
            pop: space_pop(kind),
            hardpoints: Vec::new(),
            base_health,
            max_health: base_health,
            health: base_health,
            scan_timer,
            radius: RADIUS,
            hit_radius: HIT_RADIUS,
            height: HEIGHT,
            reveal_range: number_or(kind, "Space_FOW_Reveal_Range", 600.0),
            visual_radius: RADIUS,
            ring_size: 0.0,
            ring_z: number_or(kind, "Select_Box_Z_Adjust", 0.0),
            select_scale: number_or(kind, "Select_Box_Scale", RADIUS * 2.0),
            hardpoints_driven: false,
            hardpoints_kill: false,
            weapons: None,
            weapon_index: 0,
            weapon: None,
            max_range: 0.0,
            engage_range: 0.0,
            has_weapons: false,
            income: None,
            modifies_income: false,
            heals: Vec::new(),
            build_list: Vec::new(),
            garrison: Vec::new(),
            garrison_placed: false,
            spawn_delay: None,
            spawn_timer: 0.0,
            capture: None,
            abilities: Vec::new(),
            passives: Vec::new(),
            bonus: Bonus::default(),
            mods: Mods::default(),
            combat_mods: CombatMods::new(),
            statuses: Vec::new(),
            cloaked: false,
            target: None,
            order: Order::default(),
            queue: Vec::new(),
            pending_ability: None,
            enemies: Vec::new(),
            pick_at: None,
            no_opportunity: false,
            seen_by: 0,
            ever_seen_by: 0,
            last_seen: Vec::new(),
            spotted: Vec::new(),
            jammed_at: -1.0,
            ion_until: 0.0,
            fields: crate::fields::InFields::default(),
            map_index: None,
            shield_down_timer: 0.0,
            shield_tick: 0.0,
            last_normal_hit: None,
            loss_rate: 0.0,
            loss_at: 0.0,
            hurt_by: Vec::new(),
            hurt_by_next: None,
            last_hit_time: -100.0,
            invulnerable: false,
            limbo: false,
            cannot_die: false,
            hyper: None,
            vulnerable: None,
            station_level: None,
            flies_by: behaves("AMBIENT_SFX") && !kind.str("SFXEvent_Ambient_Moving").is_empty(),
            fly_timer: None,
            pad_owner: None,
            income_mod_abilities: Vec::new(),
            building: Building::default(),
            home: [0.0; 2],
            home_of: None,
            tip: None,
            going: false,
            cruise: 0.0,
            guard_follow: None,
            guard_at: None,
            guard_of: None,
            hunt_timer: 0.0,
            sides: None,
            unit_ai: behaves("UNIT_AI"),
            flown_through: is_field_type(kind) || (!is_mobile && !behaves("SPACE_OBSTACLE")),
            path_extent: None,
            path_offset: None,
            history: None,
            hold_fire: false,
            order_hardpoint: None,
            target_hp: None,
            aim: None,
            wing: None,
            carrier: None,
        };
        let ring = number_or(kind, "Select_Box_Scale", 0.0);
        let scale_factor = number_or(kind, "Scale_Factor", 1.0);
        unit.ring_size = if ring > 0.0 { ring * if scale_factor > 0.0 { scale_factor } else { 1.0 } } else { 0.0 };
        unit.arm(database, kind, campaign, held_back, random);
        unit.give_abilities_and_income(kind);
        if player.id >= 0 {
            let built = build_list_for(database, kind, &player.faction_name, rules);
            unit.build_list = built.iter().map(Object::place).collect();
            for spawn in database.spawn_list(kind, tech_level) {
                let (want, remaining) = (spawn.start, spawn.remaining);
                let kind = spawn.object.place();
                unit.garrison.push(Garrison { kind, want, remaining, spawned: 0.0, live: Vec::new() });
            }
            unit.spawn_delay = Some(number_or(kind, "Spawned_Squadron_Delay_Seconds", 5.0));
            unit.spawn_timer = f64::from(id % 16) / 16.0;
        }
        if behaves("CAPTURE_POINT") {
            unit.capture = Some(Capture {
                radius: number_or(kind, "Capture_Point_Radius", 500.0),
                time: number_or(kind, "Capture_Point_Transition_Time_Seconds", 10.0),
                progress: 0.0,
                by: None,
            });
        }
        let auto = if player.human { player.autofire.or(autofire).unwrap_or(false) } else { player.id >= 0 };
        [unit.abilities, unit.passives] =
            attach_abilities(&abilities(database, kind), &automatic_abilities(kind), auto);
        unit.apply_bonuses(kind, player.adjust);
        unit
    }

    /// Its hardpoints, each drawing its first wait to fire, then its own weapons where none fires, and its reach.
    fn arm(
        &mut self,
        database: &Database,
        kind: &Object<'_>,
        campaign: bool,
        held_back: &[String],
        random: &mut Random,
    ) {
        for name in kind.list("HardPoints") {
            if let Some(definition) = database.hardpoint(name) {
                self.hardpoints.push(Hardpoint::new(database, &definition, random));
            }
        }
        // `finishHardpoints`: each hardpoint's route is the first of its collision mesh.
        let meshes: Vec<String> = self.hardpoints.iter().map(|hardpoint| hardpoint.mesh.clone()).collect();
        for hardpoint in &mut self.hardpoints {
            let first = meshes.iter().position(|mesh| *mesh == hardpoint.mesh);
            hardpoint.route = first.filter(|_| !hardpoint.mesh.is_empty());
        }
        self.hardpoints_driven = self.hardpoints.iter().any(|hardpoint| hardpoint.destroyable);
        self.hardpoints_kill =
            self.hardpoints_driven && kind.bool("Should_Be_Destroyed_When_All_Hardpoints_Destroyed").unwrap_or(true);
        let names = kind.list("Projectile_Types");
        let armed_hardpoint = self.hardpoints.iter().any(Hardpoint::is_weapon);
        if names.first().is_some_and(|name| database.object_type(name).is_some()) && !armed_hardpoint {
            let projectiles: Vec<Option<Object<'_>>> = names.iter().map(|name| database.object_type(name)).collect();
            let made = weapons(kind, &projectiles, self.attack_range, 0, random);
            let locked = |must_buy: bool, name: &str| {
                campaign && must_buy && !name.is_empty() && held_back.contains(&js::trim(name).to_uppercase())
            };
            let starting = starting_weapon(kind, locked);
            let last = made.len().saturating_sub(1);
            // A whole number of at least 0, so the cast is exact; past the last it is the last.
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "whole and not below 0")]
            let index = if starting >= last as f64 { last } else { starting as usize };
            self.weapon_index = index;
            self.weapon = Some(if made[index].is_some() { index } else { 0 });
            self.weapons = Some(made);
        }
        let armed = self.hardpoints.iter().filter(|hardpoint| hardpoint.is_weapon()).map(|hardpoint| hardpoint.range);
        let own = self.own_weapon().map_or(0.0, |weapon| weapon.range);
        self.max_range = armed.chain([own]).fold(self.attack_range, js::max);
        let engage = number_or(kind, "Targeting_Max_Attack_Distance", 0.0);
        self.engage_range = if truthy(engage) { engage } else { self.max_range };
        self.has_weapons = self.weapon.is_some() || armed_hardpoint;
    }

    /// Its income, its heals and whether it modifies its side's income, from its type's abilities.
    fn give_abilities_and_income(&mut self, kind: &Object<'_>) {
        let blocks = kind.sub("Abilities");
        let nodes = |tag: &'static str| blocks.iter().flat_map(move |block| block.all(tag));
        self.income = nodes("Income_Stream_Ability").next().map(Income::new);
        self.income_mod_abilities = nodes("Income_Stream_Mod_Ability").map(IncomeModAbility::new).collect();
        self.modifies_income = !self.income_mod_abilities.is_empty();
        self.heals = nodes("Force_Healing_Ability").map(Heal::new).collect();
    }

    /// The weapon of its own it fires now (`weapon`).
    #[must_use]
    pub fn own_weapon(&self) -> Option<&Weapon> {
        self.weapons.as_ref()?.get(self.weapon?)?.as_ref()
    }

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
