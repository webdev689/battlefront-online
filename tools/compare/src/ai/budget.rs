//! The AI's budget (`reference/ai/budget.mjs`): each step's answer and the whole budget after it.

use ai::GalacticBudget;
use serde_json::{Value, json};

use crate::cases::{Tally, flag, list, number, whole};
use crate::galaxy::{encoded, same, text};

fn dump(budget: &GalacticBudget) -> Value {
    let categories: Vec<Value> = budget
        .categories
        .values()
        .map(|category| {
            let rows: Vec<usize> = category.rows.iter().copied().collect();
            json!([
                category.name,
                encoded(category.weight),
                encoded(category.old_weight),
                encoded(category.cash),
                encoded(category.income),
                encoded(category.total),
                encoded(category.total_income),
                rows
            ])
        })
        .collect();
    let rows: Vec<Value> = budget
        .rows
        .iter()
        .map(|row| {
            let numbers = [row.requested, row.allocated, row.horizon, row.rate, row.saved, row.immediate, row.minimum];
            let mut fields = vec![json!(row.category)];
            fields.extend(numbers.into_iter().map(encoded));
            fields.push(json!(row.released));
            Value::Array(fields)
        })
        .collect();
    json!({ "initialized": budget.initialized, "duration": encoded(budget.duration), "dirty": budget.dirty,
        "spare": encoded(budget.spare), "blocked": budget.blocked, "categories": categories, "rows": rows })
}

fn row(value: &Value) -> Option<usize> {
    (!value.is_null()).then(|| whole(value))
}

fn step(budget: &mut GalacticBudget, op: &Value) -> Value {
    let field = |name: &str| number(&op[name]);
    if let Some(values) = op.get("weights") {
        let values: Vec<(&str, f64)> = list(values).iter().map(|pair| (text(&pair[0]), number(&pair[1]))).collect();
        budget.weights(&values, field("credits"), flag(&op["complete"]));
        Value::Null
    } else if let Some(name) = op.get("reserve") {
        json!(budget.reserve(text(name), field("cost"), field("time"), field("limit")))
    } else if let Some(at) = op.get("allocate") {
        json!(budget.allocate(row(at), field("amount")))
    } else if let Some(at) = op.get("pay") {
        budget.pay(row(at), field("amount")).map_or(Value::Null, encoded)
    } else if let Some(at) = op.get("wait") {
        encoded(budget.wait(whole(at), field("cost")))
    } else if let Some(at) = op.get("spendable") {
        encoded(budget.spendable(row(at)))
    } else if let Some(name) = op.get("ask") {
        let (name, cost, time, limit) = (text(name), field("cost"), field("time"), field("limit"));
        json!([encoded(budget.available(name, time, limit)), budget.admits(name, cost, time, limit)])
    } else if op.get("fiscal").is_some() {
        budget.fiscal(field("fiscal"), field("credits"), field("duration"));
        Value::Null
    } else if op.get("change").is_some() {
        budget.credit_change(field("change"));
        Value::Null
    } else if let Some(at) = op.get("release") {
        budget.release(row(at));
        Value::Null
    } else {
        budget.spare = field("spare");
        budget.service();
        Value::Null
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let mut budget = GalacticBudget::default();
        for each in list(&case["steps"]) {
            let op = &each["op"];
            let answer = step(&mut budget, op);
            if let Some(expected) = op.get("answer") {
                same(tally, index, "answer", &answer, expected);
            }
            same(tally, index, "budget", &dump(&budget), &each["state"]);
        }
    }
}
