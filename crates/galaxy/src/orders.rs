//! A player's orders to the galaxy as `galacticnet.js`'s `runCommand` reads them, and how they name fleets and units
//! (`fleetRef`, `recordRef`, `sideRef`): by the id the room stamped, else by place. How an order travels is the
//! protocol's; an order that does not read as one (`validCommand`) never becomes an [`Order`].

use crate::pending::Choice;
use crate::production::QueueKind;
use crate::record::{Galaxy, UnitPlace, key};
use crate::sell::locate_record;

/// A fleet as an order names it (`fleetRef`): by id, or by its place among the fleets. The reference's -1 for none is
/// no reference at all ([`None`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FleetRef {
    Id(i64),
    Index(i64),
}

/// A unit as an order names it (`recordRef`): by id, or by its place in a fleet, a garrison, or a planet's ground or
/// orbital structures (`f`, `g`, `s`, `o`), the fleet or planet first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordRef {
    Id(i64),
    Fleet(i64, i64),
    Garrison(i64, i64),
    GroundStructure(i64, i64),
    OrbitalStructure(i64, i64),
}

/// Which side of the overview units are dragged from or to (`kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideKind {
    Fleet,
    Ground,
}

/// One side of units dragged in a planet's overview (`sideRef`): a fleet in orbit or the ground, its planet, the fleet,
/// the units chosen (all where none), the slot, and whether it is the pathfinder's cell (`pf`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Side {
    pub kind: SideKind,
    pub planet: i64,
    pub fleet: Option<FleetRef>,
    pub records: Option<Vec<RecordRef>>,
    pub slot: Option<i64>,
    pub pathfinder: bool,
}

/// An order, by `runCommand`'s cases: planets, slots and places in lists as whole numbers, none where not given.
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    /// A fleet sent along the sender's route (`path`), to raid there, a hero's ability waiting for it to arrive.
    Move {
        fleet: Option<FleetRef>,
        to: Option<i64>,
        slot: Option<i64>,
        raid: bool,
        ability: Option<RecordRef>,
        path: Option<Vec<i64>>,
    },
    /// Units moved between the sender's fleets in orbit, into a slot or a fleet given.
    Transfer {
        fleet: Option<FleetRef>,
        slot: Option<i64>,
        records: Option<Vec<RecordRef>>,
        target: Option<FleetRef>,
    },
    /// Companies sent up from a planet into a fleet; fresh, into a new fleet sent on to a planet, landing there where
    /// `land_on`.
    Embark {
        planet: Option<i64>,
        records: Option<Vec<RecordRef>>,
        target: Option<FleetRef>,
        slot: Option<i64>,
        fresh: bool,
        to: Option<i64>,
        path: Option<Vec<i64>>,
        land_on: bool,
    },
    /// A fleet's companies landed on a planet, raiding where it may.
    Land {
        fleet: Option<FleetRef>,
        planet: Option<i64>,
        records: Option<Vec<RecordRef>>,
        raid: bool,
    },
    /// Units dragged from one side of a planet's overview to the other (`dropOverviewUnits`).
    Drop {
        source: Option<Side>,
        target: Option<Side>,
    },
    /// A type queued at a planet, by its name.
    Build {
        planet: Option<i64>,
        kind: String,
    },
    /// An item taken from a planet's queue, named by its place and its type's name.
    Cancel {
        planet: Option<i64>,
        queue: Option<QueueKind>,
        at: Option<i64>,
        kind: String,
    },
    /// A hero's ability slot activated at a planet.
    Slot {
        record: Option<RecordRef>,
        planet: Option<i64>,
    },
    /// A unit of the base layout given a marker.
    Marker {
        record: Option<RecordRef>,
        planet: Option<i64>,
        id: i64,
    },
    /// A company of the base layout sent up to orbit.
    LayoutEmbark {
        planet: Option<i64>,
        record: Option<RecordRef>,
    },
    /// A company landed from orbit onto a marker of the base layout, its id and type's name.
    LayoutLand {
        planet: Option<i64>,
        fleet: Option<FleetRef>,
        unit: Option<RecordRef>,
        id: i64,
        marker: String,
    },
    /// A unit sold.
    Sell {
        record: Option<RecordRef>,
    },
    /// An answer to the vote on a battle waiting; none where it is neither to fight nor to resolve.
    Battle {
        id: i64,
        choice: Option<Choice>,
    },
    /// A pick from a hero's ability panel at a planet (`panel`), from the rows the game offered it there.
    Panel {
        record: Option<RecordRef>,
        planet: Option<i64>,
        pick: PanelPick,
    },
    /// A planet selected or zoomed into or out of, for the story (`select`, `zoom`).
    Select {
        planet: Option<i64>,
    },
    Zoom {
        planet: Option<i64>,
        out: bool,
    },
    /// A button of the story's screen clicked, by name; native where it is one of the galaxy screen's own (`ui`).
    Ui {
        name: String,
        native: bool,
    },
    /// A story dialog the seat has read (`dialog`), by its id where it is a whole number.
    Dialog {
        id: Option<i64>,
    },
    /// A seat's answer to the story's choice of heroes to neutralize (`choice`): the row, -1 for none, and the button.
    Choice {
        id: i64,
        index: i64,
        gui: Option<String>,
    },
    /// A player gone.
    Left,
    /// The GC Settings menu's pop caps, land and space, each where given.
    PopCaps {
        land: Option<f64>,
        space: Option<f64>,
    },
}

/// What a panel's pick names by its kind (`kind`): a corruption by its slot, a type sliced by name, a hack, a
/// structure sabotaged, an item bought by name, or a kind no panel offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelPick {
    Corruption { slot: Option<i64> },
    Slice { kind: String },
    Hack,
    Sabotage { structure: Option<RecordRef> },
    Market { item: String },
    None,
}

impl PanelPick {
    /// The kind of panel it is from, as offers name it.
    #[must_use]
    pub fn kind(&self) -> Option<&'static str> {
        Some(match self {
            Self::Corruption { .. } => "corruption",
            Self::Slice { .. } => "slice",
            Self::Hack => "hack",
            Self::Sabotage { .. } => "sabotage",
            Self::Market { .. } => "market",
            Self::None => return None,
        })
    }
}

/// What an order came to, for the sender (`commandResult`): nothing, refused with the reference's text (`why`), done,
/// or a type queued or taken from a queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Nothing,
    Refused(&'static str),
    Done,
    Built(usize),
    Cancelled(usize),
}

/// A place in a list, where a whole number is one.
pub(crate) fn place(value: i64) -> Option<usize> {
    usize::try_from(value).ok()
}

/// The fleet named (`fleetOf`).
pub(crate) fn fleet_of(galaxy: &Galaxy, fleet: Option<FleetRef>) -> Option<usize> {
    match fleet? {
        FleetRef::Id(id) => galaxy.fleets.iter().position(|fleet| fleet.id.is_some_and(|own| i64::from(own) == id)),
        FleetRef::Index(index) => place(index).filter(|&index| index < galaxy.fleets.len()),
    }
}

/// Whether an order named a fleet that is gone (`lostFleet`): the order is dropped rather than run on another.
pub(crate) fn lost_fleet(galaxy: &Galaxy, fleet: Option<FleetRef>) -> bool {
    fleet.is_some_and(|named| named != FleetRef::Index(-1) && fleet_of(galaxy, Some(named)).is_none())
}

/// The unit with an id (`recordById`): in the fleets first, then each planet's garrison and structures.
fn record_by_id(galaxy: &Galaxy, id: i64) -> Option<UnitPlace> {
    let is = |unit: &crate::record::GalacticUnit| unit.id.is_some_and(|own| i64::from(own) == id);
    for (fleet, at) in galaxy.fleets.iter().enumerate() {
        if let Some(unit) = at.units.iter().position(is) {
            return Some(UnitPlace::Fleet { fleet, unit });
        }
    }
    for (planet, at) in galaxy.planets.iter().enumerate() {
        if let Some(unit) = at.garrison.iter().position(is) {
            return Some(UnitPlace::Garrison { planet, unit });
        }
        if let Some(unit) = at.ground_structures.iter().position(is) {
            return Some(UnitPlace::GroundStructure { planet, unit });
        }
        if let Some(unit) = at.orbital_structures.iter().position(is) {
            return Some(UnitPlace::OrbitalStructure { planet, unit });
        }
    }
    None
}

/// The unit named (`fromRecordRef`).
pub(crate) fn record_of(galaxy: &Galaxy, record: Option<RecordRef>) -> Option<UnitPlace> {
    let pair = |a: i64, b: i64| Some((place(a)?, place(b)?));
    let planet = |a: i64, b: i64, list: fn(&crate::record::Planet) -> usize| {
        let (planet, unit) = pair(a, b)?;
        (unit < list(galaxy.planets.get(planet)?)).then_some((planet, unit))
    };
    match record? {
        RecordRef::Id(id) => record_by_id(galaxy, id),
        RecordRef::Fleet(a, b) => {
            let (fleet, unit) = pair(a, b)?;
            (unit < galaxy.fleets.get(fleet)?.units.len()).then_some(UnitPlace::Fleet { fleet, unit })
        }
        RecordRef::Garrison(a, b) => {
            planet(a, b, |at| at.garrison.len()).map(|(planet, unit)| UnitPlace::Garrison { planet, unit })
        }
        RecordRef::GroundStructure(a, b) => planet(a, b, |at| at.ground_structures.len())
            .map(|(planet, unit)| UnitPlace::GroundStructure { planet, unit }),
        RecordRef::OrbitalStructure(a, b) => planet(a, b, |at| at.orbital_structures.len())
            .map(|(planet, unit)| UnitPlace::OrbitalStructure { planet, unit }),
    }
}

/// The units named that are there (`records`); none where none were named.
pub(crate) fn records_of(galaxy: &Galaxy, records: Option<&[RecordRef]>) -> Option<Vec<UnitPlace>> {
    records.map(|records| records.iter().filter_map(|&record| record_of(galaxy, Some(record))).collect())
}

/// Whether any unit named is gone (`lostRecords`).
pub(crate) fn lost_records(galaxy: &Galaxy, records: Option<&[RecordRef]>) -> bool {
    records.is_some_and(|named| records_of(galaxy, Some(named)).is_some_and(|found| found.len() != named.len()))
}

/// The places in a fleet of the units given that are in it, in the order given.
pub(crate) fn in_fleet(places: &[UnitPlace], fleet: usize) -> Vec<usize> {
    places
        .iter()
        .filter_map(|&at| match at {
            UnitPlace::Fleet { fleet: held, unit } if held == fleet => Some(unit),
            _ => None,
        })
        .collect()
}

/// The places in a planet's garrison of the units given that are in it.
pub(crate) fn in_garrison(places: &[UnitPlace], planet: usize) -> Vec<usize> {
    places
        .iter()
        .filter_map(|&at| match at {
            UnitPlace::Garrison { planet: held, unit } if held == planet => Some(unit),
            _ => None,
        })
        .collect()
}

/// Whether a unit is alive and held by a faction, at the planet given where one is (`ownsRecord`): a fleet's units
/// are its owner's, so another faction's hero can't be borrowed.
pub(crate) fn owns_record(galaxy: &Galaxy, record: UnitPlace, faction: &str, planet: Option<usize>) -> bool {
    if galaxy.unit(record).dead {
        return false;
    }
    locate_record(galaxy, record).is_some_and(|(owner, _, at)| {
        key(owner.as_deref()) == key(Some(faction)) && planet.is_none_or(|planet| i64::try_from(planet) == Ok(at))
    })
}
