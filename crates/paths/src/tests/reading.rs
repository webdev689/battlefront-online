//! What the search reads of the game's data: its constants, space layers, obstacle offsets and extents, from data
//! files built here.

use std::collections::BTreeMap;

use core::f64::consts::PI;
use xml::Database;

use crate::{Body, Constants, Extent, layer_mask, obstacle_offset, path_extent, ring_step};

/// A database of the given constants and objects, each `(name, tags)`, as the game's windows-1252 files hold them.
fn database(constants: &[(&str, &str)], objects: &[(&str, &[(&str, &str)])]) -> Database {
    let element = |tag: &str, value: &str| format!("<{tag}>{value}</{tag}>");
    let constants: String = constants.iter().map(|&(tag, value)| element(tag, value)).collect();
    let objects: String = objects
        .iter()
        .map(|&(name, tags)| {
            let tags: String = tags.iter().map(|&(tag, value)| element(tag, value)).collect();
            format!("<SpaceUnit Name=\"{name}\">{tags}</SpaceUnit>")
        })
        .collect();
    let files: BTreeMap<&str, String> = [
        ("Data/XML/GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
        ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("Data/XML/Units.xml", format!("<Units>{objects}</Units>")),
    ]
    .into_iter()
    .collect();
    let bytes = |text: &String| text.chars().map(|character| u8::try_from(character).unwrap()).collect();
    Database::load(&|path| files.get(path).map(bytes)).unwrap()
}

#[test]
fn the_search_s_constants_are_the_game_s_each_its_default_where_the_game_gives_no_finite_number() {
    let defaults = database(&[], &[]);
    let read = Constants::read(&defaults.constants());
    assert_eq!((read.max_expansions, read.rotations, read.tries, read.expansion_distance), (3500.0, 24.0, 6.0, 300.0));
    assert_eq!((read.wait_distance, read.slow, read.horizon, read.match_face), (20.0, 0.2, 135.0, 10.0 * PI / 180.0));
    assert_eq!(ring_step(&defaults.constants()), 50.0);
    let given = database(
        &[
            ("MaxRotationsSpace", "12"),
            ("SpacePathingTries", "-3"),
            ("XYExpansionDistanceSpace", "250abc"),
            ("MinObstacleCostSpace", "Infinity"),
            ("WaitOperatorSpeedCoefficient", "0.5"),
            ("SpaceObjectTrackingInterval", "60"),
            ("MatchFacingDeltaSpace", "90"),
            ("DestinationSearchRadiusIncrementSpace", "4"),
            ("OffMapCostPenalty", ""),
        ],
        &[],
    );
    let read = Constants::read(&given.constants());
    // At least one try, a number's leading digits, and the default for infinity and for nothing.
    assert_eq!((read.rotations, read.tries, read.expansion_distance), (12.0, 1.0, 250.0));
    assert_eq!((read.min_obstacle, read.off_map), (15.0, 20.0));
    // The wait's distance and the speed it slows to share a constant; the horizon is in seconds, the facing in radians.
    assert_eq!((read.wait_distance, read.slow, read.horizon, read.match_face), (50.0, 0.5, 90.0, PI / 2.0));
    assert_eq!(ring_step(&given.constants()), 10.0);
}

#[test]
fn a_type_s_layers_are_the_names_it_gives_in_any_case_and_every_layer_where_it_names_none() {
    let layers = [
        ("Frigate | capital", 6),
        ("corvette,SuperCapital", 9),
        ("frigate\u{a0}corvette", 3),
        ("Fighter", 15),
        ("frigates", 15),
        ("", 15),
    ];
    let objects: Vec<(String, [(&str, &str); 1])> =
        layers.iter().enumerate().map(|(at, &(names, _))| (format!("Ship_{at}"), [("Space_Layer", names)])).collect();
    let mut listed: Vec<(&str, &[(&str, &str)])> =
        objects.iter().map(|(name, tags)| (name.as_str(), &tags[..])).collect();
    listed.push(("Variant", &[("Variant_Of_Existing_Type", "Ship_0")]));
    listed.push(("Unlayered", &[]));
    let database = database(&[], &listed);
    for (at, &(names, mask)) in layers.iter().enumerate() {
        assert_eq!(layer_mask(&database.object_type(&format!("Ship_{at}")).unwrap()), mask, "{names:?}");
    }
    assert_eq!(layer_mask(&database.object_type("Variant").unwrap()), 6);
    assert_eq!(layer_mask(&database.object_type("Unlayered").unwrap()), 15);
}

#[test]
fn an_obstacle_offset_is_its_first_two_numbers_scaled_none_where_both_are_0() {
    let offsets = [
        ("10, -5", "2", f64::NAN, Some([20.0, -10.0])),
        ("10, -5", "2", 3.0, Some([30.0, -15.0])),
        // A leading comma parts off an empty text, which `Number` reads as 0; a run of commas parts once.
        (",5,3", "", f64::NAN, Some([0.0, 5.0])),
        ("5,,3", "", 0.0, Some([5.0, 3.0])),
        ("0, 0, 7", "", f64::NAN, None),
        // Hexadecimal as `Number` reads it, a scale of 0 as none, and parts not a number left out.
        ("0x10 2", "0", f64::NAN, Some([16.0, 2.0])),
        ("abc 4 5", "", f64::NAN, Some([4.0, 5.0])),
        ("-0x10, 1, 2", "", f64::NAN, Some([1.0, 2.0])),
        ("7", "", f64::NAN, None),
        ("", "", f64::NAN, None),
    ];
    let objects: Vec<(String, [(&str, &str); 2])> = offsets
        .iter()
        .enumerate()
        .map(|(at, &(offset, scale, ..))| {
            (format!("Station_{at}"), [("Space_Obstacle_Offset", offset), ("Scale_Factor", scale)])
        })
        .collect();
    let listed: Vec<(&str, &[(&str, &str)])> = objects.iter().map(|(name, tags)| (name.as_str(), &tags[..])).collect();
    let database = database(&[], &listed);
    for (at, &(offset, _, own, expected)) in offsets.iter().enumerate() {
        let object = database.object_type(&format!("Station_{at}")).unwrap();
        assert_eq!(obstacle_offset(&object, own), expected, "{offset:?}");
    }
}

#[test]
fn a_ship_reaches_its_hard_extents_or_half_its_box_and_a_structure_as_far_every_way() {
    let database = database(
        &[],
        &[
            ("Ship", &[("Custom_Hard_XExtent", "30"), ("Scale_Factor", "2")]),
            ("Plain", &[]),
            ("Station", &[("Scale_Factor", "2")]),
            ("Soft", &[("Scale_Factor", "2"), ("Custom_Soft_Footprint_Radius", "1"), ("Space_Obstacle_Radius", "25")]),
            ("Obstacle", &[("Scale_Factor", "2"), ("Space_Obstacle_Radius", "25")]),
        ],
    );
    let object = |name| database.object_type(name).unwrap();
    let model_box = Some([[-6.0, -2.0], [10.0, 4.0]]);
    let extent = |long, wide, radius| Extent { long, wide, radius };
    let ship = Body { scale: f64::NAN, ..Body::default() };
    let collision = Body { collision_half: Some([10.0, 4.0]), ..ship };
    assert_eq!(path_extent(&collision, &object("Ship")), extent(60.0, 8.0, 60.0));
    assert_eq!(path_extent(&Body { model_box, ..ship }, &object("Ship")), extent(60.0, 6.0, 60.0));
    assert_eq!(path_extent(&ship, &object("Ship")), extent(60.0, 0.0, 60.0));
    // Its own scale first, and the collision box before the model's.
    let own = Body { scale: 0.5, model_box, ..collision };
    assert_eq!(path_extent(&own, &object("Plain")), extent(5.0, 2.0, 5.0));
    let station = Body { structure: true, model_box, radius: 99.0, ..ship };
    assert_eq!(path_extent(&station, &object("Station")), extent(20.0, 20.0, 20.0));
    let bare = Body { model_box: None, radius: 0.0, ..station };
    assert_eq!(path_extent(&bare, &object("Station")), extent(80.0, 80.0, 80.0));
    // The soft footprint before the obstacle radius, and 4 at least.
    assert_eq!(path_extent(&bare, &object("Soft")), extent(4.0, 4.0, 4.0));
    assert_eq!(path_extent(&station, &object("Obstacle")), extent(50.0, 50.0, 50.0));
}
