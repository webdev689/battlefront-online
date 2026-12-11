//! Spying on planets (`galacticspy.js`): for how long, where it may spy, and spying; what a spy sees is
//! [`crate::stealth::spy_mask`].

use xml::{Database, Node, Object};

use crate::hero_respawn::{ability_respawn_time, schedule_hero_respawn};
use crate::record::{GalacticUnit, Galaxy, VisibilityModifier};
use crate::stealth::spy_mask;
use crate::victory::allied;

/// Whether a value says yes: yes, true or 1, in any case (`yes`).
fn yes(value: Option<&str>) -> bool {
    matches!(value.unwrap_or_default().trim().to_lowercase().as_str(), "yes" | "true" | "1")
}

fn key(name: &str) -> String {
    name.to_uppercase()
}

/// How long a spy sees (`spyDuration`): the ability's Duration_In_Secs, else 30 seconds.
#[must_use]
pub fn spy_duration(ability: &Node) -> f64 {
    let seconds = ability.num("Duration_In_Secs").unwrap_or(0.0);
    if seconds > 0.0 { seconds } else { 30.0 }
}

/// Whether an owner may spy on a planet (`canSpy`): one not in the background, not destroyed and not its ally's.
#[must_use]
pub fn can_spy(galaxy: &Galaxy, database: &Database, owner: Option<&str>, planet: usize) -> bool {
    galaxy
        .planets
        .get(planet)
        .is_some_and(|at| !at.background && !at.destroyed && !allied(database, owner, at.owner.as_deref()))
}

/// What spying did, for the turn: whether the ability landed on the ground (for the story) and whether the spy left
/// to respawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spied {
    pub landed: bool,
    pub despawned: bool,
}

/// Spies on a planet (`activateSpy`), where the owner may and the spy lives: the owner sees what the ability shows,
/// for its time, at the planet, or at every planet not in the background within the type's
/// Galactic_Influence_Range; a spy whose ability Causes_Despawn leaves to respawn by the ability's time. None where
/// it may not (the turn plays the refusal); the turn plays the ability's sound and tells the battles.
pub fn activate_spy(
    galaxy: &mut Galaxy,
    database: &Database,
    (actor, owner, planet): (&GalacticUnit, Option<&str>, usize),
    ability: &Node,
    kind: Option<&Object<'_>>,
) -> Option<Spied> {
    if !can_spy(galaxy, database, owner, planet) || actor.dead {
        return None;
    }
    let mask = spy_mask(ability);
    let range =
        kind.and_then(|kind| kind.num("Galactic_Influence_Range")).filter(|range| !range.is_nan()).unwrap_or(0.0);
    let expires = galaxy.time + spy_duration(ability);
    let source = format!("SPY:{}", key(kind.map_or(ability.tag.as_str(), |kind| kind.name())));
    let centre = galaxy.planets[planet].pos;
    let near =
        |pos: [f64; 3]| pos.iter().zip(centre).map(|(at, from)| libm::pow(at - from, 2.0)).sum::<f64>() < range * range;
    let targets: Vec<usize> = if range > 0.0 {
        (0..galaxy.planets.len()).filter(|&at| !galaxy.planets[at].background && near(galaxy.planets[at].pos)).collect()
    } else {
        vec![planet]
    };
    for at in targets {
        let modifier = VisibilityModifier {
            owner: owner.map(str::to_owned),
            source: source.clone(),
            mask,
            expires: Some(expires),
        };
        galaxy.planets[at].visibility_modifiers.push(modifier);
    }
    let landed = key(ability.val("Activation_Style").unwrap_or_default()) == "GROUND_ACTIVATED";
    let despawned = yes(ability.val("Causes_Despawn"));
    if despawned {
        let mut random = galaxy.random.clone();
        let time = ability_respawn_time(Some(ability), &mut || random.draw());
        galaxy.random = random;
        schedule_hero_respawn(galaxy, database, (actor, planet), (owner, None), (time, true));
    }
    Some(Spied { landed, despawned })
}
