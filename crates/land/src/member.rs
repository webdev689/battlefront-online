//! A company's member made (`land.js`'s `spawn`, its `place`): what its type gives the unit, where it stands, what a
//! saved battle kept of it and its side's difficulty, and the bonuses it takes and carries.

use std::collections::BTreeSet;
use std::f64::consts::PI;

use js::{max, min, round};
use maps::CELL;
use xml::{Database, Object};

use crate::combat::UnitMods;
use crate::spawn::{Making, Member, behaviour, holds};
use crate::types::land_health;
use crate::unit::{LandSquad, LandUnit, Ranks, UnitKind, Wear};
use crate::world::LandWorld;

/// Ticks of the reference's logic a second (`LOGIC_FPS`), which its speeds are given in.
const LOGIC_FPS: f64 = 30.0;
const DEGREE: f64 = PI / 180.0;

/// `value || fallback` for a number: the fallback where it is 0 or not a number.
pub(crate) fn or(value: f64, fallback: f64) -> f64 {
    if value.is_nan() || value == 0.0 { fallback } else { value }
}

fn unit_kind(categories: &[String]) -> UnitKind {
    let has = |name: &str| categories.iter().any(|category| category == name);
    if has("INFANTRY") {
        UnitKind::Infantry
    } else if has("AIR") {
        UnitKind::Air
    } else if has("STRUCTURE") {
        UnitKind::Structure
    } else {
        UnitKind::Vehicle
    }
}

/// What a type gives a unit (`spawn`'s `landUnit`, `ranks` and `wear`).
fn from_type(database: &Database, unit: &mut LandUnit, kind: &Object<'_>) {
    let number = |key: &str, none: f64| kind.num(key).unwrap_or(none);
    let flag = |key: &str| kind.bool(key).unwrap_or(false);
    let locomotor = holds(&behaviour(kind), "LOCOMOTOR");
    let speed_factor = database.constants().num("Object_Max_Speed_Multiplier_Land").unwrap_or(1.0);
    let movement = kind.str("MovementClass");
    let categories = database.categories(kind);
    unit.speed = if locomotor { number("Max_Speed", 1.0) * LOGIC_FPS * speed_factor } else { 0.0 };
    unit.turn = number("Max_Rate_Of_Turn", 10.0) * LOGIC_FPS * DEGREE * speed_factor;
    unit.untargetable = !kind.bool("Is_Valid_Target").unwrap_or(true);
    unit.max_health = land_health(database, kind, 50.0);
    unit.health = unit.max_health;
    unit.max_shield = number("Shield_Points", 0.0);
    unit.shield = unit.max_shield;
    unit.armor = kind.str("Armor_Type").to_owned();
    unit.aim_z = number("Ranged_Target_Z_Adjust", 6.0);
    unit.base_range = Some(number("Targeting_Max_Attack_Distance", 140.0));
    unit.kind = unit_kind(&categories);
    unit.hit_radius = or(number("Custom_Soft_Footprint_Radius", 0.0), max(4.0, number("Select_Box_Scale", 12.0) * 0.3));
    unit.captures = kind.str("Influences_Capture_Point").is_empty() || flag("Influences_Capture_Point");
    let floats = holds(movement, "hover") || holds(movement, "flying");
    unit.lift = if floats { number("Hover_Offset", 0.0) } else { 0.0 };
    unit.flies = holds(movement, "flying");
    unit.hover_height = if locomotor { number("Hover_Height", 0.0) } else { 0.0 };
    unit.crusher = holds(kind.str("LandBehavior"), "SQUASH") || holds(kind.str("Property_Flags"), "crusher");
    unit.supercrusher = flag("Is_Supercrusher");
    unit.squashable = flag("Is_Squashable");
    unit.squashable_big = flag("Is_Squashable_By_Supercrusher");
    unit.min_range = number("Targeting_Min_Attack_Distance", 0.0);
    let spread = kind.tuples("Targeting_Fire_Inaccuracy").into_iter();
    unit.inaccuracy = spread
        .map(|row| (row[0].to_uppercase(), row.get(1).map_or(f64::NAN, |value| js::parse_float(value))))
        .collect();
    if kind.has("Turret_Targets_Ground_Vehicles") || kind.has("Turret_Targets_Anything_Else") {
        let rank = |what: &str| number(&format!("Turret_Targets_{what}"), 9999.0);
        let (vehicle, infantry) = (rank("Ground_Vehicles"), rank("Ground_Infantry"));
        unit.ranks = Some(Ranks { vehicle, infantry, air: rank("Air_Vehicles"), other: rank("Anything_Else") });
    }
    let at: Vec<f64> = kind.list("Land_Damage_Thresholds").into_iter().map(js::number).collect();
    let sounds: Vec<String> = kind.list("Land_Damage_SFX").into_iter().map(str::to_owned).collect();
    if at.len() > 1 && !sounds.is_empty() {
        unit.wear = Some(Wear { at, sounds });
    }
    unit.foot = holds(movement, "infantry") || unit.kind == UnitKind::Infantry;
    unit.body = if unit.foot { 5.5 } else { min(30.0, max(12.0, unit.hit_radius * 0.9)) };
    let stopped = number("Stopped_Rate_Of_Turn", 0.0);
    unit.stop_turn = if stopped > 0.0 { stopped * LOGIC_FPS * DEGREE } else { unit.turn };
    unit.pre_turns = flag("Has_Pre_Turn_Anim");
    unit.walk_transition = flag("Walk_Transition");
}

impl LandWorld {
    /// The nearest free cell's corner to a unit, one no other unit stands on (`nearestFree`): else the nearest open,
    /// and for a wide need, a narrow one's. Structures and units inside others are left out with their slices.
    #[must_use]
    pub fn nearest_free(&self, unit: &LandUnit, need: u32) -> Option<[f64; 2]> {
        let size = self.ground.size as f64;
        let mut taken = BTreeSet::new();
        for other in &self.units {
            if other.id == unit.id || other.dead || other.flies {
                continue;
            }
            let (column, row) = (round(other.x / CELL), round(other.y / CELL));
            if (other.x - column * CELL).abs() < 1.0 && (other.y - row * CELL).abs() < 1.0 {
                taken.insert((row * size + column) as i64);
            }
        }
        self.nearest_open(unit.x, unit.y, need, Some(&taken))
            .or_else(|| self.nearest_open(unit.x, unit.y, need, None))
            .or_else(|| if need > 1 { self.nearest_free(unit, 1) } else { None })
    }

    /// A member made and put in its squad, where the room builds its model (`spawn`'s `place`).
    pub(crate) fn make_member(
        &mut self,
        database: &Database,
        making: &mut Making<'_>,
        squad: &mut LandSquad,
        member: &Member<'_, '_>,
    ) {
        let (kind, placed) = (member.kind, member.place);
        let file = kind.str("Land_Model_Name");
        let Some(model_box) = (!file.is_empty()).then(|| (making.model_box)(file)).flatten() else {
            return;
        };
        let mut unit = LandUnit::new(self.last_unit + 1, kind.place(), placed.side);
        unit.unit_name = making.names.as_deref_mut().and_then(|names| names.name_for(kind.name(), making.random));
        (unit.squad, unit.offset, unit.x, unit.y, unit.heading) =
            (Some(squad.id), placed.offset, placed.x, placed.y, placed.heading);
        (unit.model_box, unit.scale) = (Some(model_box), kind.num("Scale_Factor").unwrap_or(1.0));
        from_type(database, &mut unit, kind);
        if unit.kind != UnitKind::Structure
            && !self.is_open(unit.x, unit.y, 1)
            && let Some([x, y]) = self.nearest_free(&unit, 1)
        {
            (unit.x, unit.y) = (x, y);
        }
        let kept = member.saved.is_some_and(|saved| saved.health.is_some_and(f64::is_finite));
        if let Some(saved) = member.saved {
            (unit.x, unit.y, unit.heading) = (saved.x, saved.y, saved.heading);
            let shield = saved.shield.map_or(0.0, |shield| or(shield, 0.0));
            if kept {
                unit.health = max(0.0, saved.health.unwrap_or(f64::NAN));
                unit.shield = max(0.0, shield);
            } else {
                unit.health = unit.max_health;
                unit.shield = min(unit.max_shield, shield);
            }
            if let Some(offset) = saved.offset {
                unit.offset = offset;
            }
            unit.restoring = kept;
        }
        if unit.flies {
            unit.captures = false;
        }
        let mods = usize::try_from(placed.side).ok().and_then(|side| self.mods.get(side)).copied();
        if let Some(mods) = mods {
            if mods.health != 1.0 {
                unit.max_health *= mods.health;
                if !kept {
                    unit.health *= mods.health;
                }
            }
            if mods.shield != 1.0 && unit.max_shield > 0.0 {
                unit.max_shield *= mods.shield;
                if !kept {
                    unit.shield *= mods.shield;
                }
            }
        }
        let span = max(model_box[1][0] - model_box[0][0], model_box[1][1] - model_box[0][1]) * unit.scale;
        unit.need = self.need_of(kind.str("MovementClass"), if unit.foot || span <= CELL { 1 } else { 2 });
        unit.rider = member.rider;
        unit.mods = Some(UnitMods::default());
        let (id, side) = (unit.id, unit.side);
        self.last_unit = id;
        squad.members.push(id);
        self.units.push(unit);
        self.sync_combat_bonuses(database);
        if let Some(rider) = member.rider.and_then(|rider| database.types.at(rider))
            && let Some(at) = self.bonus_source(database, &rider, side, Some(id))
        {
            self.bonus_holders[at].carried = true;
        }
    }
}
