//! The weather (`land.js`'s `setWeather`, `weatherPhase`, `wxNow`, `wxOf` and the step's turn for it): a scenario's
//! phases in turn, each eased into the next, and what the weather now does to a unit's sight and speed.

use xml::{Database, Phase};

use crate::member::or;
use crate::unit::LandUnit;
use crate::world::LandWorld;

/// The weather as it is now (`weather`): the scenario's phases and the one it is in, the time left of it or of
/// easing out of it, its name and strength, the level, lightning and fog it is at, and the scenario's emitter.
#[derive(Debug, Clone, PartialEq)]
pub struct Weather {
    pub phases: Vec<Phase>,
    pub phase: usize,
    pub left: f64,
    pub name: String,
    pub strength: f64,
    pub level: f64,
    pub ease: f64,
    /// Whether it is easing out of its phase into the next (`out`).
    pub out: bool,
    pub lightning: f64,
    pub fog: f64,
    pub emitter: String,
}

impl Default for Weather {
    fn default() -> Self {
        Self {
            phases: Vec::new(),
            phase: 0,
            left: 0.0,
            name: "clear".to_owned(),
            strength: 0.0,
            level: 0.0,
            ease: 1.0,
            out: false,
            lightning: 0.0,
            fog: 0.0,
            emitter: String::new(),
        }
    }
}

/// What the weather does to a unit: its sight and speed multiplied (`wxOf`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeatherEffect {
    pub sight: f64,
    pub speed: f64,
}

impl Weather {
    /// Enters a phase (`weatherPhase`).
    fn enter(&mut self, phase: usize) {
        let Some(entered) = self.phases.get(phase) else { return };
        self.left = entered.seconds;
        self.name.clone_from(&entered.name);
        self.strength = entered.strength;
        self.level = entered.strength;
        self.lightning = or(entered.lightning, 0.0);
        self.fog = or(entered.fog, 0.0);
    }

    /// The weather's name while its level is above a half, else clear (`wxNow`).
    #[must_use]
    pub fn now(&self) -> &str {
        if self.level > 0.5 { &self.name } else { "clear" }
    }
}

impl LandWorld {
    /// Starts a scenario of the tables by its name in any case (`setWeather`); nothing for one not there or of no
    /// phases.
    pub fn set_weather(&mut self, name: &str) {
        let Some(scenario) = self.tables.as_ref().and_then(|tables| tables.scenarios.get(&name.to_uppercase())) else {
            return;
        };
        if scenario.phases.is_empty() {
            return;
        }
        let weather = &mut self.weather;
        weather.phases.clone_from(&scenario.phases);
        weather.emitter.clone_from(&scenario.emitter);
        weather.phase = 0;
        weather.out = false;
        weather.enter(0);
    }

    /// The step's turn for the weather: a phase run out eases out over its easing time, then the next begins, the
    /// last followed by the first; while easing, the level, lightning and fog go from the phase's to the next's. Gives
    /// back the weather's new name where a phase begun changed it (`onWeather`).
    pub fn tick_weather(&mut self, dt: f64) -> Option<String> {
        let weather = &mut self.weather;
        let mut changed = None;
        if !weather.phases.is_empty() {
            weather.left -= dt;
            if weather.left <= 0.0 {
                if weather.out {
                    weather.out = false;
                    weather.phase = (weather.phase + 1) % weather.phases.len();
                    let was = weather.name.clone();
                    weather.enter(weather.phase);
                    changed = (was != weather.name).then(|| weather.name.clone());
                } else {
                    weather.out = true;
                    weather.ease = weather.phases[weather.phase].ease;
                    weather.left = weather.ease;
                }
            }
        }
        if weather.out {
            let count = weather.phases.len();
            let (from, to) = (&weather.phases[weather.phase], &weather.phases[(weather.phase + 1) % count]);
            let share = js::max(0.0, js::min(1.0, 1.0 - weather.left / weather.ease));
            let mix = |from: f64, to: f64| or(from, 0.0) + (or(to, 0.0) - or(from, 0.0)) * share;
            weather.level = mix(from.strength, to.strength);
            weather.lightning = mix(from.lightning, to.lightning);
            weather.fog = mix(from.fog, to.fog);
        }
        changed
    }

    /// What the weather now does to a unit (`wxOf`): nothing to a side made weatherproof; else the tables' change for
    /// the weather's name by the first of the unit's type's weather categories, movement class and `Default`, in
    /// capitals, that it names; 1 where none.
    #[must_use]
    pub fn weather_of(&self, database: &Database, unit: &LandUnit) -> WeatherEffect {
        let none = WeatherEffect { sight: 1.0, speed: 1.0 };
        if self.weatherproof.contains(&unit.side) {
            return none;
        }
        let Some(change) = self.tables.as_ref().and_then(|tables| tables.weather.get(self.weather.now())) else {
            return none;
        };
        let Some(kind) = database.types.at(unit.object_type) else { return none };
        let mut keys = kind.list("Weather_Category");
        keys.extend([kind.str("MovementClass"), "Default"]);
        let keys: Vec<String> = keys.into_iter().filter(|key| !key.is_empty()).map(str::to_uppercase).collect();
        let pick =
            |by: &indexmap::IndexMap<String, f64>| keys.iter().find_map(|key| by.get(key).copied()).unwrap_or(1.0);
        WeatherEffect { sight: pick(&change.sight), speed: pick(&change.speed) }
    }
}
