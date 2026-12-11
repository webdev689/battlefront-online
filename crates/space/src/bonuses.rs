//! The bonuses units give each other (`sim.js`'s `bonusSource`, `takeBonuses`, `giveBonus`, `refreshBonuses` and
//! `tickBonuses`): each source of bonuses a type offers ([`tactical::bonus_sources`]) gives its combat modifiers to the
//! units it fits while its holder lives. Units of one type and owner hold their sources together, as a group; a unit
//! alone takes its own kind's bonus only where the ability applies to itself. A squadron holds its type's, as its
//! fighters hold theirs, and the last unit or squadron a company makes carries the company's. The bonuses a
//! reinforcement carries in come with their slice.

use indexmap::IndexSet;
use tactical::{BonusSource, SPACE, bonus_sources};
use xml::{Database, Object};

use crate::unit_parts::ModSource;
use crate::world::World;

/// The reference's limits past which a holder forgets the dead among the units it gave to.
const GROUP_GIVEN: usize = 4096;
const HOST_GIVEN: usize = 512;

/// Whose a bonus is, as its key names it: a group's of one type and owner, one unit's, or a player's that no unit
/// holds, as an upgrade gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Giver {
    Group(i32),
    Host(u32),
    Upgrade(i32),
}

/// A holder of a type's bonus sources (`bonusHolders`' entries).
#[derive(Debug, Clone, PartialEq)]
pub struct BonusHolder {
    /// The type that offers them, by its place, and the player whose they are.
    pub kind: usize,
    pub owner: i32,
    /// The unit that holds them alone, if one does.
    pub host: Option<u32>,
    /// A group's units, in the order they came, the dead among them until the step forgets them; none for a holder
    /// that is not a group.
    pub hosts: Option<IndexSet<u32>>,
    /// Whether they give to a variant of a type they name, as an upgrade's do, and whether a unit carries them for
    /// a type it came with.
    pub alias: bool,
    pub carried: bool,
    /// The units they gave to, each once, where the holder keeps them: one without a host does not.
    pub given: Option<IndexSet<u32>>,
}

impl BonusHolder {
    /// The key a source gives its modifiers by (`keys`): the holder's, then the source's ability and its place
    /// among the type's sources.
    fn key(&self, source: &BonusSource<'_>, place: usize) -> ModSource {
        let giver = match (&self.hosts, self.host) {
            (Some(_), _) => Giver::Group(self.owner),
            (None, Some(host)) => Giver::Host(host),
            (None, None) => Giver::Upgrade(self.owner),
        };
        ModSource::Bonus { giver, kind: self.kind, ability: source.index, place }
    }
}

impl World {
    /// Whether a holder still gives: a group while it has hosts, the dead among them until the step forgets them;
    /// another while its host lives, or always where it has none.
    fn holder_live(&self, holder: &BonusHolder) -> bool {
        match &holder.hosts {
            Some(hosts) => !hosts.is_empty(),
            None => holder.host.is_none_or(|host| !self.gone(host)),
        }
    }

    /// Offers a player the bonus sources of a type (`bonusSource`), held by a unit, or by none, as an upgrade's
    /// are. A unit that holds them for its own type, neither as an alias nor carried, joins its type and owner's
    /// group, which gives to every live unit as it begins; a group's first unit takes the group's bonuses once a
    /// second joins. Any other holder is new and gives to every live unit. Nothing for a type that offers none, or
    /// a player the world lacks.
    pub fn bonus_source(
        &mut self,
        database: &Database,
        kind: &Object<'_>,
        owner: i32,
        host: Option<u32>,
        alias: bool,
        carried: bool,
    ) {
        if bonus_sources(kind, SPACE).is_empty() || self.player(owner).is_none() {
            return;
        }
        let place = kind.place();
        let mut holder = BonusHolder { kind: place, owner, host, hosts: None, alias, carried, given: None };
        if let Some(host) = host.filter(|_| !alias && !carried) {
            let group = |holder: &BonusHolder| holder.hosts.is_some() && holder.kind == place && holder.owner == owner;
            if let Some(at) = self.bonus_holders.iter().position(group) {
                let mut others = Vec::new();
                if let Some(hosts) = &mut self.bonus_holders[at].hosts {
                    hosts.insert(host);
                    if hosts.len() == 2 {
                        others.extend(hosts.iter().copied().filter(|&other| other != host));
                    }
                }
                for other in others {
                    self.give_bonus(database, at, other);
                }
                return;
            }
            holder.host = None;
            holder.hosts = Some(IndexSet::from([host]));
            holder.given = Some(IndexSet::new());
        } else if host.is_some() {
            holder.given = Some(IndexSet::new());
        }
        self.bonus_holders.push(holder);
        let at = self.bonus_holders.len() - 1;
        for place in 0..self.units.len() {
            let id = self.units[place].id;
            self.give_bonus(database, at, id);
        }
    }

    /// Offers the bonuses a company's types offer to the last unit or squadron it made, which carries them
    /// (`carryBonuses`): the company's own and its units' the database has, but the host's own type, those the
    /// company made and those not kept.
    pub(crate) fn carry_bonuses(
        &mut self,
        database: &Database,
        company: &Object<'_>,
        owner: i32,
        host: u32,
        made: &[Object<'_>],
        keep: &dyn Fn(&Object<'_>) -> bool,
    ) {
        let host_kind = self.unit(host).map(|unit| unit.kind).or_else(|| self.squad(host).map(|squad| squad.kind));
        let units = company.list("Company_Units").into_iter().filter_map(|name| database.object_type(name));
        for kind in std::iter::once(*company).chain(units) {
            if Some(kind.place()) == host_kind
                || made.contains(&kind)
                || !keep(&kind)
                || bonus_sources(&kind, SPACE).is_empty()
            {
                continue;
            }
            self.bonus_source(database, &kind, owner, Some(host), false, true);
        }
    }

    /// Gives a unit what every live holder gives (`takeBonuses`).
    pub(crate) fn take_bonuses(&mut self, database: &Database, id: u32) {
        for at in 0..self.bonus_holders.len() {
            if self.holder_live(&self.bonus_holders[at]) {
                self.give_bonus(database, at, id);
            }
        }
    }

    /// Gives a live unit a holder's bonuses (`giveBonus`), each source's where it fits: not a lone host's own
    /// kind's unless it applies to itself, switched on by the battle's story powers or its Initially_Enabled, and
    /// fitting the unit's type and side. A unit whose modifiers changed is counted among those given to and takes
    /// its bonuses again.
    fn give_bonus(&mut self, database: &Database, at: usize, id: u32) {
        let Some(place) = self.place_of(id).filter(|&place| !self.units[place].dead) else { return };
        let unit = &self.units[place];
        let holder = &self.bonus_holders[at];
        let (Some(player), Some(owner)) = (self.player(unit.player), self.player(holder.owner)) else { return };
        let (Some(kind), Some(unit_type)) = (database.types.at(holder.kind), database.types.at(unit.kind)) else {
            return;
        };
        let parent = unit_type.parent().filter(|_| holder.alias);
        let alias = parent.map(|parent| parent.name().to_uppercase()).unwrap_or_default();
        let lone = holder.hosts.as_ref().is_some_and(|hosts| hosts.contains(&id) && hosts.len() < 2);
        let mut given = Vec::new();
        for (index, source) in bonus_sources(&kind, SPACE).into_iter().enumerate() {
            let own = holder.host == Some(id) && !holder.carried;
            if (own || lone) && !source.on_self {
                continue;
            }
            let name = source.name.unwrap_or("");
            if !self.powers.on(&owner.faction_name, kind.name(), name, source.initially)
                || !source.fits_type(database, &unit_type, &alias)
                || !source.fits_owner(&player.faction_name, owner.team == player.team)
            {
                continue;
            }
            given.push((holder.key(&source, index), source.key, source.mods));
        }
        let adjust = player.adjust;
        let unit = &mut self.units[place];
        let mut changed = false;
        for (source, key, mods) in given {
            for (made, value) in mods {
                changed |= unit.combat_mods.set(made, key, source, value);
            }
        }
        if !changed {
            return;
        }
        let Self { units, bonus_holders, .. } = self;
        let holder = &mut bonus_holders[at];
        if let Some(list) = &mut holder.given {
            let limit = if holder.hosts.is_some() { GROUP_GIVEN } else { HOST_GIVEN };
            if list.len() > limit {
                list.retain(|&given| units.iter().any(|unit| unit.id == given && !unit.dead));
            }
            list.insert(id);
        }
        units[place].apply_bonuses(&unit_type, adjust);
    }

    /// Takes a holder's bonuses from a live unit, those of its sources that `which` keeps; where it had any, it
    /// takes its bonuses again.
    fn take_back(
        &mut self,
        database: &Database,
        holder: &BonusHolder,
        id: u32,
        which: impl Fn(&BonusSource<'_>) -> bool,
    ) {
        let Some(place) = self.place_of(id).filter(|&place| !self.units[place].dead) else { return };
        let Some(kind) = database.types.at(holder.kind) else { return };
        let mut gone = false;
        for (index, source) in bonus_sources(&kind, SPACE).iter().enumerate() {
            if which(source) {
                gone |= self.units[place].combat_mods.drop(holder.key(source, index));
            }
        }
        if gone {
            self.rebonus(database, place);
        }
    }

    /// A unit takes its bonuses again, with its player's adjustment.
    fn rebonus(&mut self, database: &Database, place: usize) {
        let unit = &self.units[place];
        let adjust = self.player(unit.player).and_then(|player| player.adjust);
        if let Some(kind) = database.types.at(unit.kind) {
            self.units[place].apply_bonuses(&kind, adjust);
        }
    }

    /// A story power switched a type's bonuses on or off (`refreshBonuses`): each of its holders takes its bonuses
    /// back from the units it gave to and, while it lives, gives to every live unit again. A holder that keeps no
    /// list takes nothing back.
    pub fn refresh_bonuses(&mut self, database: &Database, kind: usize) {
        for at in 0..self.bonus_holders.len() {
            if self.bonus_holders[at].kind != kind {
                continue;
            }
            let holder = self.bonus_holders[at].clone();
            for &id in holder.given.iter().flatten() {
                self.take_back(database, &holder, id, |_| true);
            }
            if let Some(given) = &mut self.bonus_holders[at].given {
                given.clear();
            }
            if self.holder_live(&holder) {
                for place in 0..self.units.len() {
                    let id = self.units[place].id;
                    self.give_bonus(database, at, id);
                }
            }
        }
    }

    /// The step's turn for bonuses (`tickBonuses`): a group forgets its dead hosts, a lone host left gives back what
    /// it took of its own kind's bonuses that do not apply to themselves, and a group with none left, or a holder
    /// whose host died, takes its bonuses back from the units it gave to and goes.
    pub fn tick_bonuses(&mut self, database: &Database) {
        let holders = std::mem::take(&mut self.bonus_holders);
        let mut kept = Vec::with_capacity(holders.len());
        for mut holder in holders {
            if let Some(hosts) = &mut holder.hosts {
                let before = hosts.len();
                hosts.retain(|&host| !self.gone(host));
                let last = hosts.first().copied().filter(|_| hosts.len() == 1 && hosts.len() < before);
                if let Some(last) = last {
                    self.take_back(database, &holder, last, |source| !source.on_self);
                }
                if holder.hosts.as_ref().is_some_and(IndexSet::is_empty) {
                    for &id in holder.given.iter().flatten() {
                        self.take_back(database, &holder, id, |_| true);
                    }
                    continue;
                }
            } else if holder.host.is_some_and(|host| self.gone(host)) {
                for &id in holder.given.iter().flatten() {
                    self.take_back(database, &holder, id, |_| true);
                }
                continue;
            }
            kept.push(holder);
        }
        self.bonus_holders = kept;
    }
}
