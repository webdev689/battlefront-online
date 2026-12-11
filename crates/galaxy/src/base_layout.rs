//! A planet's base layout (`baselayoutdata.js`'s rules): which of a land map's markers each structure and company of
//! its owner stands at, who may see it, and companies embarked from it or landed onto it. Drawing the layout, dragging
//! on it and swapping markers (`swapLayoutMarkers`, `layoutMarkerPoint`) are the client's; a swap reaches the room as
//! an order setting a unit's marker.

use xml::Database;

use crate::fog::intelligence;
use crate::invasion::{can_land, carried_company, company_transport};
use crate::politics::surface_reachable;
use crate::prerequisites::planet_allows_company;
use crate::record::{Fleet, GalacticUnit, Galaxy, Planet};

/// A marker of a land map: its type's place, where it stands on the map (each 0 to 1) and its id.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LayoutMarker {
    pub kind: usize,
    pub x: f64,
    pub y: f64,
    pub id: i64,
}

/// A map's markers by what they are for, each by its place among the markers (`layoutMarkerGroups`): special
/// structures inside the base, nearest its middle first, and outside; markers for types of their own; defenders.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkerGroups {
    pub inside: Vec<usize>,
    pub outside: Vec<usize>,
    pub specific: Vec<usize>,
    pub units: Vec<usize>,
}

/// A structure's place in the layout: its marker, the structure there (by its place among the planet's ground
/// structures) and the type shown, whether it may not be moved, and how faintly it is shown, where it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuildingSlot {
    pub marker: usize,
    pub record: Option<usize>,
    pub kind: Option<usize>,
    pub fixed: bool,
    pub alpha: Option<f64>,
}

/// A company's place in the layout: its marker and the company there, by its place in the garrison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitSlot {
    pub marker: usize,
    pub record: Option<usize>,
}

/// A planet's layout (`assignBaseLayout`).
#[derive(Debug, Clone, PartialEq)]
pub struct BaseLayout {
    pub buildings: Vec<BuildingSlot>,
    pub units: Vec<UnitSlot>,
    pub groups: MarkerGroups,
}

/// A type's name in capitals, each run of underscores and spaces one space (`normalized`).
fn normalized(name: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for character in name.to_uppercase().chars() {
        if character == '_' || js::is_space(character) {
            gap = true;
            continue;
        }
        if gap {
            out.push(' ');
            gap = false;
        }
        out.push(character);
    }
    if gap {
        out.push(' ');
    }
    out
}

fn type_name(database: &Database, kind: usize) -> &str {
    database.types.at(kind).map_or("", |object| object.name())
}

/// Whether a marker is for a type of its own, that type (`compatible`).
fn compatible(database: &Database, marker: &LayoutMarker, kind: usize) -> bool {
    let name = type_name(database, kind).to_uppercase();
    database.types.at(marker.kind).is_some_and(|object| {
        object.list("Marker_For_Specific_Object_Type").iter().any(|wanted| wanted.to_uppercase() == name)
    })
}

/// Sorts a map's markers by what they are for (`layoutMarkerGroups`).
#[must_use]
pub fn layout_marker_groups(database: &Database, markers: &[LayoutMarker]) -> MarkerGroups {
    let pool = |name: &str| -> Vec<usize> {
        (0..markers.len()).filter(|&place| normalized(type_name(database, markers[place].kind)) == name).collect()
    };
    let mut inside = pool("IN BASE SPECIAL STRUCTURE POSITION");
    if !inside.is_empty() {
        let count = inside.len() as f64;
        let x = inside.iter().fold(0.0, |sum, &place| sum + markers[place].x) / count;
        let y = inside.iter().fold(0.0, |sum, &place| sum + markers[place].y) / count;
        let square = |value: f64| value * value;
        let (across, down) = (|place: usize| square(markers[place].x - x), |place: usize| square(markers[place].y - y));
        js::sort_by(&mut inside, |&a, &b| across(a) + down(a) - across(b) - down(b));
    }
    let outside = pool("OUT BASE SPECIAL STRUCTURE POSITION");
    let units = pool("DEFENDING FORCES POSITION");
    let specific = (0..markers.len())
        .filter(|place| !inside.contains(place) && !outside.contains(place) && !units.contains(place))
        .filter(|&place| {
            database
                .types
                .at(markers[place].kind)
                .is_some_and(|object| !object.list("Marker_For_Specific_Object_Type").is_empty())
        })
        .collect();
    MarkerGroups { inside, outside, specific, units }
}

/// Whether a viewer may see a planet's base layout (`canViewBaseLayout`): its surface reachable, and the viewer its
/// owner or seeing its ground forces.
#[must_use]
pub fn can_view_base_layout(galaxy: &Galaxy, database: &Database, planet: usize, viewer: &str) -> bool {
    galaxy.planets.get(planet).is_some_and(|at| {
        surface_reachable(database, at)
            && (at.owner.as_deref() == Some(viewer)
                || intelligence(galaxy, at.index).is_some_and(|intel| intel.ground_contents))
    })
}

/// Places a structure at a slot, as the type given; one not fixed counts as placed, and, where kept, keeps the marker.
fn put(slot: &mut BuildingSlot, (record, kind, fixed): (usize, usize, bool), placed: &mut Vec<usize>) -> Option<usize> {
    slot.record = Some(record);
    slot.kind = Some(kind);
    slot.fixed = fixed;
    if fixed {
        return None;
    }
    placed.push(record);
    Some(slot.marker)
}

/// Lays out a planet's base on a map's markers (`assignBaseLayout`), its owner's ground structures and garrison;
/// where `persist`, each structure and company not fixed keeps the marker it was given.
pub fn assign_base_layout(
    database: &Database,
    planet: &mut Planet,
    markers: &[LayoutMarker],
    persist: bool,
) -> BaseLayout {
    let groups = layout_marker_groups(database, markers);
    let order = groups.inside.iter().chain(&groups.specific).chain(&groups.outside);
    let mut buildings: Vec<BuildingSlot> = order
        .map(|&marker| BuildingSlot {
            marker,
            record: None,
            kind: None,
            fixed: groups.specific.contains(&marker),
            alpha: None,
        })
        .collect();
    let mut units: Vec<UnitSlot> = groups.units.iter().map(|&marker| UnitSlot { marker, record: None }).collect();
    let owner = planet.owner.clone();
    let structures: Vec<usize> =
        (0..planet.ground_structures.len()).filter(|&place| planet.ground_structures[place].owner == owner).collect();
    let troops: Vec<usize> =
        (0..planet.garrison.len()).filter(|&place| planet.garrison[place].owner == owner).collect();
    let kind_of = |place: usize| planet.ground_structures[place].kind;
    let mut placed: Vec<usize> = Vec::new();
    let mut kept: Vec<(usize, i64)> = Vec::new();
    let mut additional: Vec<(usize, usize)> = Vec::new();
    for &record in &structures {
        let object = database.types.at(kind_of(record));
        let other = object
            .and_then(|object| database.object_type(object.str("Place_Other_Type_At_Every_Specific_Marker_Position")));
        if let Some(other) = other {
            for slot in &mut buildings {
                if slot.record.is_none() && compatible(database, &markers[slot.marker], other.place()) {
                    put(slot, (record, kind_of(record), true), &mut placed);
                }
            }
            placed.push(record);
        }
        let more = object.map(|object| object.list("Tactical_Additional_Structure_Type")).unwrap_or_default();
        for kind in more.into_iter().filter_map(|name| database.object_type(name)).map(|kind| kind.place()) {
            if !additional.iter().any(|(added, _)| *added == kind) {
                additional.push((kind, record));
            }
        }
    }
    for &record in structures.iter().rev() {
        if placed.contains(&record) {
            continue;
        }
        let free = |slot: &&mut BuildingSlot| {
            slot.record.is_none() && compatible(database, &markers[slot.marker], kind_of(record))
        };
        if let Some(slot) = buildings.iter_mut().find(free) {
            put(slot, (record, kind_of(record), true), &mut placed);
            slot.alpha = Some(192.0 / 255.0);
            placed.push(record);
        }
    }
    for &(kind, source) in additional.iter().rev() {
        let free =
            |slot: &&mut BuildingSlot| slot.record.is_none() && compatible(database, &markers[slot.marker], kind);
        if let Some(slot) = buildings.iter_mut().find(free) {
            put(slot, (source, kind, true), &mut placed);
        }
    }
    let ordinary = |record: usize| -> Vec<usize> {
        let out_base = database
            .types
            .at(kind_of(record))
            .is_some_and(|object| object.str("Base_Position").eq_ignore_ascii_case("OUT_BASE"));
        let (first, second) =
            if out_base { (&groups.outside, &groups.inside) } else { (&groups.inside, &groups.outside) };
        first.iter().chain(second).copied().collect()
    };
    for &record in structures.iter().rev() {
        if placed.contains(&record) {
            continue;
        }
        let (eligible, wanted) = (ordinary(record), planet.ground_structures[record].marker_id);
        let free = |slot: &&mut BuildingSlot| {
            slot.record.is_none() && Some(markers[slot.marker].id) == wanted && eligible.contains(&slot.marker)
        };
        if let Some(slot) = buildings.iter_mut().find(free) {
            kept.extend(
                put(slot, (record, kind_of(record), false), &mut placed).map(|marker| (record, markers[marker].id)),
            );
        }
    }
    for &record in &structures {
        if placed.contains(&record) {
            continue;
        }
        for marker in ordinary(record) {
            if let Some(slot) = buildings.iter_mut().find(|slot| slot.marker == marker && slot.record.is_none()) {
                kept.extend(
                    put(slot, (record, kind_of(record), false), &mut placed).map(|marker| (record, markers[marker].id)),
                );
                break;
            }
        }
    }
    let mut seated: Vec<usize> = Vec::new();
    for &record in &troops {
        let wanted = planet.garrison[record].marker_id;
        if let Some(slot) =
            units.iter_mut().find(|slot| slot.record.is_none() && Some(markers[slot.marker].id) == wanted)
        {
            slot.record = Some(record);
            seated.push(record);
        }
    }
    for &record in &troops {
        if seated.contains(&record) {
            continue;
        }
        if let Some(slot) = units.iter_mut().find(|slot| slot.record.is_none()) {
            slot.record = Some(record);
            if persist {
                planet.garrison[record].marker_id = Some(markers[slot.marker].id);
            }
        }
    }
    if persist {
        for (record, id) in kept {
            planet.ground_structures[record].marker_id = Some(id);
        }
    }
    BaseLayout { buildings, units, groups }
}

/// The companies in an owner's fleets in orbit at a planet, not in a jump (`layoutOrbitCompanies`): each fleet's place,
/// the unit's place in it and the company it is or carries.
#[must_use]
pub fn layout_orbit_companies(
    galaxy: &Galaxy,
    database: &Database,
    planet: usize,
    owner: Option<&str>,
) -> Vec<(usize, usize, usize)> {
    let index = galaxy.planets[planet].index as i64;
    let here = |fleet: &Fleet| fleet.planet == index && fleet.leg.is_none() && fleet.owner.as_deref() == owner;
    (0..galaxy.fleets.len())
        .filter(|&fleet| here(&galaxy.fleets[fleet]))
        .flat_map(|fleet| {
            let units = &galaxy.fleets[fleet].units;
            (0..units.len())
                .filter_map(move |unit| carried_company(database, &units[unit]).map(|company| (fleet, unit, company)))
        })
        .collect()
}

/// A transport carrying a company, keeping its marker (none being -1).
fn carrying(transport: usize, company: &GalacticUnit) -> GalacticUnit {
    GalacticUnit {
        kind: transport,
        carries: Some(company.kind),
        marker_id: Some(company.marker_id.unwrap_or(-1)),
        ..GalacticUnit::default()
    }
}

/// Embarks a company of the garrison into its owner's first fleet in orbit there, not in a jump, or a new fleet
/// (`embarkLayoutCompany`), carried by its first Company_Transport_Unit: only on the owner's planet, a company of the
/// owner's with a transport. Whether it embarked.
pub fn embark_layout_company(
    galaxy: &mut Galaxy,
    database: &Database,
    planet: usize,
    owner: Option<&str>,
    record: usize,
) -> bool {
    let at = &galaxy.planets[planet];
    let Some(company) = at.garrison.get(record) else { return false };
    let Some(transport) = company_transport(database, Some(company.kind)) else { return false };
    if at.owner.as_deref() != owner || company.owner.as_deref() != owner {
        return false;
    }
    let unit = carrying(transport, company);
    let index = at.index as i64;
    let found = galaxy
        .fleets
        .iter()
        .position(|fleet| fleet.planet == index && fleet.leg.is_none() && fleet.owner.as_deref() == owner);
    let fleet = found.unwrap_or_else(|| {
        let fresh = Fleet { owner: owner.map(str::to_owned), planet: index, dest: -1, ..Fleet::default() };
        galaxy.fleets.push(fresh);
        galaxy.fleets.len() - 1
    });
    galaxy.fleets[fleet].units.push(unit);
    galaxy.planets[planet].garrison.remove(record);
    true
}

/// Lands a company from an owner's fleet in orbit onto a defenders' marker (`landLayoutCompany`), sending the company
/// at the marker, where there is one, up into the fleet on its transport: only on the owner's planet, from its fleet
/// that may land there, of a company the planet allows, with room in the garrison (Max_Ground_Forces_On_Planet, 10 by
/// default). The target is the marker's id and type's name, and the company at it by its place in the garrison. The
/// landed company's place in the garrison, for the turn to tell, where it landed; fleets left empty go.
pub fn land_layout_company(
    galaxy: &mut Galaxy,
    database: &Database,
    (planet, owner): (usize, Option<&str>),
    (fleet, unit): (usize, usize),
    (id, marker, record): (i64, &str, Option<usize>),
) -> Option<usize> {
    let lander = galaxy.fleets.get(fleet)?;
    let company = carried_company(database, lander.units.get(unit)?)?;
    let at = &galaxy.planets[planet];
    if at.owner.as_deref() != owner
        || lander.owner.as_deref() != owner
        || normalized(marker) != "DEFENDING FORCES POSITION"
        || !can_land(galaxy, database, fleet, planet, false)
        || !planet_allows_company(database, at, company)
    {
        return None;
    }
    let old = record.and_then(|record| at.garrison.get(record).map(|old| (record, old)));
    let transport = old.and_then(|(_, old)| company_transport(database, Some(old.kind)));
    let room = database.constants().num("Max_Ground_Forces_On_Planet").unwrap_or(10.0);
    if at.garrison.len() as f64 >= room || (record.is_some() && (transport.is_none() || old.is_none())) {
        return None;
    }
    let up = old.zip(transport).map(|((place, old), transport)| (place, carrying(transport, old)));
    galaxy.fleets[fleet].units.remove(unit);
    if let Some((place, transport)) = up {
        galaxy.fleets[fleet].units.push(transport);
        galaxy.planets[planet].garrison.remove(place);
    }
    let landed =
        GalacticUnit { kind: company, owner: owner.map(str::to_owned), marker_id: Some(id), ..GalacticUnit::default() };
    let garrison = &mut galaxy.planets[planet].garrison;
    garrison.push(landed);
    let place = garrison.len() - 1;
    galaxy.fleets.retain(|fleet| !fleet.units.is_empty());
    Some(place)
}
