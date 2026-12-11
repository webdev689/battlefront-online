//! A battle waiting for its players: a vote of the two human sides' seats ends in a fight once one seat chooses to
//! fight, and a seat silent past the vote's time chooses its fallback.

use galaxy::{BattleRequest, Choice, Decision, Galaxy, Pending, PendingContext, Seat};
use xml::CampaignData;

use crate::database;

#[test]
fn a_vote_fights_once_any_seat_chooses_to() {
    let database = database("<Faction Name=\"Empire\"/><Faction Name=\"Rebel\"/>", "<Planet Name=\"Moon\"/>");
    let campaigns = CampaignData::load(&|_| None);
    let humans = Some(vec!["EMPIRE".to_owned(), "REBEL".to_owned()]);
    let galaxy = Galaxy { humans, ..Galaxy::default() };
    let seat = |faction: &str| Seat { faction: faction.to_owned(), human: true, left: false };
    let seats = [seat("Empire"), seat("Rebel")];
    let context = PendingContext {
        galaxy: &galaxy,
        data: (&database, &campaigns),
        seats: &seats,
        me: "Empire",
        single_player_campaign: false,
        auto_resolve: None,
        linked_tactical: false,
    };
    let request = BattleRequest {
        attacker: Some("Empire".to_owned()),
        defender: Some("Rebel".to_owned()),
        ..BattleRequest::default()
    };
    let is_human = |faction: &str| ["EMPIRE", "REBEL"].contains(&faction.to_uppercase().as_str());
    let mut pending = Pending::default();
    assert_eq!(pending.net_begin(&context, request.clone(), &is_human), None);
    assert_eq!(pending.answer(&context, (0, 1), Choice::Resolve), None);
    assert_eq!(pending.answer(&context, (1, 1), Choice::Fight), Some(Decision::Fight(request.clone())));
    assert_eq!(pending.net_begin(&context, request.clone(), &is_human), None);
    assert_eq!(pending.answer(&context, (0, 2), Choice::Resolve), None);
    let ticks: Vec<Option<Decision>> = (0..300).map(|_| pending.tick(&context, false)).collect();
    assert_eq!(ticks.iter().flatten().collect::<Vec<_>>(), [&Decision::Resolve { request, held: true }]);
    assert!(ticks[299].is_some());
}
