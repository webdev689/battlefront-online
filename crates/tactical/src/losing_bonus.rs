//! The losing sides' bonus (`losingbonus.js`): in a battle of three teams, the two behind the one earning most are
//! paid a share of how far behind they are, split among their players.

/// A team as the bonus sees it: its players, what they earn together a second, and whether it may be paid (in
/// space, while its station stands).
#[derive(Debug, Clone, PartialEq)]
pub struct Earners<P> {
    pub players: Vec<P>,
    pub earn: f64,
    pub paid: bool,
}

/// What each player behind is given (`losingSideBonus`), in the order the reference gives it: none unless there are
/// three teams and one of them earns. `rate_of` is what a player earns alone, `share` the part of the lead paid (the
/// constant times the seconds passed), and `out` whether a player is beaten, who is given nothing.
pub fn losing_side_bonus<P: Copy>(
    teams: &[Earners<P>],
    rate_of: impl Fn(P) -> f64,
    share: f64,
    out: impl Fn(P) -> bool,
) -> Vec<(P, f64)> {
    let [first, second, third] = teams else {
        return Vec::new();
    };
    if first.earn == 0.0 && second.earn == 0.0 && third.earn == 0.0 {
        return Vec::new();
    }
    // The reference's own comparisons, so that ties and earnings not numbers order the teams as it does.
    let (low, middle, most) = if first.earn <= second.earn {
        if first.earn <= third.earn {
            if second.earn < third.earn { (first, second, third.earn) } else { (first, third, second.earn) }
        } else {
            (third, first, second.earn)
        }
    } else if third.earn < second.earn {
        (third, second, first.earn)
    } else if third.earn <= first.earn {
        (second, third, first.earn)
    } else {
        (second, first, third.earn)
    };
    let mut given = Vec::new();
    for team in [middle, low] {
        if team.paid {
            pay(team, (most - team.earn) * share, &rate_of, &out, &mut given);
        }
    }
    given
}

/// A team's bonus split among its players still in: by how little each earns of the team's earnings, else evenly;
/// all of it to a player alone.
fn pay<P: Copy>(
    team: &Earners<P>,
    bonus: f64,
    rate_of: &impl Fn(P) -> f64,
    out: &impl Fn(P) -> bool,
    given: &mut Vec<(P, f64)>,
) {
    let count = team.players.len();
    if count < 2 {
        if let Some(&only) = team.players.first()
            && !out(only)
        {
            given.push((only, bonus));
        }
        return;
    }
    for &player in &team.players {
        if !out(player) {
            let part = if team.earn > 0.0 { 1.0 - rate_of(player) / team.earn } else { 1.0 / count as f64 };
            given.push((player, part * bonus));
        }
    }
}
