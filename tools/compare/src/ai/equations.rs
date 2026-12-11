//! The AI's equations (`reference/ai/equations.mjs`): equations parsed whole, then worked out over targets.

use ai::{Equations, Expression, Parameter, Reason, Senses, Word, category_parameter, parse, type_parameter};
use game::Random;
use serde_json::{Value, json};

use crate::cases::{Tally, list, number, whole};
use crate::galaxy::{encoded, same, text};

fn shown(expression: &Expression) -> Value {
    match expression {
        Expression::Number(number) => json!(["num", js::number_text(*number)]),
        Expression::Call(name, arguments) => json!(["call", name, arguments.iter().map(shown).collect::<Vec<_>>()]),
        Expression::See(name, parameters) => {
            let shown_parameters: Vec<Value> = parameters
                .iter()
                .map(|parameter| match &parameter.name {
                    Word::Missing => json!([null, "undefined", parameter.value]),
                    Word::Number(number) => json!([js::number_text(*number), "number", parameter.value]),
                    Word::Text(name) => json!([name, "string", parameter.value]),
                })
                .collect();
            json!(["see", name, shown_parameters, category_parameter(parameters), type_parameter(parameters)])
        }
        Expression::Binary(operator, left, right) => json!([operator, shown(left), shown(right)]),
    }
}

/// A target: its key and the value it adds to what is perceived.
struct Target {
    key: String,
    value: f64,
}

struct Sensed {
    random: Random,
}

impl Senses<Target> for Sensed {
    fn see(&mut self, name: &str, parameters: &[Parameter], target: Option<&Target>) -> f64 {
        let length = |text: &str| text.encode_utf16().count() as f64;
        let mut sum = length(name) * 0.5 + parameters.len() as f64;
        for parameter in parameters {
            sum += length(&parameter.name.written()) * 0.25 + length(&parameter.value);
        }
        sum + target.map_or(0.0, |target| target.value) - 7.0
    }

    fn draw(&mut self) -> f64 {
        self.random.draw()
    }

    fn key(&self, target: &Target) -> String {
        target.key.clone()
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let mut brain = Equations::default();
        for (name, source) in case["equations"].as_object().expect("equations") {
            brain.equations.insert(name.clone(), parse(text(source)));
        }
        let parsed: serde_json::Map<String, Value> =
            brain.equations.iter().map(|(name, expression)| (name.clone(), shown(expression))).collect();
        same(tally, index, "parsed", &Value::Object(parsed), &case["parsed"]);
        for (goal, functions) in case["goals"].as_object().expect("goals") {
            let functions: Vec<String> = list(functions).iter().map(|function| text(function).to_owned()).collect();
            if !functions.is_empty() {
                brain.functions.insert(goal.clone(), functions);
            }
        }
        let seed = u32::try_from(whole(&case["seed"])).expect("a seed");
        let mut senses = Sensed { random: Random::seeded(seed) };
        let targets = [
            None,
            Some(Target { key: "P1".to_owned(), value: 3.0 }),
            Some(Target { key: "P2".to_owned(), value: -1.5 }),
            Some(Target { key: String::new(), value: 10.0 }),
        ];
        let mut reason = Reason::default();
        for step in list(&case["steps"]) {
            let target = targets[whole(&step["target"])].as_ref();
            let port = if let Some(name) = step.get("fn") {
                reason.function(&brain, &mut senses, text(name), target)
            } else {
                reason.desire(&brain, &mut senses, text(&step["desire"]), target)
            };
            tally.number(index, "value", port, number(&step["answer"]));
        }
        let memo: Vec<Value> = reason.memo.iter().map(|(key, value)| json!([key, encoded(*value)])).collect();
        same(tally, index, "memo", &json!(memo), &case["memo"]);
    }
}
