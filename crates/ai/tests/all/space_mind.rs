//! What the space AI perceives over a view of the space world.

use ai::{Parameter, SpaceMind, SpacePlayer, SpaceTarget, SpaceTeam, SpaceUnit, SpaceView, Word};

use crate::{database, kind};

fn parameter(name: &str, value: &str) -> Parameter {
    Parameter { name: Word::Text(name.to_owned()), value: value.to_owned() }
}

#[test]
fn a_space_mind_sums_friends_and_foes_and_spreads_their_threat() {
    let database = database(
        "",
        "<DesiredSpaceFOWCellSize>100</DesiredSpaceFOWCellSize><AI_FogCellsPerThreatCell>1</AI_FogCellsPerThreatCell>",
        "<SpaceUnit Name=\"Wing\"><CategoryMask>Fighter</CategoryMask><AI_Combat_Power>10</AI_Combat_Power></SpaceUnit>\
         <SpaceUnit Name=\"Hero\"><CategoryMask>SpaceHero</CategoryMask><AI_Combat_Power>30</AI_Combat_Power></SpaceUnit>",
    );
    let (wing, hero) = (kind(&database, "Wing"), kind(&database, "Hero"));
    let unit = |kind: usize, player: usize, x: f64| SpaceUnit { kind, player, x, y: 50.0, ..SpaceUnit::default() };
    let view = SpaceView {
        units: vec![unit(wing, 0, 50.0), unit(hero, 1, 250.0), SpaceUnit { dead: true, ..unit(hero, 1, 50.0) }],
        players: vec![
            SpacePlayer { team: 0, ..SpacePlayer::default() },
            SpacePlayer { id: 1, team: 1, ..SpacePlayer::default() },
        ],
        teams: vec![SpaceTeam::default(), SpaceTeam::default()],
        max: (400.0, 100.0),
        ..SpaceView::default()
    };
    let mut draw = || 0.5;
    let mut mind = SpaceMind::new(&database, &view, 0, &mut draw);
    assert_eq!(mind.total, 40.0);
    assert_eq!(mind.perceive("Variable_Enemy.Force", &[], None), 0.75);
    assert_eq!(
        mind.perceive("Variable_Self.ForceUnnormalized", &[parameter("Parameter_Category", "\"[Hero]\"")], None),
        0.0
    );
    assert_eq!(
        mind.perceive("Variable_Enemy.ForceUnnormalized", &[parameter("Parameter_Category", "Hero")], None),
        30.0
    );
    // The hero's threat stands in the third of four cells; the wing's own spreads over the first two.
    let enemy = SpaceTarget::place(250.0, 50.0, 10.0);
    assert_eq!(mind.perceive("Variable_Target.EnemyUnitConcentrationUnnormalized", &[], Some(&enemy)), 30.0);
    let near = SpaceTarget::unit(&view, 0);
    assert_eq!(mind.perceive("Variable_Target.DistanceToNearestEnemy", &[], Some(&near)), 200.0);
    assert!(mind.perceive("Variable_Target.Health", &[], Some(&near)).is_nan());
    assert_eq!(mind.perceive("Game.ForceVisibility", &[], None), 1.0);
}
