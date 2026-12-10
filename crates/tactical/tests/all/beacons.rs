//! Map beacons placed, waited on and gone, as the reference keeps them.

use std::collections::BTreeMap;

use xml::Database;

use tactical::{Beacons, beacon_type};

#[test]
fn an_owner_waits_between_beacons_and_each_lasts_its_time() {
    let files: BTreeMap<&str, &str> = [
        ("Data/XML/GameConstants.xml", "<GameConstants><BeaconPlaceDelay>2000</BeaconPlaceDelay></GameConstants>"),
        ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        (
            "Data/XML/Units.xml",
            "<Units><MarkerObject Name=\"Beacon_E\"><Beacon_Lifetime_In_Secs>3</Beacon_Lifetime_In_Secs></MarkerObject></Units>",
        ),
        (
            "Data/XML/Factions.xml",
            "<Factions><Faction Name=\"Empire\"><Multiplayer_Beacon_Type>beacon_e</Multiplayer_Beacon_Type></Faction></Factions>",
        ),
    ]
    .into_iter()
    .collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let kind = beacon_type(&database, &database.faction("Empire").unwrap()).unwrap();
    assert_eq!(kind.name(), "Beacon_E");
    let (red, blue) = (0, 1);
    let mut beacons = Beacons::new(&database);
    let shown = |beacons: &Beacons<u8>, now| {
        beacons.live(now).map(|beacon| (beacon.owner, beacon.at[0], beacon.until)).collect::<Vec<_>>()
    };
    assert!(beacons.place(red, &kind, [1.0, 0.0, 0.0], 0.0).is_some());
    assert!(!beacons.ready(red, 1.5));
    assert!(beacons.place(red, &kind, [2.0, 0.0, 0.0], 1.5).is_none());
    assert!(beacons.place(blue, &kind, [3.0, 0.0, 0.0], 1.5).is_some());
    assert_eq!(shown(&beacons, 1.5), [(red, 1.0, 3.0), (blue, 3.0, 4.5)]);
    // Red's next takes the place of their last; then blue's goes.
    assert!(beacons.place(red, &kind, [4.0, 0.0, 0.0], 2.0).is_some());
    assert_eq!(shown(&beacons, 2.0), [(blue, 3.0, 4.5), (red, 4.0, 5.0)]);
    assert_eq!(shown(&beacons, 4.5), [(red, 4.0, 5.0)]);
}
