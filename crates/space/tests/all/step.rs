//! The step's own parts on a database built here: players paying to repair a station's hardpoints, a campaign
//! battle's overrun, and the dead dropped. Every value expected is the reference's own: its `World`'s
//! `repairHardpoint`, `tickRepairs`, `updateEnd` (with `checkOverrun`) and `kill`, on the same units and steps, but
//! where the space crate's note lists a departure.

use std::collections::BTreeMap;

use space::{AbilityTarget, Event, Jump, Standing, Status, StatusSource, World};
use xml::Database;

use crate::building::{unit, world};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Frigate"><Behavior>SELECTABLE, STARSHIP_LOCOMOTOR</Behavior><Max_Speed>2</Max_Speed>
<Tactical_Health>500</Tactical_Health><AI_Combat_Power>10</AI_Combat_Power></SpaceUnit>
<SpaceUnit Name="Cruiser"><Behavior>SELECTABLE, STARSHIP_LOCOMOTOR</Behavior><Max_Speed>2</Max_Speed>
<Tactical_Health>900</Tactical_Health><AI_Combat_Power>25</AI_Combat_Power></SpaceUnit>
<SpaceUnit Name="Hulk"><Behavior>SELECTABLE</Behavior><Tactical_Health>100</Tactical_Health>
<AI_Combat_Power>-40</AI_Combat_Power></SpaceUnit>
<StarBase Name="Station"><Behavior>SELECTABLE</Behavior><Tactical_Health>1000</Tactical_Health>
<HardPoints>HP_Gun, HP_Gun, HP_Plate</HardPoints></StarBase>
<SpaceUnit Name="Gunship"><Behavior>SELECTABLE, STARSHIP_LOCOMOTOR</Behavior><Max_Speed>2</Max_Speed>
<Tactical_Health>500</Tactical_Health><HardPoints>HP_Gun</HardPoints></SpaceUnit>
<SpaceUnit Name="Sniper"><Behavior>SELECTABLE, STARSHIP_LOCOMOTOR</Behavior><Max_Speed>2</Max_Speed>
<Tactical_Health>500</Tactical_Health><Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>CONCENTRATE_FIRE</Type>
<Supports_Autofire>Yes</Supports_Autofire><Expiration_Seconds>6</Expiration_Seconds><Recharge_Seconds>12</Recharge_Seconds>
<GUI_Activated_Ability_Name>Focus_Spec</GUI_Activated_Ability_Name></Unit_Ability></Unit_Abilities_Data>
<Abilities SubObjectList="Yes"><Concentrate_Fire_Attack_Ability Name="Focus_Spec">
<Activation_Max_Range>800</Activation_Max_Range></Concentrate_Fire_Attack_Ability></Abilities></SpaceUnit>
</Units>"#;

const HARDPOINTS: &str = r#"<HardPoints>
<HardPoint Name="HP_Gun"><Type>HARD_POINT_WEAPON_LASER</Type><Health>100</Health>
<Repair_Cost_Per_Frame>2</Repair_Cost_Per_Frame><Repair_Amount_Per_Frame>1.5</Repair_Amount_Per_Frame></HardPoint>
<HardPoint Name="HP_Plate"><Type>HARD_POINT_SHIELD_GENERATOR</Type><Health>200</Health>
<Repair_Cost_Per_Frame>1</Repair_Cost_Per_Frame></HardPoint>
</HardPoints>"#;

/// An overrun at twice the other side's power, after a second.
const OVERRUN: &str = "<Tactical_Overrun_Multiple>2</Tactical_Overrun_Multiple>\
    <Minimum_Tactical_Overrun_Time_In_Secs>1</Minimum_Tactical_Overrun_Time_In_Secs>";

fn database_with(constants: &str) -> Database {
    let factions = r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#;
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
        ("Factions.xml", factions.to_owned()),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>".to_owned()),
        ("Units.xml", UNITS.to_owned()),
        ("HardPoints.xml", HARDPOINTS.to_owned()),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// Each of a station's hardpoints' health and who pays to repair it, as "health/players" or "health/-".
fn hardpoints(world: &World, place: usize) -> Vec<String> {
    let shown = |players: &Vec<i32>| players.iter().map(i32::to_string).collect::<Vec<_>>().join("+");
    let paying = |players: &Option<Vec<i32>>| players.as_ref().map_or("-".to_owned(), shown);
    let hardpoints = world.units[place].hardpoints.iter();
    hardpoints.map(|hardpoint| format!("{}/{}", hardpoint.health, paying(&hardpoint.repairers))).collect()
}

fn credits(world: &World, player: i32) -> f64 {
    world.player(player).unwrap().credits
}

fn repairs(world: &World) -> Vec<(u32, usize)> {
    world.repairs.iter().copied().collect()
}

#[test]
fn a_player_repairs_a_worn_hardpoint_of_a_station_standing_and_pays_for_it_by_the_frame() {
    let database = database_with("");
    let mut world = world(&database, false);
    let station = unit(&mut world, &database, "Station", 1, [0.0; 3]);
    let frigate = unit(&mut world, &database, "Frigate", 1, [500.0, 0.0, 0.0]);
    let (id, other) = (world.units[station].id, world.units[frigate].id);
    assert_eq!((world.units[station].is_station, id, other), (true, 1, 2));
    world.units[station].hardpoints[0].health = 40.0;
    world.units[station].hardpoints[2].health = 50.0;
    world.units[station].health = 300.0;
    // Asked again, of a whole one, of none, of what is no station: refused; any player may pay, of any side.
    let asks = [(1, id, 0), (1, id, 0), (3, id, 0), (2, id, 1), (1, id, 9), (1, other, 0), (2, id, 2)]
        .map(|(player, unit, index)| world.repair_hardpoint(player, unit, index));
    assert_eq!(asks, [true, false, true, false, false, false, true]);
    world.player_mut(1).unwrap().credits = 100.0;
    world.player_mut(3).unwrap().credits = 5.0;
    world.player_mut(2).unwrap().credits = 1000.0;
    // Three frames: player 3, who cannot pay 6, stops; one with no amount to mend by still pays.
    world.tick_repairs(&database, 0.1);
    assert_eq!(hardpoints(&world, station), ["44.5/1", "100/-", "50/2"]);
    assert_eq!(world.units[station].health, 402.272_203_125);
    assert_eq!([credits(&world, 1), credits(&world, 3), credits(&world, 2)], [94.0, 5.0, 997.0]);
    assert_eq!(repairs(&world), [(1, 0), (1, 2)]);
    for _ in 0..5 {
        world.tick_repairs(&database, 0.5);
    }
    assert_eq!(hardpoints(&world, station), ["100/-", "100/-", "50/2"]);
    assert_eq!(world.units[station].health, 623.797_610_527_413);
    assert_eq!([credits(&world, 1), credits(&world, 2)], [4.0, 922.0]);
    assert_eq!(repairs(&world), [(1, 2)]);
    // A hardpoint lost is let be, unpaid for, and cannot be asked for again.
    world.units[station].hardpoints[2].alive = false;
    world.tick_repairs(&database, 0.5);
    assert_eq!(hardpoints(&world, station), ["100/-", "100/-", "50/-"]);
    assert_eq!((credits(&world, 2), repairs(&world)), (922.0, vec![]));
    assert_eq!([world.repair_hardpoint(1, id, 0), world.repair_hardpoint(1, id, 2)], [false, false]);
    // Worn again it may be; the station dead, it is let be unpaid for, and none may be asked for.
    world.units[station].hardpoints[0].health = 10.0;
    assert_eq!((world.repair_hardpoint(1, id, 0), repairs(&world)), (true, vec![(1, 0)]));
    world.units[station].dead = true;
    world.tick_repairs(&database, 0.5);
    assert_eq!(hardpoints(&world, station), ["10/-", "100/-", "50/-"]);
    assert_eq!((credits(&world, 1), repairs(&world), world.repair_hardpoint(1, id, 1)), (4.0, vec![], false));
}

/// Units of each type named for a player, in a column.
fn fleet(world: &mut World, database: &Database, player: i32, names: &[&str]) -> Vec<usize> {
    let x = f64::from(player) * 3000.0;
    let at = |index: usize| [x, index as f64 * 100.0, 0.0];
    names.iter().enumerate().map(|(index, name)| unit(world, database, name, player, at(index))).collect()
}

/// Two seconds of steps of a campaign battle under fog between the two teams, the world set up as said: the step at
/// which an overrun was told and for which team, and which teams' fog is lifted.
fn overrun(constants: &str, setup: impl FnOnce(&mut World, &Database)) -> (Option<(u64, i32)>, i32) {
    let database = database_with(constants);
    let mut world = world(&database, false);
    (world.campaign, world.fog, world.overrun_sides) = (true, true, vec![0, 1]);
    setup(&mut world, &database);
    let mut told = None;
    for _ in 0..60 {
        world.time += 1.0 / 30.0;
        world.update_end(&database, 1.0 / 30.0);
        for event in world.events.drain(..) {
            if let Event::Overrun { team } = event {
                assert_eq!(told.replace((world.overrun_frame, team)), None, "told once");
            }
        }
    }
    (told, world.fog_lifted)
}

fn stronger_empire(world: &mut World, database: &Database) {
    fleet(world, database, 1, &["Frigate", "Frigate", "Frigate"]);
    fleet(world, database, 2, &["Frigate"]);
}

#[test]
fn a_side_more_than_the_multiple_stronger_overruns_the_other_once_its_least_time_has_run() {
    assert_eq!(overrun(OVERRUN, stronger_empire), (Some((30, 0)), 1));
    let rebels = |world: &mut World, database: &Database| {
        fleet(world, database, 1, &["Frigate"]);
        fleet(world, database, 2, &["Cruiser", "Cruiser", "Cruiser"]);
    };
    assert_eq!(overrun(OVERRUN, rebels), (Some((30, 1)), 2));
    // A side with nothing is overrun.
    let alone = |world: &mut World, database: &Database| drop(fleet(world, database, 1, &["Frigate"]));
    assert_eq!(overrun(OVERRUN, alone), (Some((30, 0)), 1));
}

#[test]
fn power_counts_live_units_and_none_below_nothing_and_must_be_more_than_the_multiple() {
    // 20 against 10, the dead cruiser not counted and the hulk's -40 counted as nothing.
    let even = |world: &mut World, database: &Database| {
        fleet(world, database, 1, &["Frigate", "Frigate"]);
        let cruiser = fleet(world, database, 3, &["Cruiser"])[0];
        world.units[cruiser].dead = true;
        fleet(world, database, 2, &["Frigate", "Hulk"]);
    };
    assert_eq!(overrun(OVERRUN, even), (None, 0));
    // The multiple is read as far as it is a number.
    let text = |multiple: &str| OVERRUN.replace(">2<", &format!(">{multiple}<"));
    assert_eq!(overrun(&text("2.9 times"), stronger_empire), (Some((30, 0)), 1));
    assert_eq!(overrun(&text("3x"), stronger_empire), (None, 0));
}

#[test]
fn no_overrun_before_thirty_seconds_unsaid_nor_outside_a_campaign_under_fog_nor_twice_nor_with_one_side() {
    let unsaid = "<Tactical_Overrun_Multiple>2</Tactical_Overrun_Multiple>";
    assert_eq!(overrun(unsaid, stronger_empire), (None, 0));
    let without = |change: fn(&mut World)| {
        move |world: &mut World, database: &Database| {
            change(world);
            stronger_empire(world, database);
        }
    };
    assert_eq!(overrun(OVERRUN, without(|world| world.fog = false)), (None, 0));
    assert_eq!(overrun(OVERRUN, without(|world| world.fog_lifted = 1)), (None, 1));
    assert_eq!(overrun(OVERRUN, without(|world| world.overrun_sides.truncate(1))), (None, 0));
    assert_eq!(overrun(OVERRUN, without(|world| world.campaign = false)), (None, 0));
}

#[test]
fn the_dead_are_dropped_every_three_seconds_that_more_than_64_units_are_held() {
    let database = database_with("");
    let mut world = world(&database, false);
    let ships: Vec<usize> = (0..66)
        .map(|index| {
            let player = if index % 2 == 1 { 2 } else { 1 };
            let at = [f64::from(index % 2) * 4000.0, index as f64 * 50.0, 0.0];
            unit(&mut world, &database, "Frigate", player, at)
        })
        .collect();
    let [live, victim, other, kept, fifth, ninth] = [0, 1, 2, 3, 5, 9].map(|index| world.units[ships[index]].id);
    world.units[ships[0]].target = Some(victim);
    world.units[ships[2]].target = Some(kept);
    world.income_mod_units = vec![victim, other, fifth];
    // A status the victim put on another, until long after.
    let status = Status { until: 100.0, ..Status::new("WEAKEN", StatusSource::Unit(victim), 100.0) };
    world.units[ships[2]].statuses.push(status);
    for dead in [victim, fifth, ninth] {
        world.kill(&database, dead, None);
    }
    let mut seen = Vec::new();
    for _ in 0..5 {
        world.time += 1.0;
        world.update_end(&database, 1.0);
        seen.push((world.units.len(), world.gc_timer));
    }
    assert_eq!(seen, [(66, 1.0), (66, 2.0), (66, 3.0), (63, 0.0), (63, 0.0)]);
    let target_of = |id: u32| world.unit(id).unwrap().target;
    // The reference keeps the dead target until the unit's next scan: a departure.
    assert_eq!((target_of(live), target_of(other)), (None, Some(kept)));
    assert_eq!((world.income_mod_units.clone(), world.units.iter().any(|unit| unit.dead)), (vec![other], false));
    // A status from one let go ends as from the dead.
    let place = world.place_of(other).unwrap();
    world.tick_abilities(&database, place, 0.1);
    assert!(world.units[place].statuses.is_empty());
}

#[test]
fn the_dead_dropped_that_stood_in_ships_way_stay_there_as_they_died_until_the_next_step_files_them() {
    let database = database_with("");
    let mut world = world(&database, false);
    let ships: Vec<usize> = (0..66)
        .map(|index| {
            let player = if index % 2 == 1 { 2 } else { 1 };
            let at = [f64::from(index % 2) * 4000.0, index as f64 * 50.0, 0.0];
            unit(&mut world, &database, "Frigate", player, at)
        })
        .collect();
    let ids: Vec<u32> = ships.iter().map(|&place| world.units[place].id).collect();
    world.file_solids(&database);
    for dead in [ids[1], ids[9]] {
        world.kill(&database, dead, None);
    }
    for _ in 0..4 {
        world.time += 1.0;
        world.update_end(&database, 1.0);
    }
    assert_eq!(world.units.len(), 64);
    let standing: Vec<(u32, Option<[f64; 3]>)> = world
        .solid
        .iter()
        .map(|standing| match *standing {
            Standing::At(place) => (world.units[place].id, None),
            Standing::Gone(solid) => {
                (u32::try_from(solid.id).unwrap(), Some([solid.x, solid.y, f64::from(solid.dead)]))
            }
        })
        .collect();
    let gone = |index: usize| [1, 9].contains(&index).then_some([4000.0, index as f64 * 50.0, 1.0]);
    assert_eq!(standing, ids.iter().enumerate().map(|(index, &id)| (id, gone(index))).collect::<Vec<_>>());
}

#[test]
fn the_dead_are_kept_while_64_units_or_fewer_are_held() {
    let database = database_with("");
    let mut world = world(&database, false);
    let ships: Vec<usize> =
        (0..64).map(|index| unit(&mut world, &database, "Frigate", 1, [0.0, index as f64 * 50.0, 0.0])).collect();
    let dead = world.units[ships[3]].id;
    world.kill(&database, dead, None);
    for _ in 0..5 {
        world.time += 1.0;
        world.update_end(&database, 1.0);
    }
    assert_eq!((world.units.len(), world.gc_timer), (64, 0.0));
}

#[test]
fn no_repair_is_paid_for_on_what_is_no_station_nor_once_the_station_dies_and_a_hull_above_its_most_is_held_to_it() {
    let database = database_with("");
    let mut world = world(&database, false);
    let gunship = unit(&mut world, &database, "Gunship", 1, [0.0; 3]);
    let station = unit(&mut world, &database, "Station", 1, [3000.0, 0.0, 0.0]);
    world.units[gunship].hardpoints[0].health = 10.0;
    let (gunship_id, id) = (world.units[gunship].id, world.units[station].id);
    assert_eq!((world.units[gunship].is_station, world.repair_hardpoint(1, gunship_id, 0)), (false, false));
    world.units[station].hardpoints[0].health = 40.0;
    world.units[station].health = 1200.0;
    world.player_mut(1).unwrap().credits = 1000.0;
    assert!(world.repair_hardpoint(1, id, 0));
    world.tick_repairs(&database, 0.1);
    assert_eq!(hardpoints(&world, station), ["44.5/1", "100/-", "200/-"]);
    assert_eq!((world.units[station].health, credits(&world, 1)), (1000.0, 994.0));
    world.units[station].dead = true;
    world.tick_repairs(&database, 0.1);
    assert_eq!(hardpoints(&world, station), ["44.5/-", "100/-", "200/-"]);
    assert_eq!((credits(&world, 1), repairs(&world)), (994.0, vec![]));
}

/// An ability's state: whether it is on, its cooldown and what it was used at.
type Used = (bool, f64, Option<AbilityTarget>);

/// A Sniper of player 1 set on a frigate of player 2 at 300, the world changed as said, then half a second's start
/// of a step: the sniper's abilities (on, cooldown, used at), whom it waits to use one on, and the launches counted.
fn sniping(change: impl FnOnce(&mut World, &Database, usize, usize)) -> (Vec<Used>, Option<u32>, u32) {
    let database = database_with("");
    let mut world = world(&database, false);
    let sniper = unit(&mut world, &database, "Sniper", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Frigate", 2, [300.0, 0.0, 0.0]);
    world.units[sniper].target = Some(world.units[target].id);
    change(&mut world, &database, sniper, target);
    world.update_begin(&database, 0.5);
    let unit = &world.units[sniper];
    let abilities =
        unit.abilities.iter().map(|state| (state.active, state.cooldown, state.data.and_then(|data| data.target)));
    (abilities.collect(), unit.pending_ability.as_ref().map(|pending| pending.target), world.launches)
}

#[test]
fn as_a_step_begins_live_units_out_of_a_jump_use_abilities_by_themselves_and_launches_are_counted_from_none() {
    let focused = vec![(false, 12.0, Some(AbilityTarget::Unit(2)))];
    assert_eq!(sniping(|_, _, _, _| {}), (focused.clone(), None, 0));
    let jumping = |world: &mut World, _: &Database, sniper: usize, _: usize| {
        world.units[sniper].hyper = Some(Jump { frame: 0.0, to: [0.0; 2], heading: 0.0, shown: false });
    };
    assert_eq!(sniping(jumping), (vec![(false, 0.0, None)], None, 0));
    assert_eq!(sniping(|world, _, _, _| world.launches = 5), (focused.clone(), None, 0));
    // A unit waiting to use one uses it once its target is in reach; a dead one waits on.
    let waiting = |dead: bool| {
        move |world: &mut World, database: &Database, sniper: usize, target: usize| {
            world.units[target].x = 2000.0;
            let (id, aimed) = (world.units[sniper].id, Some(AbilityTarget::Unit(world.units[target].id)));
            assert_eq!(world.use_ability_closing(database, id, "CONCENTRATE_FIRE", aimed), Ok(()));
            world.units[target].x = 300.0;
            world.units[sniper].dead = dead;
        }
    };
    assert_eq!(sniping(waiting(false)), (focused, None, 0));
    assert_eq!(sniping(waiting(true)), (vec![(false, 0.0, None)], Some(2), 0));
}

#[test]
fn an_overrun_is_weighed_every_fifteen_steps_the_first_side_of_equals_wins_and_it_sees_at_once() {
    let half = "<Tactical_Overrun_Multiple>2</Tactical_Overrun_Multiple>\
        <Minimum_Tactical_Overrun_Time_In_Secs>0.5</Minimum_Tactical_Overrun_Time_In_Secs>";
    // The rebel far off is seen by both sides the step the fog lifts.
    let database = database_with(half);
    let mut world = world(&database, false);
    (world.campaign, world.fog, world.overrun_sides) = (true, true, vec![0, 1]);
    fleet(&mut world, &database, 1, &["Frigate", "Frigate", "Frigate"]);
    let far = unit(&mut world, &database, "Frigate", 2, [30_000.0, 0.0, 0.0]);
    let mut told = None;
    for _ in 0..60 {
        world.time += 1.0 / 30.0;
        world.update_end(&database, 1.0 / 30.0);
        if world.events.iter().any(|event| matches!(event, Event::Overrun { team: 0 })) && told.is_none() {
            told = Some((world.overrun_frame, world.units[far].seen_by));
        }
        world.events.clear();
    }
    assert_eq!((told, world.fog_lifted), (Some((15, 3)), 1));
    let equals = "<Tactical_Overrun_Multiple>0.5</Tactical_Overrun_Multiple>\
        <Minimum_Tactical_Overrun_Time_In_Secs>1</Minimum_Tactical_Overrun_Time_In_Secs>";
    let even = |world: &mut World, database: &Database| {
        fleet(world, database, 1, &["Frigate", "Frigate"]);
        fleet(world, database, 2, &["Frigate", "Frigate"]);
    };
    assert_eq!(overrun(equals, even), (Some((30, 0)), 1));
}
