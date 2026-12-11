//! Types and positions as scripts hold them (`scripts.js`'s `typeWrap`, `pos`, `at` and `typeOf`), and the globals
//! that find and gather types: `Find_Object_Type`, `Create_Position` and `WeightedTypeList`.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use xml::Object;

use crate::host::{Battle, Shared, SharedRef};
use crate::host_object::{HostObject, Mark, give, mark_of, nothing, one};
use crate::host_players::{faction_of, tech_held};
use crate::host_values::{js_falsy, js_number, js_string};
use crate::machine::Scripts;
use crate::require::upper;
use crate::value::HostValue;

fn argument(arguments: &[HostValue], place: usize) -> &HostValue {
    arguments.get(place).unwrap_or(&HostValue::Nil)
}

fn engine(function: impl Fn(&mut Scripts<'_>, Vec<HostValue>) -> crate::engine::Returned + 'static) -> HostValue {
    HostValue::Engine(crate::engine::EngineFunction::new(function))
}

pub(crate) fn define_type_globals<W: Battle>(scripts: &mut Scripts<'_>, shared: &SharedRef<W>) {
    let finding = Rc::downgrade(shared);
    scripts.global(
        b"Find_Object_Type",
        &engine(move |_, arguments| {
            let Some(shared) = finding.upgrade() else { return Ok(Vec::new()) };
            let kind = type_of(&shared, argument(&arguments, 0));
            give(kind.map(|kind| type_object(&shared, kind)))
        }),
    );
    let placing = Rc::downgrade(shared);
    scripts.global(
        b"Create_Position",
        &engine(move |_, arguments| {
            let Some(shared) = placing.upgrade() else { return Ok(Vec::new()) };
            let coordinate = |place: usize| match argument(&arguments, place) {
                HostValue::Number(number) => *number,
                value => {
                    let number = js_number(value);
                    if number.is_nan() || number == 0.0 { 0.0 } else { number }
                }
            };
            one(position(&shared, [coordinate(0), coordinate(1), coordinate(2)]))
        }),
    );
    let making = Rc::downgrade(shared);
    let lists = HostObject::new("WeightedTypeList")
        .method("Create", move |_, _| one(weighted_list(&making)))
        .absent("WeightedTypeList");
    scripts.global(b"WeightedTypeList", &lists.into_value());
}

/// `typeOf`: the type a value names, a type the host made or a name the database has, trimmed and in any case.
pub(crate) fn type_of<W: Battle>(shared: &Shared<W>, value: &HostValue) -> Option<usize> {
    if let Some(Mark::Type(kind)) = mark_of(value) {
        return Some(*kind);
    }
    let name = if js_falsy(value) { Vec::new() } else { js_string(value) };
    let world = shared.world.borrow();
    world.database()?.object_type(&String::from_utf8_lossy(&name)).map(|object| object.place())
}

/// `at`: the place a value stands for, where it is a position or a unit, as the host reads the unit now. Forces come
/// with the plans.
pub(crate) fn at<W: Battle>(shared: &Shared<W>, value: &HostValue) -> Option<[f64; 3]> {
    match mark_of(value) {
        Some(Mark::Position(place)) => Some(*place),
        Some(Mark::Thing(id)) => crate::host_units::read(shared, *id).map(|thing| thing.place),
        _ => None,
    }
}

/// `pos`: a position, a new object each time.
pub(crate) fn position<W: Battle>(shared: &SharedRef<W>, place: [f64; 3]) -> HostValue {
    let [x, y, z] = place;
    let measuring = Rc::downgrade(shared);
    HostObject::new("Position")
        .marked(Mark::Position(place))
        .value("x", HostValue::Number(x))
        .value("y", HostValue::Number(y))
        .value("z", HostValue::Number(z))
        .method("Is_Valid", |_, _| one(HostValue::Boolean(true)))
        .method("Get_Game_Object", nothing)
        .method("Get_Distance", move |_, arguments| {
            let Some(shared) = measuring.upgrade() else { return Ok(Vec::new()) };
            let other = at(&shared, argument(&arguments, 0));
            let distance = other.map_or(1e9, |other| js::hypot(&[other[0] - x, other[1] - y]));
            one(HostValue::Number(distance))
        })
        .method("Get_XYZ", move |_, _| Ok(vec![HostValue::Number(x), HostValue::Number(y), HostValue::Number(z)]))
        .absent("Position")
        .into_value()
}

/// `type`: the object for a type, made once and the same after.
pub(crate) fn type_object<W: Battle>(shared: &SharedRef<W>, kind: usize) -> HostValue {
    if let Some(made) = shared.state.borrow().types.get(&kind) {
        return made.clone();
    }
    let made = type_wrap(shared, kind);
    shared.state.borrow_mut().types.insert(kind, made.clone());
    made
}

/// A question of a type's, answered from its object in the database.
fn ask<W: Battle>(
    shared: &Weak<Shared<W>>,
    kind: usize,
    answer: impl Fn(&Shared<W>, &Object<'_>) -> HostValue + 'static,
) -> impl Fn(&mut Scripts<'_>, Vec<HostValue>) -> crate::engine::Returned + 'static {
    let shared = Weak::clone(shared);
    move |_, _| {
        let Some(shared) = shared.upgrade() else { return Ok(Vec::new()) };
        let world = shared.world.borrow();
        let object = world.database().and_then(|database| database.types.at(kind));
        give(object.map(|object| answer(&shared, &object)))
    }
}

/// A question of a type's about the value it is given.
fn with_argument<W: Battle>(
    shared: &Weak<Shared<W>>,
    kind: usize,
    answer: impl Fn(&Shared<W>, &Object<'_>, &HostValue) -> HostValue + 'static,
) -> impl Fn(&mut Scripts<'_>, Vec<HostValue>) -> crate::engine::Returned + 'static {
    let shared = Weak::clone(shared);
    move |_, arguments| {
        let Some(shared) = shared.upgrade() else { return Ok(Vec::new()) };
        let world = shared.world.borrow();
        let object = world.database().and_then(|database| database.types.at(kind));
        let other = arguments.first().unwrap_or(&HostValue::Nil);
        give(object.map(|object| answer(&shared, &object, other)))
    }
}

/// The projectile categories a missile shield turns, and those a laser defence does.
pub(crate) const MISSILE_SHIELDED: &[&str] = &["ROCKET", "MPTL_ROCKET"];
pub(crate) const LASER_DEFENDED: &[&str] = &["MISSILE", "ROCKET", "MPTL_ROCKET"];

/// Whether a type's projectiles are of one of these categories, its Projectile_Category trimmed, in any case.
pub(crate) fn projectile_among(object: &Object<'_>, categories: &[&str]) -> HostValue {
    let category = js::trim(object.str("Projectile_Category"));
    HostValue::Boolean(categories.iter().any(|wanted| category.eq_ignore_ascii_case(wanted)))
}

/// `typeWrap`. Its bribe's cost (`Get_Bribe_Cost`) is 0 in a space battle, which has no bribes.
pub(crate) fn type_wrap<W: Battle>(shared: &SharedRef<W>, kind: usize) -> HostValue {
    let weak = Rc::downgrade(shared);
    let world = shared.world.borrow();
    let name = world.database().and_then(|database| database.types.at(kind)).map(|object| object.name().to_owned());
    drop(world);
    let number = |value: f64| HostValue::Number(value);
    HostObject::new(name.unwrap_or_default())
        .marked(Mark::Type(kind))
        .method("Get_Name", ask(&weak, kind, |_, object| HostValue::Text(upper(object.name().as_bytes()))))
        .method(
            "Is_Hero",
            ask(&weak, kind, |_, object| {
                HostValue::Boolean(object.str("CategoryMask").to_uppercase().contains("HERO"))
            }),
        )
        .method(
            "Get_Combat_Rating",
            ask(&weak, kind, move |shared, object| {
                let world = shared.world.borrow();
                let Some(database) = world.database() else { return HostValue::Nil };
                number(galaxy::tactical_power(database, &shared.state.borrow().strategic, object.place()))
            }),
        )
        .method(
            "Get_Score_Cost_Credits",
            ask(&weak, kind, move |_, object| number(object.num("Score_Cost_Credits").unwrap_or(0.0))),
        )
        .method(
            "Get_Max_Range",
            ask(&weak, kind, move |_, object| {
                let range = object.num("Targeting_Max_Attack_Distance").or_else(|| object.num("Max_Attack_Distance"));
                number(range.unwrap_or(800.0))
            }),
        )
        .method(
            "Get_Min_Range",
            ask(&weak, kind, move |_, object| number(object.num("Targeting_Min_Attack_Distance").unwrap_or(0.0))),
        )
        .method(
            "Get_Build_Cost",
            ask(&weak, kind, move |_, object| {
                let cost = object.num("Tactical_Build_Cost_Multiplayer").or_else(|| object.num("Build_Cost_Credits"));
                number(cost.unwrap_or(0.0))
            }),
        )
        .method(
            "Get_Tactical_Build_Cost",
            ask(&weak, kind, move |shared, object| {
                number(tactical::tactical_cost(shared.world.borrow().rules(), object))
            }),
        )
        .method("Get_Tech_Level", ask(&weak, kind, move |_, object| number(object.num("Tech_Level").unwrap_or(0.0))))
        .method("Is_Valid", |_, _| one(HostValue::Boolean(true)))
        .method(
            "Is_Affected_By_Missile_Shield",
            ask(&weak, kind, |_, object| projectile_among(object, MISSILE_SHIELDED)),
        )
        .method(
            "Is_Affiliated_With",
            with_argument(&weak, kind, |shared, object, other| {
                let faction = faction_of(shared, other).map(|faction| upper(faction.as_bytes()));
                let affiliated = faction.is_some_and(|faction| {
                    object.list("Affiliation").iter().any(|name| upper(name.as_bytes()) == faction)
                });
                HostValue::Boolean(affiliated)
            }),
        )
        .method(
            "Is_Build_Locked",
            with_argument(&weak, kind, |shared, object, other| {
                let (locked, unlocked) = tech_held(shared, other, object.place());
                HostValue::Boolean(locked || (object.bool("Build_Initially_Locked").unwrap_or(false) && !unlocked))
            }),
        )
        .method("Is_Obsolete", |_, _| one(HostValue::Boolean(false)))
        .method("Get_Bribe_Cost", |_, _| one(HostValue::Number(0.0)))
        .method("Is_Affected_By_Laser_Defense", ask(&weak, kind, |_, object| projectile_among(object, LASER_DEFENDED)))
        .absent("Type")
        .into_value()
}

/// A weighted list of types (`WeightedTypeList`): its types by place and the kinds named that are no type, each with
/// its weight (`__weighted`, `__kinds`).
#[derive(Debug, Default)]
struct Weighted {
    types: Vec<(usize, f64)>,
    kinds: Vec<(Vec<u8>, f64)>,
}

/// `+value || 0`.
fn weight(value: &HostValue) -> f64 {
    let number = js_number(value);
    if number.is_nan() || number == 0.0 { 0.0 } else { number }
}

/// `add`: a type with its weight, or a kind where a text names no type.
fn add_type<W: Battle>(shared: &Shared<W>, list: &RefCell<Weighted>, value: &HostValue, given: &HostValue) {
    if let Some(kind) = type_of(shared, value) {
        list.borrow_mut().types.push((kind, weight(given)));
    } else if let HostValue::Text(text) = value {
        let trimmed = js::trim(&String::from_utf8_lossy(text)).to_owned();
        if !trimmed.is_empty() {
            list.borrow_mut().kinds.push((upper(trimmed.as_bytes()), weight(given)));
        }
    }
}

/// `Parse`: types from a list, each with the weight at its place or the one weight given, or from text, names
/// split at commas, each with the weight at its place or followed by its own.
fn parse<W: Battle>(shared: &Shared<W>, list: &RefCell<Weighted>, names: &HostValue, weights: &HostValue) {
    let weight_at = |place: usize| match weights {
        HostValue::List(weights) => weights.get(place).cloned().unwrap_or(HostValue::Nil),
        other => other.clone(),
    };
    if let HostValue::List(names) = names {
        for (place, name) in names.iter().enumerate() {
            add_type(shared, list, name, &weight_at(place));
        }
        return;
    }
    let text = if js_falsy(names) { Vec::new() } else { js_string(names) };
    let text = String::from_utf8_lossy(&text).into_owned();
    let parts: Vec<HostValue> =
        text.split(',').map(js::trim).filter(|part| !part.is_empty()).map(HostValue::text).collect();
    if let HostValue::List(_) = weights {
        for (place, part) in parts.iter().enumerate() {
            add_type(shared, list, part, &weight_at(place));
        }
    } else {
        for pair in parts.chunks_exact(2) {
            add_type(shared, list, &pair[0], &pair[1]);
        }
    }
}

/// `WeightedTypeList.Create`.
fn weighted_list<W: Battle>(shared: &Weak<Shared<W>>) -> HostValue {
    let list: Rc<RefCell<Weighted>> = Rc::default();
    let with = |body: fn(&SharedRef<W>, &RefCell<Weighted>, &[HostValue]) -> crate::engine::Returned| {
        let (shared, list) = (Weak::clone(shared), Rc::clone(&list));
        move |_: &mut Scripts<'_>, arguments: Vec<HostValue>| {
            let Some(shared) = shared.upgrade() else { return Ok(Vec::new()) };
            body(&shared, &list, &arguments)
        }
    };
    HostObject::new("WeightedTypeList")
        .method("Is_Valid", |_, _| one(HostValue::Boolean(true)))
        .method(
            "Parse",
            with(|shared, list, arguments| {
                parse(shared, list, argument(arguments, 0), argument(arguments, 1));
                Ok(Vec::new())
            }),
        )
        .method(
            "Add_Type",
            with(|shared, list, arguments| {
                add_type(shared, list, argument(arguments, 0), argument(arguments, 1));
                Ok(Vec::new())
            }),
        )
        .method("Get_Count", with(|_, list, _| one(HostValue::Number(list.borrow().types.len() as f64))))
        .method(
            "Get_Weight",
            with(|shared, list, arguments| {
                let kind = type_of(shared, argument(arguments, 0));
                let found =
                    list.borrow().types.iter().find(|(listed, _)| Some(*listed) == kind).map(|(_, weight)| *weight);
                one(HostValue::Number(found.unwrap_or(0.0)))
            }),
        )
        .method(
            "Get_Type_At",
            with(|shared, list, arguments| {
                let place = js_number(argument(arguments, 0)) - 1.0;
                let listed = list.borrow().types.get(place as usize).map(|(kind, _)| *kind);
                let whole = place >= 0.0 && place.fract() == 0.0;
                give(listed.filter(|_| whole).map(|kind| type_object(shared, kind)))
            }),
        )
        .absent("WeightedTypeList")
        .into_value()
}
