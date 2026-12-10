//! What may be built where (`sim.js`'s `buildCost`, `buildTime`, `isUpgradeType`, `ownedCount`, `holdQueues`,
//! `withQueues`, `queuedCount`, `queuesOf`, `buildOptions`, `cantBuild`, `companyCount`, `queuedPop` and
//! `buildersOf`): a player's builders, what each offers them, and why a type cannot be built. A campaign battle's
//! hold on what may be built (`spacefleet.js`'s `buildGate`) comes with it.

use game::RuleMode;
use indexmap::IndexMap;
use tactical::{pad_cost, tactical_cost};
use xml::{Database, Object};

use crate::unit_type::{build_list_for, company_space_units, is_company_type, number_or, space_pop, text_or};
use crate::world::World;

/// One thing waiting in a build queue: its type, the seconds it takes and has left, and the player it is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Queued {
    pub kind: usize,
    pub total: f64,
    pub left: f64,
    pub player: i32,
}

/// A building rising on a pad (`construction`): the seconds it has left and takes, and the type it becomes, where any.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Construction {
    pub left: f64,
    pub total: f64,
    pub result: Option<usize>,
}

/// What a unit builds and is built as.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Building {
    /// Its build queues by name, the player's number and the queue's, in the order first used (`buildQueues`).
    pub queues: IndexMap<String, Vec<Queued>>,
    /// Its own building, where it rises on a pad (`construction`).
    pub construction: Option<Construction>,
    /// What stands on it, unit or squadron by number, where it is a pad (`padChild`); the pad it was raised on
    /// (`padOf`); and whether scripts lock it (`padLocked`).
    pub pad_child: Option<u32>,
    pub pad_of: Option<u32>,
    pub pad_locked: bool,
    /// The station raised in its place by an upgrade, which took its queues: the reference hands over the queues
    /// themselves, which its turn goes on through.
    pub replaced_by: Option<u32>,
}

/// Why a type cannot be built, as the reference words it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unbuildable {
    NotYours,
    Locked,
    NotAvailable,
    AlreadyResearched,
    InProgress,
    AllyResearching,
    /// What is still needed, by its text's key, else its name: the words in the player's language are the client's.
    Requires(String),
    LimitReached,
    PopulationCap,
    QueueFull,
    NoCredits,
}

impl Unbuildable {
    /// The reference's words for it, but what is still needed, which is named by its key.
    #[must_use]
    pub fn words(&self) -> String {
        match self {
            Self::NotYours => "Not under your control".to_owned(),
            Self::Locked => "Locked".to_owned(),
            Self::NotAvailable => "Not available".to_owned(),
            Self::AlreadyResearched => "Already researched".to_owned(),
            Self::InProgress => "In progress".to_owned(),
            Self::AllyResearching => "Already being researched by an ally".to_owned(),
            Self::Requires(key) => format!("Requires {key}"),
            Self::LimitReached => "Limit reached".to_owned(),
            Self::PopulationCap => "Population cap reached".to_owned(),
            Self::QueueFull => "Build queue full".to_owned(),
            Self::NoCredits => "Not enough credits".to_owned(),
        }
    }
}

/// What a type costs a faction to build (`buildCost`): what the tactical rules ask of a type priced for battles, by
/// its pad's price where a faction is named, else its credits.
#[must_use]
pub fn build_cost(mode: RuleMode, database: &Database, kind: &Object<'_>, faction: &str) -> f64 {
    if !(kind.has("Tactical_Build_Cost_Multiplayer") || kind.has("Tactical_Build_Cost_Campaign")) {
        number_or(kind, "Build_Cost_Credits", 0.0)
    } else if faction.is_empty() {
        tactical_cost(mode, kind)
    } else {
        pad_cost(mode, database, kind, faction)
    }
}

/// The seconds a type takes to build (`buildTime`): its tactical time, else its time, else 10.
#[must_use]
pub fn build_time(kind: &Object<'_>) -> f64 {
    number_or(kind, "Tactical_Build_Time_Seconds", number_or(kind, "Build_Time_Seconds", 10.0))
}

/// Whether a type is an upgrade (`isUpgradeType`).
#[must_use]
pub fn is_upgrade_type(kind: &Object<'_>) -> bool {
    kind.tag().to_lowercase() == "upgradeobject"
}

/// Whether two names are the same in capitals.
fn same_upper(left: &str, right: &str) -> bool {
    left.chars().flat_map(char::to_uppercase).eq(right.chars().flat_map(char::to_uppercase))
}

impl World {
    /// How many a player has of a type, by its name in any case (`ownedCount`): their live units but fighters, and
    /// their team's stations, of the type, and their live squadrons of it or leading its team.
    #[must_use]
    pub fn owned_count(&self, database: &Database, player: i32, name: &str) -> usize {
        let team = self.player(player).map(|owner| owner.team);
        let named = |kind: usize| database.types.at(kind).is_some_and(|kind| same_upper(kind.name(), name));
        let units = self.units.iter().filter(|unit| {
            !unit.dead
                && unit.wing.is_none()
                && (unit.player == player
                    || (unit.is_station && self.player(unit.player).map(|owner| owner.team) == team))
                && named(unit.kind)
        });
        let squads = self.squads.iter().filter(|squad| {
            !squad.dead && squad.player == player && (named(squad.kind) || squad.team_of.is_some_and(named))
        });
        units.count() + squads.count()
    }

    /// Keeps a unit among those holding build queues (`holdQueues`), in the order first kept.
    pub(crate) fn hold_queues(&mut self, id: u32) {
        self.queue_holders.insert(id);
    }

    /// The place of the unit whose queues are a builder's (`buildQueues`): its own, or, for a station an upgrade
    /// replaced, those of the one raised in its place, to which the reference hands the very queues, so that what is
    /// built, asked or cancelled through the old station reaches them.
    pub(crate) fn queue_holder(&self, mut place: usize) -> usize {
        while let Some(next) = self.units[place].building.replaced_by.and_then(|id| self.place_of(id)) {
            place = next;
        }
        place
    }

    /// The places of the live units kept as holding build queues that hold any (`withQueues`); the dead and gone are
    /// let go as they are passed.
    pub(crate) fn with_queues(&mut self) -> Vec<usize> {
        let mut places = Vec::new();
        let mut index = 0;
        while let Some(&id) = self.queue_holders.get_index(index) {
            match self.place_of(id).filter(|&place| !self.units[place].dead) {
                None => {
                    self.queue_holders.shift_remove_index(index);
                }
                Some(place) => {
                    if !self.units[place].building.queues.is_empty() {
                        places.push(place);
                    }
                    index += 1;
                }
            }
        }
        places
    }

    /// How many of a type wait in the build queues of a player's team (`queuedCount`): for the player, or for anyone
    /// on the team.
    pub fn queued_count(&mut self, player: i32, kind: usize, team_wide: bool) -> usize {
        let team = self.player(player).map(|owner| owner.team);
        let mut count = 0;
        for place in self.with_queues() {
            let unit = &self.units[place];
            if self.player(unit.player).map(|owner| owner.team) != team {
                continue;
            }
            let items = unit.building.queues.values().flatten();
            count += items.filter(|item| item.kind == kind && (team_wide || item.player == player)).count();
        }
        count
    }

    /// A builder's queues for a player (`queuesOf`), by name.
    #[must_use]
    pub fn queues_of(&self, builder: usize, player: i32) -> Vec<(&str, &[Queued])> {
        let prefix = format!("{player}:");
        let queues = self.units[self.queue_holder(builder)].building.queues.iter();
        let queues = queues.filter(|(name, _)| name.starts_with(&prefix));
        queues.map(|(name, queue)| (name.as_str(), queue.as_slice())).collect()
    }

    /// What a builder offers a player (`buildOptions`), by the types' places. A pad offers what its type builds for
    /// the faction of the player holding it while nothing stands on it; anything else, its own list to its player,
    /// and a station's or a community's to their team.
    #[must_use]
    pub fn build_options(&self, database: &Database, builder: usize, player: i32) -> Vec<usize> {
        let unit = &self.units[builder];
        let Some(kind) = database.types.at(unit.kind) else { return Vec::new() };
        if !unit.is_pad {
            let team = |player: i32| self.player(player).map(|owner| owner.team);
            let shared = unit.is_station || kind.bool("Is_Community_Property") == Some(true);
            let offered = unit.player == player || (shared && team(unit.player) == team(player));
            return if offered { unit.build_list.clone() } else { Vec::new() };
        }
        if unit.pad_owner != Some(player) || unit.building.pad_child.is_some() {
            return Vec::new();
        }
        let Some(owner) = self.player(player) else { return Vec::new() };
        build_list_for(database, &kind, &owner.faction_name, self.rules).iter().map(Object::place).collect()
    }

    /// The player a builder builds for (`cantBuild`'s): the one given, else the pad's holder or its own player.
    pub(crate) fn builder_player(&self, builder: usize, player: Option<i32>) -> Option<i32> {
        let unit = &self.units[builder];
        let player = player.or(if unit.is_pad { unit.pad_owner } else { Some(unit.player) });
        player.filter(|&player| self.player(player).is_some())
    }

    /// Why a player cannot build a type at a builder (`cantBuild`), none where they can: theirs by default as
    /// [`World::builder_player`] finds them. The builder must not be locked and must offer it; an upgrade must not be
    /// held or queued on their team; what it requires must be held or owned; no limit on what stands or was ever bought
    /// may be reached, by them or their team; a unit must fit in their population with what they queue; it must not
    /// be locked to them; a human's queue at a builder must have room; and they must afford it.
    pub fn cant_build(
        &mut self,
        database: &Database,
        builder: usize,
        kind: usize,
        player: Option<i32>,
    ) -> Option<Unbuildable> {
        let Some(player) = self.builder_player(builder, player) else { return Some(Unbuildable::NotYours) };
        if self.units[builder].building.pad_locked {
            return Some(Unbuildable::Locked);
        }
        let object = database.types.at(kind).filter(|_| self.build_options(database, builder, player).contains(&kind));
        let Some(object) = object else { return Some(Unbuildable::NotAvailable) };
        let team = self.player(player).map_or(-1, |owner| owner.team);
        let held = |world: &Self, name: &str| world.team(team).is_some_and(|team| team.upgrades.contains(name));
        let upgrade = is_upgrade_type(&object);
        if upgrade {
            if held(self, &object.name().to_uppercase()) {
                return Some(Unbuildable::AlreadyResearched);
            }
            if self.queued_count(player, kind, true) > 0 {
                let own = self.queued_count(player, kind, false) > 0;
                return Some(if own { Unbuildable::InProgress } else { Unbuildable::AllyResearching });
            }
        }
        for required in object.list("Tactical_Build_Prerequisites") {
            let found = database.object_type(required);
            let met = match found.filter(is_upgrade_type) {
                Some(_) => held(self, &required.to_uppercase()),
                None => self.owned_count(database, player, required) > 0,
            };
            if !met {
                let key = found.map(|found| found.str("Text_ID")).filter(|key| !key.is_empty()).unwrap_or(required);
                return Some(Unbuildable::Requires(key.to_owned()));
            }
        }
        if self.limit_reached(database, player, &object) {
            return Some(Unbuildable::LimitReached);
        }
        let owner = self.player(player)?;
        let (pop, have, cap) = (space_pop(&object), owner.pop, owner.pop_cap);
        if !upgrade && pop > 0.0 && have + pop + self.queued_pop(database, player) > cap {
            return Some(Unbuildable::PopulationCap);
        }
        let owner = self.player(player)?;
        if owner.locked_tech.contains(&kind) {
            return Some(Unbuildable::NotAvailable);
        }
        let unit = &self.units[builder];
        if owner.human && !unit.is_pad {
            let name = format!("{player}:{}", text_or(&object, "Tactical_Production_Queue", "Tactical_Units"));
            let most = number_or(&database.constants(), "Max_Build_Queue", 5.0);
            let queues = &self.units[self.queue_holder(builder)].building.queues;
            if queues.get(&name).is_some_and(|queue| queue.len() as f64 >= most) {
                return Some(Unbuildable::QueueFull);
            }
        }
        if owner.credits < build_cost(self.rules, database, &object, &owner.faction_name) {
            return Some(Unbuildable::NoCredits);
        }
        None
    }

    /// Whether a limit on a type is reached (`cantBuild`'s): what stands of it, owned, queued, in companies or waiting,
    /// for the player or their whole team, or what was ever bought, by either, where the type sets such a limit.
    fn limit_reached(&mut self, database: &Database, player: i32, object: &Object<'_>) -> bool {
        let limit = |key: &str| number_or(object, key, 0.0);
        let kind = object.place();
        let team = self.player(player).and_then(|owner| self.team(owner.team)).map(|team| team.players.clone());
        let team = team.unwrap_or_else(|| vec![player]);
        let ever = |world: &Self, player: i32| {
            world.player(player).and_then(|owner| owner.ever_bought.get(&kind).copied()).unwrap_or(0.0)
        };
        let most = limit("Build_Limit_Current_Per_Player");
        if most > 0.0 && self.standing(database, player, object) >= most {
            return true;
        }
        let most = limit("Build_Limit_Current_For_All_Allies");
        if most > 0.0 && team.iter().map(|&ally| self.standing(database, ally, object)).sum::<f64>() >= most {
            return true;
        }
        let most = limit("Build_Limit_Lifetime_Per_Player");
        if most > 0.0 && ever(self, player) >= most {
            return true;
        }
        let most = limit("Build_Limit_Lifetime_For_All_Allies");
        most > 0.0 && team.iter().map(|&ally| ever(self, ally)).sum::<f64>() >= most
    }

    /// What stands of a type for a player (`cantBuild`'s `standing`): owned, queued for them, in their companies and
    /// waiting to come in.
    fn standing(&mut self, database: &Database, player: i32, object: &Object<'_>) -> f64 {
        let kind = object.place();
        let owned = self.owned_count(database, player, object.name());
        let queued = self.queued_count(player, kind, false);
        let in_companies = self.company_count(database, player, object);
        let waiting =
            self.player(player).map_or(0, |owner| owner.reinforcements.iter().filter(|&&wait| wait == kind).count());
        (owned + queued + in_companies + waiting) as f64
    }

    /// How many a player has of a company's space units (`companyCount`), 0 for a type that is no company.
    #[must_use]
    pub fn company_count(&self, database: &Database, player: i32, object: &Object<'_>) -> usize {
        if !is_company_type(object) {
            return 0;
        }
        company_space_units(database, object).iter().map(|unit| self.owned_count(database, player, unit.name())).sum()
    }

    /// The population a player's units waiting in their team's build queues will take (`queuedPop`).
    pub fn queued_pop(&mut self, database: &Database, player: i32) -> f64 {
        let team = self.player(player).map(|owner| owner.team);
        let mut pop = 0.0;
        for place in self.with_queues() {
            let unit = &self.units[place];
            if self.player(unit.player).map(|owner| owner.team) != team {
                continue;
            }
            for item in unit.building.queues.values().flatten().filter(|item| item.player == player) {
                if let Some(kind) = database.types.at(item.kind).filter(|kind| !is_upgrade_type(kind)) {
                    pop += space_pop(&kind);
                }
            }
        }
        pop
    }

    /// The units a player may build at (`buildersOf`), by number: live, no pad nor rising on one, with a list to build;
    /// theirs, their team's station, or their team's community property.
    #[must_use]
    pub fn builders_of(&self, database: &Database, player: i32) -> Vec<u32> {
        let team = self.player(player).map(|owner| owner.team);
        let station = team.and_then(|team| self.team(team)).and_then(|team| team.station);
        let builds = |unit: &&crate::Unit| {
            let community = || {
                self.player(unit.player).map(|owner| owner.team) == team
                    && database.types.at(unit.kind).is_some_and(|kind| kind.bool("Is_Community_Property") == Some(true))
            };
            !unit.dead
                && !unit.is_pad
                && unit.building.construction.is_none()
                && !unit.build_list.is_empty()
                && (unit.player == player || Some(unit.id) == station || community())
        };
        self.units.iter().filter(builds).map(|unit| unit.id).collect()
    }
}
