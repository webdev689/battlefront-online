//! A campaign's battle set out and its result on a database built here: the fleet's layout and the small craft's
//! order, as the reference's own `test-fleet-layout.mjs` checks them; the anchors, retreat and spawn points from the
//! map's markers or without them; the cap, the flagship and its riders; and the result's survivors, squadrons merged
//! as `test-squadron-refill.mjs` checks them. The layout's values are those tests' own; the rest are worked from
//! `campaignbattle.js`'s `placeCampaignBattle` and `battleResult` on the same files, which `space-world` compares.

use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, FRAC_PI_6, PI, SQRT_2};

use xml::Database;

use space::{
    Adjust, CampaignBattle, CampaignBook, CampaignSide, Event, Fielded, MapPlace, Orbital, PlayerEntry, Roster, Setup,
    TeamSetup, World, arrange, small_craft_order, split_for_cap,
};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Cap"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Ship_Class>Capital</Ship_Class>
<Space_Model_Name>NO_SUCH_MODEL.ALO</Space_Model_Name><Tactical_Health>1000</Tactical_Health>
<Population_Value>2</Population_Value></SpaceUnit>
<SpaceUnit Name="Big_Cap"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Ship_Class>Capital</Ship_Class>
<Space_Model_Name>NO_SUCH_MODEL.ALO</Space_Model_Name><Tactical_Health>2000</Tactical_Health></SpaceUnit>
<SpaceUnit Name="Shield_Cap"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Ship_Class>Capital</Ship_Class>
<Space_Model_Name>NO_SUCH_MODEL.ALO</Space_Model_Name><Tactical_Health>500</Tactical_Health>
<Shield_Points>200</Shield_Points></SpaceUnit>
<SpaceUnit Name="Frig"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Ship_Class>Frigate</Ship_Class>
<Space_Model_Name>NO_SUCH_MODEL.ALO</Space_Model_Name><Tactical_Health>400</Tactical_Health>
<Population_Value>1</Population_Value></SpaceUnit>
<SpaceUnit Name="Fight"><Ship_Class>Fighter</Ship_Class><Space_Model_Name>NO_SUCH_MODEL.ALO</Space_Model_Name>
</SpaceUnit>
<SpaceUnit Name="Bomb"><Ship_Class>Bomber</Ship_Class><Space_Model_Name>NO_SUCH_MODEL.ALO</Space_Model_Name>
</SpaceUnit>
<SpaceUnit Name="Trans"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Ship_Class>Transport</Ship_Class>
<Space_Model_Name>NO_SUCH_MODEL.ALO</Space_Model_Name><Tactical_Health>100</Tactical_Health></SpaceUnit>
<SpaceUnit Name="Wing"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Tactical_Health>10</Tactical_Health></SpaceUnit>
<Squadron Name="Wing_Squadron"><Squadron_Units>Wing, Wing, Wing, Wing</Squadron_Units>
<Squadron_Offsets>0, 0</Squadron_Offsets><Squadron_Offsets>0, 40</Squadron_Offsets>
<Squadron_Offsets>0, -40</Squadron_Offsets><Squadron_Offsets>-40, 0</Squadron_Offsets></Squadron>
<StarBase Name="Station"><Tactical_Health>3000</Tactical_Health><Base_Level>2</Base_Level></StarBase>
<HeroUnit Name="Rider"><Attach_To_Flagship_During_Space_Battle>Yes</Attach_To_Flagship_During_Space_Battle>
</HeroUnit>
<HeroCompany Name="Rider_Company"><Company_Units>Rider</Company_Units></HeroCompany>
</Units>"#;

/// The Empire may field 4; the Rebels without limit.
const FACTIONS: &str = r#"<Factions>
<Faction Name="Empire"><Space_Tactical_Unit_Cap>4</Space_Tactical_Unit_Cap></Faction>
<Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#;

fn database_with(constants: &str) -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
        ("Factions.xml", FACTIONS.to_owned()),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("Units.xml", UNITS.to_owned()),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// The Empire's player 1 on team 0, the Rebels' player 2 on team 1.
fn world(database: &Database) -> World {
    world_adjusted(database, None)
}

/// The same, player 1's battle adjusted as given.
fn world_adjusted(database: &Database, adjust: Option<Adjust>) -> World {
    let player =
        |id, team| PlayerEntry { id, team, adjust: if id == 1 { adjust } else { None }, ..PlayerEntry::default() };
    let setup = Setup {
        seed: 7,
        min: [-20_000.0; 2],
        max: [20_000.0; 2],
        teams: vec![
            TeamSetup { faction: "Empire".to_owned(), ..TeamSetup::default() },
            TeamSetup { faction: "Rebel".to_owned(), ..TeamSetup::default() },
        ],
        players: vec![player(1, 0), player(2, 1)],
        ..Setup::default()
    };
    World::set_up(database, &setup).unwrap()
}

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap().place()
}

/// What a side brings, each under the gid its side and place give it.
fn side(database: &Database, team: i32, names: &[&str]) -> CampaignSide {
    let units = names
        .iter()
        .enumerate()
        .map(|(at, name)| Roster { gid: format!("{team}:{at}"), kind: kind(database, name), ..Roster::default() })
        .collect();
    CampaignSide { team, units, ..CampaignSide::default() }
}

/// Team 0 attacking with its ships, team 1 defending with its own.
fn battle(database: &Database, attacker: &[&str], defender: &[&str]) -> CampaignBattle {
    CampaignBattle {
        attacker: side(database, 0, attacker),
        defender: side(database, 1, defender),
        ..CampaignBattle::default()
    }
}

/// A marker of a name where it stands, turned so many degrees.
fn marker(name: &str, position: [f64; 3], rotation: [f64; 3]) -> MapPlace {
    MapPlace { kind: name.to_owned(), position, rotation }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
}

/// Where the ship placed so many places in stands, by its place among those arranged.
fn of(out: &[(usize, f64, f64)], unit: usize) -> [f64; 2] {
    let (_, x, y) = *out.iter().find(|(at, ..)| *at == unit).unwrap();
    [x, y]
}

#[test]
fn a_single_capital_sits_on_the_anchor() {
    let database = database_with("");
    let [x, y] = of(&arrange(&database, &[kind(&database, "Cap")], [0.0; 2], 0.0), 0);
    assert!(near(x, 0.0) && near(y, 0.0));
}

#[test]
fn three_capitals_stand_in_two_rows_a_cell_apart() {
    let database = database_with("");
    let out = arrange(&database, &[kind(&database, "Cap"); 3], [0.0; 2], 0.0);
    assert!(near(of(&out, 0)[0], 30.0) && near(of(&out, 2)[0], -30.0), "the rows a cell apart along the heading");
    assert!(near(of(&out, 0)[1], 30.0) && near(of(&out, 1)[1], -30.0), "the first row is centred across");
    assert!(near(of(&out, 2)[1], 0.0), "the shorter row is centred");
}

#[test]
fn a_single_screen_ship_goes_straight_ahead() {
    let database = database_with("");
    let out = arrange(&database, &[kind(&database, "Cap"), kind(&database, "Frig")], [0.0; 2], 0.0);
    let [x, y] = of(&out, 1);
    assert!(near(y, 0.0) && x > 0.0);
    assert!(near(x, SQRT_2 * 30.0 + SQRT_2 * 30.0), "at the grid's radius and half its group's size");
}

#[test]
fn a_single_lead_ship_goes_farther_out_ahead() {
    let database = database_with("");
    let kinds = [kind(&database, "Cap"), kind(&database, "Frig"), kind(&database, "Fight")];
    let out = arrange(&database, &kinds, [0.0; 2], 0.0);
    let [x, y] = of(&out, 2);
    assert!(near(y, 0.0) && x > of(&out, 1)[0]);
}

#[test]
fn the_screen_arc_is_symmetric_and_reaches_behind() {
    let database = database_with("");
    let frigate = kind(&database, "Frig");
    let out = arrange(&database, &[kind(&database, "Cap"), frigate, frigate, frigate], [0.0; 2], 0.0);
    let ([ax, ay], [bx, by]) = (of(&out, 1), of(&out, 3));
    assert!(near(ax, bx) && near(ay, -by), "symmetric about the heading");
    assert!(ax < 0.0, "its ends reach behind the anchor (225 degrees)");
}

#[test]
fn transports_sit_behind_in_rows_of_two() {
    let database = database_with("");
    let transport = kind(&database, "Trans");
    let out = arrange(&database, &[kind(&database, "Cap"), transport, transport, transport], [0.0; 2], 0.0);
    assert!((1..4).all(|unit| of(&out, unit)[0] < -200.0), "200 behind the first group");
    assert!(near(of(&out, 1)[0], of(&out, 2)[0]) && of(&out, 3)[0] < of(&out, 1)[0], "rows of two");
}

#[test]
fn small_craft_fly_bombers_and_fighters_in_pairs() {
    let names = |classes: &[u8], names: &[&str]| {
        small_craft_order(classes).iter().map(|&at| names[at]).collect::<Vec<&str>>().join(" ")
    };
    let mixed = ["F0", "B0", "B1", "B2", "B3"];
    assert_eq!(names(&[0, 1, 1, 1, 1], &mixed), "B0 B1 F0 B2 B3", "more bombers: half the excess first");
    let fighters = ["F0", "F1", "F2", "F3", "B0", "B1"];
    assert_eq!(names(&[0, 0, 0, 0, 1, 1], &fighters), "B0 F0 F1 F2 B1 F3", "more fighters: the extra after a pair");
    assert_eq!(names(&[0, 0, 0], &["F0", "F1", "F2"]), "F0 F1 F2", "one kind keeps its order");
}

#[test]
fn the_layout_turns_with_the_facing() {
    let database = database_with("");
    let out = arrange(&database, &[kind(&database, "Cap"), kind(&database, "Frig")], [100.0, 50.0], FRAC_PI_2);
    let (_, x, y) = out[1];
    assert!(near(x, 100.0) && y > 50.0);
}

#[test]
fn without_markers_the_defender_holds_the_middle_and_the_attacker_comes_from_the_west() {
    let database = database_with("");
    let mut world = world(&database);
    let mut battle = battle(&database, &["Cap"], &["Frig", "Frig"]);
    battle.defender.station = Some("Station".to_owned());
    let book = world.place_campaign_battle(&database, &battle, &[]);
    let station = world.unit(book.station.unwrap()).unwrap();
    assert_eq!((station.x, station.y, station.heading), (0.0, 0.0, 0.0), "the station as spawn's default faces");
    assert_eq!(world.teams[1].station, book.station);
    for gid in ["1:0", "1:1"] {
        let frigate = world.unit(book.entity[gid]).unwrap();
        assert!(near(frigate.x, 0.0) && near(frigate.y.abs(), 30.0) && near(frigate.heading, PI), "facing the entry");
    }
    let spawn = |team: usize| world.teams[team].spawn_points.clone();
    assert_eq!(spawn(1), vec![[0.0, 0.0, -PI]], "facing the middle from it: atan2(-0, -0)");
    assert_eq!(spawn(0), vec![[-2000.0, 0.0, 0.0]], "across from the middle, facing it");
    assert_eq!(world.retreat_direction, Some([-1.0, -0.0, 0.0]), "back the way it faces");
    assert_eq!(world.retreat_marker, None);
}

#[test]
fn the_attacker_enters_at_the_entry_nearest_the_defender_and_retreats_by_the_first() {
    let database = database_with("");
    let mut world = world(&database);
    let mut battle = battle(&database, &["Cap"], &["Frig"]);
    battle.defender.station = Some("Station".to_owned());
    let orbital = |gid: &str| Orbital { kind: "Frig".to_owned(), gid: Some(gid.to_owned()), unit_name: None };
    battle.defender.orbital = vec![orbital("o:0"), orbital("o:1")];
    let map = [
        marker("Attacker Entry Position", [-3000.0, 0.0, 0.0], [0.0, 10.0, 180.0]),
        marker("Defending_Forces_Position", [500.0, 0.0, 0.0], [0.0, 0.0, 90.0]),
        marker("ATTACKER_ENTRY_POSITION", [2000.0, 100.0, 0.0], [0.0, 0.0, 45.0]),
        marker("Space  Station Position", [800.0, 800.0, 0.0], [0.0, 0.0, 30.0]),
        marker("Orbital Special Structure Position", [-400.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
    ];
    let book = world.place_campaign_battle(&database, &battle, &map);
    let station = world.unit(book.station.unwrap()).unwrap();
    assert_eq!((station.x, station.y), (800.0, 800.0));
    assert!(near(station.heading, FRAC_PI_6), "turned as its marker is");
    let made = book.orbital["o:0"].and_then(|id| world.unit(id)).unwrap();
    assert_eq!((made.x, made.y), (-400.0, 0.0));
    assert_eq!(book.orbital["o:1"], None, "none made without a marker of its own");
    assert_eq!(world.teams[1].spawn_points, vec![[500.0, 0.0, FRAC_PI_2]], "as the defending marker faces");
    let [entry] = world.teams[0].spawn_points[..] else { panic!("one place") };
    assert_eq!((entry[0], entry[1]), (2000.0, 100.0), "the nearer entry");
    assert!(near(entry[2], FRAC_PI_4));
    let [x, y, z] = world.retreat_direction.unwrap();
    let pitch = 10f64.to_radians();
    assert!(
        near(x, libm::cos(pitch)) && near(y, 0.0) && near(z, libm::sin(pitch)),
        "back along the first entry's turn"
    );
    assert_eq!(world.retreat_marker, Some([-3000.0, 0.0, 0.0]));
    let result = world.battle_result(&database, &book, &battle, 1);
    assert!(["o:0", "o:1"].iter().all(|gid| result.alive.contains(&(*gid).to_owned())), "unmade ones count alive");
    assert_eq!((result.station, result.station_level, result.attacker_won), (true, Some(2.0), false));
}

#[test]
fn over_the_cap_one_of_each_type_takes_the_field_and_the_rest_wait() {
    let database = database_with("");
    let mut world = world(&database);
    let battle = battle(&database, &["Cap", "Cap", "Cap", "Frig"], &[]);
    let book = world.place_campaign_battle(&database, &battle, &[]);
    assert_eq!(book.entity.keys().collect::<Vec<_>>(), ["0:0", "0:3"], "a capital and the frigate: 3 of 4");
    let waiting: Vec<&str> = book.waiting.iter().map(|waiting| waiting.gid.as_str()).collect();
    assert_eq!(waiting, ["0:1", "0:2"]);
    let cap = kind(&database, "Cap");
    assert_eq!(world.player(1).unwrap().reinforcements, [cap, cap], "brought in later");
    world.player_mut(1).unwrap().reinforcements.pop();
    let called = world.spawn(&database, &database.object_type("Cap").unwrap(), 1, [0.0; 3]).unwrap();
    let mut book = book;
    let built = Event::Built { player: 1, kind: cap, unit: Some(called), unit_kind: Some(cap), replaced: None };
    book.note_built(&world, &built);
    assert_eq!(book.called[&0], [(called, cap)], "kept for its team");
    let alive = |world: &World, book: &CampaignBook| world.battle_result(&database, book, &battle, 0).alive;
    assert_eq!(alive(&world, &book), ["0:0", "0:3", "0:1", "0:2"], "one still waiting, one called down alive");
    let place = world.place_of(called).unwrap();
    world.units[place].dead = true;
    assert_eq!(alive(&world, &book), ["0:0", "0:3", "0:1"], "the one called down is lost");
}

#[test]
fn a_company_of_riders_boards_the_best_capital() {
    let database = database_with("");
    let mut world = world(&database);
    let mut battle = battle(&database, &["Cap", "Big_Cap", "Trans"], &[]);
    battle.attacker.units[2].company = Some(kind(&database, "Rider_Company"));
    let book = world.place_campaign_battle(&database, &battle, &[]);
    let flagship = book.entity["0:1"];
    assert_eq!(world.flagships.iter().copied().collect::<Vec<u32>>(), [flagship], "the stronger capital leads");
    assert_eq!(world.flagship_riders[&flagship], [kind(&database, "Rider")]);
    assert_eq!(book.entity["0:2"], flagship, "the company is aboard, not made");
    assert_eq!(world.units.iter().filter(|unit| unit.player == 1).count(), 2);
}

#[test]
fn the_flagship_is_weighed_by_its_players_adjustment() {
    let database = database_with("");
    let adjust = Adjust { health: 1.0, shield: 10.0, damage: 1.0, credit: 1.0, build_space: 1.0 };
    for (adjust, leads) in [(None, "0:0"), (Some(adjust), "0:1")] {
        let mut world = world_adjusted(&database, adjust);
        let mut battle = battle(&database, &["Cap", "Shield_Cap", "Trans"], &[]);
        battle.attacker.units[2].company = Some(kind(&database, "Rider_Company"));
        let book = world.place_campaign_battle(&database, &battle, &[]);
        assert_eq!(world.flagships.first(), Some(&book.entity[leads]), "1,000 hull, else 500 and 200 shields by 10");
    }
}

#[test]
fn what_is_left_under_the_cap_takes_what_fits_it_exactly() {
    let database = database_with("");
    let ship = |name| Fielded { kind: kind(&database, name), company: None, pathfinder: false };
    let units = [ship("Cap"), ship("Frig"), ship("Cap"), ship("Frig"), ship("Frig"), ship("Frig")];
    // One of each for 3; of the room of 5, the capital's share is under one and the frigates' is all three; the
    // capital then fits the 2 left.
    let (field, waiting) = split_for_cap(&database, &units, 8.0, None);
    assert_eq!((field, waiting), (vec![0, 1, 3, 4, 5, 2], Vec::new()));
}

#[test]
fn a_ship_called_down_counts_for_one_of_those_waiting() {
    let database = database_with("");
    let mut world = world(&database);
    let battle = battle(&database, &["Cap", "Cap", "Cap", "Frig"], &[]);
    let mut book = world.place_campaign_battle(&database, &battle, &[]);
    world.player_mut(1).unwrap().reinforcements.clear();
    let cap = kind(&database, "Cap");
    let called = world.spawn(&database, &database.object_type("Cap").unwrap(), 1, [0.0; 3]).unwrap();
    book.note_built(
        &world,
        &Event::Built { player: 1, kind: cap, unit: Some(called), unit_kind: Some(cap), replaced: None },
    );
    let alive = world.battle_result(&database, &book, &battle, 0).alive;
    assert_eq!(alive, ["0:0", "0:3", "0:1"], "both called down, one made");
}

#[test]
fn a_fleet_without_riders_marks_no_flagship() {
    let database = database_with("");
    let mut world = world(&database);
    let book = world.place_campaign_battle(&database, &battle(&database, &["Cap", "Big_Cap"], &[]), &[]);
    assert_eq!(book.entity.len(), 2);
    assert!(world.flagships.is_empty() && world.flagship_riders.is_empty());
}

/// Three squadrons of 4 with 1, 3 and 1 fighters left, by the threshold the constants give.
fn squadrons_left(constants: &str) -> Vec<String> {
    let database = database_with(constants);
    let mut world = world(&database);
    let battle = battle(&database, &["Wing_Squadron"; 3], &[]);
    let book = world.place_campaign_battle(&database, &battle, &[]);
    for (gid, alive) in [("0:0", 1), ("0:1", 3), ("0:2", 1)] {
        let fighters = world.squad(book.entity[gid]).unwrap().fighters.clone();
        for fighter in &fighters[alive..] {
            let place = world.place_of(*fighter).unwrap();
            world.units[place].dead = true;
        }
    }
    world.battle_result(&database, &book, &battle, 0).alive
}

#[test]
fn survivors_of_a_type_fill_the_first_squadrons_and_a_remnant_under_the_share_disbands() {
    assert_eq!(squadrons_left(""), ["0:0"], "4 and 1 of 4: the 1 under a half");
    let constants = "<Squadron_Refill_Threshold>0.25</Squadron_Refill_Threshold>";
    assert_eq!(squadrons_left(constants), ["0:0", "0:1"], "4 and 1 of 4: a quarter kept");
}

#[test]
fn a_ship_gone_to_the_neutral_side_lives_but_one_gone_to_the_enemy_does_not() {
    let database = database_with("");
    let mut world = world(&database);
    let battle = battle(&database, &["Cap", "Frig"], &[]);
    let book = world.place_campaign_battle(&database, &battle, &[]);
    for (gid, player) in [("0:0", -1), ("0:1", 2)] {
        let place = world.place_of(book.entity[gid]).unwrap();
        world.units[place].player = player;
    }
    assert_eq!(world.battle_result(&database, &book, &battle, 0).alive, ["0:0"]);
}
