//! A campaign's custom settings (`reference/galaxy/settings.mjs`): limits, defaults, the credits slider, tech ranges,
//! shared setups and custom settings applied.

use galaxy::{
    CampaignLimits, CampaignSettings, Galaxy, Player, SetupOptions, apply_campaign_settings, apply_ground_auto_resolve,
    campaign_defaults, campaign_limits, credit_steps, credits_at, tech_adjust, tech_range,
};
use serde_json::{Value, json};
use xml::Database;

use super::{database, encoded, same, text};
use crate::cases::{Tally, flag, list, number};

fn limits_value(limits: &CampaignLimits) -> Value {
    json!({
        "custom": limits.custom,
        "minTech": encoded(limits.min_tech),
        "maxTech": encoded(limits.max_tech),
        "minCredits": encoded(limits.min_credits),
        "maxCredits": encoded(limits.max_credits)
    })
}

fn settings_value(settings: &CampaignSettings) -> Value {
    json!({
        "custom": settings.custom,
        "credits": encoded(settings.credits),
        "tech": encoded(settings.tech),
        "maxTech": encoded(settings.max_tech),
        "autoResolve": encoded(settings.auto_resolve),
        "groundAutoResolve": settings.ground_auto_resolve,
        "randomEvents": settings.random_events,
        "landPopCap": encoded(settings.land_pop_cap),
        "spacePopCap": encoded(settings.space_pop_cap)
    })
}

/// A value of a setup as the reference reads it: a number as it is, else as `+` reads it; truth as `!!` reads it.
fn as_number(value: &Value) -> Option<f64> {
    match value {
        Value::Null => None,
        Value::String(text) if text == "NaN" => Some(f64::NAN),
        Value::String(text) => Some(js::number(text)),
        other => Some(number(other)),
    }
}

fn as_truth(value: &Value) -> Option<bool> {
    match value {
        Value::Null => None,
        Value::Bool(on) => Some(*on),
        other => Some(number(other) != 0.0),
    }
}

fn dump(galaxy: &Galaxy) -> Value {
    let players: Vec<Value> = galaxy
        .players
        .iter()
        .map(|player| {
            json!([
                player.faction,
                encoded(player.credits),
                encoded(player.tech),
                encoded(player.max_tech),
                player.unlocked_types
            ])
        })
        .collect();
    json!({
        "groundAutoResolve": galaxy.ground_auto_resolve,
        "randomEvents": galaxy.random_events,
        "landPopCap": encoded(galaxy.land_pop_cap),
        "spacePopCap": encoded(galaxy.space_pop_cap),
        "campaignAutoResolve": galaxy.campaign_auto_resolve.map(encoded),
        "players": players
    })
}

fn step(galaxy: &mut Galaxy, database: &Database, step: &Value) -> Value {
    let campaign = database.object_type("Main").expect("a campaign");
    let limits = campaign_limits(&campaign);
    let faction = || text(&step["faction"]);
    match text(&step["op"]) {
        "limits" => limits_value(&limits),
        "defaults" => settings_value(&campaign_defaults(&campaign, faction())),
        "credits" => json!([encoded(credit_steps(&limits)), encoded(credits_at(&limits, number(&step["position"])))]),
        "tech" => {
            let (lo, hi, adj) = tech_range(database, &limits, faction());
            json!([encoded(tech_adjust(database, faction())), { "lo": encoded(lo), "hi": encoded(hi), "adj": encoded(adj) }])
        }
        "setup" => {
            let setup = &step["setup"];
            let options = setup.get("options").map(|options| SetupOptions {
                ground_auto_resolve: as_truth(options.get("groundAutoResolve").unwrap_or(&Value::Null)),
                random_events: as_truth(options.get("randomEvents").unwrap_or(&Value::Null)),
                land_pop_cap: as_number(options.get("landPopCap").unwrap_or(&Value::Null)),
                space_pop_cap: as_number(options.get("spacePopCap").unwrap_or(&Value::Null)),
            });
            apply_ground_auto_resolve(galaxy, options.as_ref());
            Value::Null
        }
        _ => {
            let held = &step["settings"];
            let settings = CampaignSettings {
                custom: flag(&held["custom"]),
                credits: number(&held["credits"]),
                tech: number(&held["tech"]),
                max_tech: number(&held["maxTech"]),
                auto_resolve: number(&held["autoResolve"]),
                ground_auto_resolve: flag(&held["groundAutoResolve"]),
                random_events: flag(&held["randomEvents"]),
                land_pop_cap: number(&held["landPopCap"]),
                space_pop_cap: number(&held["spacePopCap"]),
            };
            apply_campaign_settings(galaxy, database, &settings, text(&step["human"]));
            Value::Null
        }
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let players = list(&case["players"]).iter().map(|player| Player {
            faction: text(&player["faction"]).to_owned(),
            credits: number(&player["credits"]),
            tech: number(&player["tech"]),
            max_tech: number(&player["maxTech"]),
            unlocked_types: list(&player["unlockedTypes"]).iter().map(|name| text(name).to_owned()).collect(),
            ..Player::default()
        });
        let mut galaxy = Galaxy { players: players.collect(), ..Galaxy::default() };
        for held in list(&case["steps"]) {
            let op = text(&held["op"]);
            let answer = step(&mut galaxy, &database, held);
            if !held["answer"].is_null() {
                same(tally, index, op, &answer, &held["answer"]);
            }
            if !held["after"].is_null() {
                same(tally, index, &format!("{op} after"), &dump(&galaxy), &held["after"]);
            }
        }
    }
}
