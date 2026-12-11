//! The black market (`blackmarket.js`): its items, what is locked until bought, prices, the offers a corrupted planet
//! makes, the respawn a purchase costs, and buying, by a human's panel or the AI's draw.

use xml::{Database, Node, parse};

use crate::economy::adjust_credits;
use crate::hero_respawn::schedule_hero_respawn;
use crate::panel::PanelSide;
use crate::planet_abilities::tech_factor;
use crate::record::{GalacticUnit, Galaxy, Planet, Player};

/// A name as the market compares it: trimmed, in capitals (`key`).
fn key(name: Option<&str>) -> String {
    js::trim(name.unwrap_or_default()).to_uppercase()
}

fn yes(value: &str) -> bool {
    matches!(js::trim(value).to_lowercase().as_str(), "yes" | "true" | "1")
}

/// A value's words, split at spaces and commas.
fn words(value: &str) -> Vec<String> {
    value
        .split(|character: char| js::is_space(character) || character == ',')
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// An item of the black market, as `BlackMarketItems.xml` writes it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MarketItem {
    pub name: String,
    pub faction: String,
    pub tech: f64,
    pub abilities: Vec<String>,
    pub cost: f64,
    pub uncommon: f64,
    pub icon: String,
    pub title: String,
    pub description: String,
    pub units: Vec<String>,
    pub tutorial_tech: f64,
    pub tutorial_cost: f64,
}

/// The items of `BlackMarketItems.xml` (`loadBlackMarket`), where the file has any: each element of its root with a
/// Name.
#[must_use]
pub fn black_market_items(source: Option<&[u8]>) -> Vec<MarketItem> {
    let root = parse(source.unwrap_or(b"<x/>"));
    let Some(top) = root.children.first() else { return Vec::new() };
    let text = |node: &Node, tag: &str| node.val(tag).unwrap_or_default().to_owned();
    let number = |node: &Node, tag: &str, fallback: f64| node.num(tag).unwrap_or(fallback);
    top.children
        .iter()
        .filter_map(|node| {
            let name = node.attr("Name").filter(|name| !name.is_empty())?;
            Some(MarketItem {
                name: name.to_owned(),
                faction: text(node, "Faction"),
                tech: number(node, "Tech_Level", 0.0),
                abilities: words(&text(node, "Ability_Names")),
                cost: number(node, "Base_Cost_Credits", 0.0),
                uncommon: number(node, "Uncommon_Price_Multiplier", 1.0),
                icon: text(node, "Icon_Name"),
                title: text(node, "Localized_Name"),
                description: text(node, "Localized_Description"),
                units: words(&text(node, "Used_By_Units")),
                tutorial_tech: number(node, "Tutorial_Tech_Level", 0.0),
                tutorial_cost: number(node, "Tutorial_Base_Cost_Credits", 0.0),
            })
        })
        .collect()
}

/// The item that grants an ability, by its name (`itemFor`).
#[must_use]
pub fn item_for<'a>(items: &'a [MarketItem], ability: &str) -> Option<&'a MarketItem> {
    items.iter().find(|item| item.abilities.iter().any(|name| key(Some(name)) == key(Some(ability))))
}

/// Whether an ability is locked until its item is bought (`marketLocked`): in a campaign, where it must be bought and
/// an item grants it that is not among those bought.
#[must_use]
pub fn market_locked(items: &[MarketItem], (campaign, must_buy): (bool, bool), name: &str, bought: &[String]) -> bool {
    if !campaign || !must_buy || name.is_empty() {
        return false;
    }
    item_for(items, name).is_some_and(|item| !bought.iter().any(|done| key(Some(done)) == key(Some(&item.name))))
}

/// Whether a galactic ability is locked for an owner (`galacticAbilityLocked`): it Must_Be_Bought_On_Black_Market,
/// and by its GUI_Activated_Ability_Name or its Name an item grants it that the owner has not bought.
#[must_use]
pub fn galactic_ability_locked(galaxy: &Galaxy, items: &[MarketItem], owner: Option<&str>, ability: &Node) -> bool {
    if !yes(ability.val("Must_Be_Bought_On_Black_Market").unwrap_or_default()) {
        return false;
    }
    let bought = galaxy
        .players
        .iter()
        .find(|player| key(Some(&player.faction)) == key(owner))
        .map_or(&[][..], |player| &player.black_market[..]);
    [ability.val("GUI_Activated_Ability_Name"), ability.attr("Name")]
        .into_iter()
        .flatten()
        .any(|name| !name.is_empty() && market_locked(items, (true, true), name, bought))
}

fn adjustment(database: &Database, faction: &str) -> f64 {
    database
        .faction(faction)
        .and_then(|faction| faction.num("Displayed_Tech_Level_Adjustment"))
        .filter(|value| *value != 0.0)
        .unwrap_or(0.0)
}

/// A player's tech level as shown (`techOf`).
fn tech_of(database: &Database, player: &Player) -> f64 {
    player.tech + adjustment(database, &player.faction)
}

/// A faction's tech level as shown (`displayedTech`): its player's, 0 where none, and its adjustment.
#[must_use]
pub fn displayed_tech(galaxy: &Galaxy, database: &Database, faction: &str) -> f64 {
    let player = galaxy.players.iter().find(|player| key(Some(&player.faction)) == key(Some(faction)));
    player.map_or(0.0, |player| player.tech) + adjustment(database, faction)
}

/// What an item costs at a planet (`itemPrice`): its base cost and the planet's Planet_Black_Market_Modifier, by the
/// ability's Price_Modifier and the buyer's tech factor; the tutorial's own cost in a tutorial. The item's uncommon
/// multiplier where it is above the tech of every other player for a human buyer, else of the faction it is of;
/// rounded, at least 0. The buyer is by its place among the players.
#[must_use]
pub fn item_price(
    galaxy: &Galaxy,
    database: &Database,
    (item, planet): (&MarketItem, &Planet),
    ability: Option<&Node>,
    buyer: Option<usize>,
) -> f64 {
    let player = buyer.map(|at| &galaxy.players[at]);
    let tutorial = player.is_some_and(|player| player.tutorial);
    let tech = if tutorial { item.tutorial_tech } else { item.tech };
    let mut price = if tutorial { item.tutorial_cost } else { item.cost };
    if !tutorial {
        let modifier =
            database.types.at(planet.kind).and_then(|kind| kind.num("Planet_Black_Market_Modifier")).unwrap_or(0.0);
        let scale = ability.map_or(1.0, |ability| ability.num("Price_Modifier").unwrap_or(1.0));
        let factor = player.map_or(1.0, |player| tech_factor(galaxy, database, Some(&player.faction)));
        price = (price + modifier) * scale * factor;
    }
    let human = player
        .filter(|player| galaxy.humans.as_ref().is_some_and(|humans| humans.contains(&key(Some(&player.faction)))));
    if human.is_some() {
        let highest = galaxy
            .players
            .iter()
            .enumerate()
            .filter(|(at, _)| Some(*at) != buyer)
            .fold(-1.0, |most, (_, other)| js::max(most, tech_of(database, other)));
        if highest < tech {
            price *= item.uncommon;
        }
    } else if let Some(owner) =
        galaxy.players.iter().find(|player| key(Some(&player.faction)) == key(Some(&item.faction)))
        && tech_of(database, owner) < tech
    {
        price *= item.uncommon;
    }
    js::max(0.0, js::round(price))
}

/// An item offered: its place among the items, its price, and whether the buyer has it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarketRow {
    pub item: usize,
    pub price: f64,
    pub bought: bool,
}

/// What a planet's market offers a player (`offers`): the items of the planet's owner's faction, priced.
#[must_use]
pub fn offers(
    galaxy: &Galaxy,
    database: &Database,
    items: &[MarketItem],
    (player, planet): (usize, usize),
    ability: Option<&Node>,
) -> Vec<MarketRow> {
    let at = &galaxy.planets[planet];
    let bought = &galaxy.players[player].black_market;
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| key(Some(&item.faction)) == key(at.owner.as_deref()))
        .map(|(index, item)| MarketRow {
            item: index,
            price: item_price(galaxy, database, (item, at), ability, Some(player)),
            bought: bought.iter().any(|name| key(Some(name)) == key(Some(&item.name))),
        })
        .collect()
}

/// How long the buyer is gone (`rollRespawn`): between its tech level's Min_Respawn_Times and Max_Respawn_Times, by a
/// draw; 0, drawing nothing, where none is given for a level of 1 to 5.
pub fn roll_respawn(
    galaxy: &Galaxy,
    database: &Database,
    player: &Player,
    ability: &Node,
    draw: &mut dyn FnMut() -> f64,
) -> f64 {
    let list = |tag: &str| -> Vec<f64> {
        words(ability.val(tag).unwrap_or_default())
            .iter()
            .map(|word| js::parse_float(word))
            .filter(|value| value.is_finite())
            .collect()
    };
    let (lo, hi) = (list("Min_Respawn_Times"), list("Max_Respawn_Times"));
    let index = displayed_tech(galaxy, database, &player.faction) - 1.0;
    #[expect(clippy::manual_range_contains, reason = "a level not a number passes, as in the reference")]
    if lo.is_empty() || index < 0.0 || index > 4.0 {
        return 0.0;
    }
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a level of 0 to 4")]
    let at = (index.fract() == 0.0).then_some(index as usize);
    let a = at.and_then(|at| lo.get(at)).copied().unwrap_or(0.0);
    let b = at.and_then(|at| hi.get(at)).copied().unwrap_or(a);
    a + (b - a) * draw()
}

/// Buys an item offered, where the player can pay (`buyItem`). Whether it did.
pub fn buy_item(
    galaxy: &mut Galaxy,
    database: &Database,
    items: &[MarketItem],
    player: usize,
    row: &MarketRow,
) -> bool {
    if galaxy.players[player].credits < row.price {
        return false;
    }
    let faction = galaxy.players[player].faction.clone();
    adjust_credits(galaxy, database, &faction, -row.price);
    galaxy.players[player].black_market.push(items[row.item].name.clone());
    true
}

/// A human's purchase from the panel (`completePurchase`), where the actor's owner is a player, the actor lives, can
/// pay and has not bought it: bought, and the actor leaves to respawn; the turn has the story despawn it.
pub fn complete_purchase(
    galaxy: &mut Galaxy,
    database: &Database,
    items: &[MarketItem],
    (actor, owner, planet): (&GalacticUnit, Option<&str>, usize),
    (row, respawn): (&MarketRow, f64),
) -> bool {
    let Some(player) = galaxy.players.iter().position(|player| key(Some(&player.faction)) == key(owner)) else {
        return false;
    };
    let at = &galaxy.players[player];
    let name = &items[row.item].name;
    if actor.dead || row.price > at.credits || at.black_market.iter().any(|done| key(Some(done)) == key(Some(name))) {
        return false;
    }
    buy_item(galaxy, database, items, player, row);
    schedule_hero_respawn(galaxy, database, (actor, planet), (owner, None), (respawn, true));
    true
}

/// The AI's pick of the items it can pay and that cost something, by their prices, by a draw (`aiChoice`); none,
/// drawing nothing, where there is none.
pub fn ai_choice(rows: &[MarketRow], credits: f64, draw: &mut dyn FnMut() -> f64) -> Option<MarketRow> {
    let can: Vec<&MarketRow> = rows.iter().filter(|row| row.price <= credits && row.price > 0.0).collect();
    let last = **can.last()?;
    let total: f64 = can.iter().map(|row| row.price).sum();
    let mut at = draw() * total;
    for row in can {
        at -= row.price;
        if at <= 0.0 {
            return Some(*row);
        }
    }
    Some(last)
}

/// Whether an owner may use a planet's market (`canBlackMarket`): the planet is held, by black market corruption (6),
/// its owner playable, and its holder is not the owner or among the owner's Allies.
#[must_use]
pub fn can_black_market(database: &Database, owner: Option<&str>, planet: &Planet) -> bool {
    let seller = planet.political_owner.as_deref().or(planet.owner.as_deref());
    seller.is_some_and(|seller| !seller.is_empty())
        && planet.current_corruption.unwrap_or(-1) == 6
        && playable(database, planet.owner.as_deref())
        && key(seller) != key(owner)
        && !allies(database, owner, seller)
}

fn playable(database: &Database, faction: Option<&str>) -> bool {
    faction
        .and_then(|faction| database.faction(faction))
        .is_some_and(|faction| faction.bool("Is_Playable") == Some(true))
}

fn allies(database: &Database, owner: Option<&str>, seller: Option<&str>) -> bool {
    owner
        .and_then(|owner| database.faction(owner))
        .is_some_and(|faction| faction.list("Allies").iter().any(|name| key(Some(name)) == key(seller)))
}

/// What using a market did: refused; a human's panel offered the rows, with the respawn rolled (the turn offers it,
/// and opens the market where local and there are rows); or the AI bought a row, or did not.
#[derive(Debug, Clone, PartialEq)]
pub enum MarketActivation {
    Refused,
    Offered { rows: Vec<MarketRow>, respawn: f64 },
    Bought(Option<MarketRow>),
}

/// Uses a planet's market (`activateBlackMarket`), where the owner is a player, the items are loaded and it may: the
/// respawn is rolled and the rows priced; a human is offered them; the AI buys one it picks, and the actor leaves to
/// respawn.
pub fn activate_black_market(
    galaxy: &mut Galaxy,
    database: &Database,
    items: Option<&[MarketItem]>,
    (actor, owner, planet): (&GalacticUnit, Option<&str>, usize),
    (ability, side): (&Node, PanelSide),
) -> MarketActivation {
    let Some(player) = galaxy.players.iter().position(|player| key(Some(&player.faction)) == key(owner)) else {
        return MarketActivation::Refused;
    };
    let at = &galaxy.planets[planet];
    let seller = at.political_owner.as_deref().or(at.owner.as_deref());
    let Some(items) = items else { return MarketActivation::Refused };
    if at.current_corruption.unwrap_or(-1) != 6
        || !playable(database, at.owner.as_deref())
        || key(seller) == key(owner)
        || allies(database, owner, seller)
    {
        return MarketActivation::Refused;
    }
    let mut random = galaxy.random.clone();
    let respawn = roll_respawn(galaxy, database, &galaxy.players[player], ability, &mut || random.draw());
    galaxy.random = random;
    let rows = offers(galaxy, database, items, (player, planet), Some(ability));
    if side != PanelSide::Ai {
        return MarketActivation::Offered { rows, respawn };
    }
    let mut random = galaxy.random.clone();
    let row = ai_choice(&rows, galaxy.players[player].credits, &mut || random.draw());
    galaxy.random = random;
    let Some(row) = row.filter(|row| buy_item(galaxy, database, items, player, row)) else {
        return MarketActivation::Bought(None);
    };
    schedule_hero_respawn(galaxy, database, (actor, planet), (owner, None), (respawn, true));
    MarketActivation::Bought(Some(row))
}
