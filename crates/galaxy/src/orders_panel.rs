//! A pick from a hero's ability panel as the room runs it (`galacticnet.js`'s `runCommand`, its `panel` case): only a
//! row the game offered that hero there (`panelside.js`'s `offerPanel`), at the price it rolled, is taken.

use xml::{CampaignData, Database};

use crate::corruption::choices_of;
use crate::corruption_act::{Corrupted, CorruptionTurn, execute_corruption};
use crate::game::Game;
use crate::hack::{Hacked, execute_hack};
use crate::market::{MarketItem, MarketRow, complete_purchase};
use crate::orders::{Answer, PanelPick, RecordRef, owns_record, record_of};
use crate::panel::{PanelOffer, panel_side};
use crate::planet_destruction::planet_records;
use crate::record::{GalacticUnit, Galaxy, UnitPlace, key};
use crate::sabotage::sabotage_structure;
use crate::slicer::{SliceOutcome, SliceRow, execute_slice};
use crate::turn::{Told, TurnHooks};
use crate::turn_fleets::merge_fleets;

type Data<'a> = (&'a Database, &'a CampaignData);

/// What a panel offered a hero: corruption, the types it may slice (with the respawn rolled, and whether there was
/// only one), a hack, the structures it may sabotage by their ids with their prices, or the market's items priced
/// (with the respawn rolled).
#[derive(Debug, Clone, PartialEq)]
pub enum PanelRows {
    Corruption,
    Slice { rows: Vec<SliceRow>, respawn: f64, only: bool },
    Hack,
    Sabotage(Vec<(u32, f64)>),
    Market { items: Vec<MarketItem>, rows: Vec<MarketRow>, respawn: f64 },
}

impl PanelRows {
    /// The kind of panel, as a pick names it.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Corruption => "corruption",
            Self::Slice { .. } => "slice",
            Self::Hack => "hack",
            Self::Sabotage(_) => "sabotage",
            Self::Market { .. } => "market",
        }
    }

    /// Sabotage's rows as an activation gave them, by place, named by the structures' ids; one with none can't be
    /// picked, as the room names units by the ids it stamps.
    #[must_use]
    pub fn sabotage(galaxy: &Galaxy, rows: &[(UnitPlace, f64)]) -> Self {
        Self::Sabotage(rows.iter().filter_map(|&(place, price)| Some((galaxy.unit(place).id?, price))).collect())
    }
}

/// What a pick did, for the story and the client: a corruption begun or its mission waiting, a slice tried, a hack,
/// a structure sabotaged, or an item bought, by name.
#[derive(Debug, Clone, PartialEq)]
pub enum Picked {
    Corrupted(Corrupted),
    Sliced(SliceOutcome),
    Hacked(Hacked),
    Sabotaged(Box<GalacticUnit>),
    Bought(String),
}

impl Game {
    /// Records what a human's panel offered a hero at a planet (`offerPanel`), in place of any before; none where the
    /// hero has no id to be named by.
    pub fn offer_panel(&mut self, record: UnitPlace, planet: usize, owner: Option<&str>, rows: PanelRows) -> bool {
        let Some(id) = self.galaxy.unit(record).id else { return false };
        let kind = rows.kind().to_owned();
        self.panels.offer(id, PanelOffer { kind, planet, owner: owner.map(str::to_owned), offer: rows });
        true
    }

    /// What follows a planet destroyed (`destroyPlanet`'s calls out): the story told what died there (as
    /// [`planet_records`] gave them before), its events fired where `notify`, a battle there ends, its battles are
    /// looked at again, the AI works out its plans again, and the battles changed merge the fleets.
    pub fn planet_destroyed(
        &mut self,
        hooks: &dyn TurnHooks,
        planet: usize,
        (dead, notify): (Vec<GalacticUnit>, bool),
    ) {
        hooks.told(Told::Destroyed { planet, dead, notify });
        if self.battle.as_ref().is_some_and(|battle| battle.planet == planet) {
            self.battle = None;
        }
        self.battles.dirty.insert(planet);
        hooks.told(Told::Invalidated);
        merge_fleets(&mut self.galaxy);
    }

    /// Runs a pick (`panel`): the hero alive and the sender's, an offer made it of the kind at the planet, for the
    /// sender; then the pick by its kind, the offer closed where it was done or a slice could be paid for, and the
    /// battles changed where done.
    pub(crate) fn panel(
        &mut self,
        (data, hooks): (Data<'_>, &dyn TurnHooks),
        faction: &str,
        (record, planet): (Option<RecordRef>, Option<i64>),
        pick: PanelPick,
    ) -> Answer {
        let (Some(record), Some(planet)) = (record_of(&self.galaxy, record), self.planet_at(planet)) else {
            return Answer::Nothing;
        };
        if !owns_record(&self.galaxy, record, faction, None) {
            return Answer::Nothing;
        }
        let actor = self.galaxy.unit(record).clone();
        let (Some(id), Some(kind)) = (actor.id, pick.kind()) else { return Answer::Nothing };
        let Some(offer) = self.panels.get(&id, kind, planet).cloned() else { return Answer::Nothing };
        if key(offer.owner.as_deref()) != key(Some(faction)) {
            return Answer::Nothing;
        }
        let credits = self.galaxy.players.iter().find(|player| key(Some(&player.faction)) == key(Some(faction)));
        let credits = credits.map_or(0.0, |player| player.credits);
        let at = (&actor, Some(faction), planet);
        let (picked, done, spent) = self.pick((data, hooks), (at, record), (pick, offer.offer), credits);
        if done || spent {
            self.panels.close(&id);
        }
        if let Some(picked) = picked {
            hooks.told(Told::Picked { actor: Box::new(actor), planet, picked });
        }
        if done {
            merge_fleets(&mut self.galaxy);
            return Answer::Done;
        }
        Answer::Nothing
    }

    /// A pick by its kind: what it did, whether done, and whether a slice could be paid for.
    fn pick(
        &mut self,
        (data, hooks): (Data<'_>, &dyn TurnHooks),
        ((actor, owner, planet), place): ((&GalacticUnit, Option<&str>, usize), UnitPlace),
        (pick, rows): (PanelPick, PanelRows),
        credits: f64,
    ) -> (Option<Picked>, bool, bool) {
        let database = data.0;
        match (pick, rows) {
            (PanelPick::Corruption { slot }, PanelRows::Corruption) => {
                let Some(planet_type) = database.types.at(self.galaxy.planets[planet].kind) else {
                    return (None, false, false);
                };
                let choice =
                    choices_of(database, &planet_type).into_iter().find(|choice| slot == Some(i64::from(choice.slot)));
                let Some(choice) = choice else { return (None, false, false) };
                let human = self.is_human(owner);
                let side = panel_side(Some(human), (false, owner), (self.me.as_deref(), None));
                let busy = hooks.linked_tactical() || self.battle.is_some();
                let turn =
                    CorruptionTurn { side, missions: !self.setup.net, tactical_busy: busy, story: hooks.story() };
                let corrupted =
                    execute_corruption(&mut self.galaxy, database, (actor, owner, planet, Some(place)), &choice, turn);
                let done = corrupted.is_some();
                (corrupted.map(Picked::Corrupted), done, false)
            }
            (PanelPick::Slice { kind }, PanelRows::Slice { rows, respawn, only }) => {
                let named = |row: &&SliceRow| {
                    database.types.at(row.kind).is_some_and(|row| key(Some(row.name())) == key(Some(&kind)))
                };
                let Some(row) = rows.iter().find(named) else { return (None, false, false) };
                let spent = row.cost <= credits;
                let outcome = execute_slice(&mut self.galaxy, database, (actor, owner, planet), row, (only, respawn));
                let done = outcome.as_ref().is_some_and(|outcome| outcome.success);
                (outcome.map(Picked::Sliced), done, spent)
            }
            (PanelPick::Hack, PanelRows::Hack) => {
                let dead = planet_records(&self.galaxy, planet);
                let hacked = execute_hack(&mut self.galaxy, database, (actor, owner, planet), false);
                let Hacked::Done { removal, .. } = hacked else { return (None, false, false) };
                if removal {
                    hooks.story_generic(self, "decrease_corruption");
                }
                self.planet_destroyed(hooks, planet, (dead, true));
                (Some(Picked::Hacked(hacked)), true, false)
            }
            (PanelPick::Sabotage { structure }, PanelRows::Sabotage(rows)) => {
                let Some(structure) = record_of(&self.galaxy, structure) else { return (None, false, false) };
                let unit = self.galaxy.unit(structure).clone();
                let Some(&(_, price)) = rows.iter().find(|&&(id, _)| unit.id == Some(id)) else {
                    return (None, false, false);
                };
                let galaxy = &mut self.galaxy;
                if !sabotage_structure(galaxy, database, (Some((actor, owner)), planet), (structure, price, false)) {
                    return (None, false, false);
                }
                let name = database.types.at(unit.kind).map(|kind| kind.name().to_owned()).unwrap_or_default();
                hooks.signal(self, None, "STORY_GALACTIC_SABOTAGE", &name);
                hooks.told(Told::Invalidated);
                (Some(Picked::Sabotaged(Box::new(unit))), true, false)
            }
            (PanelPick::Market { item }, PanelRows::Market { items, rows, respawn }) => {
                let named =
                    |row: &&MarketRow| items.get(row.item).is_some_and(|at| key(Some(&at.name)) == key(Some(&item)));
                let Some(row) = rows.iter().find(named) else { return (None, false, false) };
                let name = items[row.item].name.clone();
                hooks.signal(self, None, "STORY_BUY_BLACK_MARKET", &name);
                let at = (actor, owner, planet);
                let done = complete_purchase(&mut self.galaxy, database, &items, at, (row, respawn));
                (done.then_some(Picked::Bought(name)), done, false)
            }
            _ => (None, false, false),
        }
    }
}
