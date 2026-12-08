use super::units;

const STATIONS: &str = r#"<Units>
    <Marker Name="Team_00_Space_Station"><Marker_For_Specific_Object_Type>Rebel_Station, Empire_Station</Marker_For_Specific_Object_Type></Marker>
    <SpaceStation Name="Empire_Station"><Affiliation>Empire</Affiliation>
        <Starting_Spawned_Units_Tech_0>Tie, 3, Ghost, 2</Starting_Spawned_Units_Tech_0>
        <Starting_Spawned_Units_Tech_2>Tie, x, Bomber, 1, Lone</Starting_Spawned_Units_Tech_2>
        <Reserve_Spawned_Units_Tech_1>tie, 4, Bomber, -2</Reserve_Spawned_Units_Tech_1>
    </SpaceStation>
    <SpaceStation Name="Rebel_Station"><Affiliation>Rebel, Pirate</Affiliation></SpaceStation>
    <Unit Name="Tie"><Space_Model_Name>tie.alo</Space_Model_Name></Unit>
    <Unit Name="Bomber"><Land_Model_Name>bomber.alo</Land_Model_Name></Unit>
</Units>"#;

const FACTIONS: (&str, &str) = (
    "Factions.xml",
    r#"<Factions><Faction Name="Empire"><Is_Playable>Yes</Is_Playable></Faction><Faction Name="Rebel"><Is_Playable>true</Is_Playable></Faction>
       <Faction Name="Hutts"><Is_Playable>yes</Is_Playable></Faction><Faction Name="Neutral"><Is_Playable>1</Is_Playable></Faction></Factions>"#,
);

#[test]
fn a_station_spawns_the_units_of_its_tech_level_or_the_nearest_below() {
    let db = units(STATIONS, &[]);
    let station = db.object_type("Empire_Station").unwrap();
    let spawned = |tech: f64| -> Vec<(&str, f64, f64)> {
        db.spawn_list(&station, tech).iter().map(|spawn| (spawn.object.name(), spawn.start, spawn.remaining)).collect()
    };
    assert_eq!(spawned(0.0), [("Tie", 3.0, 3.0)]);
    assert_eq!(spawned(1.9), [("Tie", 3.0, 7.0)]);
    assert_eq!(spawned(2.0), [("Tie", 1.0, 5.0), ("Bomber", 1.0, -1.0)]);
    assert_eq!(spawned(5.5), spawned(2.0));
    assert!(spawned(6.0).is_empty() && spawned(-1.0).is_empty() && spawned(f64::NAN).is_empty());
}

#[test]
fn spawn_counts_are_parse_int_s_numbers() {
    let nines = "9".repeat(400);
    let db = units(
        &format!(
            r#"<Units>
                <SpaceStation Name="Station">
                  <Starting_Spawned_Units_Tech_0>Tie, 1e5, Bomber, {nines}, Ghost, 9007199254740993</Starting_Spawned_Units_Tech_0>
                  <Reserve_Spawned_Units_Tech_0>Tie, 99999999999999999999, Bomber, -0, Ghost, {nines}</Reserve_Spawned_Units_Tech_0>
                </SpaceStation>
                <Unit Name="Tie"/><Unit Name="Bomber"/><Unit Name="Ghost"/>
              </Units>"#
        ),
        &[],
    );
    let station = db.object_type("Station").unwrap();
    let spawned: Vec<(f64, f64)> =
        db.spawn_list(&station, 0.0).iter().map(|spawn| (spawn.start, spawn.remaining)).collect();
    assert_eq!(spawned, [(1.0, 1e20 + 1.0), (1.0, 1.0), (9_007_199_254_740_992.0, 9_007_199_254_740_992.0)]);
}

#[test]
fn a_faction_s_station_is_the_first_the_marker_names_for_it() {
    let db = units(STATIONS, &[]);
    assert_eq!(db.skirmish_station("pirate", None).unwrap().name(), "Rebel_Station");
    assert_eq!(db.skirmish_station("EMPIRE", None).unwrap().name(), "Empire_Station");
    assert!(db.skirmish_station("Hutts", None).is_none());
    let marker = db.object_type("Empire_Station");
    assert!(db.skirmish_station("Empire", marker).is_none());
}

#[test]
fn a_skirmish_offers_the_playable_factions_with_a_station() {
    assert_eq!(units(STATIONS, &[FACTIONS]).skirmish_factions(), ["Empire", "Rebel"]);
    let unmarked = units(r#"<Units><Unit Name="Tie"/></Units>"#, &[FACTIONS]);
    assert_eq!(unmarked.skirmish_factions(), ["Empire", "Rebel", "Hutts"]);
    let no_stations = units(r#"<Units><Marker Name="Team_00_Space_Station"/></Units>"#, &[FACTIONS]);
    assert_eq!(no_stations.skirmish_factions(), ["Empire", "Rebel", "Hutts"]);
}

#[test]
fn particles_are_drawn_with_the_space_model_else_the_land_model() {
    let db = units(STATIONS, &[]);
    assert_eq!((db.particle_file(" tie "), db.particle_file("Bomber")), ("tie.alo", "bomber.alo"));
    assert_eq!((db.particle_file("Rebel_Station"), db.particle_file("Nothing")), ("", ""));
}
