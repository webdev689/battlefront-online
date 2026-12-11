//! A battle waiting for its players (`galacticpending.js`'s rules): whether it may be auto-resolved, and in a game of
//! humans the vote between fighting it and auto-resolving it. Its dialogs, sounds and music are the client's; fighting
//! and auto-resolving it are the turn's, told by the [`Decision`] a vote reaches.

use xml::{CampaignData, Database};

use crate::battles::BattleRequest;
use crate::record::{Galaxy, key};

/// A seat of the game (`setup.players`): the faction it plays, whether a human holds it, and whether they left.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seat {
    pub faction: String,
    pub human: bool,
    pub left: bool,
}

/// What a vote is for or against: fighting the battle, or auto-resolving it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Fight,
    Resolve,
}

/// What a battle waiting comes to: fought, or auto-resolved (`held` where the galaxy stays paused as it is).
#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    Fight(BattleRequest),
    Resolve { request: BattleRequest, held: bool },
}

/// A vote under way (`request` with its voters): the seats voting, the human sides, whether only fighting may be
/// chosen, the answers in the order given, the steps counted and the steps it waits, and what a seat silent by then
/// chooses.
#[derive(Debug, Clone, PartialEq)]
pub struct Vote {
    pub id: u32,
    pub request: BattleRequest,
    pub voters: Vec<usize>,
    pub humans: Vec<String>,
    pub locked: bool,
    pub answers: Vec<(usize, Choice)>,
    pub steps: f64,
    pub timeout: f64,
    pub fallback: Choice,
}

/// What a battle waiting reads of the game: its galaxy, data and seats, the faction the view is of (`me`), whether
/// the campaign is for one player, the game's auto-resolve option, and whether a story's linked battle waits.
#[derive(Debug, Clone, Copy)]
pub struct PendingContext<'a> {
    pub galaxy: &'a Galaxy,
    pub data: (&'a Database, &'a CampaignData),
    pub seats: &'a [Seat],
    pub me: &'a str,
    pub single_player_campaign: bool,
    pub auto_resolve: Option<f64>,
    pub linked_tactical: bool,
}

/// Whether one side of humans or more is enough to fight a battle (`playable`): two or more always; one where the
/// campaign is for one player, or a human still in the game plays it.
#[must_use]
pub fn playable(seats: &[Seat], single_player_campaign: bool, humans: &[String]) -> bool {
    match humans.len() {
        0 => false,
        1 if !single_player_campaign => humans.iter().any(|faction| {
            seats.iter().any(|seat| seat.human && !seat.left && key(Some(&seat.faction)) == key(Some(faction)))
        }),
        _ => true,
    }
}

/// The battles waiting for players (`PendingBattle`): the planets a story barred auto-resolving at, the vote under
/// way, and how many votes were begun.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pending {
    pub disabled: Vec<usize>,
    pub vote: Option<Vote>,
    pub votes: u32,
}

/// Whether the campaign bars auto-resolving a battle (`forbidden`): where it does not allow it at all; in a story
/// campaign, at a planet and kind of battle its Autoresolve_Exclusion_Locations pair, or a space battle a unit of
/// either side there bars ([`story_locked`]).
#[must_use]
pub fn forbidden(galaxy: &Galaxy, (database, campaigns): (&Database, &CampaignData), request: &BattleRequest) -> bool {
    let Some(campaign) = galaxy.campaign.and_then(|place| campaigns.campaigns.at(place)) else { return false };
    if !campaign.bool("Is_Autoresolve_Allowed").unwrap_or(true) {
        return true;
    }
    if campaign.bool("Is_Story_Campaign") != Some(true) {
        return false;
    }
    let name = key(galaxy
        .planets
        .get(request.planet)
        .and_then(|planet| database.types.at(planet.kind))
        .map(|kind| kind.name()));
    let mode = if request.land { "LAND" } else { "SPACE" };
    let list = campaign.list("Autoresolve_Exclusion_Locations");
    if list.chunks_exact(2).any(|pair| key(Some(pair[0])) == name && key(Some(pair[1])) == mode) {
        return true;
    }
    mode == "SPACE" && story_locked(galaxy, database, request)
}

/// Whether a unit of either side at a planet bars a story campaign's auto-resolve (`storyLocked`): one alive in their
/// fleets in orbit, not in a jump, of a type or carrying one with Prevents_Story_Campaign_Autoresolve; an orbital
/// structure of theirs alive of such a type; or the planet's station, where it is theirs.
#[must_use]
pub fn story_locked(galaxy: &Galaxy, database: &Database, request: &BattleRequest) -> bool {
    let Some(planet) = galaxy.planets.get(request.planet) else { return false };
    let sides = [key(request.attacker.as_deref()), key(request.defender.as_deref())];
    let side = |owner: Option<&str>| sides.contains(&key(owner));
    let flagged = |kind: Option<usize>| {
        kind.and_then(|kind| database.types.at(kind))
            .is_some_and(|object| object.bool("Prevents_Story_Campaign_Autoresolve") == Some(true))
    };
    let orbit = galaxy.fleets.iter().filter(|fleet| fleet.planet == planet.index as i64 && fleet.leg.is_none());
    let in_orbit = orbit
        .filter(|fleet| side(fleet.owner.as_deref()))
        .flat_map(|fleet| &fleet.units)
        .any(|unit| !unit.dead && (flagged(Some(unit.kind)) || flagged(unit.carries)));
    in_orbit
        || planet
            .orbital_structures
            .iter()
            .any(|unit| !unit.dead && side(unit.owner.as_deref()) && flagged(Some(unit.kind)))
        || (planet.station.is_some() && side(planet.owner.as_deref()) && flagged(planet.station))
}

impl Pending {
    /// Bars auto-resolving at a planet, or lifts the bar (`disable`).
    pub fn disable(&mut self, planet: usize, on: bool) {
        if on {
            if !self.disabled.contains(&planet) {
                self.disabled.push(planet);
            }
        } else {
            self.disabled.retain(|&barred| barred != planet);
        }
    }

    /// Whether a story barred auto-resolving at a planet (`restricted`).
    #[must_use]
    pub fn restricted(&self, planet: usize) -> bool {
        self.disabled.contains(&planet)
    }

    /// Whether a battle may be auto-resolved (`allowed`).
    #[must_use]
    pub fn allowed(&self, context: &PendingContext<'_>, request: &BattleRequest) -> bool {
        !self.restricted(request.planet) && !forbidden(context.galaxy, context.data, request)
    }

    /// Whether a battle may only be fought (`single`): where the constants always bypass auto-resolve, it may not be
    /// auto-resolved, the player plays the tutorial, or a story's linked battle waits.
    #[must_use]
    pub fn single(&self, context: &PendingContext<'_>, request: &BattleRequest) -> bool {
        context.data.0.constants().bool("AlwaysBypassAutoResolve") == Some(true)
            || !self.allowed(context, request)
            || tutorial(context.galaxy, context.me)
            || context.linked_tactical
    }

    /// Whether a land battle settles by itself, as the galaxy auto-resolves ground battles, where it may
    /// (`groundAuto`).
    #[must_use]
    pub fn ground_auto(&self, context: &PendingContext<'_>, request: &BattleRequest) -> bool {
        request.land && context.galaxy.ground_auto_resolve == Some(true) && !self.single(context, request)
    }

    /// Begins a battle in a game of humans (`netBegin`): auto-resolved at once where no human side may fight it, the
    /// game's option is never to ask (0), or it settles by itself; else a vote of the seats of its sides still in the
    /// game, locked to fighting where it may not be auto-resolved, waiting AutoResolveVoteDefaultTimeOut seconds (at
    /// least 1), a silent seat choosing to fight where locked or the constants say so, else to auto-resolve.
    pub fn net_begin(
        &mut self,
        context: &PendingContext<'_>,
        request: BattleRequest,
        is_human: &dyn Fn(&str) -> bool,
    ) -> Option<Decision> {
        let humans = human_sides(&request, is_human);
        if !playable(context.seats, context.single_player_campaign, &humans)
            || context.auto_resolve.unwrap_or(2.0) == 0.0
            || self.ground_auto(context, &request)
        {
            return Some(Decision::Resolve { request, held: false });
        }
        self.votes += 1;
        let sides = [key(request.attacker.as_deref()), key(request.defender.as_deref())];
        let voters = context
            .seats
            .iter()
            .enumerate()
            .filter(|(_, seat)| seat.human && !seat.left && sides.contains(&key(Some(&seat.faction))))
            .map(|(place, _)| place)
            .collect();
        let constants = context.data.0.constants();
        let locked = !self.allowed(context, &request);
        let timeout = js::max(1.0, constants.num("AutoResolveVoteDefaultTimeOut").unwrap_or(10.0)) * 30.0;
        let fallback = if locked || constants.bool("AutoResolveVoteDefaultToTactical") == Some(true) {
            Choice::Fight
        } else {
            Choice::Resolve
        };
        self.vote = Some(Vote {
            id: self.votes,
            request,
            voters,
            humans,
            locked,
            answers: Vec::new(),
            steps: 0.0,
            timeout,
            fallback,
        });
        None
    }

    /// Counts a step of the vote (`tick`), unless the galaxy is held for the story: once it has waited its time,
    /// every silent seat chooses its fallback and the votes are counted.
    pub fn tick(&mut self, context: &PendingContext<'_>, held: bool) -> Option<Decision> {
        let vote = self.vote.as_mut()?;
        if held {
            return None;
        }
        vote.steps += 1.0;
        if vote.steps >= vote.timeout {
            for &voter in &vote.voters {
                if !vote.answers.iter().any(|(seat, _)| *seat == voter) {
                    vote.answers.push((voter, vote.fallback));
                }
            }
            return self.tally(context);
        }
        None
    }

    /// A seat's answer to a vote (`answer`): taken once, from a seat voting on that vote, and only to fight where it
    /// is locked; then the votes are counted.
    pub fn answer(
        &mut self,
        context: &PendingContext<'_>,
        (seat, id): (usize, u32),
        choice: Choice,
    ) -> Option<Decision> {
        let vote = self.vote.as_mut()?;
        if vote.id != id || !vote.voters.contains(&seat) || vote.answers.iter().any(|(voter, _)| *voter == seat) {
            return None;
        }
        if vote.locked && choice != Choice::Fight {
            return None;
        }
        vote.answers.push((seat, choice));
        self.tally(context)
    }

    /// Counts the votes once every seat has answered (`tally`): fought where it is locked, may not now be auto-resolved,
    /// or any seat chose to fight; else auto-resolved, the galaxy held as it is.
    pub fn tally(&mut self, context: &PendingContext<'_>) -> Option<Decision> {
        let vote = self.vote.as_ref()?;
        if !vote.voters.iter().all(|voter| vote.answers.iter().any(|(seat, _)| seat == voter)) {
            return None;
        }
        let fight = vote.locked
            || !self.allowed(context, &vote.request)
            || vote.answers.iter().any(|(_, choice)| *choice == Choice::Fight);
        let vote = self.vote.take()?;
        Some(if fight {
            Decision::Fight(vote.request)
        } else {
            Decision::Resolve { request: vote.request, held: true }
        })
    }

    /// A seat left the vote (`left`), its side gone with it where it left the game: auto-resolved where no human side
    /// may fight it now; else the votes are counted.
    pub fn left(
        &mut self,
        context: &PendingContext<'_>,
        (seat, faction): (usize, &str),
        gone: bool,
    ) -> Option<Decision> {
        let vote = self.vote.as_mut()?;
        vote.voters.retain(|&voter| voter != seat);
        if gone {
            vote.humans.retain(|human| key(Some(human)) != key(Some(faction)));
        }
        if !playable(context.seats, context.single_player_campaign, &vote.humans) {
            let vote = self.vote.take()?;
            return Some(Decision::Resolve { request: vote.request, held: true });
        }
        self.tally(context)
    }
}

/// The human sides of a battle; a side of no faction is never human, as the reference's `isHuman` says.
fn human_sides(request: &BattleRequest, is_human: &dyn Fn(&str) -> bool) -> Vec<String> {
    [&request.attacker, &request.defender].into_iter().flatten().filter(|side| is_human(side)).cloned().collect()
}

/// Whether the player of the faction the view is of plays the tutorial (`tutorial`).
#[must_use]
pub fn tutorial(galaxy: &Galaxy, me: &str) -> bool {
    galaxy
        .players
        .iter()
        .find(|player| key(Some(&player.faction)) == key(Some(me)))
        .is_some_and(|player| player.tutorial)
}
