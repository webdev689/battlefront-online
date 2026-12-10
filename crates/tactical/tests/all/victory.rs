//! A battle's victory requested, held back, counted down and offered for retry, as the reference runs it.

use tactical::{TacticalVictory, Told};

const RED: u8 = 0;
const BLUE: u8 = 1;

/// Blue's player may retry a win of theirs.
fn retry(team: &u8) -> bool {
    *team == BLUE
}

#[test]
fn a_request_held_back_wins_once_let_go_and_counts_down() {
    let mut victory = TacticalVictory::new();
    assert!(victory.request(RED, 12, 3.0, true, false, retry));
    assert!(victory.request(BLUE, 16, 5.0, true, false, retry));
    assert_eq!(victory.update(true, retry, |_| unreachable!("no test while held back")), None);
    assert!(victory.told().is_empty());
    // Let go, the first held wins; a team has won, so there is nothing to test.
    assert_eq!(victory.update(false, retry, |_| unreachable!("a team has won")), None);
    let told = victory.told();
    assert!(matches!(told.as_slice(), [Told::Won(win)] if win.team == RED && win.kind == 12 && !win.retry));
    assert_eq!(victory.winner().map(|win| win.frames), Some(2.0));
    assert!(!victory.request(BLUE, 11, 210.0, false, false, retry));
    assert_eq!(victory.update(false, retry, |_| {}), None);
    let ended = victory.update(false, retry, |_| {}).unwrap();
    assert_eq!((ended.team, ended.frames, victory.finished()), (RED, 0.0, true));
    assert_eq!(victory.update(false, retry, |_| {}), None);
}

#[test]
fn a_win_the_player_may_retry_stops_at_its_last_frame() {
    let mut victory = TacticalVictory::new();
    let found = |victory: &mut TacticalVictory<u8>| {
        victory.request(BLUE, 11, 2.0, false, false, retry);
    };
    assert_eq!(victory.update(false, retry, found), None);
    let told = victory.told();
    assert!(matches!(told.as_slice(), [Told::Won(win), Told::RetryOffered] if win.team == BLUE && win.retry));
    for _ in 0..4 {
        assert_eq!(victory.update(false, retry, |_| {}), None);
        assert_eq!(victory.winner().map(|win| win.frames), Some(1.0));
    }
    assert!(victory.told().is_empty() && !victory.finished());
}
