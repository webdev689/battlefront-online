//! A planet's base layout: a structure stands at a marker of its own type, others inside the base nearest its middle
//! first, and companies at the markers they were given.

use galaxy::{GalacticUnit, LayoutMarker, Planet, assign_base_layout};

use crate::database;

#[test]
fn structures_fill_markers_of_their_own_type_then_the_base_from_its_middle() {
    let database = database(
        "<Faction Name=\"Empire\"/>",
        "<Marker Name=\"In_Base_Special_Structure_Position\"/><Marker Name=\"Defending_Forces_Position\"/>\
         <Marker Name=\"Turret_Marker\"><Marker_For_Specific_Object_Type>Turret</Marker_For_Specific_Object_Type></Marker>\
         <GroundStructure Name=\"Turret\"/><GroundStructure Name=\"Barracks\"/><GroundCompany Name=\"Troop\"/>",
    );
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let marker = |name: &str, x: f64, id: i64| LayoutMarker { kind: kind(name), x, y: 0.0, id };
    let markers = [
        marker("In_Base_Special_Structure_Position", 0.0, 0),
        marker("In_Base_Special_Structure_Position", 0.4, 1),
        marker("In_Base_Special_Structure_Position", 0.6, 2),
        marker("Turret_Marker", 0.9, 3),
        marker("Defending_Forces_Position", 0.5, 4),
        marker("Defending_Forces_Position", 0.5, 5),
    ];
    let empire = Some("Empire".to_owned());
    let unit = |name: &str, marker_id: Option<i64>| GalacticUnit {
        kind: kind(name),
        owner: empire.clone(),
        marker_id,
        ..GalacticUnit::default()
    };
    let mut planet = Planet {
        owner: empire.clone(),
        ground_structures: vec![unit("Barracks", None), unit("Turret", None)],
        garrison: vec![unit("Troop", None), unit("Troop", Some(5))],
        ..Planet::default()
    };
    let layout = assign_base_layout(&database, &mut planet, &markers, true);
    assert_eq!(layout.groups.inside, [1, 2, 0]);
    let placed: Vec<(usize, Option<usize>)> = layout.buildings.iter().map(|slot| (slot.marker, slot.record)).collect();
    assert_eq!(placed, [(1, Some(0)), (2, None), (0, None), (3, Some(1))]);
    let seated: Vec<Option<usize>> = layout.units.iter().map(|slot| slot.record).collect();
    assert_eq!(seated, [Some(0), Some(1)]);
    assert_eq!((planet.ground_structures[0].marker_id, planet.garrison[0].marker_id), (Some(1), Some(4)));
}
