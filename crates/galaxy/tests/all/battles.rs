//! The battles found: each pair of enemies at a planet fought once, whichever side finds it; records found by ids;
//! and a battle engaged with records keeps them.

use std::collections::BTreeMap;

use galaxy::{
    BattleTurn, Battles, Engagement, Fleet, GalacticUnit, Galaxy, Planet, TurnState, UnitPlace, land_records,
};
use xml::Database;

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    ("Data/XML/GameConstants.xml", "<GameConstants/>"),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Empire\"><Enemies>Rebel, Hutts</Enemies></Faction><Faction Name=\"Rebel\"><Enemies>Empire, Hutts</Enemies></Faction><Faction Name=\"Hutts\"><Enemies>Empire, Rebel</Enemies></Faction></Factions>",
    ),
    ("Data/XML/Units.xml", "<Units><SpaceUnit Name=\"Cruiser\"/><Planet Name=\"Moon\"/></Units>"),
];

#[derive(Default)]
struct Turn {
    battles: Battles,
    calls: Vec<String>,
}

impl BattleTurn for Turn {
    fn battles(&mut self) -> &mut Battles {
        &mut self.battles
    }

    fn is_human(&self, _: Option<&str>) -> bool {
        false
    }

    fn begin(&mut self, galaxy: &mut Galaxy, engagement: Engagement) -> bool {
        let records = engagement.records.map(|held| galaxy.held_places(&held));
        self.calls.push(format!("begin {} {records:?} {:?}", engagement.planet, engagement.invasion_ids));
        true
    }

    fn space(&mut self, _: &mut Galaxy, planet: usize, attacker: Option<&str>, defender: Option<&str>) {
        self.calls.push(format!("space {planet} {} {}", attacker.unwrap_or_default(), defender.unwrap_or_default()));
    }
}

fn setting() -> (Database, Galaxy) {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let planet = |index: usize| Planet {
        index,
        kind: kind("Moon"),
        #[expect(clippy::cast_precision_loss, reason = "a planet's place")]
        pos: [index as f64 * 20.0, 0.0, 0.0],
        owner: Some("Empire".to_owned()),
        ..Planet::default()
    };
    let fleet = |owner: &str| Fleet {
        owner: Some(owner.to_owned()),
        planet: 0,
        units: vec![GalacticUnit { kind: kind("Cruiser"), ..GalacticUnit::default() }],
        dest: -1,
        ..Fleet::default()
    };
    let fleets = vec![fleet("Empire"), fleet("Rebel"), fleet("Hutts")];
    let galaxy =
        Galaxy { planets: vec![planet(0), planet(1)], links: vec![Vec::new(); 2], fleets, ..Galaxy::default() };
    (database, galaxy)
}

#[test]
fn each_pair_fights_once_whichever_side_finds_it() {
    let (database, mut galaxy) = setting();
    let mut turn = Turn { battles: Battles::new(&galaxy), ..Turn::default() };
    Battles::update(&mut galaxy, &database, (&mut turn, TurnState { pending: true, ..TurnState::default() }));
    assert_eq!(turn.calls, ["space 0 Empire Rebel", "space 0 Hutts Empire"]);
    assert!(turn.battles.dirty.is_empty());
}

#[test]
fn records_are_found_by_whole_places_and_kept_when_given() {
    let (database, mut galaxy) = setting();
    let ids: Vec<String> = ["0.5:0", "1:0", "2:0.0", "-0:0"].map(str::to_owned).to_vec();
    let found = land_records(&galaxy, &ids);
    let fleets: Vec<usize> = found
        .iter()
        .map(|place| match place {
            UnitPlace::Fleet { fleet, .. } => *fleet,
            _ => usize::MAX,
        })
        .collect();
    assert_eq!(fleets, [1, 2, 0]);
    let mut turn = Turn::default();
    let engagement = Engagement {
        planet: 1,
        attacker: Some("Empire".to_owned()),
        defender: Some("Rebel".to_owned()),
        records: Some(galaxy.hold_all(&[UnitPlace::Fleet { fleet: 2, unit: 0 }])),
        invasion_ids: Some(vec!["0:0".to_owned()]),
        ..Engagement::default()
    };
    let state = TurnState { pending: true, ..TurnState::default() };
    assert!(Battles::engage(&mut galaxy, &database, (&mut turn, state), engagement));
    assert_eq!(turn.calls, ["begin 1 Some([Fleet { fleet: 2, unit: 0 }]) Some([\"0:0\"])"]);
}

#[test]
fn units_held_are_found_wherever_they_move_until_they_leave() {
    let (_, mut galaxy) = setting();
    let held = galaxy.hold_all(&[UnitPlace::Fleet { fleet: 2, unit: 0 }, UnitPlace::Fleet { fleet: 1, unit: 0 }]);
    assert_eq!(galaxy.hold(UnitPlace::Fleet { fleet: 2, unit: 0 }), held[0]);
    galaxy.fleets.remove(0);
    let moved = galaxy.fleets[1].units.remove(0);
    galaxy.fleets[0].units.insert(0, moved);
    assert_eq!(
        galaxy.held_places(&held),
        [UnitPlace::Fleet { fleet: 0, unit: 0 }, UnitPlace::Fleet { fleet: 0, unit: 1 }]
    );
    let landed = galaxy.fleets[0].units.remove(1);
    galaxy.planets[1].garrison.push(landed);
    galaxy.fleets[0].units.clear();
    assert_eq!(galaxy.held(held[0]), None);
    assert_eq!(galaxy.held(held[1]), Some(UnitPlace::Garrison { planet: 1, unit: 0 }));
}
