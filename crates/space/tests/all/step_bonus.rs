//! The losing sides' bonus in a skirmish of three teams, on a database built here; every value expected is the
//! reference's own `World`'s `losingTeamBonus`, through its `updateEnd`, on the same players and units.

use std::collections::BTreeMap;

use space::{Adjust, Construction, Income, PlayerEntry, PlayerSetup, Setup, TeamSetup, World};
use xml::Database;

use crate::building::unit;

const UNITS: &str = r#"<Units><SpaceUnit Name="Frigate"><Behavior>SELECTABLE, STARSHIP_LOCOMOTOR</Behavior>
<Max_Speed>2</Max_Speed><Tactical_Health>500</Tactical_Health></SpaceUnit></Units>"#;

/// Factions all playable, the neutral one only where said; a tenth of a lead paid by the second.
fn database(neutral: bool) -> Database {
    let playable = |name: &str, yes: bool| {
        format!(r#"<Faction Name="{name}"><Is_Playable>{}</Is_Playable></Faction>"#, if yes { "Yes" } else { "No" })
    };
    let factions =
        ["Empire", "Rebel", "Underworld"].map(|name| playable(name, true)).concat() + &playable("Neutral", neutral);
    let constants =
        "<Multiplayer_Losing_Team_Bonus_Credit_Percentage>0.1</Multiplayer_Losing_Team_Bonus_Credit_Percentage>";
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
        ("Factions.xml", format!("<Factions>{factions}</Factions>")),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>".to_owned()),
        ("Units.xml", UNITS.to_owned()),
        ("HardPoints.xml", "<HardPoints/>".to_owned()),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// The units the bonus reads, by place.
struct Made {
    first: usize,
    underworld: Option<usize>,
}

/// A skirmish of as many teams as said: the Empire's players 1 and 3, the Rebels' 2, and after them the Underworld's
/// 4 and the Rebels' 5 again. Each earns by a frigate: 30 a second for 1; 10 for 3, by the rate its last turn found,
/// where its value would give 1; 10 for 2, which has another of 100 still rising and a dead one; 2 for 4, its 0.002
/// paid every no seconds. The Empire's and the Rebels' first frigates are their stations. Then the world is changed
/// as said and half a second's end of a step taken: each player's credits and what it counts earned.
fn bonus(teams: usize, neutral: bool, change: impl FnOnce(&mut World, &Database, &Made)) -> Vec<(i32, f64, f64)> {
    let database = database(neutral);
    let factions = ["Empire", "Rebel", "Underworld", "Rebel"];
    let team = |faction: &&str| TeamSetup { faction: (*faction).to_owned(), ..TeamSetup::default() };
    let player = |id, team| PlayerEntry { id, team, setup: PlayerSetup::default(), ..PlayerEntry::default() };
    let players = [(1, 0), (2, 1), (3, 0), (4, 2), (5, 3)].into_iter().filter(|&(_, team)| (team as usize) < teams);
    let setup = Setup {
        seed: 7,
        min: [-20_000.0; 2],
        max: [20_000.0; 2],
        skirmish: true,
        teams: factions[..teams].iter().map(team).collect(),
        players: players.map(|(id, team)| player(id, team)).collect(),
        ..Setup::default()
    };
    let mut world = World::set_up(&database, &setup).unwrap();
    let mut earner = |world: &mut World, player: i32, value: f64, interval: f64, rate: Option<f64>| {
        let place = unit(world, &database, "Frigate", player, [f64::from(player) * 1000.0, 0.0, 0.0]);
        world.units[place].income = Some(Income { value, interval, timer: 0.0, skirmish: false, rate });
        place
    };
    let first = earner(&mut world, 1, 30.0, 1.0, None);
    earner(&mut world, 3, 1.0, 1.0, Some(10.0));
    let rebel = earner(&mut world, 2, 10.0, 1.0, None);
    let rising = earner(&mut world, 2, 100.0, 1.0, None);
    let dead = earner(&mut world, 2, 100.0, 1.0, None);
    let underworld = (teams > 2).then(|| earner(&mut world, 4, 0.002, 0.0, None));
    world.units[rising].building.construction = Some(Construction { left: 1.0, total: 1.0, result: None });
    world.units[dead].dead = true;
    world.teams[0].station = Some(world.units[first].id);
    world.teams[1].station = Some(world.units[rebel].id);
    change(&mut world, &database, &Made { first, underworld });
    world.update_end(&database, 0.5);
    let players = world.players.iter().filter(|player| player.id >= 0);
    players.map(|player| (player.id, player.credits, player.stats.earned)).collect()
}

fn paid(players: &[(i32, f64)]) -> Vec<(i32, f64, f64)> {
    players.iter().map(|&(id, given)| (id, 6000.0 + given, given)).collect()
}

#[test]
fn a_side_behind_with_its_station_standing_is_paid_a_share_of_how_far_behind_it_earns() {
    // The Empire earns 40, the Rebels 10 (what rises and the dead earn nothing): a tenth of 30 for half a second.
    assert_eq!(bonus(3, false, |_, _, _| {}), paid(&[(1, 0.0), (2, 1.5), (3, 0.0), (4, 0.0)]));
    // The Underworld earns 2 of its every no seconds, held to a thousandth.
    let standing = |world: &mut World, _: &Database, made: &Made| {
        world.teams[2].station = Some(world.units[made.underworld.unwrap()].id);
    };
    let both = paid(&[(1, 0.0), (2, 1.5), (3, 0.0), (4, 1.900_000_000_000_000_1)]);
    assert_eq!(bonus(3, false, standing), both);
    // Each is paid as its handicap pays it.
    let handicaps = |world: &mut World, _: &Database, _: &Made| {
        let adjust = |credit| Some(Adjust { health: 1.0, shield: 1.0, damage: 1.0, credit, build_space: 1.0 });
        world.player_mut(2).unwrap().adjust = adjust(2.0);
        world.player_mut(4).unwrap().adjust = adjust(0.5);
    };
    assert_eq!(bonus(3, false, handicaps), paid(&[(1, 0.0), (2, 3.0), (3, 0.0), (4, 0.0)]));
}

#[test]
fn what_a_player_earns_starts_again_past_a_rate_not_a_number() {
    let broken = |world: &mut World, database: &Database, made: &Made| {
        world.units[made.first].income.as_mut().unwrap().rate = Some(f64::NAN);
        let place = unit(world, database, "Frigate", 1, [50.0, 50.0, 0.0]);
        world.units[place].income = Some(Income { value: 6.0, interval: 2.0, timer: 0.0, skirmish: false, rate: None });
    };
    let given = 0.150_000_000_000_000_02;
    assert_eq!(bonus(3, false, broken), paid(&[(1, 0.0), (2, given), (3, 0.0), (4, 0.0)]));
}

#[test]
fn none_is_paid_but_among_three_teams_to_a_side_not_defeated_whose_station_stands() {
    let none = |players: &[i32]| paid(&players.iter().map(|&id| (id, 0.0)).collect::<Vec<_>>());
    assert_eq!(bonus(3, false, |world, _, _| world.teams[1].defeated = true), none(&[1, 2, 3, 4]));
    assert_eq!(bonus(2, false, |_, _, _| {}), none(&[1, 2, 3]));
    assert_eq!(bonus(4, false, |_, _, _| {}), none(&[1, 2, 3, 4, 5]));
    let fallen = |world: &mut World, _: &Database, _: &Made| {
        world.teams[0].station = None;
        let station = world.teams[1].station.unwrap();
        let place = world.place_of(station).unwrap();
        world.units[place].dead = true;
    };
    assert_eq!(bonus(3, false, fallen), none(&[1, 2, 3, 4]));
    // The neutral side is none of the teams, playable or not.
    assert_eq!(bonus(3, true, |_, _, _| {}), paid(&[(1, 0.0), (2, 1.5), (3, 0.0), (4, 0.0)]));
}
