//! The bonus paid to the teams behind, as the reference pays it.

use tactical::{Earners, losing_side_bonus};

const RATES: [f64; 5] = [30.0, 6.0, 2.0, 0.0, 0.0];

fn team(players: &[usize], earn: f64, paid: bool) -> Earners<usize> {
    Earners { players: players.to_vec(), earn, paid }
}

fn bonus(teams: &[Earners<usize>], share: f64) -> Vec<(usize, f64)> {
    losing_side_bonus(teams, |player| RATES[player], share, |player| player == 4)
}

#[test]
fn the_middle_team_then_the_last_are_paid_their_share_of_the_lead() {
    // The middle team splits 5.5 by how little each earns; the last, earning nothing, splits 7.5 evenly, but its
    // beaten player is given nothing.
    let teams = [team(&[0], 30.0, true), team(&[1, 2], 8.0, true), team(&[3, 4], 0.0, true)];
    assert_eq!(bonus(&teams, 0.25), [(1, 1.375), (2, 4.125), (3, 3.75)]);
}

#[test]
fn teams_not_paid_none_earning_and_other_counts_are_given_nothing() {
    let teams = [team(&[0], 30.0, true), team(&[1, 2], 8.0, false), team(&[3], 0.0, true)];
    assert_eq!(bonus(&teams, 0.5), [(3, 15.0)]);
    let idle = [team(&[0], 0.0, true), team(&[1], -0.0, true), team(&[3], 0.0, true)];
    assert_eq!(bonus(&idle, 0.5), []);
    assert_eq!(bonus(&teams[..2], 0.5), []);
}
