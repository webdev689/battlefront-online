//! The AI's files (`landbrain.js`'s `readBrain`, `readGoalFunctions`, `hashOrder`, `aiSets`, `aiPlayer`,
//! `aiPlayerType`, `extension`, `adjustmentKey`, `difficultyAdjustment`, `aiFreeStore` and `loadHintSets`): the
//! equations, goals and templates of a brain, the AI players, difficulty adjustments and hint sets, read from the
//! game's files as the reference reads them, by its patterns rather than as XML.

use indexmap::IndexMap;
use xml::Database;

use crate::brain_text::{Text, all, element, named_element, one, part, strip};
use crate::equations::{Equations, parse};

/// The game's files the AI reads: each file's key (its path in capitals, with backslashes), and its bytes by path.
#[derive(Clone, Copy)]
pub struct AiFiles<'a> {
    pub keys: &'a [String],
    pub read: &'a dyn Fn(&str) -> Option<Vec<u8>>,
}

impl core::fmt::Debug for AiFiles<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.debug_struct("AiFiles").field("keys", &self.keys.len()).finish_non_exhaustive()
    }
}

impl AiFiles<'_> {
    /// A file's text, read as windows-1252 (`fetchText`); empty where there is none.
    fn text(&self, path: &str) -> String {
        (self.read)(path).map(|bytes| js::windows_1252(&bytes)).unwrap_or_default()
    }

    /// The keys of the files directly in a folder of `Data\XML\AI` ending `.XML`, sorted (`findFiles`).
    fn found(&self, folder: &str) -> Vec<String> {
        let within = format!("XML\\AI\\{}", folder.to_uppercase());
        let mut found: Vec<String> = self
            .keys
            .iter()
            .filter(|key| {
                let upper = key.to_uppercase();
                upper.rsplit_once('\\').is_some_and(|(path, file)| path.ends_with(&within) && file.ends_with(".XML"))
            })
            .cloned()
            .collect();
        found.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        found
    }

    /// The names of those files, without `.XML` (`dirFiles`).
    fn names(&self, folder: &str) -> Vec<String> {
        let file = |key: &String| key.rsplit('\\').next().unwrap_or_default().to_owned();
        self.found(folder).iter().map(file).map(|name| name[..name.len() - 4].to_owned()).collect()
    }
}

/// A goal's definition from the Goals folder.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GoalDefinition {
    pub name: String,
    pub type_name: String,
    pub flags: Vec<String>,
    pub bits: u32,
    pub mode: String,
    pub category: String,
    pub reach: String,
    pub like: Vec<String>,
    pub exclusions: Vec<String>,
    pub per_failure: f64,
    pub per_start_failure: f64,
    pub track: f64,
    pub start_track: f64,
    pub time_limit: f64,
    pub build_delay: f64,
}

/// What a template switches on or off: goal categories, goals, and plans by name, goal and category.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Switch {
    pub categories: Vec<String>,
    pub goals: Vec<String>,
    pub plan_names: Vec<String>,
    pub plan_goals: Vec<String>,
    pub plan_categories: Vec<String>,
}

/// A template from the Templates folder.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Template {
    pub name: String,
    pub priority: f64,
    pub trigger: String,
    pub untrigger: String,
    pub on: Switch,
    pub off: Switch,
    pub budget: Vec<(String, String)>,
    pub tactical: Vec<(String, f64)>,
}

/// A brain (`readBrain`): its equations and goals' functions, goals' flags and definitions, templates, and the goal
/// categories in the engine's hash order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Brain {
    pub equations: Equations,
    pub goals: IndexMap<String, Vec<String>>,
    pub definitions: IndexMap<String, GoalDefinition>,
    pub templates: IndexMap<String, Template>,
    pub category_order: Vec<String>,
}

/// The equation files every brain reads first (`FILES`), and the goal sets of one with no player (`SETS`).
pub const EQUATION_FILES: [&str; 8] = [
    "BasicLandEquations",
    "AI_Equations_ExpansionGeneric_Land",
    "AI_Equations_ExpansionGeneric_LandSkirmish",
    "AI_Equations_Empire_Land",
    "AI_Equations_Rebel_Land",
    "AI_Equations_Underworld_Land",
    "BudgetingEquations",
    "HeroEquations",
];
pub const GOAL_SETS: [&str; 5] = [
    "BasicLandGoalSet",
    "AI_GoalSet_ExpansionGeneric_Land",
    "AI_GoalSet_Empire_Land",
    "AI_GoalSet_Rebel_Land",
    "AI_GoalSet_Underworld_Land",
];

const GOAL_BITS: [(&str, u32); 16] = [
    ("FRIENDLY", 1),
    ("ENEMY", 2),
    ("NEUTRAL", 4),
    ("CONTESTED", 8),
    ("GLOBAL", 0x10),
    ("FRIENDLY_UNIT", 0x20),
    ("ENEMY_UNIT", 0x40),
    ("FRIENDLY_STRUCTURE", 0x80),
    ("ENEMY_STRUCTURE", 0x100),
    ("TACTICAL_LOCATION", 0x200),
    ("FRIENDLY_BUILD_PAD", 0x400),
    ("ENEMY_BUILD_PAD", 0x800),
    ("FRIENDLY_CASH_POINT", 0x1000),
    ("ENEMY_CASH_POINT", 0x2000),
    ("FRIENDLY_REINFORCEMENT_POINT", 0x4000),
    ("ENEMY_REINFORCEMENT_POINT", 0x8000),
];

/// `parseFloat(text) || 0`.
fn number_or_zero(text: &str) -> f64 {
    let number = js::parse_float(text);
    if number.is_nan() { 0.0 } else { number + 0.0 }
}

/// Each goal's functions from the goal-function files (`readGoalFunctions`): every `<Goal>` and `<Function>` pair.
#[must_use]
pub fn goal_functions(files: AiFiles<'_>, sets: &[String]) -> IndexMap<String, Vec<String>> {
    let mut out: IndexMap<String, Vec<String>> = IndexMap::new();
    for set in sets {
        let text = Text::new(&strip(&files.text(&format!("Data/XML/AI/GoalFunctions/{set}.xml"))));
        let pairs = text.every(|text, at| {
            let goal = tight(text, at, "Goal")?;
            let function = tight(text, text.spaces(goal.end), "Function")?;
            Some(crate::brain_text::Found {
                start: at,
                end: function.end,
                captures: vec![goal.captures[0].clone(), function.captures[0].clone()],
            })
        });
        for pair in pairs {
            out.entry(pair.captures[0].to_uppercase()).or_default().push(pair.captures[1].to_uppercase());
        }
    }
    out
}

/// `<k>\s*([^<\s]+)\s*</k>`: one word.
fn tight(text: &Text, at: usize, tag: &str) -> Option<crate::brain_text::Found> {
    let found = element(text, at, tag, false)?;
    let word = &found.captures[0];
    (!word.is_empty() && !word.chars().any(js::is_space)).then_some(found)
}

/// A brain read from the AI's folders (`readBrain`): the equation files named, then those of the PerceptualEquations
/// folder not named, sorted; the goal sets' functions; the Goals and Templates folders' files in turn; the first of
/// each name kept.
#[must_use]
pub fn read_brain(files: AiFiles<'_>, equation_files: &[String], sets: &[String], goals: Option<&[String]>) -> Brain {
    let mut brain = Brain::default();
    let first: Vec<String> = equation_files.iter().map(|file| file.to_uppercase()).collect();
    let mut extra: Vec<String> =
        files.names("PERCEPTUALEQUATIONS").into_iter().filter(|file| !first.contains(&file.to_uppercase())).collect();
    extra.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    for file in equation_files.iter().chain(&extra) {
        let raw = strip(&files.text(&format!("Data/XML/AI/PerceptualEquations/{file}.xml")));
        read_equations(&mut brain.equations, &raw.replace("<Equations>", "").replace("</Equations>", ""));
    }
    brain.equations.functions = goal_functions(files, sets);
    let goal_files = goals.map_or_else(|| files.names("GOALS"), <[String]>::to_vec);
    for file in goal_files {
        read_goals(&mut brain, &Text::new(&strip(&files.text(&format!("Data/XML/AI/Goals/{file}.xml")))));
    }
    for file in files.names("TEMPLATES") {
        read_templates(&mut brain, &Text::new(&strip(&files.text(&format!("Data/XML/AI/Templates/{file}.xml")))));
    }
    let categories = Text::new(&strip(&files.text("Data/XML/Enum/AIGoalCategoryType.xml")));
    let entries = categories.every(|text, at| {
        let found = named_element(text, at)?;
        let value = &found.captures[1];
        let digits = value.strip_prefix('-').unwrap_or(value);
        (!digits.is_empty() && digits.chars().all(|character| character.is_ascii_digit())).then_some(found)
    });
    let ordered: Vec<(f64, String)> =
        entries.into_iter().map(|found| (js::number(&found.captures[1]), found.captures[0].to_uppercase())).collect();
    brain.category_order = hash_order(&ordered);
    brain
}

fn read_equations(equations: &mut Equations, source: &str) {
    let text = Text::new(source);
    let opened = text.every(|text, at| {
        let (name, after) = text.name(at + 1)?;
        (text.slice(after, after + 1) == ">").then(|| crate::brain_text::Found {
            start: at,
            end: after + 1,
            captures: vec![name],
        })
    });
    for found in opened {
        let name = &found.captures[0];
        let Some(end) = text.find(&format!("</{name}>"), found.start, false) else { continue };
        let body = text.slice(found.end, end);
        if end > 0
            && !equations.equations.contains_key(&name.to_uppercase())
            && !body.chars().all(|character| character == '<' || js::is_space(character))
        {
            equations.equations.insert(name.to_uppercase(), parse(&body));
        }
    }
}

fn read_goals(brain: &mut Brain, text: &Text) {
    let found = text.every(|text, at| {
        let (name, after) = text.name(at + 1)?;
        if text.slice(after, after + 1) != ">" {
            return None;
        }
        let flags = element(text, text.spaces(after + 1), "AIGoalApplicationFlags", false)?;
        Some(crate::brain_text::Found { start: at, end: flags.end, captures: vec![name, flags.captures[0].clone()] })
    });
    for goal in found {
        let (type_name, flags) = (&goal.captures[0], &goal.captures[1]);
        let name = type_name.to_uppercase();
        let flags: Vec<String> = flags.split('|').map(|flag| js::trim(flag).to_uppercase()).collect();
        brain.goals.insert(name.clone(), flags.clone());
        if brain.definitions.contains_key(&name) {
            continue;
        }
        let body = match text.find(&format!("</{type_name}>"), goal.start, false) {
            Some(end) if end > 0 => Text::new(&text.slice(goal.start, end)),
            _ => Text::new(""),
        };
        let listed = |tag: &str| -> Vec<String> {
            let split = |value: String| {
                let parts = value.split(|character: char| js::is_space(character) || matches!(character, ',' | '|'));
                parts.map(|part| js::trim(part).to_uppercase()).filter(|part| !part.is_empty()).collect::<Vec<_>>()
            };
            all(&body, tag).into_iter().flat_map(split).collect()
        };
        let limit = one(&body, "Time_Limit");
        let delay = one(&body, "Build_Time_Delay_Tolerance");
        let bits = flags
            .iter()
            .fold(0, |bits, flag| bits | GOAL_BITS.iter().find(|(name, _)| name == flag).map_or(0, |b| b.1));
        let definition = GoalDefinition {
            name: name.clone(),
            type_name: type_name.clone(),
            flags,
            bits,
            mode: one(&body, "GameMode").to_uppercase(),
            category: one(&body, "Category").to_uppercase(),
            reach: one(&body, "Reachability").to_uppercase(),
            like: listed("Is_Like"),
            exclusions: listed("Global_Exclusions"),
            per_failure: number_or_zero(&one(&body, "Per_Failure_Desire_Adjust")),
            per_start_failure: number_or_zero(&one(&body, "Per_Activation_Failure_Desire_Adjust")),
            track: number_or_zero(&one(&body, "Tracking_Duration")),
            start_track: number_or_zero(&one(&body, "Activation_Tracking_Duration")),
            time_limit: if limit.is_empty() { -1.0 } else { js::parse_float(&limit) },
            build_delay: if delay.is_empty() { 2.0 } else { js::parse_float(&delay) },
        };
        brain.definitions.insert(name, definition);
    }
}

fn read_templates(brain: &mut Brain, text: &Text) {
    let found = text.every(|text, at| {
        let (name, after) = text.name(at + 1)?;
        let priority = text.spaces(after + 1);
        (text.slice(after, after + 1) == ">" && text.literal(priority, "<Priority>", false))
            .then(|| crate::brain_text::Found { start: at, end: priority + 10, captures: vec![name] })
    });
    for template in found {
        let name = &template.captures[0];
        let body = match text.find(&format!("</{name}>"), template.start, false) {
            Some(end) if end > 0 => Text::new(&text.slice(template.start, end)),
            _ => Text::new(""),
        };
        let pairs = |section: &str| {
            let inner = Text::new(&part(&body, section));
            inner
                .every(named_element)
                .into_iter()
                .map(|found| (found.captures[0].to_uppercase(), found.captures[1].clone()))
                .collect::<Vec<_>>()
        };
        let budget = pairs("Budget").into_iter().map(|(name, value)| (name, value.to_uppercase())).collect();
        let tactical = pairs("Tactical_Budget_Allowance")
            .into_iter()
            .map(|(name, value)| (name, number_or_zero(&value)))
            .collect();
        if !brain.templates.contains_key(&name.to_uppercase()) {
            let template = Template {
                name: name.clone(),
                priority: number_or_zero(&one(&body, "Priority")),
                trigger: one(&body, "Trigger").to_uppercase(),
                untrigger: one(&body, "Un_Trigger").to_uppercase(),
                on: switch(&body, "Turn_On"),
                off: switch(&body, "Turn_Off"),
                budget,
                tactical,
            };
            brain.templates.insert(name.to_uppercase(), template);
        }
    }
}

/// What a template's Turn_On or Turn_Off names (`sw`).
fn switch(body: &Text, section: &str) -> Switch {
    let block = Text::new(&part(body, section));
    let goals = Text::new(&part(&block, "Goals"));
    let plans = Text::new(&part(&block, "Plans"));
    let upper =
        |text: &Text, tag: &str| all(text, tag).into_iter().map(|value| value.to_uppercase()).collect::<Vec<_>>();
    Switch {
        categories: upper(&goals, "Category"),
        goals: upper(&goals, "Goal_Type"),
        plan_names: upper(&plans, "Name"),
        plan_goals: upper(&plans, "Goal_Type"),
        plan_categories: upper(&plans, "Goal_Category"),
    }
}

/// The engine's hash of a whole number (`pmHash`): a Park–Miller step of it XORed with 0xdeadbeef, kept to 31 bits.
fn engine_hash(value: f64) -> u32 {
    let mixed = (js::to_int32(value) ^ 0xdead_beef_u32 as i32) & 0x7fff_ffff;
    let unsigned = i64::from(mixed);
    let mut hash = (unsigned % 127_773) * 16_807 - (unsigned / 127_773) * 2_836;
    if hash < 0 {
        hash += 0x7fff_ffff;
    }
    hash as u32
}

/// Names in the order the engine's hash table keeps their numbers (`hashOrder`): the first name of each number kept,
/// its buckets growing eightfold (then twofold past 512) as it fills, each bucket's numbers ascending.
#[must_use]
pub fn hash_order(entries: &[(f64, String)]) -> Vec<String> {
    let mut buckets: u32 = 8;
    let mut names: IndexMap<u64, String> = IndexMap::new();
    let mut list: Vec<f64> = Vec::new();
    let place = |list: &mut Vec<f64>, number: f64, buckets: u32| {
        let bucket = engine_hash(number) & (buckets - 1);
        let in_bucket: Vec<usize> =
            (0..list.len()).filter(|&at| engine_hash(list[at]) & (buckets - 1) == bucket).collect();
        let (Some(&first), Some(&last)) = (in_bucket.first(), in_bucket.last()) else {
            list.push(number);
            return;
        };
        let mut at = first;
        while at < last + 1 && list[at] < number {
            at += 1;
        }
        list.insert(at, number);
    };
    for (number, name) in entries {
        let key = number.to_bits();
        if names.contains_key(&key) || (*number == 0.0 && names.contains_key(&(-number).to_bits())) {
            continue;
        }
        names.insert(key, name.clone());
        if (list.len() + 1) as f64 / f64::from(buckets) > 1.0 {
            buckets = if buckets < 512 { buckets * 8 } else { buckets * 2 };
            let mut again = Vec::new();
            for &kept in &list {
                place(&mut again, kept, buckets);
            }
            list = again;
        }
        place(&mut list, *number, buckets);
    }
    let name_of = |number: f64| {
        names.get(&number.to_bits()).or_else(|| names.get(&(-number).to_bits())).cloned().unwrap_or_default()
    };
    list.into_iter().map(name_of).collect()
}

/// The AI's data read once (`PLAYERS`, `ADJUST`, `HINTS`): its players by name in capitals, difficulty adjustments,
/// and hint sets.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AiData {
    pub players: IndexMap<String, crate::players::AiPlayer>,
    pub adjustments: IndexMap<String, crate::players::Adjustment>,
    pub hint_sets: IndexMap<String, IndexMap<String, f64>>,
}

impl AiData {
    /// The AI's data from the game's files.
    #[must_use]
    pub fn read(files: AiFiles<'_>) -> Self {
        let players = crate::players::read_players(&files.found("PLAYERS"), &|path| files.text(path));
        let adjustments = crate::players::read_adjustments(&files.text("Data/XML/DifficultyAdjustments.xml"));
        let mut hint_sets = IndexMap::new();
        for key in files.found("HINTSETS") {
            let Some(bytes) = (files.read)(&key) else { continue };
            if bytes.is_empty() {
                continue;
            }
            for root in &xml::parse(&bytes).children {
                for set in &root.children {
                    let hints =
                        set.children.iter().map(|hint| (hint.tag.to_uppercase(), js::number(&hint.text))).collect();
                    hint_sets.insert(set.tag.to_uppercase(), hints);
                }
            }
        }
        Self { players, adjustments, hint_sets }
    }

    /// A faction's AI player (`aiPlayer`): its Basic_AI's, else the None player's; none for no faction.
    #[must_use]
    pub fn player(&self, database: &Database, faction: Option<&str>) -> Option<&crate::players::AiPlayer> {
        let found = faction.filter(|name| !name.is_empty()).and_then(|name| database.faction(name))?;
        self.players.get(&found.str("Basic_AI").to_uppercase()).or_else(|| self.players.get("NONE"))
    }

    /// A faction's goal sets (`aiSets`): its Basic_AI player's, where it names any.
    #[must_use]
    pub fn sets(&self, database: &Database, faction: Option<&str>) -> Option<&[String]> {
        let found = faction.filter(|name| !name.is_empty()).and_then(|name| database.faction(name))?;
        self.players.get(&found.str("Basic_AI").to_uppercase()).and_then(|player| player.sets.as_deref())
    }

    /// An AI player by name, in any case (`aiPlayerType`).
    #[must_use]
    pub fn player_type(&self, name: Option<&str>) -> Option<&crate::players::AiPlayer> {
        self.players.get(&name.unwrap_or_default().to_uppercase())
    }

    /// The free store scripts a side runs, in space and on land (`aiFreeStore`): the named player's, else its
    /// faction's Basic_AI player's; empty for none.
    #[must_use]
    pub fn free_store(
        &self,
        database: &Database,
        faction: Option<&str>,
        player_type: Option<&str>,
    ) -> (String, String) {
        let named = player_type.filter(|name| !name.is_empty()).and_then(|name| self.players.get(&name.to_uppercase()));
        let basic = || {
            let found = faction.filter(|name| !name.is_empty()).and_then(|name| database.faction(name))?;
            self.players.get(&found.str("Basic_AI").to_uppercase())
        };
        named.or_else(basic).map(|player| (player.space.clone(), player.land.clone())).unwrap_or_default()
    }

    /// The goal sets a brain is read with (`loadBrain`): the named player's, else the faction's, else the land sets.
    #[must_use]
    pub fn brain_sets(&self, database: &Database, faction: Option<&str>, player_type: Option<&str>) -> Vec<String> {
        self.sets_or(database, faction, player_type, &GOAL_SETS)
    }

    /// The goal sets a space brain is read with (`loadSpaceBrain`), the space sets where neither names any.
    #[must_use]
    pub fn space_brain_sets(
        &self,
        database: &Database,
        faction: Option<&str>,
        player_type: Option<&str>,
    ) -> Vec<String> {
        self.sets_or(database, faction, player_type, &crate::space_view::SPACE_GOAL_SETS)
    }

    fn sets_or(
        &self,
        database: &Database,
        faction: Option<&str>,
        player_type: Option<&str>,
        otherwise: &[&str],
    ) -> Vec<String> {
        let named = player_type.filter(|name| !name.is_empty()).and_then(|name| self.player_type(Some(name)));
        let sets = named
            .and_then(|player| player.sets.clone())
            .or_else(|| self.sets(database, faction).map(<[String]>::to_vec));
        sets.unwrap_or_else(|| otherwise.iter().map(|set| (*set).to_owned()).collect())
    }
}
