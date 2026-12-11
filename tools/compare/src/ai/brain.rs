//! The AI's files (`reference/ai/brain.mjs`): the brain read, players, difficulty adjustments, free stores and hint
//! sets.

use ai::{
    Adjustment, AiData, AiFiles, AiPlayer, Expression, adjustment_key, difficulty_adjustment, extension, read_brain,
};
use serde_json::{Value, json};

use crate::cases::{Tally, list};
use crate::galaxy::{database, encoded, name, same, text};

fn shown(expression: &Expression) -> Value {
    match expression {
        Expression::Number(number) => json!(["num", js::number_text(*number)]),
        Expression::Call(name, arguments) => json!(["call", name, arguments.iter().map(shown).collect::<Vec<_>>()]),
        Expression::See(name, parameters) => {
            let parameters: Vec<Value> =
                parameters.iter().map(|parameter| json!([parameter.name.written(), parameter.value])).collect();
            json!(["see", name, parameters])
        }
        Expression::Binary(operator, left, right) => json!([operator, shown(left), shown(right)]),
    }
}

fn player(player: Option<&AiPlayer>) -> Value {
    player.map_or(Value::Null, |player| {
        json!([
            player.name,
            player.sets,
            player.space,
            player.land,
            player.galactic,
            player.land_templates,
            player.space_templates,
            player.galactic_templates,
            encoded(player.extension),
            player.easy,
            player.normal,
            player.hard
        ])
    })
}

fn adjustment(adjustment: Option<&Adjustment>) -> Value {
    adjustment.map_or(Value::Null, |found| {
        let values = [
            found.credit,
            found.damage,
            found.health,
            found.shield,
            found.bribe,
            found.galactic_sleep,
            found.galactic_contrast,
            found.space_sleep,
            found.land_sleep,
            found.space_contrast,
            found.land_contrast,
            found.space_build,
            found.land_build,
            found.galactic_build,
        ];
        Value::Array(values.into_iter().map(encoded).collect())
    })
}

fn bytes(text: &str) -> Vec<u8> {
    text.chars().map(|character| u8::try_from(character).expect("windows-1252")).collect()
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let texts = case["texts"].as_object().expect("texts");
        let database = database(&case["texts"]);
        let key = |path: &str| path.replace('/', "\\").to_uppercase();
        // Reversed, so the port's own sorting is what orders a folder.
        let keys: Vec<String> = texts.keys().rev().map(|path| key(path)).collect();
        let read =
            |path: &str| texts.iter().find(|(file, _)| key(file) == key(path)).map(|(_, text)| bytes(self::text(text)));
        let files = AiFiles { keys: &keys, read: &read };
        let sets: Vec<String> = list(&case["sets"]).iter().map(|set| text(set).to_owned()).collect();
        let equation_files: Vec<String> = ["BasicLandEquations", "AI_Equations_Empire_Land", "HeroEquations"]
            .iter()
            .map(|file| (*file).to_owned())
            .collect();
        let brain = read_brain(files, &equation_files, &sets, None);
        let equations: Vec<Value> =
            brain.equations.equations.iter().map(|(name, found)| json!([name, shown(found)])).collect();
        let functions: Vec<Value> =
            brain.equations.functions.iter().map(|(name, found)| json!([name, found])).collect();
        let goals: Vec<Value> = brain.goals.iter().map(|(name, flags)| json!([name, flags])).collect();
        let definitions: Vec<Value> = brain
            .definitions
            .values()
            .map(|goal| {
                let mut row = vec![
                    json!(goal.name),
                    json!(goal.type_name),
                    json!(goal.flags),
                    json!(goal.bits),
                    json!(goal.mode),
                    json!(goal.category),
                    json!(goal.reach),
                    json!(goal.like),
                    json!(goal.exclusions),
                ];
                let numbers = [
                    goal.per_failure,
                    goal.per_start_failure,
                    goal.track,
                    goal.start_track,
                    goal.time_limit,
                    goal.build_delay,
                ];
                row.extend(numbers.into_iter().map(encoded));
                Value::Array(row)
            })
            .collect();
        let templates: Vec<Value> = brain
            .templates
            .values()
            .map(|template| {
                let switch = |found: &ai::Switch| {
                    json!([found.categories, found.goals, found.plan_names, found.plan_goals, found.plan_categories])
                };
                let tactical: Vec<Value> =
                    template.tactical.iter().map(|(name, value)| json!([name, encoded(*value)])).collect();
                json!([
                    template.name,
                    encoded(template.priority),
                    template.trigger,
                    template.untrigger,
                    switch(&template.on),
                    switch(&template.off),
                    template.budget,
                    tactical
                ])
            })
            .collect();
        let port = json!({ "eq": equations, "fnOf": functions, "goals": goals, "defs": definitions,
            "templates": templates, "catOrder": brain.category_order });
        same(tally, index, "brain", &port, &case["read"]);

        let data = AiData::read(files);
        for each in list(&case["factions"]) {
            let faction = name(&each["faction"]);
            let found = data.player(&database, faction);
            let difficulty = name(&each["difficulty"]);
            let (space, land) = data.free_store(&database, faction, None);
            let port = json!({
                "sets": data.sets(&database, faction),
                "player": player(found),
                "key": adjustment_key(found, difficulty),
                "adjustment": adjustment(difficulty_adjustment(&data.adjustments, found, false, difficulty)),
                "store": { "space": space, "land": land },
            });
            let expected = json!({ "sets": each["sets"], "player": each["player"], "key": each["key"],
                "adjustment": each["adjustment"], "store": each["store"] });
            same(tally, index, "faction", &port, &expected);
        }
        for each in list(&case["types"]) {
            let named = name(&each["name"]);
            let found = data.player_type(named);
            let difficulty = name(&each["difficulty"]);
            let adjusted =
                found.and_then(|found| difficulty_adjustment(&data.adjustments, Some(found), true, difficulty));
            let (space, land) = data.free_store(&database, Some("Empire"), named);
            let port = json!({ "player": player(found), "adjustment": adjustment(adjusted),
                "store": { "space": space, "land": land } });
            let expected =
                json!({ "player": each["player"], "adjustment": each["adjustment"], "store": each["store"] });
            same(tally, index, "player type", &port, &expected);
        }
        for pair in list(&case["extensions"]) {
            same(
                tally,
                index,
                "extension",
                &encoded(extension(name(&pair[0]))),
                &encoded(crate::cases::number(&pair[1])),
            );
        }
        let hints: Vec<Value> = data
            .hint_sets
            .iter()
            .map(|(set, hints)| {
                let hints: Vec<Value> = hints.iter().map(|(hint, value)| json!([hint, encoded(*value)])).collect();
                json!([set, hints])
            })
            .collect();
        same(tally, index, "hints", &json!(hints), &case["hints"]);
    }
}
