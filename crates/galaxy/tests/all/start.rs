//! The galaxy a campaign starts with, its first fleet moved, and ids stamped.

use std::collections::BTreeMap;

use galaxy::{GalacticUnit, Galaxy, replace_first_fleet, stamp_ids, starting_galaxy};
use xml::{CampaignData, Database};

const FILES: [(&str, &str); 8] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    (
        "Data/XML/GameConstants.xml",
        "<GameConstants><MaximumFleetMovementDistance>50</MaximumFleetMovementDistance></GameConstants>",
    ),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Empire\"><Benefits_From_Corruption>yes</Benefits_From_Corruption></Faction><Faction Name=\"Rebel\"/><Faction Name=\"Neutral\"><Is_Neutral>yes</Is_Neutral></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><Planet Name=\"Kuat\"><Behavior>PLANET</Behavior><Galactic_Position>0 0 0</Galactic_Position><Scale_Factor>2</Scale_Factor></Planet><Planet Name=\"Hoth\"><Behavior>PLANET, SELECTABLE</Behavior><Galactic_Position>30, 40</Galactic_Position></Planet><Planet Name=\"Far\"><Behavior>PLANET</Behavior><Galactic_Position>300 0 0</Galactic_Position></Planet><Planet Name=\"Nebula\"><Galactic_Position>1 1 1</Galactic_Position></Planet><SpaceUnit Name=\"Station\"><Behavior>DUMMY_STAR_BASE</Behavior><Base_Level>2</Base_Level><Create_Additional_Object>Destroyer</Create_Additional_Object></SpaceUnit><SpaceUnit Name=\"Destroyer\"><Behavior>DUMMY_STARSHIP</Behavior><Create_Additional_Object>Station</Create_Additional_Object></SpaceUnit><SpaceUnit Name=\"Troops\"><Behavior>DUMMY_GROUND_COMPANY</Behavior><Company_Transport_Unit>Transport</Company_Transport_Unit></SpaceUnit><SpaceUnit Name=\"Transport\"><Behavior>DUMMY_STARSHIP</Behavior></SpaceUnit><SpaceUnit Name=\"Locked\"><Build_Initially_Locked>yes</Build_Initially_Locked><Build_Can_Be_Unlocked_By_Slicer>yes</Build_Can_Be_Unlocked_By_Slicer><Tech_Level>1</Tech_Level><Affiliation>Rebel</Affiliation></SpaceUnit></Units>",
    ),
    ("Data/XML/CampaignFiles.xml", "<Files><File>Campaigns.xml</File></Files>"),
    (
        "Data/XML/Campaigns.xml",
        "<Campaigns><Campaign Name=\"Main\"><Locations>Kuat, Hoth, hoth, Far, Nebula, Nowhere</Locations><Trade_Routes>Lane</Trade_Routes><Starting_Credits>Empire, 1000</Starting_Credits><Starting_Credits>Rebel, 2000</Starting_Credits><Starting_Tech_Level>Rebel, 2</Starting_Tech_Level><Home_Location>Rebel, Hoth</Home_Location><Starting_Forces>Empire, Kuat, Station</Starting_Forces><Starting_Forces>Rebel, Hoth, Troops</Starting_Forces><Starting_Forces>Rebel, Hoth, Destroyer</Starting_Forces><Starting_Active_Player>Rebel</Starting_Active_Player></Campaign></Campaigns>",
    ),
    ("Data/XML/TradeRouteFiles.xml", "<Files><File>Routes.xml</File></Files>"),
    (
        "Data/XML/Routes.xml",
        "<Routes><TradeRoute Name=\"Lane\"><Point_A>Kuat</Point_A><Point_B>Far</Point_B><HS_Speed_Factor>2</HS_Speed_Factor></TradeRoute></Routes>",
    ),
];

fn start() -> (Database, Galaxy) {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let read = |path: &str| files.get(path).map(|text| text.as_bytes().to_vec());
    let (database, data) = (Database::load(&read).unwrap(), CampaignData::load(&read));
    let galaxy = starting_galaxy(&database, &data, data.campaigns.place("Main").unwrap());
    (database, galaxy)
}

fn name(database: &Database, kind: usize) -> &str {
    database.types.at(kind).unwrap().name()
}

#[test]
fn a_campaign_places_its_planets_forces_and_players() {
    let (database, galaxy) = start();
    let planets: Vec<_> = galaxy
        .planets
        .iter()
        .map(|planet| {
            let place = (planet.name.as_str(), planet.owner.as_deref(), planet.pos, planet.background, planet.radius);
            (place.0, place.1, place.2, place.3, place.4, planet.current_corruption, planet.space_level)
        })
        .collect();
    assert_eq!(
        planets,
        [
            ("Kuat", Some("Empire"), [0.0, 0.0, 0.0], false, 9.84, Some(3), 2.0),
            ("Hoth", Some("Rebel"), [30.0, 40.0, 0.0], false, 4.92, Some(-1), 2.0),
            ("Far", Some("Neutral"), [300.0, 0.0, 0.0], false, 4.92, Some(-1), 0.0),
            ("Nebula", Some("Neutral"), [1.0, 1.0, 1.0], true, 4.92, Some(-1), 0.0)
        ]
    );
    // A station and a ship each place the other, once.
    assert_eq!(galaxy.planets[1].station.map(|kind| name(&database, kind)), Some("Station"));
    assert_eq!(
        galaxy.planets[1].garrison.iter().map(|unit| name(&database, unit.kind)).collect::<Vec<_>>(),
        ["Troops"]
    );
    let fleets: Vec<(Option<&str>, i64, &str, Option<u32>)> = galaxy
        .fleets
        .iter()
        .map(|fleet| (fleet.owner.as_deref(), fleet.planet, name(&database, fleet.units[0].kind), fleet.units[0].group))
        .collect();
    assert_eq!(fleets, [(Some("Empire"), 0, "Destroyer", Some(1)), (Some("Rebel"), 1, "Destroyer", Some(1))]);
    let players: Vec<_> = galaxy
        .players
        .iter()
        .map(|player| {
            (
                player.faction.as_str(),
                player.credits,
                player.tech,
                player.max_tech,
                player.home,
                player.unlocked_types.as_slice(),
            )
        })
        .collect();
    assert_eq!(
        players,
        [
            ("Empire", 1000.0, 0.0, 5.0, -1, [].as_slice()),
            ("Rebel", 2000.0, 2.0, 5.0, 1, ["Locked".to_owned()].as_slice())
        ]
    );
    let links: Vec<Vec<(usize, bool, f64)>> = galaxy
        .links
        .iter()
        .map(|links| links.iter().map(|link| (link.to, link.route.is_some(), link.cost)).collect())
        .collect();
    assert_eq!(
        links,
        [vec![(1, false, 50.0), (2, true, 150.0)], vec![(0, false, 50.0)], vec![(0, true, 150.0)], vec![]]
    );
    assert_eq!((galaxy.active.as_str(), galaxy.auto_reveal), ("Rebel", None));
}

#[test]
fn a_first_fleet_whose_first_unit_has_no_group_moves_whole() {
    let (database, mut galaxy) = start();
    galaxy.fleets[0].units[0].group = None;
    let destroyer = database.object_type("Destroyer").unwrap().place();
    galaxy.fleets[0].units.push(GalacticUnit { kind: destroyer, group: Some(7), ..GalacticUnit::default() });
    assert_eq!(replace_first_fleet(&mut galaxy, 0), Some(1));
    assert_eq!((galaxy.fleets.len(), galaxy.fleets[1].units.len(), galaxy.fleets[1].slot), (2, 2, Some(0)));
    stamp_ids(&mut galaxy);
    let ids: Vec<(Option<u32>, Vec<Option<u32>>)> =
        galaxy.fleets.iter().map(|fleet| (fleet.id, fleet.units.iter().map(|unit| unit.id).collect())).collect();
    assert_eq!(ids, [(Some(1), vec![Some(2)]), (Some(3), vec![Some(4), Some(5)])]);
    assert_eq!((galaxy.planets[1].garrison[0].id, galaxy.next_id), (Some(6), 7));
}
