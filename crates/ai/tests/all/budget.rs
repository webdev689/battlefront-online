//! The AI's budget: weights, rows reserved and paid, fiscal cycles.

use ai::GalacticBudget;

#[test]
fn the_first_complete_weights_share_out_the_credits() {
    let mut budget = GalacticBudget::default();
    budget.weights(&[("Military", 3.0), ("research", 1.0), ("Spy", f64::NAN)], 1000.0, true);
    assert_eq!(budget.category("MILITARY").unwrap().total, 750.0);
    assert_eq!(budget.category("Research").unwrap().cash, 250.0);
    assert_eq!(budget.category("spy").unwrap().weight, 0.0);
    // Weights that could not all be worked out zero every category and admit only what is free.
    budget.weights(&[("Military", 3.0)], 1000.0, false);
    assert_eq!(budget.category("Military").unwrap().weight, 0.0);
    assert!(budget.blocked);
    assert!(!budget.admits("Military", 1.0, 0.0, -1.0));
    assert!(budget.admits("Military", 0.0, 0.0, -1.0));
}

#[test]
fn a_row_reserves_cash_and_pays_out_of_it() {
    let mut budget = GalacticBudget::default();
    budget.weights(&[("Military", 1.0)], 1000.0, true);
    assert!(budget.reserve("Military", 1500.0, 0.0, -1.0).is_none());
    let row = budget.reserve("military", 400.0, 0.0, -1.0);
    assert_eq!(budget.category("Military").unwrap().cash, 600.0);
    assert_eq!(budget.spendable(row), 0.0);
    assert!(budget.allocate(row, 400.0));
    assert_eq!(budget.spendable(row), 400.0);
    assert_eq!(budget.pay(row, 500.0), None);
    assert_eq!(budget.rows[0].minimum, 100.0);
    assert_eq!(budget.pay(row, 300.0), Some(300.0));
    assert_eq!(budget.category("Military").unwrap().total, 700.0);
    budget.release(row);
    assert_eq!(budget.category("Military").unwrap().cash, 700.0);
    assert_eq!(budget.pay(row, 1.0), None);
}

#[test]
fn a_cycle_pays_each_category_its_share_and_the_credits_beyond_the_pool() {
    let mut budget = GalacticBudget::default();
    budget.weights(&[("Military", 1.0), ("Research", 1.0)], 1000.0, true);
    budget.fiscal(450.0, 1200.0, 45.0);
    let military = budget.category("Military").unwrap();
    assert_eq!(military.total_income, 5.0);
    assert_eq!(military.total, 600.0);
    budget.credit_change(-100.0);
    assert_eq!(budget.category("Research").unwrap().total, 550.0);
}
