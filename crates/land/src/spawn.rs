//! Spawning (`land.js`'s `spawn`): a company's squads, each member's place in them, and the units made, each with
//! what its type gives it ([`crate::member`]), then let out round the place asked ([`crate::unload`]).
//!
//! What the members' weapons, hardpoints, abilities, garrisons and upgrades give them comes with those slices; turrets, a crusher's reach and a stealth mesh with models. A member is made where the room builds its
//! model, which the room tells by the model's box.

use game::{Random, UnitNames};
use js::{max, min};
use xml::{Database, Object};

use crate::unit::{LandSquad, RosterEntry, SavedMember};
use crate::world::LandWorld;

/// A model's box, least corner and most, as the room's models give it.
pub type ModelBox = [[f64; 3]; 2];

/// What a spawn asks for: a type, where, facing which way, for which side; and a saved battle's members, where it
/// restores a squad.
#[derive(Debug, Clone, Copy)]
pub struct SpawnAsk<'a> {
    pub type_name: &'a str,
    pub x: f64,
    pub y: f64,
    pub heading: f64,
    pub side: i32,
    pub saved: Option<&'a [SavedMember]>,
}

/// What the room lends a spawn: the names dealt, its random stream, and the box of a model it builds, by the model's
/// file name, none where it builds none.
pub struct Making<'a> {
    pub names: Option<&'a mut UnitNames>,
    pub random: &'a Random,
    pub model_box: &'a dyn Fn(&str) -> Option<ModelBox>,
}

impl std::fmt::Debug for Making<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Making")
            .field("names", &self.names)
            .field("random", &self.random)
            .finish_non_exhaustive()
    }
}

/// Where a member goes: its squad, its place there and how many share its row's squad (`slots`).
#[derive(Debug, Clone, Copy)]
struct Slot {
    group: usize,
    at: f64,
    in_group: f64,
}

/// Whether a text holds a word in any case.
pub(crate) fn holds(text: &str, word: &str) -> bool {
    text.as_bytes().windows(word.len()).any(|window| window.eq_ignore_ascii_case(word.as_bytes()))
}

/// Whether a text holds a word in any case, standing alone (`/\bword\b/i`).
pub(crate) fn holds_word(text: &str, word: &str) -> bool {
    let bytes = text.as_bytes();
    let part_of_word = |at: usize| bytes.get(at).is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_');
    (0..=bytes.len().saturating_sub(word.len())).any(|start| {
        bytes.len() >= word.len()
            && bytes[start..start + word.len()].eq_ignore_ascii_case(word.as_bytes())
            && (start == 0 || !part_of_word(start - 1))
            && !part_of_word(start + word.len())
    })
}

/// Its land and other behaviours, in one text.
pub(crate) fn behaviour(object: &Object<'_>) -> String {
    format!("{} {}", object.str("LandBehavior"), object.str("Behavior"))
}

/// A member run by its script that nobody selects, made in a squad of its own in a mixed company (`stand`).
fn stands_alone(object: &Object<'_>) -> bool {
    !object.str("Lua_Script").is_empty() && !holds_word(&behaviour(object), "SELECTABLE")
}

impl LandWorld {
    /// Makes a company of a type, or one squad of it, and lets it out round the place asked (`spawn`): its squads'
    /// number, else the first made's, or none for a type not in the database. A company's first member carries the
    /// bonuses of its types that none of its members is. A squad none of whose members was made
    /// is not in the world.
    pub fn spawn(&mut self, database: &Database, making: &mut Making<'_>, asked: &SpawnAsk<'_>) -> Option<u32> {
        let object = database.object_type(asked.type_name)?;
        let mut kinds: Vec<Object<'_>> = if object.has("Company_Units") {
            object.list("Company_Units").into_iter().filter_map(|name| database.object_type(name)).collect()
        } else {
            vec![object]
        };
        let riders: Vec<Option<Object<'_>>>;
        if let Some(saved) = asked.saved {
            let kept: Vec<&SavedMember> =
                saved.iter().filter(|member| database.object_type(&member.object_type).is_some()).collect();
            kinds = kept.iter().filter_map(|member| database.object_type(&member.object_type)).collect();
            riders = kept
                .iter()
                .map(|member| member.rider.as_deref().filter(|rider| !rider.is_empty()))
                .map(|rider| rider.and_then(|rider| database.object_type(rider)))
                .collect();
        } else {
            let body = |kind: &Object<'_>| database.object_type(js::trim(kind.str("Unique_Ground_Unit")));
            riders = kinds.iter().map(|kind| body(kind).map(|_| *kind)).collect();
            kinds = kinds.iter().map(|kind| body(kind).unwrap_or(*kind)).collect();
        }
        let mixed = kinds.iter().any(|kind| kind.place() != kinds[0].place());
        let alone: Vec<bool> = kinds.iter().map(|kind| asked.saved.is_none() && mixed && stands_alone(kind)).collect();
        let pack = alone.iter().filter(|alone| !**alone).count() as f64;
        let most = if asked.saved.is_some() { 0.0 } else { object.num("Max_Squad_Size").unwrap_or(0.0) };
        let per = if most > 0.0 { most } else { max(1.0, pack) };
        let packs = if pack > 0.0 { (pack / per).ceil() } else { 0.0 };
        let groups = max(1.0, packs + (kinds.len() as f64 - pack)) as usize;
        let company = self.next_company();
        let mut squads: Vec<LandSquad> = (0..groups)
            .map(|_| {
                let mut squad = self.make_squad(object.place(), asked.side);
                (squad.company, squad.forming) = (Some(company), true);
                squad
            })
            .collect();
        let (mut packed, mut lone) = (0.0, 0);
        let slots: Vec<Slot> = alone
            .iter()
            .map(|&alone| {
                if alone {
                    lone += 1;
                    return Slot { group: packs as usize + lone - 1, at: 0.0, in_group: 1.0 };
                }
                let group = (packed / per).floor();
                let slot = Slot { group: group as usize, at: packed % per, in_group: min(per, pack - group * per) };
                packed += 1.0;
                slot
            })
            .collect();
        for slot in &slots {
            squads[slot.group].expected += 1;
        }
        let foot = kinds.first().is_some_and(|kind| holds(kind.str("MovementClass"), "infantry"));
        let gap = if foot { 14.0 } else { 55.0 };
        let layout = Layout { gap, columns: if foot { 3.0 } else { per }, apart: if foot { gap * 4.5 } else { 60.0 } };
        for (index, kind) in kinds.iter().enumerate() {
            let slot = slots[index];
            let place = layout.place(asked, slot, groups);
            let saved = asked.saved.and_then(|saved| saved.get(index));
            let member = Member { kind, rider: riders[index].map(|rider| rider.place()), place, saved };
            self.make_member(database, making, &mut squads[slot.group], &member);
        }
        let made: Vec<u32> = squads.iter().filter(|squad| !squad.members.is_empty()).map(|squad| squad.id).collect();
        for squad in &mut squads {
            if squad.members.is_empty() {
                continue;
            }
            let full =
                squad.members.iter().filter_map(|&id| self.unit(id)).fold(0.0, |sum, unit| sum + unit.max_health);
            squad.full = max(squad.full, full);
            squad.mates.clone_from(&made);
            squad.roster = squad
                .members
                .iter()
                .filter_map(|&id| self.unit(id))
                .map(|unit| RosterEntry { object_type: unit.object_type, rider: unit.rider, offset: unit.offset })
                .collect();
        }
        let first = made.first().copied().unwrap_or(squads[0].id);
        let host = squads.iter().find_map(|squad| squad.members.first().copied());
        let mut kinds_made = Vec::new();
        for unit in squads.iter().flat_map(|squad| &squad.members).filter_map(|&id| self.unit(id)) {
            kinds_made.push(unit.object_type);
            kinds_made.extend(unit.rider);
        }
        for mut squad in squads {
            squad.forming = false;
            if !squad.members.is_empty() {
                self.squads.push(squad);
            }
        }
        if object.has("Company_Units")
            && let Some(host) = host
        {
            self.carry_bonuses(database, &object, Some(host), &kinds_made, None);
        }
        if asked.saved.is_none() {
            self.unload_grid(database, &made, asked.x, asked.y, asked.heading);
        }
        Some(first)
    }
}

/// How a company's members stand round the place asked: the gap between them, the columns of a squad and the space
/// between squads.
struct Layout {
    gap: f64,
    columns: f64,
    apart: f64,
}

impl Layout {
    /// A member's place in its squad's formation, and where that puts it.
    fn place(&self, asked: &SpawnAsk<'_>, slot: Slot, groups: usize) -> Placed {
        let across = (slot.group as f64 - (groups as f64 - 1.0) / 2.0) * self.apart;
        let offset = [
            -(slot.at / self.columns).floor() * self.gap,
            (slot.at % self.columns - (min(self.columns, slot.in_group) - 1.0) / 2.0) * self.gap,
        ];
        let (cosine, sine) = (libm::cos(asked.heading), libm::sin(asked.heading));
        Placed {
            offset,
            x: asked.x + cosine * offset[0] - sine * (offset[1] + across),
            y: asked.y + sine * offset[0] + cosine * (offset[1] + across),
            heading: asked.heading,
            side: asked.side,
        }
    }
}

/// Where a member is first put.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placed {
    pub offset: [f64; 2],
    pub x: f64,
    pub y: f64,
    pub heading: f64,
    pub side: i32,
}

/// A member to make: its type, its rider, where it goes and what a save kept of it.
pub(crate) struct Member<'a, 'database> {
    pub kind: &'a Object<'database>,
    pub rider: Option<usize>,
    pub place: Placed,
    pub saved: Option<&'a SavedMember>,
}
