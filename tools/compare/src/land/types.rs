//! `land.js`'s helpers on types (`reference/land/types.mjs`): each case's database and rule mode, and every type's
//! health, build list, hero company and upgrade, cost, population, member's share and build time compared; and what
//! random income abilities share.

use game::RuleMode;
use land::{
    builds_for, cost_of, income_split, is_hero_company, is_upgrade, land_health, land_pop, member_pop_share, time_of,
};
use serde_json::Value;

use crate::cases::{Tally, flag, list, number};
use crate::galaxy::{database, name, text};

fn bit(value: bool) -> f64 {
    f64::from(u8::from(value))
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["files"]);
        let mode = RuleMode {
            campaign: flag(&case["mode"]["campaign"]),
            skirmish: flag(&case["mode"]["skirmish"]),
            corrupted: flag(&case["mode"]["corrupted"]),
        };
        let faction = name(&case["faction"]);
        let campaign = flag(&case["campaign"]);
        for asked in list(&case["types"]) {
            let object = database.object_type(text(&asked["name"])).expect("a type of the case");
            let member = database.object_type(text(&asked["member"])).expect("a type of the case");
            tally.number(
                index,
                "health",
                land_health(&database, &object, number(&asked["none"])),
                number(&asked["health"]),
            );
            let builds: Vec<&str> =
                builds_for(&database, mode, &object, faction, campaign).iter().map(xml::Object::name).collect();
            let reference: Vec<&str> = list(&asked["builds"]).iter().map(text).collect();
            tally.text(index, "builds", &builds.join(","), &reference.join(","));
            tally.number(index, "hero company", bit(is_hero_company(&database, &object)), bit(flag(&asked["hero"])));
            tally.number(index, "upgrade", bit(is_upgrade(&object)), bit(flag(&asked["upgrade"])));
            tally.number(index, "cost", cost_of(&database, mode, &object, faction), number(&asked["cost"]));
            tally.number(index, "population", land_pop(&object), number(&asked["pop"]));
            tally.number(index, "member's share", member_pop_share(&object, &member), number(&asked["share"]));
            tally.number(index, "build time", time_of(&object), number(&asked["time"]));
        }
        for income in list(&case["incomes"]) {
            let tree = xml::parse(text(&income["text"]).as_bytes());
            let split = tree.children.first().and_then(income_split);
            let reference = &income["split"];
            tally.number(index, "split or none", bit(split.is_some()), bit(!reference.is_null()));
            if let (Some(split), false) = (split, reference.is_null()) {
                tally.number(index, "split", bit(split.split), bit(flag(&reference[0])));
                tally.number(index, "full", bit(split.full), bit(flag(&reference[1])));
                tally.number(index, "favors", bit(split.favors), bit(flag(&reference[2])));
                let share = split.owner_share.unwrap_or(f64::NAN);
                let reference_share = if reference[3].is_null() { f64::NAN } else { number(&reference[3]) };
                tally.number(index, "owner's share", share, reference_share);
                tally.number(
                    index,
                    "owner's share or none",
                    bit(split.owner_share.is_some()),
                    bit(!reference[3].is_null()),
                );
            }
        }
    }
}
