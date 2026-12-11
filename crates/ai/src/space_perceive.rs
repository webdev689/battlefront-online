//! The space mind's threat cells and perceptions (`spacebrain.js`'s `grid`, `at`, `see` and `perceive`).

use crate::equations::{Parameter, Senses, category_parameter, type_parameter};
use crate::space_mind::{Side, SpaceMind, clamp_index, truthy};
use crate::space_view::SpaceTarget;

/// What a threat cell holds: power spread over each unit's reach (`force`), or where each unit stands (`stand`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spread {
    Force,
    Stand,
}

impl SpaceMind<'_> {
    /// The threat cells of a side's units of the categories (`grid`), at a single's precision, kept for the mind's
    /// life: each unit's power where it stands, or spread evenly over the square of its reach (at least half a cell's
    /// diagonal).
    fn grid(&mut self, foe: bool, spread: Spread, wanted: Option<&[String]>, attenuation: f64) -> Vec<f32> {
        let kind = match spread {
            Spread::Force => "force",
            Spread::Stand => "stand",
        };
        let key = format!(
            "{}{kind}{}@{}",
            if foe { "e" } else { "f" },
            wanted.map(|found| found.join("|")).unwrap_or_default(),
            js::number_text(attenuation)
        );
        if let Some(found) = self.grids.get(&key) {
            return found.clone();
        }
        let (cells_x, cells_y, cell) = (self.cells_x, self.cells_y, self.cell);
        let least = cell * core::f64::consts::SQRT_2 / 2.0;
        let mut grid = vec![0.0_f32; cells_x * cells_y];
        let list = if foe { self.foes.clone() } else { self.friends.clone() };
        for at in list {
            if !self.in_categories(at, wanted) {
                continue;
            }
            let value = self.weigh(at, attenuation);
            if value.is_nan() || value <= 0.0 {
                continue;
            }
            let unit = self.unit(at);
            let (x, y) = (unit.x - self.view.min.0, unit.y - self.view.min.1);
            let add =
                |grid: &mut Vec<f32>, index: usize, amount: f64| grid[index] = (f64::from(grid[index]) + amount) as f32;
            if spread == Spread::Stand {
                let row = clamp_index(js::round(y / cell - 0.5), cells_y - 1);
                let column = clamp_index(js::round(x / cell - 0.5), cells_x - 1);
                if let (Some(row), Some(column)) = (row, column) {
                    add(&mut grid, row * cells_x + column, value);
                }
                continue;
            }
            let reach = js::max(
                least,
                if truthy(unit.max_range) {
                    unit.max_range
                } else {
                    unit.weapon_range.filter(|range| truthy(*range)).unwrap_or(0.0)
                },
            );
            let x0 = js::max(0.0, ((x - reach) / cell).floor());
            let x1 = js::min((cells_x - 1) as f64, ((x + reach) / cell).floor());
            let y0 = js::max(0.0, ((y - reach) / cell).floor());
            let y1 = js::min((cells_y - 1) as f64, ((y + reach) / cell).floor());
            let each = value / (4.0 * reach * reach) * cell * cell;
            let mut row = y0;
            while row <= y1 {
                let mut column = x0;
                while column <= x1 {
                    add(&mut grid, row as usize * cells_x + column as usize, each);
                    column += 1.0;
                }
                row += 1.0;
            }
        }
        self.grids.insert(key, grid.clone());
        grid
    }

    /// A side's power about a target (`at`): its cells over the target's rectangle, or over a square of the target
    /// unit's reach (at least half a cell); a unit standing counts less itself; force scaled by the area's scale.
    fn at(
        &mut self,
        target: &SpaceTarget,
        foe: bool,
        spread: Spread,
        wanted: Option<&[String]>,
        attenuation: f64,
    ) -> f64 {
        let cell = self.cell;
        let reach = target.unit.map_or(0.0, |at| {
            let unit = self.unit(at);
            js::max(
                js::max(
                    if truthy(unit.max_range) { unit.max_range } else { 0.0 },
                    unit.weapon_range.filter(|range| truthy(*range)).unwrap_or(0.0),
                ),
                cell / 2.0,
            )
        });
        let (left, top, width, height) =
            target.rect.unwrap_or((target.x - reach, target.y - reach, 2.0 * reach, 2.0 * reach));
        let (min_x, min_y) = self.view.min;
        let x0 = js::max(0.0, ((left - min_x) / cell).floor());
        let x1 = js::min((self.cells_x - 1) as f64, ((left + width - min_x) / cell).floor());
        let y0 = js::max(0.0, ((top - min_y) / cell).floor());
        let y1 = js::min((self.cells_y - 1) as f64, ((top + height - min_y) / cell).floor());
        let grid = self.grid(foe, spread, wanted, attenuation);
        let mut sum = 0.0;
        let mut row = y0;
        while row <= y1 {
            let mut column = x0;
            while column <= x1 {
                sum += f64::from(grid[row as usize * self.cells_x + column as usize]);
                column += 1.0;
            }
            row += 1.0;
        }
        if let Some(at) = target.unit
            && spread == Spread::Stand
            && foe == (self.team_of(at) != self.view.players[self.player].team)
            && self.in_categories(at, wanted)
        {
            sum = js::max(0.0, sum - self.weigh(at, attenuation));
        }
        if spread == Spread::Force { sum * self.area_scale } else { sum }
    }
}

/// A parameter's value whose name holds a word, any case of its plain letters.
fn parameter<'p>(parameters: &'p [Parameter], word: &str) -> Option<&'p str> {
    parameters
        .iter()
        .find(|parameter| parameter.name.written().to_ascii_lowercase().contains(word))
        .map(|found| found.value.as_str())
}

/// The space AI's difficulty names (`LEVELS`).
fn level_name(difficulty: &str) -> &'static str {
    match difficulty {
        "easy" => "Easy",
        "hard" => "Hard",
        _ => "Normal",
    }
}

impl SpaceMind<'_> {
    /// What a perception gives (`perceive`): `Game.` facts, the distance to the nearest field a script asks for,
    /// `Variable_Self.` and `Variable_Enemy.` totals and facts, and `Variable_Target.` facts about the target; 0 for
    /// any other. Script perceptions answered by the scripts' host wait for it.
    pub fn perceive(&mut self, name: &str, parameters: &[Parameter], target: Option<&SpaceTarget>) -> f64 {
        let wanted = category_parameter(parameters);
        let wanted = wanted.as_deref();
        let types = type_parameter(parameters);
        let (who, rest) = name.split_once('.').unwrap_or((name, ""));
        let what = rest.to_uppercase();
        let what = what.strip_prefix("LOCATION.").unwrap_or(&what).to_owned();
        let attenuation = js::parse_float(parameter(parameters, "attenuator").unwrap_or("0"));
        let attenuation = if attenuation.is_nan() { 0.0 } else { attenuation + 0.0 };
        if who == "Game" {
            return self.game(&what, wanted);
        }
        let field = "Script_GetDistanceToNearestSpaceField";
        if who.get(..field.len()).is_some_and(|start| start.eq_ignore_ascii_case(field)) {
            let Some(target) = target else { return 1e9 };
            let kind = parameter(parameters, "script_string").unwrap_or_default().to_uppercase();
            let mut least: f64 = 1e9;
            for field in &self.view.fields {
                let matches = match kind.as_str() {
                    "ASTEROID" => field.asteroid,
                    "NEBULA" => field.nebula,
                    _ => false,
                };
                if matches {
                    least = js::min(
                        least,
                        js::max(0.0, js::hypot(&[field.x - target.x, field.y - target.y]) - field.radius),
                    );
                }
            }
            return least;
        }
        match who {
            "Variable_Self" | "Variable_Enemy" => {
                self.variable(who == "Variable_Self", &what, parameters, (wanted, &types), attenuation)
            }
            "Variable_Target" => {
                target.map_or(0.0, |target| self.about(target, &what, parameters, (wanted, &types), attenuation))
            }
            _ => 0.0,
        }
    }

    fn game(&self, what: &str, wanted: Option<&[String]>) -> f64 {
        let player = &self.view.players[self.player];
        match what {
            "FORCEVISIBILITY" => {
                let (mut count, mut seen) = (0.0, 0.0);
                let friends = self.friends.iter().filter(|&&at| self.unit(at).player != self.player);
                for &at in self.foes.iter().chain(friends) {
                    if !self.in_categories(at, wanted) {
                        continue;
                    }
                    count += 1.0;
                    if !self.view.fog || self.unit(at).seen_by & player.bit != 0 {
                        seen += 1.0;
                    }
                }
                if count == 0.0 { 0.0 } else { seen / count }
            }
            "ISCAMPAIGNGAME" => f64::from(u8::from(self.view.campaign)),
            "AGE" => self.view.time,
            "FORCEUNNORMALIZED" => self.total,
            _ => 0.0,
        }
    }
}

/// A perception's categories and types.
type Wanted<'w> = (Option<&'w [String]>, &'w [String]);

impl SpaceMind<'_> {
    fn variable(
        &mut self,
        own_side: bool,
        what: &str,
        parameters: &[Parameter],
        wanted: Wanted<'_>,
        attenuation: f64,
    ) -> f64 {
        let (categories, types) = wanted;
        let (own, other) = if own_side { (Side::Friends, Side::Foes) } else { (Side::Foes, Side::Friends) };
        let player = self.view.players[self.player].clone();
        let total = self.total;
        match what {
            "FRIENDLYFORCEUNNORMALIZED" | "FORCEUNNORMALIZED" => self.sum(own, categories, &[], attenuation),
            "FRIENDLYFORCE" | "FORCE" => Self::norm(self.sum(own, categories, &[], attenuation), total),
            "ENEMYFORCEUNNORMALIZED" => self.sum(other, categories, &[], attenuation),
            "ENEMYFORCE" => Self::norm(self.sum(other, categories, &[], attenuation), total),
            "FORCENBTD" => {
                let part = self.sum(own, categories, &[], attenuation);
                Self::norm(part, self.sum(own, None, &[], 0.0))
            }
            "REINFORCEMENTSUNNORMALIZED" if own_side => player.reinforcements.iter().fold(0.0, |sum, &kind| {
                let Some(object) = self.database.types.at(kind) else { return sum };
                let own_power = object.num("AI_Combat_Power").unwrap_or(0.0);
                let squad = || {
                    object.list("Squadron_Units").into_iter().fold(0.0, |sum, name| {
                        sum + self
                            .database
                            .object_type(name)
                            .map_or(0.0, |member| member.num("AI_Combat_Power").unwrap_or(20.0))
                    })
                };
                sum + if truthy(own_power) { own_power } else { squad() }
            }),
            "BASELEVEL" => {
                if own_side {
                    self.level
                } else {
                    self.their_level
                }
            }
            "TECHLEVEL" if own_side => player.tech_level,
            "TECHLEVEL" => {
                let foe = self.view.players.iter().find(|other| other.id >= 0 && other.team != player.team);
                foe.map_or(0.0, |foe| foe.tech_level)
            }
            "UNITSPACEAVAILABLE" if own_side => js::max(0.0, player.pop_cap - player.pop),
            "CREDITSUNNORMALIZED" if own_side => player.credits,
            "ISFACTION" => {
                let faction = player.faction.to_uppercase();
                let named = parameters.iter().any(|parameter| {
                    parameter.name.written().to_ascii_lowercase().contains("faction")
                        && parameter.value.to_uppercase() == faction
                });
                f64::from(u8::from(own_side && named))
            }
            "ISDIFFICULTY" => {
                let wanted = format!("[{}]", level_name(&player.difficulty)).to_ascii_lowercase();
                f64::from(u8::from(
                    parameters.iter().any(|parameter| parameter.value.to_ascii_lowercase().contains(&wanted)),
                ))
            }
            "HASUNIT" => {
                let list = self.list_of(own);
                let has = list.iter().any(|&at| types.contains(&self.upper_name(self.unit(at).kind)));
                f64::from(u8::from(!types.is_empty() && has))
            }
            "TACTICALBUILTSTRUCTURECOUNT" => {
                let named = |kind: usize| types.contains(&self.upper_name(kind));
                let list = self.list_of(own);
                let count = list.iter().filter(|&&at| {
                    let unit = self.unit(at);
                    unit.structure && (types.is_empty() || named(unit.kind) || unit.building.is_some_and(named))
                });
                count.count() as f64
            }
            "OPENBUILDPADCOUNT" if own_side => {
                let pads = self.view.units.iter().filter(|unit| {
                    !unit.dead
                        && unit.pad
                        && !unit.pad_child
                        && unit.pad_owner == Some(self.player)
                        && (types.is_empty() || types.contains(&self.upper_name(unit.kind)))
                });
                pads.count() as f64
            }
            "ISDEFENDER" => {
                let Some(defender) = self.view.defender_team else { return 0.0 };
                let mine = player.team == defender;
                f64::from(u8::from(if own_side { mine } else { !mine }))
            }
            "CANRETREAT" => {
                let can =
                    self.view.retreat.as_ref().and_then(|retreat| retreat.can_retreat.get(self.player)) == Some(&0);
                f64::from(u8::from(own_side && can))
            }
            "ISRETREATING" => {
                let active = self.view.retreat.as_ref().and_then(|retreat| retreat.active_team);
                f64::from(u8::from(active.is_some_and(|team| (team == player.team) == own_side)))
            }
            _ => 0.0,
        }
    }

    fn list_of(&self, side: Side) -> Vec<usize> {
        match side {
            Side::Friends => self.friends.clone(),
            Side::Foes => self.foes.clone(),
            Side::FriendsAll => self.friends_all.clone(),
            Side::FoesAll => self.foes_all.clone(),
        }
    }

    /// The share of the map's diagonal a point lies from a start (`ISENEMYSTARTLOCATION`), 1 at the start.
    fn nearness(&self, start: (f64, f64), target: &SpaceTarget) -> f64 {
        let (min, max) = (self.view.min, self.view.max);
        let span = 2.0 * js::hypot(&[max.0 - min.0, max.1 - min.1]) / 2.0;
        js::max(0.0, 1.0 - js::hypot(&[start.0 - target.x, start.1 - target.y]) / span)
    }

    fn about(
        &mut self,
        target: &SpaceTarget,
        what: &str,
        parameters: &[Parameter],
        wanted: Wanted<'_>,
        attenuation: f64,
    ) -> f64 {
        let (categories, types) = wanted;
        let total = self.total;
        let unit = target.unit;
        let flag = |holds: bool| f64::from(u8::from(holds));
        let counts = |mind: &Self| unit.is_some_and(|at| mind.in_categories(at, categories));
        match what {
            "TYPE.ISTYPE" => flag(target.kind.is_some_and(|kind| types.contains(&self.upper_name(kind)))),
            "ISCONTESTABLE" => flag(unit.is_some_and(|at| self.unit(at).capture)),
            "HASBUILTOBJECT" => flag(unit.is_some_and(|at| self.unit(at).pad_child)),
            "ENEMYFORCEUNNORMALIZED" => self.at(target, true, Spread::Force, categories, attenuation),
            "FRIENDLYFORCEUNNORMALIZED" => self.at(target, false, Spread::Force, categories, attenuation),
            "ENEMYFORCE" => Self::norm(self.at(target, true, Spread::Force, categories, attenuation), total),
            "FRIENDLYFORCE" => Self::norm(self.at(target, false, Spread::Force, categories, attenuation), total),
            "ENEMYFORCENBTD" => {
                let near = self.at(target, true, Spread::Force, categories, attenuation);
                Self::norm(near, self.sum(Side::Foes, None, &[], 0.0))
            }
            "FRIENDLYFORCENBTD" => {
                let near = self.at(target, false, Spread::Force, categories, attenuation);
                Self::norm(near, self.sum(Side::Friends, None, &[], 0.0))
            }
            "ENEMYUNITCONCENTRATIONUNNORMALIZED" => self.at(target, true, Spread::Stand, categories, 0.0),
            "FRIENDLYUNITCONCENTRATIONUNNORMALIZED" => self.at(target, false, Spread::Stand, categories, 0.0),
            "ENEMYUNITCONCENTRATION" => Self::norm(self.at(target, true, Spread::Stand, categories, 0.0), total),
            "FRIENDLYUNITCONCENTRATION" => Self::norm(self.at(target, false, Spread::Stand, categories, 0.0), total),
            "ENEMYUNITCONCENTRATIONNBTD" => {
                let near = self.at(target, true, Spread::Stand, categories, 0.0);
                Self::norm(near, self.sum(Side::Foes, None, &[], 0.0))
            }
            "FRIENDLYUNITCONCENTRATIONNBTD" => {
                let near = self.at(target, false, Spread::Stand, categories, 0.0);
                Self::norm(near, self.sum(Side::Friends, None, &[], 0.0))
            }
            "FORCEUNNORMALIZED" => unit.filter(|_| counts(self)).map_or(0.0, |at| self.weigh(at, attenuation)),
            "FORCE" => unit.filter(|_| counts(self)).map_or(0.0, |at| Self::norm(self.weigh(at, attenuation), total)),
            "FORCENBTD" => match unit.filter(|_| counts(self)) {
                Some(at) => {
                    let side = if self.team_of(at) == self.view.players[self.player].team {
                        Side::Friends
                    } else {
                        Side::Foes
                    };
                    let weight = self.weigh(at, attenuation);
                    Self::norm(weight, self.sum(side, None, &[], 0.0))
                }
                None => 0.0,
            },
            "ISBUILDPAD" => flag(unit.is_some_and(|at| self.unit(at).pad)),
            "DISTANCETONEARESTFRIENDLY" => self.nearest(Side::FriendsAll, target, categories, types),
            "DISTANCETONEARESTENEMY" => self.nearest(Side::FoesAll, target, categories, types),
            "HEALTH" => unit.map_or(1.0, |at| self.unit(at).health_fraction.unwrap_or(f64::NAN)),
            "SHIELD" => unit.map_or(0.0, |at| {
                let found = self.unit(at);
                if found.max_shield > 0.0 { found.shield / found.max_shield } else { 0.0 }
            }),
            "CONTAINSHERO" => flag(
                unit.is_some_and(|at| self.categories(at).iter().any(|held| held == "SPACEHERO" || held == "HERO")),
            ),
            "HARDPOINTHEALTH" => {
                let named = parameter(parameters, "hard_point_type").unwrap_or_default();
                let inner = named
                    .find('[')
                    .and_then(|open| named[open + 1..].find(']').map(|close| &named[open + 1..open + 1 + close]));
                let kind = format!("HARD_POINT_{}", js::trim(inner.unwrap_or_default()).to_uppercase());
                let points: Vec<bool> = unit
                    .map(|at| {
                        self.unit(at).hardpoints.iter().filter(|(of, _)| *of == kind).map(|(_, alive)| *alive).collect()
                    })
                    .unwrap_or_default();
                if points.is_empty() {
                    0.0
                } else {
                    points.iter().filter(|alive| **alive).count() as f64 / points.len() as f64
                }
            }
            "AREENGINESONLINE" => flag(unit.is_some_and(|at| self.unit(at).mobile && self.unit(at).engine_alive)),
            "TIMELASTSEENUNNORMALIZED" => self.seen.map_or(0.0, |seen| seen(target)),
            "TIMELASTSEEN" => {
                let time = self.view.time;
                if time > 0.0 { js::min(1.0, self.seen.map_or(0.0, |seen| seen(target)) / time) } else { 0.0 }
            }
            "ISENEMYSTARTLOCATION" => self.enemy_start.map_or(0.0, |start| self.nearness(start, target)),
            "ISFRIENDLYSTARTLOCATION" => self.view.players[self.player].station.map_or(0.0, |at| {
                let station = self.unit(at);
                self.nearness((station.x, station.y), target)
            }),
            _ => 0.0,
        }
    }
}

impl Senses<SpaceTarget> for SpaceMind<'_> {
    fn see(&mut self, name: &str, parameters: &[Parameter], target: Option<&SpaceTarget>) -> f64 {
        self.perceive(name, parameters, target)
    }

    fn draw(&mut self) -> f64 {
        (self.random)()
    }

    fn key(&self, target: &SpaceTarget) -> String {
        target.key.clone()
    }
}
