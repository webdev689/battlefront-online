use indexmap::IndexMap;
use maps::{Zone, ZoneLink};
use paths::{LandZonePaths, ZoneHint, ZoneRoute, ZoneRouteOptions};

fn zone(index: i64, x: f64, y: f64, links: &[(usize, u32)], props: &[(&str, i32)]) -> Zone {
    Zone {
        index,
        name: String::new(),
        x,
        y,
        z: 0.0,
        cells: Vec::new(),
        props: props.iter().map(|&(name, value)| (name.to_owned(), value)).collect::<IndexMap<_, _>>(),
        links: links.iter().map(|&(to, flags)| ZoneLink { to, flags }).collect(),
    }
}

/// A at 0, B at 100 and C at 200 along x, D at 100 up y; A links to B and D, B to C, D to C, the last of them from a
/// later zone to an earlier.
fn zones() -> Vec<Zone> {
    vec![
        zone(0, 0.0, 0.0, &[(1, 1), (3, 2)], &[]),
        zone(1, 100.0, 0.0, &[(2, 1)], &[("cover", 4)]),
        zone(2, 200.0, 0.0, &[], &[]),
        zone(3, 100.0, 100.0, &[(2, 2)], &[]),
    ]
}

fn plain<'options>() -> ZoneRouteOptions<'options> {
    ZoneRouteOptions {
        threshold: None,
        weight: None,
        link_mask: None,
        link_factors: Vec::new(),
        hints: Vec::new(),
        threat: None,
    }
}

fn route(zones: &[Zone], to: usize, options: &ZoneRouteOptions) -> Option<ZoneRoute> {
    LandZonePaths::new(zones).route(zones, 0, to, options)
}

#[test]
fn a_route_takes_the_shortest_links() {
    let zones = zones();
    assert_eq!(route(&zones, 2, &plain()), Some(ZoneRoute { zones: vec![0, 1, 2], cost: 200.0 }));
}

#[test]
fn a_link_from_a_later_zone_to_an_earlier_joins_nothing() {
    let zones = zones();
    let masked = ZoneRouteOptions { link_mask: Some(2.0), ..plain() };
    assert_eq!(route(&zones, 2, &masked), None);
}

#[test]
fn threat_past_the_threshold_closes_a_zone_and_below_it_makes_it_dearer() {
    let zones = zones();
    let threat_of = |level: f64| move |zone: usize| if zone == 1 { level } else { 0.0 };
    let (closing, dearer) = (threat_of(20.0), threat_of(5.0));
    assert_eq!(route(&zones, 2, &ZoneRouteOptions { threshold: Some(10.0), threat: Some(&closing), ..plain() }), None);
    let mild = route(&zones, 2, &ZoneRouteOptions { threshold: Some(10.0), threat: Some(&dearer), ..plain() });
    assert_eq!(mild, Some(ZoneRoute { zones: vec![0, 1, 2], cost: 250.0 }));
    let paths = LandZonePaths::new(&zones);
    assert_eq!(paths.reach(&zones, 0, Some(10.0), Some(&closing)), [0, 3]);
    assert_eq!(paths.reach(&zones, 1, Some(10.0), Some(&closing)), [0, 3]);
}

#[test]
fn a_hint_makes_a_zone_dearer_by_its_value() {
    let zones = zones();
    let hinted =
        ZoneRouteOptions { hints: vec![ZoneHint { name: "cover".to_owned(), base: 0.0, weight: 1.0 }], ..plain() };
    assert_eq!(route(&zones, 2, &hinted), Some(ZoneRoute { zones: vec![0, 1, 2], cost: 600.0 }));
}

#[test]
fn a_route_to_its_own_zone_is_that_zone_alone() {
    let zones = zones();
    let alone = route(&zones, 0, &plain()).unwrap();
    assert_eq!(alone.zones, [0]);
    assert!(alone.cost.is_nan());
}
