//! The galaxy a campaign starts with (`galaxy.js`'s `startingGalaxy`): its planets, trade routes and the jumps between
//! planets, the forces the campaign places, and its players.

use indexmap::IndexMap;
use js::{hypot, number, trim};
use xml::{CampaignData, Database, Object};

use crate::forces::place_starting_force;
use crate::record::{Galaxy, Link, Planet, Player, Route};
use crate::tech::unlock_below_tech;

/// A planet's radius at a scale of 1 (`PLANET_RADIUS`).
pub const PLANET_RADIUS: f64 = 4.92;

fn same(a: &str, b: &str) -> bool {
    trim(a).to_uppercase() == trim(b).to_uppercase()
}

/// A position: a value's first three numbers, each 0 where missing or not a number (`vec3`).
fn position(object: &Object<'_>, key: &str) -> [f64; 3] {
    let values = object.vec(key).unwrap_or_else(|| vec![0.0; 3]);
    let at = |index: usize| values.get(index).copied().filter(|value| !value.is_nan()).unwrap_or(0.0);
    [at(0), at(1), at(2)]
}

/// A value of a row the reference reads past its end as `undefined`, written as JavaScript writes it.
fn part<'a>(row: &[&'a str], index: usize) -> &'a str {
    row.get(index).copied().unwrap_or("undefined")
}

/// A number as `+text || 0` reads it.
fn number_or_zero(text: Option<&str>) -> f64 {
    let value = text.map_or(f64::NAN, number);
    if value.is_nan() { 0.0 } else { value }
}

/// Rows by their first value in capitals, a later row taking an earlier's values in its place (`perFaction`).
fn per_faction<'a>(campaign: &Object<'a>, key: &str) -> IndexMap<String, Vec<&'a str>> {
    let mut rows = IndexMap::new();
    for row in campaign.tuples(key) {
        rows.insert(row[0].to_uppercase(), row[1..].to_vec());
    }
    rows
}

/// A faction's first value of rows by faction.
fn first_value<'a>(rows: &IndexMap<String, Vec<&'a str>>, key: &str) -> Option<&'a str> {
    rows.get(key).and_then(|row| row.first().copied())
}

/// The galaxy a campaign starts with (`startingGalaxy`), the campaign by its place among the campaign data's.
///
/// # Panics
/// Where the campaign data has no campaign at that place.
#[must_use]
pub fn starting_galaxy(database: &Database, data: &CampaignData, campaign: usize) -> Galaxy {
    let object = data.campaigns.at(campaign).expect("a campaign");
    let mut galaxy = Galaxy { campaign: Some(campaign), ..Galaxy::default() };
    let mut by_name: IndexMap<String, usize> = IndexMap::new();
    for name in object.list("Locations") {
        let Some(kind) = database.object_type(name) else { continue };
        if by_name.contains_key(&kind.name().to_uppercase()) {
            continue;
        }
        let behaviours = kind.list("Behavior");
        let index = galaxy.planets.len();
        galaxy.planets.push(Planet {
            kind: kind.place(),
            index,
            name: kind.name().to_owned(),
            pos: position(&kind, "Galactic_Position"),
            background: kind.bool("In_Background") == Some(true)
                || !behaviours.iter().any(|behaviour| same(behaviour, "PLANET")),
            selectable: behaviours.iter().any(|behaviour| same(behaviour, "SELECTABLE")),
            current_corruption: Some(-1),
            ..Planet::default()
        });
        by_name.insert(kind.name().to_uppercase(), index);
    }
    let at = |name: &str| by_name.get(&trim(name).to_uppercase()).copied();
    for row in object.tuples("Corruption_Level_Override") {
        if let Some(planet) = at(row[0]) {
            let level = number(part(&row, 1));
            galaxy.planets[planet].current_corruption = Some(if level >= 1.0 { 3 } else { -1 });
        }
    }
    for name in object.list("Trade_Routes") {
        let Some(route) = data.routes.place(name) else { continue };
        let kind = data.routes.at(route).expect("a route");
        let (Some(a), Some(b)) = (at(kind.str("Point_A")), at(kind.str("Point_B"))) else { continue };
        galaxy.routes.push(Route { kind: route, a, b });
    }
    let (credits, tech) = (per_faction(&object, "Starting_Credits"), per_faction(&object, "Starting_Tech_Level"));
    let (max_tech, ai, home) = (
        per_faction(&object, "Max_Tech_Level"),
        per_faction(&object, "AI_Player_Control"),
        per_faction(&object, "Home_Location"),
    );
    let neutral = database.factions.iter().find(|faction| faction.bool("Is_Neutral") == Some(true));
    for planet in &mut galaxy.planets {
        planet.owner = neutral.map(|faction| faction.name().to_owned());
        let scale = database.types.at(planet.kind).and_then(|kind| kind.num("Scale_Factor")).unwrap_or(1.0);
        planet.radius = scale * PLANET_RADIUS;
    }
    for row in object.tuples("Special_Case_Production") {
        let (Some(planet), Some(kind)) = (at(part(&row, 1)), database.object_type(part(&row, 2))) else { continue };
        if kind.bool("Build_Requires_Initial_Placement") == Some(true) {
            galaxy.planets[planet].special_production.push(kind.name().to_uppercase());
        }
    }
    let forces: Vec<(&str, Option<usize>, &str)> =
        object.tuples("Starting_Forces").into_iter().map(|row| (row[0], at(part(&row, 1)), part(&row, 2))).collect();
    let mut entered = Vec::new();
    for planet in 0..galaxy.planets.len() {
        for &(faction, _, type_name) in forces.iter().filter(|force| force.1 == Some(planet)) {
            let (Some(kind), Some(faction)) = (database.object_type(type_name), database.faction(faction)) else {
                continue;
            };
            let faction = faction.name();
            galaxy.planets[planet].forces.push((faction.to_owned(), kind.place()));
            galaxy.planets[planet].owner = Some(faction.to_owned());
            place_starting_force(&mut galaxy, database, (planet, Some(faction), kind.place()), &mut entered);
        }
    }
    let mut factions: Vec<&String> = Vec::new();
    for name in credits.keys().chain(ai.keys()).chain(home.keys()) {
        if !factions.contains(&name) {
            factions.push(name);
        }
    }
    for key in factions {
        let Some(faction) = database.faction(key) else { continue };
        let first = |rows| first_value(rows, key);
        galaxy.players.push(Player {
            faction: faction.name().to_owned(),
            ai: first(&ai).map(str::to_owned),
            credits: number_or_zero(first(&credits)),
            tech: number_or_zero(first(&tech)),
            max_tech: if max_tech.contains_key(key) { number_or_zero(first(&max_tech)) } else { 5.0 },
            home: if home.contains_key(key) {
                at(first(&home).unwrap_or("undefined")).map_or(-1, |planet| i64::try_from(planet).expect("few planets"))
            } else {
                -1
            },
            advisor_hints: [true; 3],
            advisor_hint_frame: 90.0,
            ..Player::default()
        });
    }
    galaxy.links = links(database, data, &galaxy);
    for planet in &mut galaxy.planets {
        let benefits = planet
            .owner
            .as_deref()
            .filter(|owner| !owner.is_empty())
            .and_then(|owner| database.faction(owner))
            .is_some_and(|faction| faction.bool("Benefits_From_Corruption") == Some(true));
        if benefits && planet.current_corruption.unwrap_or(-1) == -1 {
            planet.current_corruption = Some(3);
        }
    }
    for player in &mut galaxy.players {
        unlock_below_tech(database, player);
    }
    galaxy.active = object.str("Starting_Active_Player").to_owned();
    galaxy.auto_reveal = object.has("Planet_Auto_Reveal").then(|| object.bool("Planet_Auto_Reveal") == Some(true));
    galaxy.ai_pathfinders = database.constants().bool("Initially_Enable_AI_Fleet_Pathfinder") == Some(true);
    galaxy
}

/// The jumps between planets not in the background (`links`): along a trade route, at its cost slowed or sped by its
/// HS_Speed_Factor, or else within MaximumFleetMovementDistance (100 where none) at their distance.
fn links(database: &Database, data: &CampaignData, galaxy: &Galaxy) -> Vec<Vec<Link>> {
    let reach = database.constants().num("MaximumFleetMovementDistance").unwrap_or(100.0);
    let planets = &galaxy.planets;
    let mut links: Vec<Vec<Link>> = vec![Vec::new(); planets.len()];
    for first in 0..planets.len() {
        for second in first + 1..planets.len() {
            if planets[first].background || planets[second].background {
                continue;
            }
            let route = galaxy
                .routes
                .iter()
                .position(|route| (route.a == first && route.b == second) || (route.a == second && route.b == first));
            let (a, b) = (planets[first].pos, planets[second].pos);
            let distance = hypot(&[a[0] - b[0], a[1] - b[1], a[2] - b[2]]);
            if route.is_none() && distance > reach {
                continue;
            }
            let cost = match route {
                Some(route) => {
                    let factor = data
                        .routes
                        .at(galaxy.routes[route].kind)
                        .and_then(|kind| kind.num("HS_Speed_Factor"))
                        .unwrap_or(1.0);
                    distance / if factor == 0.0 { 1.0 } else { factor }
                }
                None => distance,
            };
            links[first].push(Link { to: second, route, cost });
            links[second].push(Link { to: first, route, cost });
        }
    }
    links
}
