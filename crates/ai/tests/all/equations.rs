//! The AI's equations: parsed as the reference parses them, and worked out over what a side perceives.

use ai::{Equations, Expression, Parameter, Reason, Senses, Word, category_parameter, parse, type_parameter};

/// Perceptions worth their name's length; draws always a half.
struct Sensed;

impl Senses<f64> for Sensed {
    fn see(&mut self, name: &str, _parameters: &[Parameter], target: Option<&f64>) -> f64 {
        name.len() as f64 + target.copied().unwrap_or(0.0)
    }

    fn draw(&mut self) -> f64 {
        0.5
    }

    fn key(&self, target: &f64) -> String {
        target.to_string()
    }
}

fn brain(equations: &[(&str, &str)]) -> Equations {
    let mut brain = Equations::default();
    for (name, source) in equations {
        brain.equations.insert((*name).to_owned(), parse(source));
    }
    brain
}

#[test]
fn equations_parse_with_the_references_precedence() {
    let value = |source: &str| Reason::default().run(&Equations::default(), &mut Sensed, &parse(source), None);
    assert_eq!(value("1 + 2 * 3 > 6"), 1.0);
    assert_eq!(value("- 2 * 3 + 10 / 0"), -6.0);
    assert_eq!(value("2 # 4 * 2"), 6.0);
    assert_eq!(value("Clamp(5, 0, 2) + MAX() + min(1, 2)"), f64::NEG_INFINITY);
    assert_eq!(value("Abs(-3) + 1."), 1.0);
    // Tokens stop at the first character they cannot read.
    assert_eq!(value("3 @ + 4"), 3.0);
}

#[test]
fn a_perception_keeps_its_parameters() {
    let Expression::See(name, parameters) = parse(
        "Variable_Enemy.Power { Parameter_Category = \"[Fighter | bomber] x\", \
        Parameter_Type = Tie, Count = 3 }",
    ) else {
        panic!("a perception")
    };
    assert_eq!(name, "Variable_Enemy.Power");
    assert_eq!(parameters[2].name, Word::Text("Count".to_owned()));
    assert_eq!(parameters[2].value, "3");
    assert_eq!(category_parameter(&parameters), Some(vec!["FIGHTER".to_owned(), "BOMBER".to_owned()]));
    assert_eq!(type_parameter(&parameters), ["TIE"]);
}

#[test]
fn equations_name_each_other_and_a_loop_reads_zero() {
    let brain =
        brain(&[("A", "Function_B.Evaluate + 1"), ("B", "function_a.evaluate * 10 + Seen"), ("C", "1 / 0 * 0 + 5")]);
    let mut reason = Reason::default();
    assert_eq!(reason.function(&brain, &mut Sensed, "A", None), 5.0);
    // With a target, A is worked out afresh and reads B, still being worked out, as 0.
    assert_eq!(reason.function(&brain, &mut Sensed, "B", Some(&2.0)), 16.0);
    assert_eq!(reason.function(&brain, &mut Sensed, "REALLYBIG", None), 1000.0);
    assert_eq!(reason.function(&brain, &mut Sensed, "MISSING", None), 0.0);
    let mut brain = brain;
    brain.functions.insert("ATTACK".to_owned(), vec!["A".to_owned(), "C".to_owned(), "ZERO".to_owned()]);
    assert_eq!(reason.desire(&brain, &mut Sensed, "attack", None), 5.0);
}
