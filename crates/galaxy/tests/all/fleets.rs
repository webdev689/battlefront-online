//! Fleets: speed, paths, bribes, an order by a human's route, and the jumps that follow.

use std::collections::BTreeMap;

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Link, MoveHooks, MoveOrder, Moved, PathRules, Planet, Player, base_speed, bribe_run,
    find_path, hyperspace_speed, order_move, step_fleets,
};
use xml::{CampaignData, Database};

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    (
        "Data/XML/GameConstants.xml",
        "<GameConstants><Object_Max_Speed_Multiplier_Galactic>10</Object_Max_Speed_Multiplier_Galactic></GameConstants>",
    ),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Hutts\"><Benefits_From_Corruption>yes</Benefits_From_Corruption><Hyperspace_Speed_Factor>0.5</Hyperspace_Speed_Factor></Faction><Faction Name=\"Empire\"><Easily_Bribed>yes</Easily_Bribed><Enemies>Hutts</Enemies></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><SpaceUnit Name=\"Cruiser\"><Hyperspace>yes</Hyperspace><Hyperspace_Speed>2</Hyperspace_Speed><Cheap_Bribe_Cost>40</Cheap_Bribe_Cost></SpaceUnit><Squadron Name=\"Wing\"><Squadron_Units>Fighter</Squadron_Units><Cheap_Bribe_Cost>5</Cheap_Bribe_Cost></Squadron><SpaceUnit Name=\"Fighter\"><Hyperspace>yes</Hyperspace><Hyperspace_Speed>1.5</Hyperspace_Speed></SpaceUnit></Units>",
    ),
];

fn setting() -> (Database, CampaignData, Galaxy) {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let read = |path: &str| files.get(path).map(|text| text.as_bytes().to_vec());
    let (database, campaign) = (Database::load(&read).unwrap(), CampaignData::load(&read));
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let planet = |index: usize, x: f64, owner: &str| Planet {
        index,
        pos: [x, 0.0, 0.0],
        radius: 2.0,
        owner: Some(owner.to_owned()),
        ..Planet::default()
    };
    let mut planets =
        vec![planet(0, 0.0, "Hutts"), planet(1, 30.0, "Empire"), planet(2, 60.0, "Hutts"), planet(3, 30.0, "Empire")];
    planets[1].current_corruption = Some(2);
    let mut links: Vec<Vec<Link>> = vec![Vec::new(); 4];
    for (a, b, cost) in [(0, 1, 30.0), (1, 2, 30.0), (0, 3, 30.0), (3, 2, 31.0)] {
        links[a].push(Link { to: b, route: None, cost });
        links[b].push(Link { to: a, route: None, cost });
    }
    let unit = |name: &str| GalacticUnit { kind: kind(name), ..GalacticUnit::default() };
    let fleet = |owner: &str, planet: i64, units: Vec<GalacticUnit>| Fleet {
        owner: Some(owner.to_owned()),
        planet,
        units,
        dest: -1,
        ..Fleet::default()
    };
    let player = |faction: &str, credits: f64| Player { faction: faction.to_owned(), credits, ..Player::default() };
    let galaxy = Galaxy {
        planets,
        links,
        fleets: vec![fleet("Empire", 1, vec![unit("Cruiser")]), fleet("Hutts", 0, vec![unit("Cruiser"), unit("Wing")])],
        players: vec![player("Hutts", 100.0), player("Empire", 0.0)],
        active: "Hutts".to_owned(),
        ..Galaxy::default()
    };
    (database, campaign, galaxy)
}

#[test]
fn a_squadron_flies_at_its_members_speed_and_bribes_are_priced_cheap() {
    let (database, campaign, galaxy) = setting();
    let fleet = &galaxy.fleets[1];
    assert_eq!((hyperspace_speed(&database, &fleet.units), base_speed(&database, fleet)), (1.5, 7.5));
    assert_eq!(find_path(&galaxy, &campaign, (0, 2), &PathRules { can_enter: None, penalty: None }), Some(vec![1, 2]));
    let run = bribe_run(&galaxy, &database, fleet, &[1, 2], true);
    assert_eq!((run.nodes, run.total), (vec![(1, Some("Empire".to_owned()), 45.0)], 45.0));
}

#[test]
fn a_humans_fleet_goes_round_an_enemy_paying_its_way_and_arrives() {
    let (database, campaign, mut galaxy) = setting();
    let story = |_: usize, _: usize| false;
    let hooks = MoveHooks { story_entry: &story, ai: None };
    let order = MoveOrder { human: Some(true), ..MoveOrder::default() };
    assert_eq!(order_move(&mut galaxy, (&database, &campaign), (1, 2), None, (None, &order), &hooks), Moved::Moved);
    let fleet = &galaxy.fleets[1];
    assert_eq!(fleet.path, [3, 2]);
    let leg = fleet.leg.as_ref().unwrap();
    assert_eq!(
        (leg.a, leg.b, leg.from, leg.to, leg.speed, leg.t),
        (0, 3, [2.0, 0.0, 0.0], [28.0, 0.0, 0.0], 7.5, Some(0.0))
    );
    assert_eq!(galaxy.players.iter().map(|player| player.credits).collect::<Vec<_>>(), [55.0, 45.0]);
    let mut steps = 0;
    let arrived = loop {
        steps += 1;
        let stepped = step_fleets(&mut galaxy, (&database, &campaign), 1.0, &hooks);
        if !stepped.arrived.is_empty() || steps == 100 {
            break stepped.arrived;
        }
    };
    assert_eq!((arrived, steps), (vec![(1, 2)], 4));
    assert_eq!((galaxy.fleets[1].planet, galaxy.fleets[1].slot), (2, Some(0)));
}
