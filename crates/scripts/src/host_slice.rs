//! A player's `Give_Random_Sliceable_Tech` (`scripts.js`'s `randomSliceableTech`): a type their faction may have
//! sliced, drawn by the cheapness of slicing it, unlocked for them; or, where one is left, their technology raised.
//! A campaign's galaxy, which the reference also raises, comes with a campaign's battle.

use crate::engine::Returned;
use crate::host::{Battle, SharedRef};
use crate::host_object::give;
use crate::host_players::PlayerKey;
use crate::host_types::type_wrap;
use crate::require::upper;
use crate::value::HostValue;

/// The highest technology level, where no campaign's galaxy gives the player's (`maxTech`).
const MOST_TECH: f64 = 5.0;
/// What raising a battle's player's level raises, as the reference's `techLevel` has no setter.
const NO_SETTER: &[u8] = b"Cannot set property techLevel of #<Player> which has only a getter";

fn single(number: f64) -> f64 {
    f64::from(number as f32)
}

/// Whether a type may be sliced for a faction: locked at first, open to the slicer, of the faction.
fn sliceable(object: &xml::Object<'_>, faction: &[u8]) -> bool {
    object.bool("Build_Initially_Locked").unwrap_or(false)
        && object.bool("Build_Can_Be_Unlocked_By_Slicer").unwrap_or(false)
        && object.list("Affiliation").iter().any(|name| upper(name.as_bytes()) == faction)
}

fn level<W: Battle>(shared: &SharedRef<W>, key: PlayerKey) -> f64 {
    let level = match key {
        PlayerKey::Battle(id) => shared.world.borrow().player(id).map_or(0.0, |player| player.tech_level),
        PlayerKey::Campaign(place) => {
            shared.state.borrow().campaign_players.get(place).map_or(0.0, |player| player.tech_level)
        }
    };
    if level.is_nan() { 0.0 } else { level }
}

fn unlocked<W: Battle>(shared: &SharedRef<W>, key: PlayerKey, kind: usize) -> bool {
    shared.state.borrow().player_states.get(&key).is_some_and(|state| state.unlocked.contains(&kind))
}

fn unlock<W: Battle>(shared: &SharedRef<W>, key: PlayerKey, kind: usize) {
    shared.state.borrow_mut().player_states.entry(key).or_default().unlocked.insert(kind);
}

/// `raise`: the player's level set between 0 and the highest, and every type of a lower level unlocked.
fn raise<W: Battle>(shared: &SharedRef<W>, key: PlayerKey, faction: &[u8], to: f64) -> Result<(), Vec<u8>> {
    let PlayerKey::Campaign(place) = key else { return Err(NO_SETTER.to_vec()) };
    let raised = js::max(0.0, js::min(MOST_TECH, to));
    if let Some(player) = shared.state.borrow_mut().campaign_players.get_mut(place) {
        player.tech_level = raised;
    }
    let below: Vec<usize> = {
        let world = shared.world.borrow();
        let Some(database) = world.database() else { return Ok(()) };
        database
            .types
            .iter()
            .filter(|object| sliceable(object, faction) && object.num("Tech_Level").unwrap_or(0.0) < raised)
            .map(|object| object.place())
            .collect()
    };
    for kind in below {
        if !unlocked(shared, key, kind) {
            unlock(shared, key, kind);
        }
    }
    Ok(())
}

pub(crate) fn random_sliceable_tech<W: Battle>(shared: &SharedRef<W>, key: PlayerKey, _: &[HostValue]) -> Returned {
    let faction = match key {
        PlayerKey::Battle(id) => shared.world.borrow().player(id).map(|player| player.faction_name),
        PlayerKey::Campaign(place) => {
            shared.state.borrow().campaign_players.get(place).map(|player| player.faction_name.clone())
        }
    };
    let Some(faction) = faction.map(|faction| upper(faction.as_bytes())) else { return Ok(Vec::new()) };
    loop {
        let tech = level(shared, key);
        let candidates: Vec<(usize, f64)> = {
            let world = shared.world.borrow();
            let Some(database) = world.database() else { return Ok(Vec::new()) };
            let found = database
                .types
                .iter()
                .filter(|object| sliceable(object, &faction) && object.num("Tech_Level").unwrap_or(0.0) <= tech);
            found
                .map(|object| (object.place(), single(1.0 / object.num("Slice_Cost_Credits").unwrap_or(0.0))))
                .collect()
        };
        let mut rows = Vec::new();
        let mut total = 0.0;
        for (kind, weight) in candidates {
            if unlocked(shared, key, kind) || weight.is_nan() || weight <= 0.0 {
                continue;
            }
            total = single(total + weight);
            rows.push((kind, total));
        }
        if rows.is_empty() {
            if tech != 0.0 || MOST_TECH <= 0.0 {
                return Ok(Vec::new());
            }
            raise(shared, key, &faction, 1.0)?;
            continue;
        }
        let drawn = shared.world.borrow_mut().draw();
        let at = single(total * single((drawn * 32768.0).floor() / 32767.0));
        let pick = rows.iter().find(|(_, reach)| at <= *reach).or(rows.last()).map_or(0, |(kind, _)| *kind);
        if rows.len() == 1 {
            if tech < MOST_TECH {
                raise(shared, key, &faction, tech + 1.0)?;
            }
        } else {
            unlock(shared, key, pick);
        }
        return give(Some(type_wrap(shared, pick)));
    }
}
