//! Capture points (`sim.js`'s `updateCapture`): a point goes to the one team whose units stand in its reach, once
//! they have stood there its transition time, and back to nobody where its holder's units leave or others come.

use xml::Database;

use crate::events::Event;
use crate::unit_type::{build_list_for, number_or};
use crate::world::World;

impl World {
    /// A capture point's turn (`updateCapture`). Its holder is the player holding it, for a build pad, else its own
    /// player unless neutral; a held point cannot be taken before the battle's countdown has passed. The units that
    /// count stand within its reach in three dimensions, live, out of hyperspace, not pads, not neutral, of a faction
    /// it lets take it and of a type that influences capture points. A held point is kept while only its holder's team
    /// stands, and a held capture point, as against a build pad, with none either; one not held goes to the one team
    /// that stands. Progress towards where it goes builds by the turn, and falls while it stays as it is. The units
    /// looked at are those the unit grid finds near it ([`World::near`]). A pad with something standing on it is not
    /// taken.
    pub(crate) fn capture(&mut self, database: &Database, place: usize, dt: f64) {
        let pad = &self.units[place];
        let Some(capture) = pad.capture.filter(|_| pad.building.pad_child.is_none()) else { return };
        let Some(kind) = database.types.at(pad.kind) else { return };
        let owner = if pad.is_pad { pad.pad_owner } else { Some(pad.player).filter(|&player| player >= 0) };
        let countdown = number_or(&database.constants(), "Space_Capture_Allowed_Countdown_Seconds", 30.0);
        if owner.is_some() && self.time < countdown {
            return;
        }
        let split = |character: char| character == ',' || js::is_space(character);
        let affiliation: Vec<String> =
            kind.str("Affiliation").split(split).filter(|name| !name.is_empty()).map(str::to_uppercase).collect();
        let team_of = |player: i32| self.player(player).map(|player| player.team);
        let owner_team = owner.and_then(team_of);
        let reach = capture.radius * capture.radius;
        let height = |z: f64| if z.is_nan() { 0.0 } else { z };
        let (mut side, mut mixed, mut kept) = (None, false, !pad.is_pad);
        for other in self.near(pad.x, pad.y, capture.radius).into_iter().map(|place| &self.units[place]) {
            if other.id == pad.id || other.dead || other.hyper.is_some() || other.is_pad || other.player < 0 {
                continue;
            }
            let influences =
                database.types.at(other.kind).is_none_or(|kind| kind.bool("Influences_Capture_Point").unwrap_or(true));
            if !influences {
                continue;
            }
            let (dx, dy, dz) = (other.x - pad.x, other.y - pad.y, height(other.z) - height(pad.z));
            if dx * dx + dy * dy + dz * dz > reach {
                continue;
            }
            let Some(player) = self.player(other.player) else { continue };
            if !affiliation.is_empty() && !affiliation.contains(&player.faction_name.to_uppercase()) {
                continue;
            }
            if owner.is_some() {
                if Some(player.team) != owner_team {
                    mixed = true;
                    break;
                }
                kept = true;
                continue;
            }
            match side {
                None => side = Some((player.id, player.team)),
                Some((_, team)) if team != player.team => {
                    mixed = true;
                    break;
                }
                Some(_) => {}
            }
        }
        let toward = match owner {
            Some(_) if mixed || !kept => None,
            Some(_) => owner,
            None if mixed => None,
            None => side.map(|(player, _)| player),
        };
        let rules = self.rules;
        let faction = toward.and_then(|toward| self.player(toward)).map(|player| player.faction_name.clone());
        let pad = &mut self.units[place];
        let Some(capture) = &mut pad.capture else { return };
        if toward == owner {
            if capture.progress > 0.0 {
                capture.progress = js::max(0.0, capture.progress - dt);
            }
            if capture.progress <= 0.0 {
                capture.by = owner;
            }
            return;
        }
        capture.by = toward;
        capture.progress += dt;
        if capture.progress < capture.time {
            return;
        }
        capture.progress = 0.0;
        if pad.is_pad {
            pad.pad_owner = toward;
        } else {
            pad.player = toward.unwrap_or(-1);
            let built = faction.map(|faction| build_list_for(database, &kind, &faction, rules));
            pad.build_list = built.unwrap_or_default().iter().map(xml::Object::place).collect();
            pad.building.queues.clear();
        }
        let id = pad.id;
        match (toward, owner) {
            (Some(player), _) => {
                pad.pad_owner = Some(player);
                self.events.push(Event::Captured { pad: id, player });
            }
            (None, Some(player)) => self.events.push(Event::Neutralised { pad: id, player }),
            (None, None) => {}
        }
    }
}
