//! The galactic AI's budget (`galacticbudget.js`): its credits split among spending categories by weights, the rows
//! plans reserve against them, saved up over fiscal cycles and paid out as plans buy. Sums are kept at a single's
//! precision where the reference rounds them so (`Math.fround`).

use indexmap::{IndexMap, IndexSet};

/// A number at a single's precision (`Math.fround`).
fn single(number: f64) -> f64 {
    f64::from(number as f32)
}

/// A category's name as the budget keeps it: in capitals.
fn key(name: &str) -> String {
    name.to_uppercase()
}

/// A spending category: its weight now and at the cycle's start, its cash and income after its rows' claims, its total
/// and total income, and its rows still held.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Category {
    pub name: String,
    pub weight: f64,
    pub old_weight: f64,
    pub cash: f64,
    pub income: f64,
    pub total: f64,
    pub total_income: f64,
    pub rows: IndexSet<usize>,
}

/// What a plan reserved (`reserve`): its category, what it still asks and has been allotted, the time it has to save
/// up, the income it draws, what it has saved and holds at once, the least it must hold, and whether it was released.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BudgetRow {
    pub category: String,
    pub requested: f64,
    pub allocated: f64,
    pub horizon: f64,
    pub rate: f64,
    pub saved: f64,
    pub immediate: f64,
    pub minimum: f64,
    pub released: bool,
}

/// A player's budget (`GalacticBudget`). Rows are held by their place, kept after they are released.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GalacticBudget {
    pub categories: IndexMap<String, Category>,
    pub rows: Vec<BudgetRow>,
    pub initialized: bool,
    /// The last fiscal cycle's length, in seconds.
    pub duration: f64,
    /// Whether the weights changed since the last cycle.
    pub dirty: bool,
    /// Credits the plans left over, for the next cycle's pool.
    pub spare: f64,
    /// Whether the weights were last set from equations that could not all be worked out.
    pub blocked: bool,
}

/// The time a row is given to save up: the time asked, at most the limit where one is given (-1 for none).
fn horizon(time: f64, limit: f64) -> f64 {
    if limit == -1.0 { time } else { js::min(time, limit) }
}

impl GalacticBudget {
    /// Sets the categories' weights (`weights`): each name's value, at least 0 and 0 where not finite, over their sum
    /// (an even share where the sum is 0), or 0 for all where the values are not complete; categories not named fall
    /// to 0. The first complete setting starts each category's total at its share of the credits.
    pub fn weights(&mut self, values: &[(&str, f64)], credits: f64, complete: bool) {
        self.blocked = !complete;
        let mut sum = 0.0;
        let mut weights: IndexMap<String, f64> = IndexMap::new();
        for &(name, value) in values {
            let weight = js::max(0.0, if value.is_finite() { value } else { 0.0 });
            weights.insert(key(name), weight);
            sum += weight;
        }
        let count = weights.len() as f64;
        for (name, &raw) in &weights {
            let weight = if complete && count > 0.0 { if sum == 0.0 { 1.0 / count } else { raw / sum } } else { 0.0 };
            if !self.categories.contains_key(name) {
                self.dirty = true;
                let category = Category { name: name.clone(), weight, old_weight: weight, ..Category::default() };
                self.categories.insert(name.clone(), category);
            }
            let category = &mut self.categories[name];
            if category.weight != weight {
                self.dirty = true;
            }
            category.weight = weight;
        }
        for category in self.categories.values_mut() {
            if !weights.contains_key(&category.name) && category.weight != 0.0 {
                category.weight = 0.0;
                self.dirty = true;
            }
        }
        if !self.initialized && complete {
            for category in self.categories.values_mut() {
                category.old_weight = category.weight;
                category.total = single(credits * category.weight);
            }
            self.initialized = true;
            self.dirty = false;
        }
        self.service();
    }

    /// A category by name, in any case (`category`).
    #[must_use]
    pub fn category(&self, name: &str) -> Option<&Category> {
        self.categories.get(&key(name))
    }

    /// What a category could spend within a time (`available`): its cash and its income over the time, at most the
    /// limit where one is given (below 0 for none); at least 0.
    #[must_use]
    pub fn available(&self, name: &str, time: f64, limit: f64) -> f64 {
        let Some(category) = self.category(name) else { return 0.0 };
        let within = js::min(time, if limit < 0.0 { time } else { limit });
        js::max(0.0, single(category.cash + within * category.income))
    }

    /// Whether a category could fund a cost (`admits`): unless blocked (where only what is free passes), its cash and
    /// its income over the row's time or the last cycle's, the longer, at least 0, reach the cost.
    #[must_use]
    pub fn admits(&self, name: &str, cost: f64, time: f64, limit: f64) -> bool {
        let Some(category) = self.category(name) else { return false };
        let within = js::max(horizon(time, limit), self.duration);
        (!self.blocked || cost == 0.0) && js::max(0.0, single(category.cash + within * category.income)) >= cost
    }

    /// Reserves a cost against a category (`reserve`), where it admits it, and funds the row; its place.
    pub fn reserve(&mut self, name: &str, cost: f64, time: f64, limit: f64) -> Option<usize> {
        if !self.admits(name, cost, time, limit) {
            return None;
        }
        let category = key(name);
        let row = BudgetRow {
            category: category.clone(),
            requested: single(cost),
            horizon: horizon(time, limit),
            ..BudgetRow::default()
        };
        let at = self.rows.len();
        self.rows.push(row);
        self.categories[&category].rows.insert(at);
        self.fund(at);
        Some(at)
    }

    /// Works each category's cash and income out again from its totals and its rows' claims (`service`).
    pub fn service(&mut self) {
        for at in 0..self.categories.len() {
            let category = &mut self.categories[at];
            category.cash = category.total;
            category.income = category.total_income;
            let rows: Vec<usize> = category.rows.iter().copied().collect();
            for &row in &rows {
                category.cash = single(category.cash - self.rows[row].saved);
                self.rows[row].immediate = 0.0;
            }
            for row in rows {
                self.fund(row);
            }
        }
    }

    /// Funds a row (`fund`): what it still needs comes from its category's cash at once where there is cash; the rest
    /// is drawn from the category's income over the row's time (or the last cycle's); where that leaves the income
    /// below 0 with no cash, the row gives back what the income cannot bear.
    fn fund(&mut self, at: usize) {
        let duration = self.duration;
        let row = &mut self.rows[at];
        let category = &mut self.categories[&row.category];
        let mut need = single(js::max(0.0, row.requested) + row.allocated - row.saved);
        if need < 0.0 {
            category.cash = single(category.cash - need);
            row.saved = single(row.saved + need);
            need = 0.0;
        }
        category.cash = single(category.cash - need);
        row.immediate = need;
        let unfunded = if category.cash < 0.0 { js::min(-category.cash, need) } else { 0.0 };
        category.cash = single(category.cash + unfunded);
        row.immediate = single(row.immediate - unfunded);
        let horizon = if row.horizon > 0.0 { row.horizon } else { duration };
        row.rate = if horizon > 0.0 { single(unfunded / horizon) } else { 0.0 };
        category.income = single(category.income - row.rate);
        if category.income < 0.0 && category.cash <= 0.0 {
            row.rate = js::max(0.0, single(category.income + row.rate));
            let delta = single(category.income * horizon);
            category.cash = single(category.cash + delta);
            row.immediate = single(row.immediate - delta);
            category.income = 0.0;
        }
    }

    /// Moves an amount of a row's request to what it is allotted (`allocate`); whether the row was held.
    pub fn allocate(&mut self, row: Option<usize>, amount: f64) -> bool {
        let Some(row) = row.and_then(|at| self.rows.get_mut(at)).filter(|row| !row.released) else { return false };
        row.requested = single(row.requested - amount);
        row.allocated = single(row.allocated + amount);
        true
    }

    /// What a row may spend now (`spendable`): what it saved and holds at once, at most what it is allotted, at least 0.
    #[must_use]
    pub fn spendable(&self, row: Option<usize>) -> f64 {
        match row.and_then(|at| self.rows.get(at)).filter(|row| !row.released) {
            Some(row) => js::max(0.0, js::min(row.allocated, single(row.saved + row.immediate))),
            None => 0.0,
        }
    }

    /// How long a row must wait to pay a cost (`wait`), in its time's share: 0 where what it may spend covers the cost
    /// and the least it must hold, to the whole.
    #[must_use]
    pub fn wait(&self, row: usize, cost: f64) -> f64 {
        let held = &self.rows[row];
        let deficit = single(cost + held.minimum - self.spendable(Some(row)));
        if deficit.trunc() <= 0.0 {
            return 0.0;
        }
        let mut denominator = js::max(single(held.allocated - held.immediate - held.saved), deficit);
        if held.horizon > 0.0 {
            denominator = single(denominator / held.horizon);
        }
        deficit / denominator
    }

    /// Pays an amount from a row (`pay`): none where it is not held or cannot spend it (to the whole credit), raising
    /// the least it must hold by what it was not allotted; else what was paid, from what it saved first, taken from
    /// its category's total.
    pub fn pay(&mut self, row: Option<usize>, amount: f64) -> Option<f64> {
        let at = row.filter(|&at| self.rows.get(at).is_some_and(|row| !row.released))?;
        let available = self.spendable(Some(at));
        let held = &mut self.rows[at];
        if single(available - amount).trunc() < 0.0 {
            if held.allocated < amount {
                held.minimum = single(held.minimum + amount - held.allocated);
            }
            return None;
        }
        let paid = js::min(amount, available);
        held.minimum = js::max(0.0, single(held.minimum - paid));
        held.allocated = js::max(0.0, single(held.allocated - paid));
        let saved = js::min(held.saved, paid);
        held.saved = single(held.saved - saved);
        held.immediate = single(held.immediate - (paid - saved));
        let category = &mut self.categories[&held.category];
        category.total = single(category.total - paid);
        Some(paid)
    }

    /// A fiscal cycle paid (`fiscal`): each category's income is its share of the income by its weight at the cycle's
    /// start; its rows save up their share of it, and the rest, with what the rows hold, returns to its total; the
    /// totals pool, are split again by the weights where they changed, and the credits the player holds beyond the
    /// pool are shared out by weight.
    pub fn fiscal(&mut self, income: f64, credits: f64, duration: f64) {
        let rate = if duration > 0.0 { income / duration } else { 0.0 };
        let mut pool = self.spare;
        for category in self.categories.values_mut() {
            category.total = category.cash;
            let previous = category.total_income;
            category.total_income = single(category.old_weight * rate);
            for &at in &category.rows {
                let row = &mut self.rows[at];
                let share = if previous > 0.0 { single(row.rate / previous * category.total_income) } else { 0.0 };
                let missing = if row.horizon > 0.0 {
                    single(share - js::max(0.0, row.requested) / row.horizon)
                } else if duration > 0.0 {
                    single(js::max(0.0, row.requested) / duration)
                } else {
                    0.0
                };
                let mut funded = js::max(0.0, single(if row.horizon > 0.0 { 0.0 } else { share } - missing));
                if funded > 0.0 {
                    funded = js::max(funded, 0.0001 / duration);
                }
                row.saved = single(row.saved + funded * duration);
                row.allocated = js::max(row.allocated, row.minimum);
                category.total = single(category.total + (share - funded) * duration + row.immediate + row.saved);
                row.horizon = js::max(0.0, single(row.horizon - duration));
            }
            category.old_weight = category.weight;
            pool = single(pool + category.total);
        }
        for category in self.categories.values_mut() {
            if self.dirty {
                category.total = single(pool * category.weight);
            }
            category.total = single(category.total + (credits - pool) * category.weight);
        }
        self.duration = duration;
        self.dirty = false;
        self.service();
    }

    /// Credits gained or lost outside a cycle, shared out by weight (`creditChange`).
    pub fn credit_change(&mut self, amount: f64) {
        for category in self.categories.values_mut() {
            category.total = single(amount * category.weight + category.total);
        }
    }

    /// Releases a row (`release`): what it saved and holds returns to its category's cash.
    pub fn release(&mut self, row: Option<usize>) {
        let Some(held) = row.and_then(|at| self.rows.get_mut(at)).filter(|row| !row.released) else { return };
        held.released = true;
        let category = &mut self.categories[&held.category];
        category.cash = single(category.cash + held.saved + held.immediate);
        if let Some(at) = row {
            category.rows.shift_remove(&at);
        }
    }
}
