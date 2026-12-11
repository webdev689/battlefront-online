//! Abilities used by themselves and those that wait for their target, on a database built here; every value expected
//! is the reference's own `aiUseAbilities` and `useAbility` closing on a target (`abilities.js`) and its `World`'s
//! `checkPending`, on the same units: whether each ability was used, at what, and how many draws of the random stream
//! were taken.

use std::collections::BTreeMap;

use space::{AbilityTarget, Jump, Order, OrderKind, PendingAbility, Swarm, World};
use xml::Database;

use crate::building::{unit, world};

/// What the database's types vary by: the activation chances of the sniper's two specs, and the droids' spec.
#[derive(Default)]
struct Options {
    focus: Option<&'static str>,
    weaken: Option<&'static str>,
    droid: Option<&'static str>,
    dps: Option<&'static str>,
}

fn ability(kind: &str, more: &str) -> String {
    format!("<Unit_Ability><Type>{kind}</Type><Supports_Autofire>Yes</Supports_Autofire>{more}</Unit_Ability>")
}

fn ship(name: &str, abilities: &str, specs: &str) -> String {
    format!(
        r#"<SpaceUnit Name="{name}"><Behavior>SELECTABLE, STARSHIP_LOCOMOTOR</Behavior><Max_Speed>2</Max_Speed>
<Tactical_Health>500</Tactical_Health><CategoryMask>Corvette</CategoryMask>
<Unit_Abilities_Data SubObjectList="Yes">{abilities}</Unit_Abilities_Data>
<Abilities SubObjectList="Yes">{specs}</Abilities></SpaceUnit>"#
    )
}

const PROJECTILES: &str = r#"<Projectile Name="Blast_Shot"><Projectile_Blast_Area_Range>500</Projectile_Blast_Area_Range>
<Projectile_Blast_Area_Damage>10</Projectile_Blast_Area_Damage></Projectile>
<Projectile Name="Wide_Shot"><Projectile_Blast_Area_Damage>10</Projectile_Blast_Area_Damage></Projectile>
<Projectile Name="Heal_Pulse"><Projectile_Instant_Heal_On_Detonation>Yes</Projectile_Instant_Heal_On_Detonation>
<Projectile_Instant_Heal_Radius>400</Projectile_Instant_Heal_Radius>
<Projectile_Instant_Heal_Health_Increase>50</Projectile_Instant_Heal_Health_Increase>
<Projectile_Instant_Heal_Targets_Category_Mask>Corvette</Projectile_Instant_Heal_Targets_Category_Mask></Projectile>"#;

const FOCUS: &str = "<Expiration_Seconds>6</Expiration_Seconds><Recharge_Seconds>12</Recharge_Seconds>\
    <GUI_Activated_Ability_Name>Focus_Spec</GUI_Activated_Ability_Name>";

const FOCUS_SPEC: &str = r#"<Concentrate_Fire_Attack_Ability Name="Focus_Spec">
<Activation_Max_Range>800</Activation_Max_Range></Concentrate_Fire_Attack_Ability>"#;

const FIGHTERS: &str = r#"<Squadron Name="Gunboat_Squadron"><Squadron_Units>Gunboat, Gunboat</Squadron_Units></Squadron>
<SpaceUnit Name="Tie"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Tactical_Health>50</Tactical_Health></SpaceUnit>
<Squadron Name="Tie_Squadron"><Squadron_Units>Tie, Tie</Squadron_Units></Squadron>"#;

fn units(options: &Options) -> String {
    let chance = |chance: Option<&str>| {
        chance.map_or(String::new(), |chance| format!("<Activation_Chance>{chance}</Activation_Chance>"))
    };
    let miner = ability(
        "PROXIMITY_MINES",
        "<Spawned_Object_Type>Blast_Shot</Spawned_Object_Type><Recharge_Seconds>10</Recharge_Seconds>\
            <GUI_Activated_Ability_Name>Mines_Gui</GUI_Activated_Ability_Name>",
    ) + &ability(
        "SPOILER",
        "<Spawned_Object_Type>Wide_Shot</Spawned_Object_Type><Recharge_Seconds>10</Recharge_Seconds>",
    );
    let tender = ability(
        "HARMONIC_BOMB",
        "<Spawned_Object_Type>Heal_Pulse</Spawned_Object_Type><Recharge_Seconds>10</Recharge_Seconds>\
            <GUI_Activated_Ability_Name>Pulse_Gui</GUI_Activated_Ability_Name>",
    );
    let sniper = ability("CONCENTRATE_FIRE", FOCUS)
        + &ability(
            "WEAKEN_ENEMY",
            "<Recharge_Seconds>30</Recharge_Seconds><GUI_Activated_Ability_Name>Weaken_Spec</GUI_Activated_Ability_Name>",
        );
    let sniper_specs = format!(
        r#"<Concentrate_Fire_Attack_Ability Name="Focus_Spec"><Activation_Max_Range>800</Activation_Max_Range>
<Excluded_Unit_Types>Excluded</Excluded_Unit_Types>{}</Concentrate_Fire_Attack_Ability>
<Weaken_Enemy_Ability Name="Weaken_Spec"><Activation_Max_Range>1000</Activation_Max_Range>{}</Weaken_Enemy_Ability>"#,
        chance(options.focus),
        chance(options.weaken)
    );
    let droider = ability(
        "BUZZ_DROIDS",
        "<Recharge_Seconds>30</Recharge_Seconds><GUI_Activated_Ability_Name>Droid_Spec</GUI_Activated_Ability_Name>",
    );
    let droid_spec = format!(
        r#"<Buzz_Droids_Ability Name="Droid_Spec"><Activation_Max_Range>900</Activation_Max_Range>
<Object_Type>{}</Object_Type><Enemy_Damage_Per_Second>{}</Enemy_Damage_Per_Second></Buzz_Droids_Ability>"#,
        options.droid.unwrap_or("Droid"),
        options.dps.unwrap_or("0")
    );
    let focus = ability("CONCENTRATE_FIRE", FOCUS);
    let short = ability(
        "CONCENTRATE_FIRE",
        "<Recharge_Seconds>12</Recharge_Seconds><GUI_Activated_Ability_Name>Focus_Spec</GUI_Activated_Ability_Name>",
    );
    [
        "<Units>".to_owned(),
        PROJECTILES.to_owned(),
        ship("Frigate", "", ""),
        ship("Excluded", "", ""),
        ship("Miner", &miner, ""),
        ship("Tender", &tender, ""),
        ship("Sniper", &sniper, &sniper_specs),
        ship("Droider", &droider, &droid_spec),
        format!(
            r#"<SpaceUnit Name="Gun_Post"><Behavior>SELECTABLE</Behavior><Tactical_Health>500</Tactical_Health>
<Unit_Abilities_Data SubObjectList="Yes">{focus}</Unit_Abilities_Data><Abilities SubObjectList="Yes">{FOCUS_SPEC}</Abilities>
</SpaceUnit>"#
        ),
        format!(
            r#"<SpaceUnit Name="Gunboat"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Tactical_Health>50</Tactical_Health><Unit_Abilities_Data SubObjectList="Yes">{focus}</Unit_Abilities_Data>
<Abilities SubObjectList="Yes">{FOCUS_SPEC}</Abilities></SpaceUnit>"#
        ),
        FIGHTERS.to_owned(),
        format!(
            r#"<SpaceUnit Name="Short_Gunboat"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Tactical_Health>50</Tactical_Health><Unit_Abilities_Data SubObjectList="Yes">{short}</Unit_Abilities_Data>
<Abilities SubObjectList="Yes">{FOCUS_SPEC}</Abilities></SpaceUnit>
<SpaceUnit Name="Mend_Gunboat"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Tactical_Health>50</Tactical_Health><Unit_Abilities_Data SubObjectList="Yes">{focus}<Unit_Ability>
<Type>REPLENISH_WINGMEN</Type><Recharge_Seconds>1</Recharge_Seconds></Unit_Ability></Unit_Abilities_Data>
<Abilities SubObjectList="Yes">{FOCUS_SPEC}</Abilities></SpaceUnit>
<Squadron Name="Mixed_Squadron"><Squadron_Units>Mend_Gunboat, Short_Gunboat</Squadron_Units></Squadron>"#
        ),
        "</Units>".to_owned(),
    ]
    .join("\n")
}

fn database(options: &Options) -> Database {
    let factions = r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#;
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", "<GameConstants/>".to_owned()),
        ("Factions.xml", factions.to_owned()),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>".to_owned()),
        ("Units.xml", units(options)),
        ("HardPoints.xml", "<HardPoints/>".to_owned()),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// Each of a unit's abilities: whether it is on, its cooldown and what it was used at.
type Used = (bool, f64, Option<AbilityTarget>);

fn used(world: &World, place: usize) -> Vec<Used> {
    let states = world.units[place].abilities.iter();
    states.map(|state| (state.active, state.cooldown, state.data.and_then(|data| data.target))).collect()
}

const IDLE: Used = (false, 0.0, None);

fn point(x: f64, y: f64) -> Option<AbilityTarget> {
    Some(AbilityTarget::Point { x, y })
}

/// A Miner of player 1 at the centre, a frigate of a player where said, and the miner's abilities used by themselves
/// once the world is changed as said.
fn mines(human: bool, player: i32, x: f64, change: impl FnOnce(&mut World, usize, usize)) -> (Vec<Used>, u64) {
    let database = database(&Options::default());
    let mut world = world(&database, human);
    let miner = unit(&mut world, &database, "Miner", 1, [0.0; 3]);
    let frigate = unit(&mut world, &database, "Frigate", player, [x, 0.0, 0.0]);
    change(&mut world, miner, frigate);
    let id = world.units[miner].id;
    world.ai_use_abilities(&database, id, true);
    (used(&world, miner), world.random.draws())
}

#[test]
fn a_blast_goes_off_by_itself_where_an_enemy_it_sees_stands_within_most_of_its_range() {
    // 0.8 of the blast's 500, and both hit radii of 20.
    let edge = 400.0 + 40.0;
    let nothing = |_: &mut World, _: usize, _: usize| {};
    assert_eq!(mines(false, 2, edge, nothing), (vec![(false, 10.0, None), IDLE], 2));
    assert_eq!(mines(false, 2, edge * 1.000_001, nothing), (vec![IDLE, IDLE], 2));
    // The next is looked at where one cools down or is on; the second's range is 150 unset, 120 of it.
    let cooling = |world: &mut World, miner: usize, _: usize| world.units[miner].abilities[0].cooldown = 1.0;
    assert_eq!(mines(false, 2, 100.0, cooling), (vec![(false, 1.0, None), (false, 10.0, None)], 2));
    let wide = 120.0 + 40.0;
    assert_eq!(mines(false, 2, wide, cooling), (vec![(false, 1.0, None), (false, 10.0, None)], 2));
    assert_eq!(mines(false, 2, wide * 1.000_001, cooling), (vec![(false, 1.0, None), IDLE], 2));
    let active = |world: &mut World, miner: usize, _: usize| world.units[miner].abilities[0].active = true;
    assert_eq!(mines(false, 2, 100.0, active), (vec![(true, 0.0, None), (false, 10.0, None)], 2));
    // One that a story switched off is refused, and the next looked at.
    let off = |world: &mut World, _: usize, _: usize| assert!(world.powers.set("Empire", "Miner", "Mines_Gui", true));
    assert_eq!(mines(false, 2, 100.0, off), (vec![IDLE, (false, 10.0, None)], 2));
}

#[test]
fn a_blast_waits_for_an_enemy_that_lives_out_of_a_jump_can_be_targeted_and_is_seen() {
    let none = (vec![IDLE, IDLE], 2);
    let dead = |world: &mut World, _: usize, frigate: usize| world.units[frigate].dead = true;
    let jumping = |world: &mut World, _: usize, frigate: usize| {
        world.units[frigate].hyper = Some(Jump { frame: 0.0, to: [0.0; 2], heading: 0.0, shown: false });
    };
    let untargetable = |world: &mut World, _: usize, frigate: usize| world.units[frigate].targetable_unit = false;
    let seen = |by: i32| {
        move |world: &mut World, _: usize, frigate: usize| {
            world.fog = true;
            world.units[frigate].seen_by = by;
        }
    };
    assert_eq!(mines(false, 2, 100.0, dead), none);
    assert_eq!(mines(false, 2, 100.0, jumping), none);
    assert_eq!(mines(false, 2, 100.0, untargetable), none);
    assert_eq!(mines(false, 2, 100.0, seen(0)), none);
    assert_eq!(mines(false, 2, 100.0, seen(1)), (vec![(false, 10.0, None), IDLE], 2));
    // An ally and the neutral side are no enemies.
    assert_eq!(mines(false, 3, 100.0, |_, _, _| {}), none);
    assert_eq!(mines(false, -1, 100.0, |_, _, _| {}), none);
}

#[test]
fn the_neutral_side_sees_all_under_fog() {
    let database = database(&Options::default());
    let mut world = world(&database, false);
    world.fog = true;
    let miner = unit(&mut world, &database, "Miner", -1, [0.0; 3]);
    let frigate = unit(&mut world, &database, "Frigate", 2, [100.0, 0.0, 0.0]);
    world.units[frigate].seen_by = 0;
    // Its abilities fire by themselves for no player: used here as the AI would, of any.
    world.ai_use_abilities(&database, world.units[miner].id, false);
    assert_eq!(used(&world, miner), [(false, 10.0, None), IDLE]);
}

#[test]
fn a_squadron_s_wingman_brought_back_aims_anew_where_its_first_s_ability_lasts_whatever_its_own_says() {
    let database = database(&Options::default());
    let mut world = world(&database, false);
    let own = world.spawn(&database, &database.object_type("Mixed_Squadron").unwrap(), 1, [0.0; 3]).unwrap();
    // Its fighters share their first's abilities, but one brought back has its own type's: one that lasts no time.
    let lost = world.squad(own).unwrap().fighters[1];
    world.kill(&database, lost, None);
    let squad = world.squads.iter().position(|squad| squad.id == own).unwrap();
    world.update_squad(&database, squad, 1.0);
    assert_eq!((world.squad(own).unwrap().fighters.as_slice(), world.random.draws()), (&[2, 4][..], 5));
    let target = unit(&mut world, &database, "Frigate", 2, [300.0, 0.0, 0.0]);
    let target = world.units[target].id;
    let fighters: Vec<usize> = [2, 4].map(|id| world.place_of(id).unwrap()).to_vec();
    for &place in &fighters {
        world.units[place].z = 0.0;
        (world.units[place].abilities[0].active, world.units[place].abilities[0].cooldown) = (true, 0.0);
    }
    assert_eq!(world.use_ability(&database, own, "CONCENTRATE_FIRE", true, Some(AbilityTarget::Unit(target))), Ok(()));
    let aimed = vec![(true, 0.0, Some(AbilityTarget::Unit(5)))];
    assert_eq!(fighters.iter().map(|&place| used(&world, place)).collect::<Vec<_>>(), [aimed.clone(), aimed]);
}

#[test]
fn a_human_s_abilities_go_off_by_themselves_only_where_they_are_not_held_to_those_set_to() {
    let database = database(&Options::default());
    let mut world = world(&database, true);
    let miner = unit(&mut world, &database, "Miner", 1, [0.0; 3]);
    unit(&mut world, &database, "Frigate", 2, [100.0, 0.0, 0.0]);
    let id = world.units[miner].id;
    world.ai_use_abilities(&database, id, true);
    assert_eq!(used(&world, miner), [IDLE, IDLE]);
    world.ai_use_abilities(&database, id, false);
    assert_eq!(used(&world, miner), [(false, 10.0, None), IDLE]);
}

#[test]
fn a_healing_pulse_goes_off_where_it_would_mend_one_of_its_side_and_asking_mends_none() {
    let database = database(&Options::default());
    let mut world = world(&database, false);
    let tender = unit(&mut world, &database, "Tender", 1, [0.0; 3]);
    let ally = unit(&mut world, &database, "Frigate", 3, [300.0, 0.0, 0.0]);
    let id = world.units[tender].id;
    world.ai_use_abilities(&database, id, true);
    assert_eq!(used(&world, tender), [IDLE]);
    world.units[ally].health = 200.0;
    world.ai_use_abilities(&database, id, true);
    assert_eq!((used(&world, tender), world.units[ally].health), (vec![(false, 10.0, None)], 200.0));
    // Switched off, it is of use but refused, and the ally is no better for the asking.
    let mut world = self::world(&database, false);
    assert!(world.powers.set("Empire", "Tender", "Pulse_Gui", true));
    let tender = unit(&mut world, &database, "Tender", 1, [0.0; 3]);
    let ally = unit(&mut world, &database, "Frigate", 3, [300.0, 0.0, 0.0]);
    world.units[ally].health = 200.0;
    let id = world.units[tender].id;
    world.ai_use_abilities(&database, id, true);
    assert_eq!((used(&world, tender), world.units[ally].health), (vec![IDLE], 200.0));
}

/// A Sniper of player 1 at the centre set on the unit made, if any, and its abilities used by themselves.
fn snipe(options: &Options, made: impl FnOnce(&mut World, &Database) -> Option<usize>) -> (Vec<Used>, u64) {
    let database = database(options);
    let mut world = world(&database, false);
    let sniper = unit(&mut world, &database, "Sniper", 1, [0.0; 3]);
    if let Some(target) = made(&mut world, &database) {
        world.units[sniper].target = Some(world.units[target].id);
    }
    let id = world.units[sniper].id;
    world.ai_use_abilities(&database, id, true);
    (used(&world, sniper), world.random.draws())
}

fn at(name: &'static str, player: i32, x: f64) -> impl FnOnce(&mut World, &Database) -> Option<usize> {
    move |world, database| Some(unit(world, database, name, player, [x, 0.0, 0.0]))
}

#[test]
fn of_those_ready_that_reach_their_target_one_is_drawn_and_used_at_it() {
    let plain = Options::default();
    // The focus reaches 800 and both hit radii; the weakening, at a point, 1,000.
    let edge = 840.0;
    let focused = vec![(false, 12.0, Some(AbilityTarget::Unit(2))), IDLE];
    assert_eq!(snipe(&plain, at("Frigate", 2, edge)), (focused.clone(), 5));
    let weakened = |x: f64| vec![IDLE, (false, 30.0, point(x, 0.0))];
    let beyond = edge * 1.000_001;
    assert_eq!(snipe(&plain, at("Frigate", 2, beyond)), (weakened(beyond), 4));
    // What a unit-aimed one may not be used on is left to those aimed at a point.
    assert_eq!(snipe(&plain, at("Excluded", 2, 300.0)), (weakened(300.0), 4));
    assert_eq!(snipe(&plain, at("Frigate", -1, 300.0)), (weakened(300.0), 4));
    assert_eq!(snipe(&plain, at("Frigate", 3, 300.0)), (weakened(300.0), 4));
    assert_eq!(snipe(&plain, at("Frigate", 2, 1040.0 * 1.000_001)), (vec![IDLE, IDLE], 2));
    let dead = |world: &mut World, database: &Database| {
        let target = unit(world, database, "Frigate", 2, [300.0, 0.0, 0.0]);
        world.units[target].dead = true;
        Some(target)
    };
    assert_eq!(snipe(&plain, dead), (vec![IDLE, IDLE], 2));
    assert_eq!(snipe(&plain, |_, _| None), (vec![IDLE, IDLE], 1));
}

#[test]
fn each_passes_its_activation_chance_first_a_blank_or_wordy_one_always_and_none_at_or_below_nothing() {
    let focused = vec![(false, 12.0, Some(AbilityTarget::Unit(2))), IDLE];
    let chances = |focus, weaken| Options { focus: Some(focus), weaken: Some(weaken), ..Options::default() };
    assert_eq!(snipe(&chances(" ", "0"), at("Frigate", 2, 300.0)), (focused.clone(), 4));
    assert_eq!(snipe(&chances("often", "-1"), at("Frigate", 2, 300.0)), (focused.clone(), 4));
    assert_eq!(snipe(&chances("0.5", "0.000001"), at("Frigate", 2, 300.0)), (focused, 5));
    // One cooling down or on is passed over without a draw.
    let database = database(&Options::default());
    let mut world = world(&database, false);
    let sniper = unit(&mut world, &database, "Sniper", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Frigate", 2, [300.0, 0.0, 0.0]);
    world.units[sniper].target = Some(world.units[target].id);
    world.units[sniper].abilities[0].cooldown = 1.0;
    world.units[sniper].abilities[1].active = true;
    world.ai_use_abilities(&database, world.units[sniper].id, true);
    assert_eq!((used(&world, sniper), world.random.draws()), (vec![(false, 1.0, None), (true, 0.0, None)], 2));
}

/// A Droider of player 1 at the centre set on an enemy at 500, with others made as said (type, player, where and
/// share of health), and its abilities used by themselves.
fn droids(
    options: &Options,
    others: &[(&str, i32, [f64; 2], f64)],
    change: impl FnOnce(&mut World, &[usize]),
) -> (Vec<Used>, u64) {
    let database = database(options);
    let mut world = world(&database, false);
    let droider = unit(&mut world, &database, "Droider", 1, [0.0; 3]);
    let enemy = unit(&mut world, &database, "Frigate", 2, [500.0, 0.0, 0.0]);
    world.units[droider].target = Some(world.units[enemy].id);
    let made: Vec<usize> = others
        .iter()
        .map(|&(name, player, [x, y], share)| {
            // A lone fighter is made in a squadron of its own: its fighter is hurt.
            let made = world.spawn(&database, &database.object_type(name).unwrap(), player, [x, y, 0.0]).unwrap();
            let first = world.squad(made).map_or(made, |squad| squad.fighters[0]);
            let place = world.place_of(first).unwrap();
            world.units[place].z = 0.0;
            world.units[place].health = share * world.units[place].max_health;
            place
        })
        .collect();
    change(&mut world, &made);
    world.ai_use_abilities(&database, world.units[droider].id, true);
    (used(&world, droider), world.random.draws())
}

#[test]
fn helping_droids_go_to_the_most_hurt_ally_in_reach_and_to_none_beyond_their_own() {
    let plain = Options::default();
    let none = |_: &mut World, _: &[usize]| {};
    // The most hurt within 900 and its hit radius is chosen, at 910 beyond the droids' own reach: none go.
    let edge = 920.0;
    let reach = [
        ("Frigate", 3, [-edge * 1.000_001, 50.0], 0.1),
        ("Frigate", 3, [-910.0, 0.0], 0.3),
        ("Frigate", 3, [100.0, 50.0], 0.5),
    ];
    assert_eq!(droids(&plain, &reach, none), (vec![IDLE], 7));
    // With none in between, the next most hurt in reach.
    let next = [reach[0], reach[2]];
    assert_eq!(droids(&plain, &next, none), (vec![(false, 30.0, point(100.0, 50.0))], 6));
    let equals = [("Frigate", 3, [-100.0, 0.0], 0.5), ("Frigate", 1, [100.0, 50.0], 0.5)];
    assert_eq!(droids(&plain, &equals, none), (vec![(false, 30.0, point(-100.0, 0.0))], 6));
    // None below 0.9 of its side's, nor an enemy, the neutral side, a fighter, the dead, one in a jump or a swarm.
    let others =
        [("Frigate", 3, [-100.0, 0.0], 0.9), ("Frigate", 2, [100.0, 50.0], 0.1), ("Frigate", -1, [200.0, 50.0], 0.1)];
    assert_eq!(droids(&plain, &others, none), (vec![IDLE], 7));
    assert_eq!(droids(&plain, &[("Tie", 3, [-100.0, 0.0], 0.1)], none), (vec![IDLE], 6));
    let gone = |world: &mut World, made: &[usize]| {
        world.units[made[0]].hyper = Some(Jump { frame: 0.0, to: [0.0; 2], heading: 0.0, shown: false });
        world.units[made[1]].dead = true;
        world.units[made[2]].swarm =
            Some(Swarm { chase: 0.0, reach: 0.0, enemy_damage: 0.0, own_damage: 0.0, speed: 0.0 });
    };
    let hurt =
        [("Frigate", 3, [-100.0, 0.0], 0.2), ("Frigate", 3, [100.0, 50.0], 0.2), ("Frigate", 3, [50.0, 0.0], 0.2)];
    assert_eq!(droids(&plain, &hurt, gone), (vec![IDLE], 7));
    // Droids that harm, or name nothing to make, go at the target.
    let ally = [("Frigate", 3, [-100.0, 0.0], 0.5)];
    let at_target = (vec![(false, 30.0, point(500.0, 0.0))], 5);
    assert_eq!(droids(&Options { dps: Some("5"), ..Options::default() }, &ally, none), at_target.clone());
    assert_eq!(droids(&Options { droid: Some(""), ..Options::default() }, &ally, none), at_target);
}

#[test]
fn the_neutral_side_s_droids_help_none_of_their_own() {
    let database = database(&Options::default());
    let mut world = world(&database, false);
    let droider = unit(&mut world, &database, "Droider", -1, [0.0; 3]);
    let enemy = unit(&mut world, &database, "Frigate", 2, [500.0, 0.0, 0.0]);
    world.units[droider].target = Some(world.units[enemy].id);
    let hurt = unit(&mut world, &database, "Frigate", -1, [-100.0, 0.0, 0.0]);
    world.units[hurt].health = 50.0;
    world.ai_use_abilities(&database, world.units[droider].id, false);
    assert_eq!((used(&world, droider), world.random.draws()), (vec![IDLE], 5));
}

/// A squadron of Gunboats of player 1 and one of Ties of player 2 at 300, the first set on what is chosen, and its
/// abilities used by themselves: each fighter's, and the draws.
fn squadron(aim: impl FnOnce(&mut World, &Database, u32) -> u32) -> (Vec<Vec<Used>>, u64) {
    let database = database(&Options::default());
    let mut world = world(&database, false);
    let kind = |name: &str| database.object_type(name).unwrap();
    let own = world.spawn(&database, &kind("Gunboat_Squadron"), 1, [0.0; 3]).unwrap();
    let enemy = world.spawn(&database, &kind("Tie_Squadron"), 2, [300.0, 0.0, 0.0]).unwrap();
    let fighters = world.squad(own).unwrap().fighters.clone();
    for &fighter in &fighters {
        let place = world.place_of(fighter).unwrap();
        world.units[place].z = 0.0;
    }
    let target = aim(&mut world, &database, enemy);
    let place = world.squad_place(own).unwrap();
    world.squads[place].target = Some(target);
    world.ai_use_abilities(&database, own, true);
    let states = fighters.iter().map(|&fighter| used(&world, world.place_of(fighter).unwrap())).collect();
    (states, world.random.draws())
}

/// A squadron's fighters all dead and gone from it, the squadron where said.
fn emptied(world: &mut World, enemy: u32, x: f64) {
    let place = world.squad_place(enemy).unwrap();
    for fighter in std::mem::take(&mut world.squads[place].fighters) {
        let unit = world.place_of(fighter).unwrap();
        world.units[unit].dead = true;
    }
    (world.squads[place].x, world.squads[place].y) = (x, 0.0);
}

#[test]
fn a_squadron_uses_its_abilities_by_its_first_fighter_at_its_target_or_that_squadron_s_first() {
    let focused = |id: u32| vec![(false, 12.0, Some(AbilityTarget::Unit(id)))];
    assert_eq!(squadron(|_, _, enemy| enemy), (vec![focused(5), focused(5)], 8));
    // A squadron with no fighters stands for itself, with no hit radius, and cannot be focused on.
    let empty = |x: f64| {
        move |world: &mut World, _: &Database, enemy: u32| {
            emptied(world, enemy, x);
            enemy
        }
    };
    assert_eq!(squadron(empty(300.0)), (vec![vec![IDLE], vec![IDLE]], 8));
    assert_eq!(squadron(empty(830.0)), (vec![vec![IDLE], vec![IDLE]], 6));
    let dead = |world: &mut World, _: &Database, enemy: u32| {
        let place = world.squad_place(enemy).unwrap();
        world.squads[place].dead = true;
        enemy
    };
    assert_eq!(squadron(dead), (vec![vec![IDLE], vec![IDLE]], 6));
    let frigate = |dead: bool| {
        move |world: &mut World, database: &Database, _: u32| {
            let place = unit(world, database, "Frigate", 2, [400.0, 0.0, 0.0]);
            world.units[place].dead = dead;
            world.units[place].id
        }
    };
    assert_eq!(squadron(frigate(false)), (vec![focused(7), focused(7)], 9));
    assert_eq!(squadron(frigate(true)), (vec![vec![IDLE], vec![IDLE]], 7));
}

/// A unit's order, as its kind, its target and how near it closes; how many orders wait after it; and what it waits
/// to use, if anything.
type Ordered = (OrderKind, Option<u32>, f64, usize, Option<PendingAbility>);

fn ordered(world: &World, place: usize) -> Ordered {
    let unit = &world.units[place];
    (unit.order.kind, unit.order.target, unit.order.reach, unit.queue.len(), unit.pending_ability.clone())
}

fn waiting(target: u32) -> Option<PendingAbility> {
    Some(PendingAbility { kind: "CONCENTRATE_FIRE".to_owned(), target, until: 95.0 })
}

/// At five seconds, a Sniper with an order waiting uses its focus on a frigate at 2,000, closing on it; then the
/// world is changed as said and the wait takes its turn: the order and wait before and after, and the abilities.
fn closing(change: impl FnOnce(&mut World, usize, usize)) -> (Ordered, Vec<Used>) {
    let database = database(&Options::default());
    let mut world = world(&database, false);
    world.time = 5.0;
    let sniper = unit(&mut world, &database, "Sniper", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Frigate", 2, [2000.0, 0.0, 0.0]);
    world.units[sniper].queue.push(Order { point: Some([1.0, 1.0]), ..Order::of(OrderKind::Move) });
    let id = world.units[sniper].id;
    let aimed = Some(AbilityTarget::Unit(world.units[target].id));
    assert_eq!(world.use_ability_closing(&database, id, "CONCENTRATE_FIRE", aimed), Ok(()));
    let before = ordered(&world, sniper);
    assert_eq!(before, (OrderKind::Attack, Some(2), 700.0, 0, waiting(2)));
    change(&mut world, sniper, target);
    world.check_pending(&database, id);
    (ordered(&world, sniper), used(&world, sniper))
}

#[test]
fn an_ability_aimed_beyond_reach_closes_on_its_target_and_is_used_once_there_within_ninety_seconds() {
    let show = |order: Ordered, used: Vec<Used>| (order, used);
    let waits = show((OrderKind::Attack, Some(2), 700.0, 0, waiting(2)), vec![IDLE, IDLE]);
    assert_eq!(closing(|_, _, _| {}), waits);
    let done =
        show((OrderKind::Attack, Some(2), 0.0, 0, None), vec![(false, 12.0, Some(AbilityTarget::Unit(2))), IDLE]);
    assert_eq!(closing(|world, _, target| world.units[target].x = 840.0), done.clone());
    let near = |time: f64| {
        move |world: &mut World, _: usize, target: usize| {
            world.units[target].x = 300.0;
            world.time = time;
        }
    };
    assert_eq!(closing(near(95.0)), done.clone());
    let given_up = show((OrderKind::Attack, Some(2), 700.0, 0, None), vec![IDLE, IDLE]);
    assert_eq!(closing(near(95.000_001)), given_up.clone());
    let dead = |world: &mut World, _: usize, target: usize| {
        world.units[target].x = 300.0;
        world.units[target].dead = true;
    };
    assert_eq!(closing(dead), given_up);
}

#[test]
fn the_wait_is_given_up_once_its_user_no_longer_closes_on_that_target_to_a_reach() {
    let changed = |change: fn(&mut Order)| {
        move |world: &mut World, sniper: usize, target: usize| {
            world.units[target].x = 300.0;
            change(&mut world.units[sniper].order);
        }
    };
    let gave_up = |kind, target, reach: f64| ((kind, target, reach, 0, None), vec![IDLE, IDLE]);
    let away = |world: &mut World, sniper: usize, target: usize| {
        world.units[target].x = 300.0;
        world.set_order(sniper, Order { point: Some([5.0, 5.0]), ..Order::of(OrderKind::Move) }, false);
    };
    assert_eq!(closing(away), gave_up(OrderKind::Move, None, 0.0));
    assert_eq!(closing(changed(|order| order.reach = 0.0)), gave_up(OrderKind::Attack, Some(2), 0.0));
    assert_eq!(closing(changed(|order| order.kind = OrderKind::Guard)), gave_up(OrderKind::Guard, Some(2), 700.0));
    assert_eq!(closing(changed(|order| order.target = Some(1))), gave_up(OrderKind::Attack, Some(1), 700.0));
}

#[test]
fn only_a_squadron_or_a_unit_that_moves_closes_and_only_on_a_unit() {
    let database = database(&Options::default());
    let mut world = world(&database, false);
    let post = unit(&mut world, &database, "Gun_Post", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Frigate", 2, [2000.0, 0.0, 0.0]);
    let aimed = Some(AbilityTarget::Unit(world.units[target].id));
    let refused = |world: &mut World, place: usize, kind: &str, target| {
        let id = world.units[place].id;
        let refusal = world.use_ability_closing(&database, id, kind, target).unwrap_err().message();
        (refusal, world.units[place].pending_ability.clone())
    };
    assert_eq!(refused(&mut world, post, "CONCENTRATE_FIRE", aimed), ("Out of range".to_owned(), None));
    let sniper = unit(&mut world, &database, "Sniper", 1, [0.0; 3]);
    assert_eq!(refused(&mut world, sniper, "WEAKEN_ENEMY", aimed), ("Out of range".to_owned(), None));
    let unaimed = refused(&mut world, sniper, "CONCENTRATE_FIRE", None);
    assert_eq!(unaimed, ("Select an enemy target".to_owned(), None));
}

#[test]
fn a_squadron_aimed_at_a_squadron_closes_on_it_and_waits_for_its_first_fighter() {
    let database = database(&Options::default());
    let mut world = world(&database, false);
    world.time = 5.0;
    let kind = |name: &str| database.object_type(name).unwrap();
    let own = world.spawn(&database, &kind("Gunboat_Squadron"), 1, [0.0; 3]).unwrap();
    let enemy = world.spawn(&database, &kind("Tie_Squadron"), 2, [3000.0, 0.0, 0.0]).unwrap();
    let them = world.squad(enemy).unwrap().fighters.clone();
    assert_eq!((own, enemy, them.as_slice()), (1, 4, [5, 6].as_slice()));
    let aimed = Some(AbilityTarget::Unit(enemy));
    assert_eq!(world.use_ability_closing(&database, own, "CONCENTRATE_FIRE", aimed), Ok(()));
    let squad = world.squad(own).unwrap();
    let order = (squad.order.kind, squad.order.target, squad.order.reach, squad.pending_ability.clone());
    assert_eq!(order, (OrderKind::Attack, Some(4), 700.0, waiting(5)));
    for fighter in them {
        let place = world.place_of(fighter).unwrap();
        world.units[place].x = 500.0;
    }
    world.check_pending(&database, own);
    let squad = world.squad(own).unwrap();
    let order = (squad.order.kind, squad.order.target, squad.order.reach, squad.pending_ability.clone());
    assert_eq!(order, (OrderKind::Attack, Some(4), 0.0, None));
    let fighters = squad.fighters.clone();
    let states: Vec<Vec<Used>> = fighters.iter().map(|&id| used(&world, world.place_of(id).unwrap())).collect();
    let focused = vec![(false, 12.0, Some(AbilityTarget::Unit(5)))];
    assert_eq!(states, [focused.clone(), focused]);
}
