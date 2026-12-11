//! Units and squadrons as scripts hold them (`scripts.js`'s `unitWrap`): one object for each, the same each time,
//! answering questions of its owner, type, place, health, categories, orders and what it holds. Its commands,
//! abilities and weapons come with their slices; a method it lacks does nothing (`absent`).

use std::rc::{Rc, Weak};

use xml::Object;

use crate::engine::Returned;
use crate::host::{Battle, Shared, SharedRef};
use crate::host_object::{HostObject, Mark, give, nothing, one};
use crate::host_players::{PlayerKey, player_object};
use crate::host_types::{LASER_DEFENDED, MISSILE_SHIELDED, at, position, projectile_among, type_object};
use crate::host_values::{js_falsy, js_string};
use crate::machine::Scripts;
use crate::require::upper;
use crate::thing::{Body, Thing};
use crate::value::HostValue;

/// What the host keeps of a unit or squadron scripts were handed: its object; the last it read of it, which it
/// answers from, as dead, once the battle no longer holds it, as the reference's object keeps its fields; and when
/// its rate of damage was last measured, its health then and the rate found (`__seen`, `__rate`).
pub(crate) struct ThingState {
    pub object: HostValue,
    pub last: Option<Thing>,
    pub seen: Option<(f64, f64)>,
    pub rate: f64,
}

/// A unit or squadron as the battle holds it now, else as the host last read it, dead.
pub(crate) fn read<W: Battle>(shared: &Shared<W>, id: u32) -> Option<Thing> {
    let found = shared.world.borrow().thing(id);
    let mut state = shared.state.borrow_mut();
    let kept = state.things.get_mut(&id);
    match (found, kept) {
        (Some(thing), Some(kept)) => {
            kept.last = Some(thing.clone());
            Some(thing)
        }
        (Some(thing), None) => Some(thing),
        (None, Some(kept)) => kept.last.clone().map(|mut thing| {
            thing.dead = true;
            for member in &mut thing.members {
                member.dead = true;
            }
            thing
        }),
        (None, None) => None,
    }
}

/// `wrap` of a unit or squadron: its object, made once and the same after.
pub(crate) fn thing_object<W: Battle>(shared: &SharedRef<W>, id: u32) -> HostValue {
    if let Some(kept) = shared.state.borrow().things.get(&id) {
        return kept.object.clone();
    }
    let last = shared.world.borrow().thing(id);
    let object = unit_wrap(shared, id, last.as_ref());
    let kept = ThingState { object: object.clone(), last, seen: None, rate: 0.0 };
    shared.state.borrow_mut().things.insert(id, kept);
    object
}

type Answer<W> = fn(&SharedRef<W>, &Thing, &[HostValue]) -> Returned;

/// A question of a unit's, given the host, what it reads of the unit and the arguments; nothing where the host never
/// read the unit.
fn ask<W: Battle>(
    shared: &Weak<Shared<W>>,
    id: u32,
    answer: Answer<W>,
) -> impl Fn(&mut Scripts<'_>, Vec<HostValue>) -> Returned + 'static {
    let shared = Weak::clone(shared);
    move |_, arguments| {
        let Some(shared) = shared.upgrade() else { return Ok(Vec::new()) };
        let Some(thing) = read(&shared, id) else { return Ok(Vec::new()) };
        answer(&shared, &thing, &arguments)
    }
}

fn argument(arguments: &[HostValue], place: usize) -> &HostValue {
    arguments.get(place).unwrap_or(&HostValue::Nil)
}

fn boolean(value: bool) -> Returned {
    one(HostValue::Boolean(value))
}

fn number(value: f64) -> Returned {
    one(HostValue::Number(value))
}

/// The answer of a type's object in the database, by its place.
fn of_type<W: Battle, T>(shared: &Shared<W>, kind: usize, answer: impl FnOnce(&Object<'_>) -> T) -> Option<T> {
    let world = shared.world.borrow();
    world.database().and_then(|database| database.types.at(kind)).map(|object| answer(&object))
}

/// Whether a type is a hero, named or not.
fn hero<W: Battle>(shared: &Shared<W>, kind: usize) -> bool {
    let yes = |object: &Object<'_>, key: &str| object.bool(key).unwrap_or(false);
    of_type(shared, kind, |object| yes(object, "Is_Named_Hero") || yes(object, "Is_Generic_Hero")).unwrap_or(false)
}

/// `unitWrap`, named by its type as the database writes it.
fn unit_wrap<W: Battle>(shared: &SharedRef<W>, id: u32, thing: Option<&Thing>) -> HostValue {
    let weak = Rc::downgrade(shared);
    let name = thing.and_then(|thing| of_type(shared, thing.kind, |object| object.name().to_owned()));
    HostObject::new(name.unwrap_or_default())
        .marked(Mark::Thing(id))
        .method("Is_Valid", ask(&weak, id, |_, thing, _| boolean(!thing.gone())))
        .method("Service_Wrapper", nothing)
        .method(
            "Get_Owner",
            ask(&weak, id, |shared, thing, _| one(player_object(shared, PlayerKey::Battle(thing.owner)))),
        )
        .method("Get_Type", ask(&weak, id, |shared, thing, _| one(type_object(shared, thing.kind))))
        .method("Get_Game_Scoring_Type", ask(&weak, id, |shared, thing, _| one(type_object(shared, thing.kind))))
        .method("Get_Position", ask(&weak, id, |shared, thing, _| one(position(shared, thing.place))))
        .method("Get_Hull", ask(&weak, id, |_, thing, _| number(thing.lead().map_or(0.0, |lead| lead.health_fraction))))
        .method(
            "Get_Health",
            ask(&weak, id, |_, thing, _| number(thing.lead().map_or(0.0, |lead| lead.health_fraction))),
        )
        .method("Get_Shield", ask(&weak, id, |_, thing, _| number(thing.lead().map_or(0.0, shield_share))))
        .method("Get_Rate_Of_Damage_Taken", ask(&weak, id, rate_of_damage))
        .method("Is_Category", ask(&weak, id, is_category))
        .method("Get_Parent_Object", ask(&weak, id, parent))
        .method("Is_In_Garrison", |_, _| boolean(false))
        .method("Get_Garrisoned_Units", |_, _| one(HostValue::List(Vec::new())))
        .method("Can_Garrison", |_, _| boolean(false))
        .method("Has_Garrison", |_, _| boolean(false))
        .method("Get_AI_Power_Vs_Unit", ask(&weak, id, ai_power))
        .method("Can_Garrison_Fire", ask(&weak, id, garrison_fires))
        .method(
            "Contains_Hero",
            ask(&weak, id, |shared, thing, _| boolean(thing.members.iter().any(|member| hero(shared, member.kind)))),
        )
        .method("Get_Contained_Heroes", ask(&weak, id, contained_heroes))
        .method("Get_Attack_Target", ask(&weak, id, attack_target))
        .method(
            "Is_Affected_By_Missile_Shield",
            ask(&weak, id, |shared, thing, _| {
                one(of_type(shared, thing.kind, |object| projectile_among(object, MISSILE_SHIELDED))
                    .unwrap_or(HostValue::Boolean(false)))
            }),
        )
        .method(
            "Is_Affected_By_Laser_Defense",
            ask(&weak, id, |shared, thing, _| {
                one(of_type(shared, thing.kind, |object| projectile_among(object, LASER_DEFENDED))
                    .unwrap_or(HostValue::Boolean(false)))
            }),
        )
        .method("Has_Active_Orders", ask(&weak, id, |_, thing, _| boolean(thing.ordered)))
        .method(
            "Are_Engines_Online",
            ask(&weak, id, |_, thing, _| boolean(thing.lead().is_some_and(|lead| lead.engines_online))),
        )
        .method("Get_Distance", ask(&weak, id, distance))
        .method("Has_Attack_Target", ask(&weak, id, has_attack_target))
        .method("Has_Property", ask(&weak, id, has_property))
        .method("Get_Game_Object", ask(&weak, id, |shared, thing, _| one(thing_object(shared, thing.id))))
        .method("Get_Time_Till_Dead", ask(&weak, id, time_till_dead))
        .method("Is_Selectable", ask(&weak, id, |_, thing, _| boolean(thing.selectable)))
        .method("Is_In_Nebula", ask(&weak, id, |_, thing, _| boolean(thing.members.iter().any(|it| it.in_nebula))))
        .method(
            "Is_In_Asteroid_Field",
            ask(&weak, id, |_, thing, _| boolean(thing.members.iter().any(|it| it.in_asteroids))),
        )
        .method(
            "Is_In_Ion_Storm",
            ask(&weak, id, |_, thing, _| boolean(thing.members.iter().any(|it| it.in_ion_storm))),
        )
        .method(
            "Get_Contained_Object_Count",
            ask(&weak, id, |_, thing, _| number(if thing.squad { thing.members.len() as f64 } else { 0.0 })),
        )
        .method("Get_Parent_Mode_Object_ID", ask(&weak, id, |_, thing, _| number(f64::from(thing.id))))
        .method("Can_Move", ask(&weak, id, |_, thing, _| boolean(thing.members.iter().any(can_move))))
        .absent("Object")
        .into_value()
}

/// `Get_Shield`: its shields' share where it has any.
fn shield_share(lead: &Body) -> f64 {
    if lead.max_shield > 0.0 { lead.shield / lead.max_shield } else { 0.0 }
}

/// `Get_Rate_Of_Damage_Taken`: the health and shields its first member lost by the second since last measured,
/// measured again no sooner than 0.05 seconds after; the rate last found before then.
fn rate_of_damage<W: Battle>(shared: &SharedRef<W>, thing: &Thing, _: &[HostValue]) -> Returned {
    let Some(lead) = thing.lead() else { return number(0.0) };
    let now = shared.world.borrow().time();
    let total = lead.health + if js_falsy(&HostValue::Number(lead.shield)) { 0.0 } else { lead.shield };
    let mut state = shared.state.borrow_mut();
    let Some(kept) = state.things.get_mut(&thing.id) else { return number(0.0) };
    let last = kept.seen.replace((now, total));
    match last {
        Some((then, before)) if now - then >= 0.05 => {
            kept.rate = js::max(0.0, (before - total) / (now - then));
            number(kept.rate)
        }
        _ => number(if kept.rate.is_nan() { 0.0 } else { kept.rate }),
    }
}

/// `Is_Category`: whether its first member's type is of any category named, in capitals, split at bars.
fn is_category<W: Battle>(shared: &SharedRef<W>, thing: &Thing, arguments: &[HostValue]) -> Returned {
    let Some(lead) = thing.lead() else { return boolean(false) };
    let name = argument(arguments, 0);
    let name = if js_falsy(name) { Vec::new() } else { upper(&js_string(name)) };
    let name = String::from_utf8_lossy(&name).into_owned();
    let world = shared.world.borrow();
    let Some(database) = world.database() else { return boolean(false) };
    let Some(object) = database.types.at(lead.kind) else { return boolean(false) };
    let categories = database.categories(&object);
    boolean(split_at_bars(&name).iter().any(|wanted| categories.iter().any(|category| category == wanted)))
}

/// Text split at bars and the white space about them (`/\s*\|\s*/`).
fn split_at_bars(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    for part in text.split('|') {
        parts.push(part);
    }
    let last = parts.len().saturating_sub(1);
    parts
        .iter()
        .enumerate()
        .map(|(place, part)| {
            let part = if place > 0 { part.trim_start_matches(js::is_space) } else { part };
            if place < last { part.trim_end_matches(js::is_space) } else { part }
        })
        .collect()
}

/// `Get_Parent_Object`: a unit's squadron, else the unit that launched it.
fn parent<W: Battle>(shared: &SharedRef<W>, thing: &Thing, _: &[HostValue]) -> Returned {
    if thing.squad {
        return Ok(Vec::new());
    }
    give(thing.squadron.or(thing.carrier).map(|id| thing_object(shared, id)))
}

/// `Get_AI_Power_Vs_Unit`: its first member's type's AI_Combat_Power, by its share of health.
fn ai_power<W: Battle>(shared: &SharedRef<W>, thing: &Thing, _: &[HostValue]) -> Returned {
    let Some(lead) = thing.lead() else { return number(0.0) };
    let power = of_type(shared, lead.kind, |object| object.num("AI_Combat_Power").unwrap_or(0.0)).unwrap_or(0.0);
    number(power * lead.health_fraction)
}

/// `Can_Garrison_Fire`: whether its first member's type has garrison guns.
fn garrison_fires<W: Battle>(shared: &SharedRef<W>, thing: &Thing, _: &[HostValue]) -> Returned {
    let Some(lead) = thing.lead() else { return boolean(false) };
    boolean(of_type(shared, lead.kind, |object| object.num("Num_Garrison_Guns").unwrap_or(0.0) > 0.0).unwrap_or(false))
}

/// `Get_Contained_Heroes`: a squadron's live heroes; a unit holds none.
fn contained_heroes<W: Battle>(shared: &SharedRef<W>, thing: &Thing, _: &[HostValue]) -> Returned {
    if !thing.squad {
        return one(HostValue::List(Vec::new()));
    }
    let heroes = thing.members.iter().filter(|member| !member.dead && hero(shared, member.kind));
    let ids: Vec<u32> = heroes.map(|member| member.id).collect();
    one(HostValue::List(ids.into_iter().map(|id| thing_object(shared, id)).collect()))
}

/// `Get_Attack_Target`: what its attack order is on, else what its first member is set on, where that lives; a
/// fighter given as its squadron.
fn attack_target<W: Battle>(shared: &SharedRef<W>, thing: &Thing, _: &[HostValue]) -> Returned {
    let Some(target) = thing.attack_target.or_else(|| thing.lead().and_then(|lead| lead.target)) else {
        return Ok(Vec::new());
    };
    let Some(found) = read(shared, target).filter(|found| !found.gone()) else { return Ok(Vec::new()) };
    one(thing_object(shared, found.squadron.unwrap_or(found.id)))
}

/// `Has_Attack_Target`: whether its first member is set on a live unit.
fn has_attack_target<W: Battle>(shared: &SharedRef<W>, thing: &Thing, _: &[HostValue]) -> Returned {
    let target = thing.lead().and_then(|lead| lead.target);
    boolean(target.and_then(|target| read(shared, target)).is_some_and(|found| !found.dead))
}

/// `Get_Distance`: the distance on the plane to what is a place, 1e9 to what is not.
fn distance<W: Battle>(shared: &SharedRef<W>, thing: &Thing, arguments: &[HostValue]) -> Returned {
    let to = at(shared, argument(arguments, 0));
    number(to.map_or(1e9, |to| js::hypot(&[thing.place[0] - to[0], thing.place[1] - to[1]])))
}

/// `Has_Property`: whether its first member's type has the property named.
fn has_property<W: Battle>(shared: &SharedRef<W>, thing: &Thing, arguments: &[HostValue]) -> Returned {
    let Some(lead) = thing.lead() else { return boolean(false) };
    let name = String::from_utf8_lossy(&js_string(argument(arguments, 0))).into_owned();
    boolean(of_type(shared, lead.kind, |object| object.has_property(&name)).unwrap_or(false))
}

/// `Get_Time_Till_Dead`: what its live members have left to take, shields included, over the damage they take by the
/// second; 1e6 where they take none, 0 where none lives.
fn time_till_dead<W: Battle>(_: &SharedRef<W>, thing: &Thing, _: &[HostValue]) -> Returned {
    let live: Vec<&Body> = thing.members.iter().filter(|member| !member.dead).collect();
    if live.is_empty() {
        return number(0.0);
    }
    let shield = |member: &Body| if member.shield.is_nan() { 0.0 } else { member.shield };
    let left = live.iter().fold(0.0, |left, member| left + js::max(0.0, member.to_kill) + js::max(0.0, shield(member)));
    let rate = live.iter().fold(0.0, |rate, member| rate + member.damage_rate);
    number(if rate > 0.0 { left / rate } else { 1e6 })
}

/// `Can_Move`'s test of a member: alive, not jumping in, and with a speed or a greatest speed above 0.
fn can_move(member: &Body) -> bool {
    !member.dead && !member.jumping && (member.max_speed > 0.0 || member.speed > 0.0)
}
