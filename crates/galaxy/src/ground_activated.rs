//! Every ground-activated ability a hero holds, used at its planet (`planetdestruction.js`'s `groundActivated`).

use xml::{Database, Node};

use super::{activate_planet_destruction, activate_political, key, yes};
use crate::overrides::ability_enabled;
use crate::record::{GalacticUnit, Galaxy, UnitPlace};
use crate::victory::Victory;
use crate::{
    CorruptionActivation, CorruptionTurn, Hacked, MarketActivation, MarketItem, PanelSide, Sabotaged, Siphoned,
    SliceActivation, Spied, activate_black_market, activate_corruption, activate_hack, activate_removal,
    activate_sabotage, activate_siphon, activate_slicer, activate_spy, galactic_ability_locked,
};

/// The abilities ground-activated where they do not say (`defaultStyle`).
const GROUND_BY_DEFAULT: [&str; 9] = [
    "PLANET_DESTRUCTION_ABILITY",
    "NEUTRALIZE_HERO_ABILITY",
    "BLACK_MARKET_ABILITY",
    "CORRUPTION_ABILITY",
    "REMOVE_CORRUPTION_ABILITY",
    "SIPHON_CREDITS_ABILITY",
    "SLICER_ABILITY",
    "GALACTIC_SABOTAGE_ABILITY",
    "HACK_SUPER_WEAPON_ABILITY",
];

/// What the turn gives the abilities: the owner's panel side, corruption's turn, the black market's items where
/// loaded, whether the hero's, its record's or the game's abilities are disabled, and victory, where it runs.
#[derive(Debug)]
pub struct GroundContext<'a> {
    pub side: PanelSide,
    pub corruption: CorruptionTurn,
    pub items: Option<&'a [MarketItem]>,
    pub disabled: bool,
    pub victory: Option<&'a mut Victory>,
}

/// What an ability did, by its kind; sabotage none where the planet or galaxy bars it.
#[derive(Debug, Clone, PartialEq)]
pub enum GroundOutcome {
    PlanetDestroyed(bool),
    Neutralized(bool),
    Market(MarketActivation),
    Corruption(CorruptionActivation),
    Removal(bool),
    Siphon(Siphoned),
    Slicer(SliceActivation),
    Hack(Hacked),
    Spy(Option<Spied>),
    Political(bool),
    Sabotage(Option<Sabotaged>),
}

impl GroundOutcome {
    /// Whether it fired, as the reference's activators answer.
    #[must_use]
    pub fn fired(&self) -> bool {
        match self {
            Self::PlanetDestroyed(done) | Self::Neutralized(done) | Self::Removal(done) | Self::Political(done) => {
                *done
            }
            Self::Market(done) => matches!(done, MarketActivation::Bought(Some(_))),
            Self::Corruption(done) => matches!(done, CorruptionActivation::Corrupted(Some(_))),
            Self::Siphon(done) => *done == Siphoned::Started,
            Self::Slicer(done) => matches!(done, SliceActivation::Sliced(Some(outcome)) if outcome.success),
            Self::Hack(done) => matches!(done, Hacked::Done { .. }),
            Self::Spy(done) => done.is_some(),
            Self::Sabotage(done) => {
                matches!(done, Some(Sabotaged::Vigilance | Sabotaged::Done { done: true, .. }))
            }
        }
    }
}

/// What a hero's ground-activated abilities did: each used, by the type holding it, whether any fired, and whether
/// the story despawns the hero (one fired that Causes_Despawn).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GroundActivated {
    pub outcomes: Vec<(usize, GroundOutcome)>,
    pub activated: bool,
    pub despawn: bool,
}

/// Uses every ground-activated ability a hero holds at its planet (`groundActivated`): a hero alive, at a planet, not
/// in its garrison or structures, of the type asked for where one is; its company's or squadron's members' abilities,
/// else its own, each where ground-activated (by default for the galactic abilities), enabled for its owner, not
/// disabled and not locked until bought on the black market. Neutralizing a hero is the story's, by `neutralize`.
pub fn ground_activated(
    galaxy: &mut Galaxy,
    database: &Database,
    (actor, owner, place, planet): (&GalacticUnit, Option<&str>, UnitPlace, Option<usize>),
    filter: Option<&str>,
    mut context: GroundContext<'_>,
    neutralize: &mut dyn FnMut(&Node) -> bool,
) -> GroundActivated {
    let mut done = GroundActivated::default();
    let Some(planet) = planet.filter(|_| !actor.dead) else { return done };
    if matches!(place, UnitPlace::Garrison { .. } | UnitPlace::GroundStructure { .. }) {
        return done;
    }
    let Some(root) = database.types.at(actor.carries.unwrap_or(actor.kind)) else { return done };
    if filter.is_some_and(|wanted| !wanted.is_empty() && key(Some(root.name())) != key(Some(wanted))) {
        return done;
    }
    let members: Vec<&str> = [root.list("Company_Units"), root.list("Squadron_Units")].concat();
    let types: Vec<_> = if members.is_empty() {
        vec![root]
    } else {
        members.into_iter().filter_map(|name| database.object_type(name)).collect()
    };
    for kind in types {
        let abilities: Vec<Node> =
            kind.sub("Abilities").iter().flat_map(|block| block.children.iter().cloned()).collect();
        for ability in &abilities {
            let tag = key(Some(&ability.tag));
            let default = if GROUND_BY_DEFAULT.contains(&tag.as_str()) { "Ground_Activated" } else { "" };
            let style = ability
                .child("Activation_Style")
                .map_or(default, |_| ability.val("Activation_Style").unwrap_or_default());
            if key(Some(style)) != "GROUND_ACTIVATED" || !ability_enabled(galaxy, owner, kind.name(), ability) {
                continue;
            }
            if context.disabled || galactic_ability_locked(galaxy, context.items.unwrap_or_default(), owner, ability) {
                continue;
            }
            let at = (actor, owner, planet);
            let outcome = match tag.as_str() {
                "PLANET_DESTRUCTION_ABILITY" => GroundOutcome::PlanetDestroyed(activate_planet_destruction(
                    galaxy,
                    database,
                    context.victory.as_deref_mut(),
                    at,
                )),
                "NEUTRALIZE_HERO_ABILITY" => GroundOutcome::Neutralized(neutralize(ability)),
                "BLACK_MARKET_ABILITY" => GroundOutcome::Market(activate_black_market(
                    galaxy,
                    database,
                    context.items,
                    at,
                    (ability, context.side),
                )),
                "CORRUPTION_ABILITY" => GroundOutcome::Corruption(activate_corruption(
                    galaxy,
                    database,
                    (actor, owner, planet, Some(place)),
                    context.corruption,
                )),
                "REMOVE_CORRUPTION_ABILITY" => {
                    GroundOutcome::Removal(activate_removal(galaxy, database, (owner, planet), ability))
                }
                "SIPHON_CREDITS_ABILITY" => {
                    GroundOutcome::Siphon(activate_siphon(galaxy, database, at, ability, Some(kind.place())))
                }
                "SLICER_ABILITY" => GroundOutcome::Slicer(activate_slicer(galaxy, database, at, ability, context.side)),
                "HACK_SUPER_WEAPON_ABILITY" => GroundOutcome::Hack(activate_hack(galaxy, database, at, context.side)),
                "SYSTEM_SPY_ABILITY" => GroundOutcome::Spy(activate_spy(galaxy, database, at, ability, Some(&kind))),
                "POLITICAL_CONTROL_BONUS_ABILITY" | "SABOTAGE_POLITICAL_CONTROL_ABILITY" => {
                    GroundOutcome::Political(activate_political(galaxy, database, at, ability))
                }
                "GALACTIC_SABOTAGE_ABILITY" => GroundOutcome::Sabotage(
                    (!galaxy.planets[planet].sabotage_restricted && !galaxy.sabotage_off)
                        .then(|| activate_sabotage(galaxy, database, at, ability, context.side)),
                ),
                _ => continue,
            };
            let fired = outcome.fired();
            if fired && yes(ability.val("Causes_Despawn")) {
                done.despawn = true;
            }
            done.activated |= fired;
            done.outcomes.push((kind.place(), outcome));
        }
    }
    done
}
