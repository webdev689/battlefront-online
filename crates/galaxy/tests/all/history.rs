//! Each faction's history: sampled at frames 0, 1, 2, 30 and every 30th, counting twice its planets' and garrisons'
//! power, and a transport and its company once each.

use galaxy::{Fleet, GalacticUnit, Galaxy, Planet, Player, update_history};

use crate::database;

#[test]
fn history_is_sampled_at_frames_0_1_2_then_every_30th() {
    let database = database(
        "<Faction Name=\"Empire\"/>",
        "<SpaceUnit Name=\"Ship\"><AI_Combat_Power>5</AI_Combat_Power></SpaceUnit>\
         <GroundCompany Name=\"Troop\"><Company_Units>Man, Man</Company_Units></GroundCompany>\
         <GroundInfantry Name=\"Man\"><AI_Combat_Power>2</AI_Combat_Power></GroundInfantry>\
         <Planet Name=\"Moon\"><AI_Combat_Power>1</AI_Combat_Power></Planet>",
    );
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let empire = Some("Empire".to_owned());
    let ship = GalacticUnit { kind: kind("Ship"), carries: Some(kind("Troop")), ..GalacticUnit::default() };
    let mut galaxy = Galaxy {
        planets: vec![Planet { kind: kind("Moon"), owner: empire.clone(), ..Planet::default() }],
        fleets: vec![Fleet { owner: empire, units: vec![ship], ..Fleet::default() }],
        players: vec![Player { faction: "Empire".to_owned(), credits: 0.1, tech: 2.0, ..Player::default() }],
        time: 2.0,
        ..Galaxy::default()
    };
    update_history(&mut galaxy, &database);
    let rows = &galaxy.history["Empire"];
    assert_eq!(rows.iter().map(|row| row.frame).collect::<Vec<_>>(), [0.0, 1.0, 2.0, 30.0, 60.0]);
    assert_eq!((rows[0].military, rows[0].planets, rows[0].economy), (20.0, 1.0, f64::from(0.1_f32)));
}
