//! Hacking and spying: a superweapon hacked, the planet destroyed and given to the neutral faction, and a spy seeing
//! planets within its range.

use std::collections::BTreeMap;

use galaxy::{
    CorruptionWork, Fleet, GalacticUnit, Galaxy, Hacked, Leg, Planet, Player, activate_spy, can_spy, execute_hack,
    type_abilities,
};
use game::Random;
use xml::Database;

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    (
        "Data/XML/GameConstants.xml",
        "<GameConstants><Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet><Hack_Super_Weapon_Required_Type>Weapon</Hack_Super_Weapon_Required_Type><Hack_Super_Weapon_Cost>300</Hack_Super_Weapon_Cost><Default_Hero_Respawn_Time>40</Default_Hero_Respawn_Time></GameConstants>",
    ),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Rebel\"/><Faction Name=\"Empire\"/><Faction Name=\"Neutral\"><Is_Neutral>yes</Is_Neutral><Is_Playable>yes</Is_Playable></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><SpaceUnit Name=\"Weapon\"/><SpaceUnit Name=\"Hero\"><Is_Named_Hero>yes</Is_Named_Hero></SpaceUnit><SpaceUnit Name=\"Hacker\"/><SpaceUnit Name=\"Spy\"><Galactic_Influence_Range>3</Galactic_Influence_Range><Abilities><System_Spy_Ability><See_Fleet_Contents>yes</See_Fleet_Contents><Duration_In_Secs>12</Duration_In_Secs><Causes_Despawn>yes</Causes_Despawn><Min_Respawn_Time>10</Min_Respawn_Time><Max_Respawn_Time>20</Max_Respawn_Time></System_Spy_Ability></Abilities></SpaceUnit><Planet Name=\"Moon\"><Planet_Capture_Bonus_Reward>250</Planet_Capture_Bonus_Reward></Planet></Units>",
    ),
];

fn database() -> Database {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap()
}

fn planet(database: &Database, index: usize, x: f64) -> Planet {
    Planet {
        index,
        kind: database.object_type("Moon").unwrap().place(),
        owner: Some("Empire".to_owned()),
        pos: [x, 0.0, 0.0],
        ..Planet::default()
    }
}

#[test]
fn a_hacked_superweapon_destroys_its_planet() {
    let database = database();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let unit = |name: &str, owner: Option<&str>| GalacticUnit {
        kind: kind(name),
        owner: owner.map(str::to_owned),
        ..GalacticUnit::default()
    };
    let empire = Some("Empire".to_owned());
    let moon = Planet {
        current_corruption: Some(2),
        credit_siphon_owner: empire.clone(),
        credit_siphon_pct: Some(0.2),
        credit_siphon_found: true,
        garrison: vec![unit("Hero", Some("Empire"))],
        ..planet(&database, 0, 0.0)
    };
    let fleet = |owner: &Option<String>, units: Vec<GalacticUnit>| Fleet {
        owner: owner.clone(),
        planet: 0,
        units,
        ..Fleet::default()
    };
    let rebel = Some("Rebel".to_owned());
    let player = |faction: &str, credits: f64| Player { faction: faction.to_owned(), credits, ..Player::default() };
    let mut galaxy = Galaxy {
        planets: vec![moon],
        fleets: vec![
            fleet(&empire, vec![unit("Weapon", None), unit("Hero", None)]),
            fleet(&rebel, vec![unit("Hacker", None)]),
        ],
        players: vec![player("Rebel", 1000.0), player("Neutral", 0.0)],
        time: 2.0,
        random: Random::seeded(7),
        ..Galaxy::default()
    };
    let hacker = unit("Hacker", Some("Rebel"));
    let done = execute_hack(&mut galaxy, &database, (&hacker, Some("Rebel"), 0), false);
    assert!(matches!(done, Hacked::Done { removal: true, handover: Some(_) }));
    assert_eq!(galaxy.players.iter().map(|player| player.credits).collect::<Vec<_>>(), [700.0, 250.0]);
    assert_eq!(galaxy.players[1].capture_rewards, ["Moon"]);
    assert_eq!(galaxy.fleets.len(), 1);
    assert_eq!(galaxy.fleets[0].owner, rebel);
    let at = &galaxy.planets[0];
    assert_eq!((at.owner.as_deref(), at.destroyed, at.current_corruption), (Some("Neutral"), true, Some(-1)));
    assert_eq!(
        (at.corruption_work, at.corruption_end, at.credit_siphon_found),
        (Some(CorruptionWork::Remove), 7.0, false)
    );
    let killed: Vec<_> =
        at.killed_heroes.iter().map(|entry| (entry.kind.as_str(), entry.owner.as_deref(), entry.due)).collect();
    assert_eq!(killed, [("Hacker", Some("Rebel"), 1260.0), ("Hero", Some("Empire"), 1260.0)]);
}

#[test]
fn a_spy_sees_the_planets_within_its_range() {
    let database = database();
    let spy = database.object_type("Spy").unwrap();
    let ability = type_abilities(&database, spy.place())[0];
    let mut hidden = planet(&database, 2, 2.5);
    hidden.background = true;
    let planets = vec![planet(&database, 0, 0.0), planet(&database, 1, 2.0), hidden, planet(&database, 3, 5.0)];
    let mut galaxy = Galaxy { planets, time: 4.0, random: Random::seeded(5), ..Galaxy::default() };
    let unit = GalacticUnit { kind: spy.place(), owner: Some("Rebel".to_owned()), ..GalacticUnit::default() };
    let spied = activate_spy(&mut galaxy, &database, (&unit, Some("Rebel"), 0), ability, Some(&spy)).unwrap();
    assert!(spied.despawned && !spied.landed);
    let seen: Vec<_> = galaxy
        .planets
        .iter()
        .map(|at| {
            at.visibility_modifiers
                .iter()
                .map(|seen| (seen.source.as_str(), seen.mask, seen.expires))
                .collect::<Vec<_>>()
        })
        .collect();
    let sees = vec![("SPY:SPY", 112, Some(16.0))];
    assert_eq!(seen, [sees.clone(), sees, Vec::new(), Vec::new()]);
    assert_eq!(galaxy.planets[0].killed_heroes[0].due, 614.0);
    assert_eq!(galaxy.random.state(), [3_171_851_297, 3_410_079_629, 836_224_253, 21]);
}

#[test]
fn a_hack_keeps_an_empty_fleet_in_a_jump_and_anyone_may_spy_on_no_ones_planet() {
    let database = database();
    let weapon = GalacticUnit { kind: database.object_type("Weapon").unwrap().place(), ..GalacticUnit::default() };
    let empire = Some("Empire".to_owned());
    let fleets = vec![
        Fleet { owner: empire.clone(), planet: 0, units: vec![weapon], ..Fleet::default() },
        Fleet { owner: empire, planet: 0, leg: Some(Leg::default()), ..Fleet::default() },
    ];
    let players = vec![Player { faction: "Rebel".to_owned(), ..Player::default() }];
    let mut galaxy = Galaxy { planets: vec![planet(&database, 0, 0.0)], fleets, players, ..Galaxy::default() };
    let hacker = GalacticUnit { kind: database.object_type("Hacker").unwrap().place(), ..GalacticUnit::default() };
    let done = execute_hack(&mut galaxy, &database, (&hacker, Some("Rebel"), 0), true);
    assert!(matches!(done, Hacked::Done { .. }));
    assert_eq!(
        galaxy.fleets.iter().map(|fleet| (fleet.units.len(), fleet.leg.is_some())).collect::<Vec<_>>(),
        [(0, true)]
    );
    let mut unowned = planet(&database, 0, 0.0);
    unowned.owner = None;
    let galaxy = Galaxy { planets: vec![unowned], ..Galaxy::default() };
    assert!(can_spy(&galaxy, &database, None, 0));
    let mut blank = planet(&database, 0, 0.0);
    blank.owner = Some(String::new());
    let galaxy = Galaxy { planets: vec![blank], ..Galaxy::default() };
    assert!(can_spy(&galaxy, &database, None, 0));
}
