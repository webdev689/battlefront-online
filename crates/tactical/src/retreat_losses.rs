//! What a retreat loses and what stops one (`retreat.js`'s `attrition`, `mitigation`, `carriesNamedHero` and
//! `hasRetreatPrevention`).

use xml::{Database, Node, Object};

use crate::retreat::{BattleKind, Retreat, RetreatBattle};

impl<P: Copy + PartialEq, E: Copy + PartialEq> Retreat<P, E> {
    /// The chance each unit going is lost (`attrition`): the constants' for the kind of battle, and on land the
    /// chance of running a blockade where the player's faction does not hold the orbit and nothing they have lets
    /// them run it; at most 1.
    pub(crate) fn attrition<B: RetreatBattle<Player = P, Entity = E>>(
        &self,
        battle: &B,
        database: &Database,
        player: P,
    ) -> f64 {
        let constants = database.constants();
        let tag = format!("{}_Retreat_Attrition_Factor", self.rules.kind.prefix());
        let mut chance = constants.num(&tag).unwrap_or(0.0);
        if self.rules.kind == BattleKind::Land
            && battle.blockaded(player)
            && !battle.everything(player).into_iter().any(|entity| {
                let kind = battle.type_of(database, entity);
                kind.and_then(|kind| kind.bool("Prevents_Blockade_Run_Attrition")) == Some(true)
            })
        {
            chance += constants.num("Blockade_Run_Attrition_Factor").unwrap_or(0.0);
        }
        js::min(1.0, chance)
    }

    /// The protection from those losses all the player has gives (`mitigation`): in each stacking category the most
    /// any Retreat_Protection_Ability gives (each from 0 up to but not 1, else none), summed in the order the
    /// categories were first met.
    pub(crate) fn mitigation<B: RetreatBattle<Player = P, Entity = E>>(
        &self,
        battle: &B,
        database: &Database,
        player: P,
    ) -> f64 {
        let mut best: Vec<(f64, f64)> = Vec::new();
        for entity in battle.everything(player) {
            let Some(kind) = battle.type_of(database, entity) else { continue };
            let blocks = kind.sub("Abilities");
            for ability in blocks.iter().flat_map(|block| block.all("Retreat_Protection_Ability")) {
                let given = ability.num("Retreat_Loss_Mitigation").unwrap_or(0.0);
                let given = if (0.0..1.0).contains(&given) { given } else { 0.0 };
                let category = ability.num("Stacking_Category").unwrap_or(0.0);
                match best.iter_mut().find(|(met, _)| *met == category) {
                    Some((_, most)) => *most = js::max(*most, given),
                    None => best.push((category, js::max(0.0, given))),
                }
            }
        }
        best.iter().fold(0.0, |sum, (_, most)| sum + most)
    }

    /// Whether an entity is or holds a named hero (`carriesNamedHero`), through all it holds, each once.
    pub(crate) fn carries_named_hero<B: RetreatBattle<Player = P, Entity = E>>(
        &self,
        battle: &B,
        database: &Database,
        entity: E,
        seen: &mut Vec<E>,
    ) -> bool {
        if seen.contains(&entity) {
            return false;
        }
        seen.push(entity);
        let named = |kind: Option<Object<'_>>| kind.and_then(|kind| kind.bool("Is_Named_Hero")) == Some(true);
        if named(battle.type_of(database, entity)) || named(battle.carried(database, entity)) {
            return true;
        }
        battle
            .parts(entity)
            .into_iter()
            .any(|part| part != entity && self.carries_named_hero(battle, database, part, seen))
    }
}

/// Whether a type stops its side retreating (`hasRetreatPrevention`): it, or a type its company or squadron is made of,
/// has a Retreat_Prevention_Ability not written as off from the start.
#[must_use]
pub fn has_retreat_prevention(database: &Database, kind: &Object<'_>) -> bool {
    if prevents(kind) {
        return true;
    }
    let mut made_of = kind.list("Company_Units");
    made_of.extend(kind.list("Squadron_Units"));
    made_of
        .into_iter()
        .any(|name| database.object_type(name).is_some_and(|other| other.place() != kind.place() && prevents(&other)))
}

fn prevents(kind: &Object<'_>) -> bool {
    let on = |ability: &Node| {
        let enabled = ability.val("Initially_Enabled").unwrap_or("Yes").to_ascii_lowercase();
        !matches!(enabled.as_str(), "no" | "false" | "0")
    };
    kind.sub("Abilities").iter().any(|block| {
        block
            .children
            .iter()
            .any(|ability| ability.tag.eq_ignore_ascii_case("RETREAT_PREVENTION_ABILITY") && on(ability))
    })
}
