//! A squadron (`sim.js`'s `Squad`): fighters made together from a squadron's type, or a lone fighter's, each in its
//! slot about the first, sharing the first's abilities with the squadron's and its team's, and ordered, counted and
//! killed as one. How squadrons fly and fight comes with their slices.

use tactical::{SPACE, bonus_sources};
use xml::{Database, Node, Object};

use crate::abilities::{Ability, abilities, automatic_abilities};
use crate::ability_auto::PendingAbility;
use crate::fighter_flight::Course;
use crate::numbers::{or_zero, truthy};
use crate::orders::{Order, OrderKind};
use crate::squad_plan::SquadPlan;
use crate::unit_parts::attach_abilities;
use crate::unit_type::{space_pop, team_leader_type};
use crate::world::World;

/// How wide a squadron counts as (`radius`).
pub(crate) const SQUAD_RADIUS: f64 = 60.0;

/// A fighter's place in its squadron.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wing {
    /// Its squadron, by number.
    pub squad: u32,
    /// Where it flies about its squadron's first fighter (`slot`), and its place among the squadron's members
    /// (`member`).
    pub slot: [f64; 3],
    pub member: usize,
    /// The types its abilities are read from: its squadron's first fighter's, then its squadron's and that one's
    /// team's (`attachAbilities` in `Squad`).
    pub abilities_of: [Option<usize>; 3],
    /// Whether it was launched from a carrier, rising from the carrier's height (`launchZ`).
    pub launched: bool,
    /// What it keeps from step to step as it flies (`fstate`).
    pub flight: FighterState,
}

/// What a fighter keeps from step to step as it flies (`fstate`): the fighter it tails in a dogfight and until when
/// it keeps to that one, 0 before any (`partner`, `lock`); whether it attacks (`mode`) and what it fires at
/// (`fireAt`), as last decided; the course it asked for (`move`); the way it is looping and how long it goes on
/// steering clear of an obstacle, NaN where it is not (`loop`, `avoid`); and how fast it is turning (`yawRate`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FighterState {
    pub partner: Option<u32>,
    pub lock: f64,
    pub attacking: bool,
    pub fire_at: Option<u32>,
    pub course: Option<Course>,
    pub looping: f64,
    pub avoiding: f64,
    pub yaw_rate: f64,
}

impl Default for FighterState {
    fn default() -> Self {
        Self {
            partner: None,
            lock: 0.0,
            attacking: false,
            fire_at: None,
            course: None,
            looping: f64::NAN,
            avoiding: f64::NAN,
            yaw_rate: 0.0,
        }
    }
}

/// A squadron's leader that brings back its lost wingmen (`replenish`), by its REPLENISH_WINGMEN ability's recharge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Replenish {
    pub leader: u32,
    pub every: f64,
    pub timer: f64,
}

/// A squadron (`Squad`).
#[derive(Debug, Clone, PartialEq)]
pub struct Squad {
    /// Its number among everything the battle makes, and its type's place.
    pub id: u32,
    pub kind: usize,
    pub unit_name: Option<String>,
    /// The type that leads its team (`teamOf`), and the team it flies as where its type creates one that is no
    /// squadron (`teamType`), by their places.
    pub team_of: Option<usize>,
    pub team_type: Option<usize>,
    pub player: i32,
    pub x: f64,
    pub y: f64,
    pub heading: f64,
    /// Its live fighters, by number, the first leading, and the names of the types it was made of (`members`).
    pub fighters: Vec<u32>,
    pub members: Vec<String>,
    pub order: Order,
    pub queue: Vec<Order>,
    /// The ability its fighters close on a target to use (`pendingAbility`).
    pub pending_ability: Option<PendingAbility>,
    /// What it attacks, by number: a unit or a squadron.
    pub target: Option<u32>,
    pub dead: bool,
    /// The unit that launched it.
    pub carrier: Option<u32>,
    pub scan_timer: f64,
    pub pop: f64,
    pub is_bomber: bool,
    /// Whether it stands as one that has arrived, chasing what comes near (`alone`).
    pub alone: bool,
    /// The seconds left of its jump in from hyperspace, 0 once it has none (`hyper`).
    pub hyper: f64,
    /// Whether its slots rise apart (`stacked`).
    pub stacked: bool,
    pub replenish: Option<Replenish>,
    /// How many fighters it was made of, 1 at least, its speed (its slowest fighter's) and its size class.
    pub size: f64,
    pub speed: f64,
    pub size_class: &'static str,
    /// Whether a script holds it from opening fire, or being picked, in a dogfight (`noOpportunity`).
    pub no_opportunity: bool,
    /// What it is set on as its turn leaves it.
    pub plan: SquadPlan,
    /// Whether it left the battle by retreating (`retreated`).
    pub retreated: bool,
}

/// A squadron type's offsets for its members (`Squadron_Offsets`), as numbers.
fn offsets_of(kind: &Object<'_>) -> Vec<Vec<f64>> {
    kind.tuples("Squadron_Offsets")
        .iter()
        .map(|tuple| tuple.iter().map(|part| js::parse_float(part)).collect())
        .collect()
}

/// An ability's Unit_Ability element of a type that names a kind, trimmed and in any case.
fn ability_node<'a>(kind: &Object<'a>, named: &str) -> Option<&'a Node> {
    let mut nodes = kind.sub("Unit_Abilities_Data").iter().flat_map(|block| block.all("Unit_Ability"));
    nodes.find(|node| js::trim(node.val("Type").unwrap_or("")).to_uppercase() == named)
}

/// How much an ability says (`says`): its modifiers, its element's children and its spec.
fn says(ability: &Ability<'_>) -> usize {
    ability.mods.len() + ability.node.children.len() + usize::from(ability.spec.is_some())
}

/// The abilities a squadron's fighters share: its first fighter's, each replaced by the squadron's or its team's of
/// the same kind where that says more, and the kinds only they have added after.
pub(crate) fn squadron_abilities<'a>(database: &'a Database, of: [Option<usize>; 3]) -> Vec<Ability<'a>> {
    let read = |place: Option<usize>| place.and_then(|place| database.types.at(place));
    let mut shared = read(of[0]).map(|kind| abilities(database, &kind)).unwrap_or_default();
    for more in [of[1], of[2]].into_iter().filter_map(read).flat_map(|kind| abilities(database, &kind)) {
        match shared.iter().position(|ability| ability.kind == more.kind) {
            None => shared.push(more),
            Some(at) if says(&more) > says(&shared[at]) => shared[at] = more,
            Some(_) => {}
        }
    }
    shared
}

impl World {
    /// A squadron by its number.
    #[must_use]
    pub fn squad(&self, id: u32) -> Option<&Squad> {
        self.squads.iter().find(|squad| squad.id == id)
    }

    /// The type of a unit or squadron, by its number.
    #[must_use]
    pub fn made_kind(&self, id: Option<u32>) -> Option<usize> {
        let id = id?;
        self.unit(id).map(|unit| unit.kind).or_else(|| self.squad(id).map(|squad| squad.kind))
    }

    /// A squadron's place among the world's squadrons, by its number.
    #[must_use]
    pub fn squad_place(&self, id: u32) -> Option<usize> {
        self.squads.iter().position(|squad| squad.id == id)
    }

    /// Whether what a number names is dead or gone: a unit or a squadron.
    #[must_use]
    pub fn gone(&self, id: u32) -> bool {
        match self.unit(id) {
            Some(unit) => unit.dead,
            None => self.squad(id).is_none_or(|squad| squad.dead),
        }
    }

    /// Whether a unit is in no squadron, or leads its own (`squad.fighters[0] === u`).
    pub(crate) fn leads(&self, place: usize) -> bool {
        let unit = &self.units[place];
        unit.wing
            .is_none_or(|wing| self.squad(wing.squad).is_some_and(|squad| squad.fighters.first() == Some(&unit.id)))
    }

    /// The unit a target stands for (`resolveTarget`): a live unit itself, a live squadron its first fighter, alive
    /// or not.
    #[must_use]
    pub fn resolve_target(&self, id: u32) -> Option<usize> {
        if let Some(place) = self.place_of(id) {
            return (!self.units[place].dead).then_some(place);
        }
        let squad = self.squad(id).filter(|squad| !squad.dead)?;
        squad.fighters.first().and_then(|&first| self.place_of(first))
    }

    /// Where what a number names stands, with its order (`posOf`): a unit; a squadron's first fighter, or the
    /// squadron itself where it has none, with the squadron's order.
    pub(crate) fn stand_of(&self, id: u32) -> Option<([f64; 2], Order)> {
        if let Some(unit) = self.unit(id) {
            return Some(([unit.x, unit.y], unit.order));
        }
        let squad = self.squad(id)?;
        let first = squad.fighters.first().and_then(|&first| self.unit(first));
        Some((first.map_or([squad.x, squad.y], |first| [first.x, first.y]), squad.order))
    }

    /// Makes a squadron of a type for a player (`Squad`'s constructor), its fighters made where its offsets place
    /// them about the point, facing its way, each holding its type's bonus sources and taking what every live holder
    /// gives. A fighter's type the database lacks is passed over, its slot kept. The squadron is not yet the world's.
    pub(crate) fn make_squad(&mut self, database: &Database, kind: &Object<'_>, player: i32, place: [f64; 3]) -> Squad {
        let id = self.next_id;
        self.next_id += 1;
        let unit_name = self.names.as_mut().and_then(|names| names.name_for(kind.name(), &self.random));
        let team_name = js::trim(kind.str("Create_Team_Type"));
        let team_type = (!team_name.is_empty()).then(|| database.object_type(team_name)).flatten();
        let team_type = team_type.filter(|team| team != kind && !team.has("Squadron_Units"));
        let mut squad = Squad {
            id,
            kind: kind.place(),
            unit_name,
            team_of: team_leader_type(database, kind).map(|leader| leader.place()),
            team_type: team_type.map(|team| team.place()),
            player,
            x: place[0],
            y: place[1],
            heading: place[2],
            fighters: Vec::new(),
            members: if kind.has("Squadron_Units") {
                kind.list("Squadron_Units").into_iter().map(str::to_owned).collect()
            } else {
                vec![kind.name().to_owned()]
            },
            order: Order::of(OrderKind::Idle),
            queue: Vec::new(),
            pending_ability: None,
            target: None,
            dead: false,
            carrier: None,
            scan_timer: self.random.draw(),
            pop: space_pop(kind),
            is_bomber: kind.bool("Is_Bomber").unwrap_or(false),
            alone: true,
            hyper: 0.0,
            stacked: false,
            replenish: None,
            size: 1.0,
            speed: 100.0,
            size_class: "FIGHTER",
            no_opportunity: false,
            plan: SquadPlan::default(),
            retreated: false,
        };
        squad.stacked = offsets_of(kind).iter().any(|offset| offset.get(2).is_some_and(|&rise| truthy(rise)));
        for (member, name) in squad.members.clone().iter().enumerate() {
            let made = self.launch_member(database, kind, (id, player, squad.stacked), member, name, place);
            squad.fighters.extend(made);
        }
        self.replenish_and_share(database, kind, &mut squad);
        squad
    }

    /// Makes a squadron's member (`launch`): a fighter of its type, where its offset (else one of a line by its
    /// place) places it about the point, facing its way, raised where the squadron is stacked, at 80% of its top
    /// speed, holding its type's bonus sources and taking what every live holder gives; none where the database lacks
    /// its type. `squad` is the squadron's number, its player and whether it is stacked.
    pub(crate) fn launch_member(
        &mut self,
        database: &Database,
        kind: &Object<'_>,
        (squad, player, stacked): (u32, i32, bool),
        member: usize,
        name: &str,
        place: [f64; 3],
    ) -> Option<u32> {
        let fighter_kind = database.object_type(name)?;
        let spaced = member as f64;
        let fallback = [-(spaced * 30.0), if member % 2 == 1 { 30.0 } else { -30.0 } * spaced, 0.0];
        let offset = offsets_of(kind).get(member).map_or(fallback.to_vec(), Clone::clone);
        let along = |at: usize| offset.get(at).copied().unwrap_or(f64::NAN);
        let slot = [along(0), along(1), or_zero(along(2))];
        let (cosine, sine) = (libm::cos(place[2]), libm::sin(place[2]));
        let at = [place[0] + cosine * slot[0] - sine * slot[1], place[1] + sine * slot[0] + cosine * slot[1], place[2]];
        let fighter = self.make_unit(database, &fighter_kind, player, at)?;
        let unit = &mut self.units[fighter];
        let abilities_of = [None; 3];
        unit.wing = Some(Wing { squad, slot, member, abilities_of, launched: false, flight: FighterState::default() });
        if stacked {
            unit.z += 35.0 + slot[2];
        }
        unit.speed = unit.max_speed * 0.8;
        let fighter_id = unit.id;
        if !bonus_sources(&fighter_kind, SPACE).is_empty() {
            self.bonus_source(database, &fighter_kind, player, Some(fighter_id), false, false);
        }
        self.take_bonuses(database, fighter_id);
        Some(fighter_id)
    }

    /// A new squadron's replenishing leader, its size, the abilities its fighters share, its speed and size class.
    fn replenish_and_share(&mut self, database: &Database, kind: &Object<'_>, squad: &mut Squad) {
        let places: Vec<usize> = squad.fighters.iter().filter_map(|&id| self.place_of(id)).collect();
        for &place in &places {
            let Some(fighter_kind) = database.types.at(self.units[place].kind) else { continue };
            if let Some(node) = ability_node(&fighter_kind, "REPLENISH_WINGMEN") {
                let every = node.num("Recharge_Seconds").unwrap_or(60.0);
                let every = if truthy(every) { every } else { 60.0 };
                squad.replenish = Some(Replenish { leader: self.units[place].id, every, timer: every });
                break;
            }
        }
        squad.size = if squad.members.is_empty() { 1.0 } else { squad.members.len() as f64 };
        let Some(&first) = places.first() else { return };
        let team = database.object_type(kind.str("Create_Team_Type"));
        let abilities_of = [Some(self.units[first].kind), Some(kind.place()), team.map(|team| team.place())];
        let shared = squadron_abilities(database, abilities_of);
        let owner = self.player(squad.player);
        let auto = owner.is_some_and(|owner| {
            if owner.human { owner.autofire.or(self.autofire).unwrap_or(false) } else { owner.id >= 0 }
        });
        for &place in &places {
            let unit = &mut self.units[place];
            let passives = database.types.at(unit.kind).map(|kind| automatic_abilities(&kind)).unwrap_or_default();
            [unit.abilities, unit.passives] = attach_abilities(&shared, &passives, auto);
            if let Some(wing) = &mut unit.wing {
                wing.abilities_of = abilities_of;
            }
        }
        squad.speed =
            places.iter().fold(f64::INFINITY, |slowest, &place| js::min(slowest, self.units[place].max_speed));
        squad.size_class = self.units[first].size_class;
    }

    /// Gives a squadron an order (`Squad`'s `setOrder`), as a unit is given one: it attacks the order's target, or
    /// nothing, and no longer stands as one that has arrived.
    pub fn set_squad_order(&mut self, place: usize, order: Order, keep_queue: bool) {
        let order = self.numbered(order);
        let squad = &mut self.squads[place];
        squad.order = order;
        if !keep_queue {
            squad.queue.clear();
        }
        squad.target = if order.kind == OrderKind::Attack { order.target } else { None };
        squad.alone = false;
    }
}
