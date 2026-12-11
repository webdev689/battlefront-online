//! The AI's equations (`landbrain.js`'s `tokens`, `parse`, `Reason`, `catParam` and `typeParam`): the perceptual
//! equations every AI reads, parsed as the reference parses them, and worked out over what a side perceives.

use indexmap::IndexMap;
use js::{is_space, parse_float};

/// A token's value (`v`): a number, a string or a name, or none for an operator.
#[derive(Debug, Clone, PartialEq)]
pub enum Word {
    Number(f64),
    Text(String),
    Missing,
}

impl Word {
    /// As JavaScript writes it (`String(v)`): `undefined` for none.
    #[must_use]
    pub fn written(&self) -> String {
        match self {
            Self::Number(number) => js::number_text(*number),
            Self::Text(text) => text.clone(),
            Self::Missing => "undefined".to_owned(),
        }
    }

    /// As the AI's files key it (`String(v || '').toUpperCase()`): none, 0 and the empty text are empty.
    #[must_use]
    pub fn key(&self) -> String {
        match self {
            Self::Number(number) if *number != 0.0 && !number.is_nan() => js::number_text(*number).to_uppercase(),
            Self::Text(text) => text.to_uppercase(),
            _ => String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Token {
    kind: &'static str,
    word: Word,
}

const OPERATORS: [&str; 18] =
    [">=", "<=", "==", "!=", "-", "+", "*", "/", "(", ")", "<", ">", "{", "}", ",", "=", "#", ""];

/// The tokens of an equation (`tokens`): numbers, strings, names (with a bracketed part) and operators, each after
/// white space, until one is not found.
fn tokens(source: &str) -> Vec<Token> {
    let text: Vec<char> = source.chars().collect();
    let mut at = 0;
    let mut out = Vec::new();
    while at < text.len() {
        let mut start = at;
        while start < text.len() && is_space(text[start]) {
            start += 1;
        }
        let Some((token, end)) = token_at(&text, start) else { break };
        out.push(token);
        at = end;
    }
    out
}

fn token_at(text: &[char], start: usize) -> Option<(Token, usize)> {
    let at = |index: usize| text.get(index).copied();
    let digits = |mut index: usize| {
        while at(index).is_some_and(|character| character.is_ascii_digit()) {
            index += 1;
        }
        index
    };
    let word = |from: usize, to: usize| text[from..to].iter().collect::<String>();
    let first = at(start)?;
    if first.is_ascii_digit() {
        let mut end = digits(start);
        if at(end) == Some('.') {
            end = digits(end + 1);
        }
        return Some((Token { kind: "num", word: Word::Number(parse_float(&word(start, end))) }, end));
    }
    if first == '.' && at(start + 1).is_some_and(|character| character.is_ascii_digit()) {
        let end = digits(start + 1);
        return Some((Token { kind: "num", word: Word::Number(parse_float(&word(start, end))) }, end));
    }
    if first == '"' {
        let close = (start + 1..text.len()).find(|&index| text[index] == '"')?;
        return Some((Token { kind: "str", word: Word::Text(word(start + 1, close)) }, close + 1));
    }
    if first.is_ascii_alphabetic() || first == '_' {
        let mut end = start + 1;
        while at(end).is_some_and(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '.')) {
            end += 1;
        }
        if at(end) == Some('[')
            && let Some(close) = (end + 1..text.len()).find(|&index| text[index] == ']')
        {
            end = close + 1;
        }
        return Some((Token { kind: "id", word: Word::Text(word(start, end)) }, end));
    }
    let pair: String = text[start..text.len().min(start + 2)].iter().collect();
    let operator = OPERATORS[..4].iter().find(|operator| pair == **operator).or_else(|| {
        let single = first.to_string();
        OPERATORS[4..17].iter().find(|operator| single == **operator)
    })?;
    Some((Token { kind: operator, word: Word::Missing }, start + operator.len()))
}

/// A named parameter of a perception (`{ Name = Value }`): its name as the token gave it, and its value as written.
#[derive(Debug, Clone, PartialEq)]
pub struct Parameter {
    pub name: Word,
    pub value: String,
}

/// An equation as parsed (`parse`).
#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    Number(f64),
    /// An operator and its two sides: `+ - * / > >= < <= == !=`, and `#` for a random number between them.
    Binary(&'static str, Box<Expression>, Box<Expression>),
    /// A function by name in lower case (`clamp`, `max`, `min`; any other gives 0) and its arguments.
    Call(String, Vec<Expression>),
    /// A perception by name, or another equation (`Function_Name.Evaluate`), with its parameters.
    See(String, Vec<Parameter>),
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> &'static str {
        self.tokens.get(self.at).map_or("", |token| token.kind)
    }

    fn take(&mut self, kind: &str) -> bool {
        let found = self.peek() == kind;
        if found {
            self.at += 1;
        }
        found
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.at).cloned();
        self.at += 1;
        token
    }

    fn binary(&mut self, operators: &[&str], next: fn(&mut Self) -> Expression) -> Expression {
        let mut left = next(self);
        loop {
            let operator = self.peek();
            if operator.is_empty() || !operators.contains(&operator) {
                return left;
            }
            self.at += 1;
            left = Expression::Binary(operator, Box::new(left), Box::new(next(self)));
        }
    }

    fn expression(&mut self) -> Expression {
        self.binary(&[">", ">=", "<", "<=", "==", "!="], Self::sum)
    }

    fn sum(&mut self) -> Expression {
        self.binary(&["+", "-"], Self::product)
    }

    fn product(&mut self) -> Expression {
        self.binary(&["*", "/"], Self::random)
    }

    fn random(&mut self) -> Expression {
        let low = self.unary();
        if self.take("#") { Expression::Binary("#", Box::new(low), Box::new(self.unary())) } else { low }
    }

    fn unary(&mut self) -> Expression {
        if self.peek() == "-" {
            self.at += 1;
            return negated(self.unary());
        }
        self.primary()
    }

    fn primary(&mut self) -> Expression {
        let Some(token) = self.next() else { return Expression::Number(0.0) };
        match (token.kind, token.word) {
            ("num", Word::Number(number)) => Expression::Number(number),
            ("(", _) => {
                let inner = self.expression();
                self.take(")");
                inner
            }
            ("-", _) => negated(self.unary()),
            ("id", Word::Text(name)) => self.named(name),
            _ => Expression::Number(0.0),
        }
    }

    fn named(&mut self, name: String) -> Expression {
        if self.peek() == "(" {
            self.at += 1;
            let mut arguments = Vec::new();
            while !self.peek().is_empty() && self.peek() != ")" {
                arguments.push(self.expression());
                self.take(",");
            }
            self.take(")");
            return Expression::Call(name.to_lowercase(), arguments);
        }
        let mut parameters = Vec::new();
        if self.take("{") {
            while !self.peek().is_empty() && self.peek() != "}" {
                let named = self.next();
                let value = if self.take("=") { self.next() } else { None };
                if let (Some(named), Some(value)) = (named, value) {
                    parameters.push(Parameter { name: named.word, value: value.word.written() });
                }
                self.take(",");
            }
            self.take("}");
        }
        Expression::See(name, parameters)
    }
}

fn negated(expression: Expression) -> Expression {
    Expression::Binary("-", Box::new(Expression::Number(0.0)), Box::new(expression))
}

/// An equation parsed (`parse`): comparisons over sums over products over random ranges (`a # b`) over signs, numbers,
/// brackets, calls and perceptions with parameters. What is missing reads as 0.
#[must_use]
pub fn parse(source: &str) -> Expression {
    Parser { tokens: tokens(source), at: 0 }.expression()
}

/// A perception's categories (`catParam`): the values of its Parameter_Category parameters (any case), each the part
/// in brackets where there is one, split at bars, trimmed, in capitals; none where there are none.
#[must_use]
pub fn category_parameter(parameters: &[Parameter]) -> Option<Vec<String>> {
    let named = parameters
        .iter()
        .filter(|parameter| parameter.name.written().to_ascii_lowercase().contains("parameter_category"));
    let found: Vec<String> = named
        .flat_map(|parameter| {
            let value = &parameter.value;
            let inside = bracketed(value).unwrap_or(value);
            inside.split('|').map(|part| js::trim(part).to_uppercase()).collect::<Vec<_>>()
        })
        .filter(|part| !part.is_empty())
        .collect();
    (!found.is_empty()).then_some(found)
}

/// The text in the first brackets, `[` to the next `]`.
fn bracketed(value: &str) -> Option<&str> {
    let open = value.find('[')?;
    let close = value[open + 1..].find(']')?;
    Some(&value[open + 1..open + 1 + close])
}

/// A perception's types (`typeParam`): the values of its Parameter_Type parameters (any case), in capitals.
#[must_use]
pub fn type_parameter(parameters: &[Parameter]) -> Vec<String> {
    let named =
        parameters.iter().filter(|parameter| parameter.name.written().to_ascii_lowercase().contains("parameter_type"));
    named.map(|parameter| parameter.value.to_uppercase()).collect()
}

/// What a side perceives, which each AI gives its own (`see`), and the random stream `#` draws on (`simRandom`).
pub trait Senses<T> {
    fn see(&mut self, name: &str, parameters: &[Parameter], target: Option<&T>) -> f64;
    fn draw(&mut self) -> f64;
    /// A target's key, which the worked-out equations are kept by.
    fn key(&self, target: &T) -> String;
}

/// The equations by name in capitals, and the functions each goal's desire is the most of.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Equations {
    pub equations: IndexMap<String, Expression>,
    pub functions: IndexMap<String, Vec<String>>,
}

/// Equations worked out (`Reason`), each kept by its name and target for the reasoning's life.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reason {
    pub memo: IndexMap<String, f64>,
}

impl Reason {
    /// An expression's value (`run`): `*` skips its right side where the left is 0, and `/` works its divisor out
    /// first and gives 0 for a divisor of 0; comparisons give 1 or 0; `a # b` draws between them; `clamp`, `max` and
    /// `min` as JavaScript's `Math` gives them, any other call 0.
    pub fn run<T>(
        &mut self,
        brain: &Equations,
        senses: &mut dyn Senses<T>,
        expression: &Expression,
        target: Option<&T>,
    ) -> f64 {
        let mut run = |reason: &mut Self, inner: &Expression| reason.run(brain, senses, inner, target);
        match expression {
            Expression::Number(number) => *number,
            Expression::Binary(operator, left, right) => match *operator {
                "*" => {
                    let first = run(self, left);
                    if first == 0.0 { 0.0 } else { first * run(self, right) }
                }
                "/" => {
                    let divisor = run(self, right);
                    if divisor == 0.0 { 0.0 } else { run(self, left) / divisor }
                }
                "#" => {
                    let (low, high) = (run(self, left), run(self, right));
                    low + senses.draw() * (high - low)
                }
                operator => {
                    let (first, second) = (run(self, left), run(self, right));
                    let truth = |holds: bool| if holds { 1.0 } else { 0.0 };
                    match operator {
                        "+" => first + second,
                        "-" => first - second,
                        ">" => truth(first > second),
                        ">=" => truth(first >= second),
                        "<" => truth(first < second),
                        "<=" => truth(first <= second),
                        "==" => truth(first == second),
                        _ => truth(first != second),
                    }
                }
            },
            Expression::Call(name, arguments) => {
                let values: Vec<f64> = arguments.iter().map(|argument| run(self, argument)).collect();
                let at = |index: usize| values.get(index).copied().unwrap_or(f64::NAN);
                match name.as_str() {
                    "clamp" => js::min(at(2), js::max(at(1), at(0))),
                    "max" => values.iter().fold(f64::NEG_INFINITY, |most, &value| js::max(most, value)),
                    "min" => values.iter().fold(f64::INFINITY, |least, &value| js::min(least, value)),
                    _ => 0.0,
                }
            }
            Expression::See(name, parameters) => match function_named(name) {
                Some(function) => self.function(brain, senses, &function, target),
                None => senses.see(name, parameters, target),
            },
        }
    }

    /// An equation's value by name (`fn`): ZERO and ONE, REALLYBIG 1000 unless defined, 0 for none; kept by name and
    /// target, as 0 while it is worked out (so a loop reads 0), and 0 where it is not finite.
    pub fn function<T>(
        &mut self,
        brain: &Equations,
        senses: &mut dyn Senses<T>,
        name: &str,
        target: Option<&T>,
    ) -> f64 {
        match name {
            "ZERO" => return 0.0,
            "ONE" => return 1.0,
            "REALLYBIG" if !brain.equations.contains_key(name) => return 1000.0,
            _ => {}
        }
        let Some(expression) = brain.equations.get(name) else { return 0.0 };
        let key = format!("{name}|{}", target.map(|target| senses.key(target)).unwrap_or_default());
        if let Some(&found) = self.memo.get(&key) {
            return found;
        }
        self.memo.insert(key.clone(), 0.0);
        let value = self.run(brain, senses, expression, target);
        let kept = if value.is_finite() { value } else { 0.0 };
        self.memo.insert(key, kept);
        kept
    }

    /// A goal's desire (`desire`): the most of its functions' values, 0 for a goal with none.
    pub fn desire<T>(&mut self, brain: &Equations, senses: &mut dyn Senses<T>, goal: &str, target: Option<&T>) -> f64 {
        let Some(functions) = brain.functions.get(&goal.to_uppercase()) else { return 0.0 };
        functions
            .iter()
            .fold(f64::NEG_INFINITY, |most, function| js::max(most, self.function(brain, senses, function, target)))
    }
}

/// The equation a perception names (`Function_Name.Evaluate`, any case), in capitals.
fn function_named(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    let inner = lower.strip_prefix("function_")?.strip_suffix(".evaluate")?;
    (!inner.is_empty()).then(|| name[9..name.len() - 9].to_uppercase())
}
