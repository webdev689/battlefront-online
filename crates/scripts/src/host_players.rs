//! Players as scripts hold them (`scripts.js`'s `playerWrap`, `player`, `campaignPlayer`, `present` and `relate`),
//! `Find_Player`, `Is_Campaign_Game` and `Is_Multiplayer_Mode`. A campaign's faction with no player in the battle is
//! the host's own, until a script brings it in (`inBattle`, which comes with spawning).

use std::rc::{Rc, Weak};

use indexmap::{IndexMap, IndexSet};

use crate::engine::Returned;
use crate::host::{Battle, Shared, SharedRef};
use crate::host_object::{HostObject, Mark, give, mark_of, nothing, one};
use crate::host_values::{js_falsy, js_number, js_string};
use crate::machine::Scripts;
use crate::require::upper;
use crate::value::HostValue;

/// A player as the host knows them: one of the battle's, by number, or a campaign's faction with none, by its place
/// among those found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum PlayerKey {
    Battle(i32),
    Campaign(usize),
}

/// A campaign's faction with no player in the battle: no credits, technology level 0, on a team of its own.
#[derive(Debug, Clone)]
pub(crate) struct CampaignPlayer {
    pub faction_name: String,
    pub neutral_faction: bool,
    pub credits: f64,
    pub tech_level: f64,
}

/// What the host keeps of a player: those they made allies (yes) or enemies (no), the types unlocked for them and,
/// for a campaign's faction, the types locked.
#[derive(Debug, Clone, Default)]
pub(crate) struct PlayerState {
    pub relations: IndexMap<PlayerKey, bool>,
    pub unlocked: IndexSet<usize>,
    pub locked: IndexSet<usize>,
}

/// A player's team: one of the battle's, or a campaign faction's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TeamKey {
    Battle(i32),
    Campaign(usize),
}

/// A player as the host's questions read them.
struct Side {
    id: f64,
    team: TeamKey,
    faction_name: String,
    neutral: bool,
    name: String,
    human: bool,
    credits: f64,
    difficulty: String,
    tech_level: f64,
    credit_adjust: Option<f64>,
}

fn side<W: Battle>(shared: &Shared<W>, key: PlayerKey) -> Option<Side> {
    match key {
        PlayerKey::Battle(id) => {
            let world = shared.world.borrow();
            let player = world.player(id)?;
            let neutral = world.neutral_id() == Some(id) || id < 0 || player.neutral_faction;
            Some(Side {
                id: f64::from(id),
                team: TeamKey::Battle(player.team),
                name: if player.name.is_empty() { player.faction_name.clone() } else { player.name },
                faction_name: player.faction_name,
                neutral,
                human: player.human,
                credits: player.credits,
                difficulty: player.difficulty,
                tech_level: player.tech_level,
                credit_adjust: player.credit_adjust,
            })
        }
        PlayerKey::Campaign(place) => {
            let state = shared.state.borrow();
            let player = state.campaign_players.get(place)?;
            Some(Side {
                id: 1000.0 + place as f64,
                team: TeamKey::Campaign(place),
                faction_name: player.faction_name.clone(),
                neutral: player.neutral_faction,
                name: player.faction_name.clone(),
                human: false,
                credits: player.credits,
                difficulty: "medium".to_owned(),
                tech_level: player.tech_level,
                credit_adjust: None,
            })
        }
    }
}

/// The player a value stands for, where it is a player the host made (`__player`).
pub(crate) fn player_of(value: &HostValue) -> Option<PlayerKey> {
    match mark_of(value) {
        Some(Mark::Player(key)) => Some(*key),
        _ => None,
    }
}

/// The faction a player is of, by name, where the value is a player.
pub(crate) fn faction_of<W: Battle>(shared: &Shared<W>, value: &HostValue) -> Option<String> {
    side(shared, player_of(value)?).map(|side| side.faction_name)
}

/// Whether a type is locked to the player a value stands for (`lockedTech`), and unlocked for them (`unlockedTech`).
pub(crate) fn tech_held<W: Battle>(shared: &Shared<W>, value: &HostValue, kind: usize) -> (bool, bool) {
    let Some(key) = player_of(value) else { return (false, false) };
    let locked = match key {
        PlayerKey::Battle(id) => shared.world.borrow().locked_tech(id).is_some_and(|locked| locked.contains(&kind)),
        PlayerKey::Campaign(_) => {
            shared.state.borrow().player_states.get(&key).is_some_and(|state| state.locked.contains(&kind))
        }
    };
    let unlocked = shared.state.borrow().player_states.get(&key).is_some_and(|state| state.unlocked.contains(&kind));
    (locked, unlocked)
}

pub(crate) fn define_player_globals<W: Battle>(scripts: &mut Scripts<'_>, shared: &SharedRef<W>) {
    let finding = Rc::downgrade(shared);
    scripts.global(
        b"Find_Player",
        &HostValue::Engine(crate::engine::EngineFunction::new(move |_, arguments| {
            let Some(shared) = finding.upgrade() else { return Ok(Vec::new()) };
            let name = arguments.first().unwrap_or(&HostValue::Nil);
            give(find_player(&shared, name).map(|key| player_object(&shared, key)))
        })),
    );
    let (campaign, net) = {
        let state = shared.state.borrow();
        (state.setup.campaign, state.setup.net)
    };
    let flag =
        move |on: bool| HostValue::Engine(crate::engine::EngineFunction::new(move |_, _| one(HostValue::Boolean(on))));
    scripts.global(b"Is_Campaign_Game", &flag(campaign));
    scripts.global(b"Is_Multiplayer_Mode", &flag(net));
}

/// `findPlayer`: `LOCAL`, `NEUTRAL` and `HOSTILE` by role; else the battle's player of the faction named, in any case,
/// else a campaign's faction, else the neutral side for `HOSTILE`.
fn find_player<W: Battle>(shared: &SharedRef<W>, name: &HostValue) -> Option<PlayerKey> {
    let name = upper(&if js_falsy(name) { Vec::new() } else { js_string(name) });
    let world = shared.world.borrow();
    let (net, human) = {
        let state = shared.state.borrow();
        (state.setup.net, state.setup.human)
    };
    match name.as_slice() {
        b"LOCAL" => {
            let first_human =
                || world.player_ids().into_iter().find(|&id| world.player(id).is_some_and(|player| player.human));
            let local = if net { first_human().or(human) } else { human };
            return local.filter(|&id| world.player(id).is_some()).map(PlayerKey::Battle);
        }
        b"NEUTRAL" => return world.neutral_id().map(PlayerKey::Battle),
        b"HOSTILE" if world.hostile_id().is_some() => return world.hostile_id().map(PlayerKey::Battle),
        _ => {}
    }
    let found = world
        .player_ids()
        .into_iter()
        .find(|&id| world.player(id).is_some_and(|player| upper(player.faction_name.as_bytes()) == name));
    let hostile = if name == b"HOSTILE" { world.neutral_id() } else { None };
    drop(world);
    found.map(PlayerKey::Battle).or_else(|| campaign_player(shared, &name)).or(hostile.map(PlayerKey::Battle))
}

/// `campaignPlayer`: in a campaign's battle, the faction the database names, the same each time it is found.
fn campaign_player<W: Battle>(shared: &SharedRef<W>, name: &[u8]) -> Option<PlayerKey> {
    if !shared.state.borrow().setup.campaign {
        return None;
    }
    let world = shared.world.borrow();
    let faction = world.database()?.faction(&String::from_utf8_lossy(name))?;
    let (faction_name, neutral_faction) = (faction.name().to_owned(), faction.bool("Is_Neutral").unwrap_or(false));
    drop(world);
    let mut state = shared.state.borrow_mut();
    let known =
        state.campaign_players.iter().position(|player| player.faction_name.eq_ignore_ascii_case(&faction_name));
    let place = known.unwrap_or_else(|| {
        let made = CampaignPlayer { faction_name, neutral_faction, credits: 0.0, tech_level: 0.0 };
        state.campaign_players.push(made);
        state.campaign_players.len() - 1
    });
    Some(PlayerKey::Campaign(place))
}

/// `player`: the object for a player, made once and the same after.
pub(crate) fn player_object<W: Battle>(shared: &SharedRef<W>, key: PlayerKey) -> HostValue {
    if let Some(made) = shared.state.borrow().players.get(&key) {
        return made.clone();
    }
    let made = player_wrap(shared, key);
    shared.state.borrow_mut().players.insert(key, made.clone());
    made
}

/// A method of a player's, given the host and the player.
fn method<W: Battle>(
    shared: &Weak<Shared<W>>,
    key: PlayerKey,
    body: fn(&SharedRef<W>, PlayerKey, &[HostValue]) -> Returned,
) -> impl Fn(&mut Scripts<'_>, Vec<HostValue>) -> Returned + 'static {
    let shared = Weak::clone(shared);
    move |_, arguments| match shared.upgrade() {
        Some(shared) => body(&shared, key, &arguments),
        None => Ok(Vec::new()),
    }
}

/// A question answered from what the host reads of the player.
fn ask<W: Battle>(
    shared: &Weak<Shared<W>>,
    key: PlayerKey,
    answer: fn(&Side) -> HostValue,
) -> impl Fn(&mut Scripts<'_>, Vec<HostValue>) -> Returned + 'static {
    let shared = Weak::clone(shared);
    move |_, _| {
        let Some(shared) = shared.upgrade() else { return Ok(Vec::new()) };
        give(side(&shared, key).map(|side| answer(&side)))
    }
}

fn argument(arguments: &[HostValue], place: usize) -> &HostValue {
    arguments.get(place).unwrap_or(&HostValue::Nil)
}

/// The difficulty's name (`LEVELS`), `Normal` for one it lacks.
fn difficulty(name: &str) -> &'static str {
    match name {
        "easy" => "Easy",
        "hard" => "Hard",
        _ => "Normal",
    }
}

/// `playerWrap`. `Select_Object`, `Retreat` and
/// `Release_Credits_For_Tactical` do nothing in a space battle, which has no selection by script, no retreat to ask
/// and no sessions of credits.
fn player_wrap<W: Battle>(shared: &SharedRef<W>, key: PlayerKey) -> HostValue {
    let weak = Rc::downgrade(shared);
    let name = side(shared, key).map(|side| side.faction_name).unwrap_or_default();
    let boolean = HostValue::Boolean;
    HostObject::new(name)
        .marked(Mark::Player(key))
        .method("Is_Valid", |_, _| one(HostValue::Boolean(true)))
        .method("Get_Faction_Name", ask(&weak, key, |side| HostValue::Text(upper(side.faction_name.as_bytes()))))
        .method("Get_Name", ask(&weak, key, |side| HostValue::text(&side.name)))
        .method("Get_ID", ask(&weak, key, |side| HostValue::Number(side.id)))
        .method("Is_Human", ask(&weak, key, |side| HostValue::Boolean(side.human)))
        .method("Is_Neutral", ask(&weak, key, |side| HostValue::Boolean(side.neutral)))
        .method(
            "Is_Enemy",
            method(&weak, key, |shared, key, arguments| relation(shared, key, argument(arguments, 0), true)),
        )
        .method(
            "Is_Ally",
            method(&weak, key, |shared, key, arguments| relation(shared, key, argument(arguments, 0), false)),
        )
        .method("Get_Credits", ask(&weak, key, |side| HostValue::Number(side.credits)))
        .method("Select_Object", nothing)
        .method("Give_Money", method(&weak, key, give_money))
        .method("Get_Tech_Level", ask(&weak, key, |side| HostValue::Number(side.tech_level)))
        .method("Give_Random_Sliceable_Tech", method(&weak, key, crate::host_slice::random_sliceable_tech))
        .method("Release_Credits_For_Tactical", nothing)
        .method("Get_Difficulty", ask(&weak, key, |side| HostValue::text(difficulty(&side.difficulty))))
        .method("Get_Space_Station", method(&weak, key, station))
        .method("Get_Enemy", method(&weak, key, enemy))
        .method("Retreat", move |_, _| one(boolean(false)))
        .method(
            "Make_Ally",
            method(&weak, key, |shared, key, arguments| relate(shared, key, argument(arguments, 0), true)),
        )
        .method(
            "Make_Enemy",
            method(&weak, key, |shared, key, arguments| relate(shared, key, argument(arguments, 0), false)),
        )
        .method("Disable_Bombing_Run", nothing)
        .method("Disable_Orbital_Bombardment", nothing)
        .method("Remove_Orbital_Bombardment", nothing)
        .method("Enable_As_Actor", nothing)
        .method("Set_Black_Market_Tutorial", nothing)
        .method("Set_Sabotage_Tutorial", nothing)
        .method(
            "Lock_Tech",
            method(&weak, key, |shared, key, arguments| lock(shared, key, argument(arguments, 0), true)),
        )
        .method(
            "Unlock_Tech",
            method(&weak, key, |shared, key, arguments| lock(shared, key, argument(arguments, 0), false)),
        )
        .absent("Player")
        .into_value()
}

/// `Get_Space_Station`: the live station of a battle player's team.
fn station<W: Battle>(shared: &SharedRef<W>, key: PlayerKey, _: &[HostValue]) -> Returned {
    let PlayerKey::Battle(id) = key else { return Ok(Vec::new()) };
    let station = shared.world.borrow().station(id);
    give(station.map(|station| crate::host_units::thing_object(shared, station)))
}

/// `Is_Enemy` (neither neutral, on other teams) and `Is_Ally` (on one team) of another player.
fn relation<W: Battle>(shared: &SharedRef<W>, key: PlayerKey, other: &HostValue, enemy: bool) -> Returned {
    let (Some(mine), Some(theirs)) = (side(shared, key), player_of(other).and_then(|other| side(shared, other))) else {
        return one(HostValue::Boolean(false));
    };
    let answer =
        if enemy { !theirs.neutral && !mine.neutral && theirs.team != mine.team } else { theirs.team == mine.team };
    one(HostValue::Boolean(answer))
}

/// `Give_Money`: `+amount || 0`, a gift multiplied by the player's adjustment where the setup gives one.
fn give_money<W: Battle>(shared: &SharedRef<W>, key: PlayerKey, arguments: &[HostValue]) -> Returned {
    let amount = js_number(argument(arguments, 0));
    let amount = if amount.is_nan() { 0.0 } else { amount };
    let Some(mine) = side(shared, key) else { return Ok(Vec::new()) };
    let given = match mine.credit_adjust {
        Some(credit) if amount > 0.0 => amount * credit,
        _ => amount,
    };
    match key {
        PlayerKey::Battle(id) => shared.world.borrow_mut().set_credits(id, mine.credits + given),
        PlayerKey::Campaign(place) => {
            if let Some(player) = shared.state.borrow_mut().campaign_players.get_mut(place) {
                player.credits += given;
            }
        }
    }
    Ok(Vec::new())
}

/// `Get_Enemy`: the first of the battle's players on another team, where neither is neutral.
fn enemy<W: Battle>(shared: &SharedRef<W>, key: PlayerKey, _: &[HostValue]) -> Returned {
    let Some(mine) = side(shared, key) else { return Ok(Vec::new()) };
    let ids = shared.world.borrow().player_ids();
    let foe = ids.into_iter().map(PlayerKey::Battle).find(|&other| {
        side(shared, other)
            .is_some_and(|theirs| !theirs.neutral && !mine.neutral && other != key && theirs.team != mine.team)
    });
    give(foe.map(|foe| player_object(shared, foe)))
}

/// `relate`: a relation kept; between two of the battle's players, allies both ways joined on one team, and an
/// enemy on the player's team moved to a team of their own.
fn relate<W: Battle>(shared: &SharedRef<W>, key: PlayerKey, other: &HostValue, ally: bool) -> Returned {
    let Some(other) = player_of(other).filter(|&other| other != key) else { return Ok(Vec::new()) };
    shared.state.borrow_mut().player_states.entry(key).or_default().relations.insert(other, ally);
    let fighting = |key: PlayerKey| matches!(key, PlayerKey::Battle(id) if id >= 0);
    let (PlayerKey::Battle(mine), PlayerKey::Battle(theirs)) = (key, other) else { return Ok(Vec::new()) };
    if !fighting(key) || !fighting(other) {
        return Ok(Vec::new());
    }
    let back = shared.state.borrow().player_states.get(&other).and_then(|state| state.relations.get(&key).copied());
    let (Some(my_side), Some(their_side)) = (side(shared, key), side(shared, other)) else { return Ok(Vec::new()) };
    if ally && back == Some(true) && my_side.team != their_side.team {
        shared.world.borrow_mut().join_team(theirs, mine);
    } else if !ally && my_side.team == their_side.team {
        shared.world.borrow_mut().leave_team(theirs);
    }
    Ok(Vec::new())
}

/// `Lock_Tech` and `Unlock_Tech`: a type locked to the player and no longer unlocked, or the other way round.
fn lock<W: Battle>(shared: &SharedRef<W>, key: PlayerKey, value: &HostValue, locking: bool) -> Returned {
    let Some(kind) = (match mark_of(value) {
        Some(Mark::Type(kind)) => Some(*kind),
        _ => None,
    }) else {
        return Ok(Vec::new());
    };
    let mut state = shared.state.borrow_mut();
    let held = state.player_states.entry(key).or_default();
    if locking {
        held.unlocked.shift_remove(&kind);
    } else {
        held.unlocked.insert(kind);
    }
    let campaign_locked = &mut held.locked;
    match key {
        PlayerKey::Battle(id) => {
            drop(state);
            if let Some(locked) = shared.world.borrow_mut().locked_tech_mut(id) {
                if locking {
                    locked.insert(kind);
                } else {
                    locked.shift_remove(&kind);
                }
            }
        }
        PlayerKey::Campaign(_) => {
            if locking {
                campaign_locked.insert(kind);
            } else {
                campaign_locked.shift_remove(&kind);
            }
        }
    }
    Ok(Vec::new())
}
