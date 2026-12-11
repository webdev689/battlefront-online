//! Planet destruction: a leader's planet destroyed wins its 7, the leader's name read trimmed; and a carried generic
//! hero's political sabotage passes vigilance, which reads the transport's type, as the reference reads the hero's.

use std::collections::BTreeMap;

use galaxy::{
    CorruptionTurn, Fleet, GalacticUnit, Galaxy, GroundContext, PanelSide, Planet, Player, UnitPlace, Victory,
    activate_planet_destruction, ground_activated,
};
use game::Random;
use xml::Database;

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    (
        "Data/XML/GameConstants.xml",
        "<GameConstants><Default_Hero_Respawn_Time>30</Default_Hero_Respawn_Time></GameConstants>",
    ),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Rebel\"><Is_Playable>yes</Is_Playable></Faction><Faction Name=\"Empire\"><Is_Playable>yes</Is_Playable><Faction_Leader> Boss </Faction_Leader></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><SpaceUnit Name=\"Main\"><Human_Victory_Conditions>Galactic_Super_Weapon_Kills_Enemy_Leader</Human_Victory_Conditions></SpaceUnit><SpaceUnit Name=\"Star\"/><SpaceUnit Name=\"Boss\"/><GroundCompany Name=\"BossCo\"><Company_Units>Boss</Company_Units></GroundCompany><SpaceUnit Name=\"Agent\"><Is_Generic_Hero>yes</Is_Generic_Hero><Abilities><Sabotage_Political_Control_Ability><Activation_Style>Ground_Activated</Activation_Style><Political_Change>2</Political_Change></Sabotage_Political_Control_Ability></Abilities></SpaceUnit><SpaceUnit Name=\"Ship\"/><Planet Name=\"World\"><Behavior>PLANET</Behavior><Planet_Vigilance>yes</Planet_Vigilance></Planet></Units>",
    ),
];

#[test]
fn a_leaders_planet_destroyed_and_a_carried_agents_sabotage() {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let empire = Some("Empire".to_owned());
    let planet = |index: usize, garrison: Vec<GalacticUnit>| Planet {
        index,
        name: format!("P{index}"),
        kind: kind("World"),
        owner: empire.clone(),
        garrison,
        ..Planet::default()
    };
    let boss = GalacticUnit { kind: kind("BossCo"), owner: empire.clone(), ..GalacticUnit::default() };
    let player = |faction: &str| Player { faction: faction.to_owned(), ..Player::default() };
    let mut galaxy = Galaxy {
        planets: vec![planet(0, vec![boss]), planet(1, Vec::new())],
        players: vec![player("Rebel"), player("Empire")],
        active: "Rebel".to_owned(),
        random: Random::seeded(4),
        ..Galaxy::default()
    };
    let campaign = database.object_type("Main").unwrap();
    let mut victory = Victory::new(&galaxy, &database, &campaign, None);
    let star = GalacticUnit { kind: kind("Star"), owner: Some("Rebel".to_owned()), ..GalacticUnit::default() };
    assert!(activate_planet_destruction(&mut galaxy, &database, Some(&mut victory), (&star, Some("Rebel"), 0)));
    assert_eq!(victory.winner.as_ref().map(|winner| (winner.kind, winner.frames)), Some((7, 30.0)));
    let agent = GalacticUnit { kind: kind("Ship"), carries: Some(kind("Agent")), ..GalacticUnit::default() };
    galaxy.fleets.push(Fleet {
        owner: Some("Rebel".to_owned()),
        planet: 1,
        units: vec![agent.clone()],
        ..Fleet::default()
    });
    let side = PanelSide::Ai;
    let context = GroundContext {
        side,
        corruption: CorruptionTurn { side, missions: false, tactical_busy: false, story: false },
        items: None,
        disabled: false,
        victory: None,
    };
    let place = UnitPlace::Fleet { fleet: 0, unit: 0 };
    let done =
        ground_activated(&mut galaxy, &database, (&agent, Some("Rebel"), place, Some(1)), None, context, &mut |_| {
            false
        });
    assert!(done.activated);
    let effects: Vec<_> = galaxy.planets[1]
        .political_effects
        .iter()
        .map(|effect| (effect.group, effect.value, effect.until, effect.source.as_str()))
        .collect();
    assert_eq!(effects, [(14, -2.0, -1.0, "SHIP")]);
}
