//! New York Form IT-2105.9 Part 3 Regular Method (Schedule A & Schedule B) — TY2025.
//!
//! Specification: `research/specs/2025/ny/it2105_9-regular.md`
//! Scenarios: `research/PENALTY-REGULAR-SCENARIOS-2025.md` (`PR1`, `PR2`, `PR4-B3`)

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Deserializer};
use t4a_graph::{Date, EvalContext, Graph, GraphError, Value};
use t4a_money::{Money, Rate};

use crate::Params;
use crate::ny7::{IT2105_9_CITE, IT2105_9_INPUT_DEPS, has_it2105_9_inputs};
use crate::rules::{money, node};

pub const IT2105_9_REG_CITE: &str =
    "Form IT-2105.9 (2025) Part 3 lines 25-39; IT-2105.9-I (2025) pp.1-4";

const PARAMS_TOML: &str = include_str!("../it2105_9-regular-params.toml");

fn percent<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    Rate::percent(&s).map_err(serde::de::Error::custom)
}

fn decimal_or_fraction<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    if let Some((n, den)) = s.split_once('/') {
        let num: i128 = n.trim().parse().map_err(serde::de::Error::custom)?;
        let den: i128 = den.trim().parse().map_err(serde::de::Error::custom)?;
        if den == 0 {
            return Err(serde::de::Error::custom("zero denominator"));
        }
        Ok(Rate::new(num, den))
    } else {
        Rate::decimal(&s).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RatePeriod {
    pub start: Date,
    pub end: Date,
    #[serde(deserialize_with = "percent")]
    pub rate_pct: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegularParams {
    pub source: String,
    pub note: String,
    #[serde(deserialize_with = "decimal_or_fraction")]
    pub installment_fraction: Rate,
    pub due_dates: [Date; 4],
    pub june_sunday_grace_date: Date,
    pub return_due_date: Date,
    pub early_return_cutoff: Date,
    pub year_boundary_end_2025: Date,
    pub denominator_days: i64,
    pub rate_periods: Vec<RatePeriod>,
    pub period1_days: i64,
    #[serde(deserialize_with = "decimal_or_fraction")]
    pub period1_factor: Rate,
    pub period2_days: i64,
    #[serde(deserialize_with = "decimal_or_fraction")]
    pub period2_factor: Rate,
    pub period3_2025_days: i64,
    #[serde(deserialize_with = "decimal_or_fraction")]
    pub period3_2025_factor: Rate,
    pub period3_2026_days: i64,
    #[serde(deserialize_with = "decimal_or_fraction")]
    pub period3_2026_factor: Rate,
    #[serde(deserialize_with = "decimal_or_fraction")]
    pub period3_total_factor: Rate,
    pub period4_days: i64,
    #[serde(deserialize_with = "decimal_or_fraction")]
    pub period4_factor: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ParamsFile {
    regular: RegularParams,
}

pub fn regular_params() -> &'static RegularParams {
    static PARAMS: OnceLock<ParamsFile> = OnceLock::new();
    &PARAMS
        .get_or_init(|| toml::from_str(PARAMS_TOML).expect("valid it2105_9-regular-params.toml"))
        .regular
}

/// Exact integer days since 1970-01-01 (Howard Hinnant's civil-from-days formula, zero floats).
pub(crate) fn days_from_civil(d: Date) -> i64 {
    let y = i64::from(d.year) - i64::from(d.month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(d.month);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(d.day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub(crate) fn days_between(start: Date, end: Date) -> i64 {
    days_from_civil(end) - days_from_civil(start)
}

/// Exact two-step integer truncation rule from `nys.it2105-9i.2025` p. 3 Note:
/// 1. `ratio_4 = floor(days * 10_000 / 365)`
/// 2. `factor_5 = floor(ratio_4 * 95 / 100)` -> `Rate::new(factor_5, 100_000)`
pub fn nys_truncated_factor(days: i64, annual_rate: Rate, denom_days: i64) -> Rate {
    if days <= 0 || denom_days <= 0 {
        return Rate::ZERO;
    }
    let ratio_4 = (i128::from(days) * 10_000) / i128::from(denom_days);
    let factor_5 = (ratio_4 * annual_rate.numerator() * 10) / annual_rate.denominator();
    Rate::new(factor_5, 100_000)
}

pub const REGULAR_INPUT_DEPS: &[&str] = &[
    "ny.it2105_9.uses_regular_method",
    "ny.it2105_9.part3",
    "ny.it2105_9.short_method_eligible",
    "ny.it2105_9.actual_withholding_dates",
    "ny.it2105_9.estimated_payment.**",
    "ny.it2105_9.pmt.**",
    "ny.it2105_9.withholding_event.**",
    "ny.it2105_9.wh.**",
    "ny.it2105_9.prior_overpayment_applied",
    "ny.it2105_9.prior_overpayment_date",
    "ny.prior_year_overpayment_applied",
    "ny.it2105_9.return_filed_date",
    "ny.it2105_9.return_balance_paid",
    "ny.it2105_9.annualized",
    "ny.it2105_9.uses_annualized_method",
    "ny.it2105_9.spouse_died_extension",
];

#[derive(Debug, Clone)]
struct DatedEntry {
    key: String,
    date: Option<Date>,
    amount: Money,
}

fn parse_date_value(v: &Value) -> Option<Date> {
    match v {
        Value::Date(d) => Some(*d),
        Value::Text(s) | Value::Enum(s) => s.parse::<Date>().ok(),
        _ => None,
    }
}

fn collect_entries(c: &EvalContext, prefixes: &[&str]) -> Vec<DatedEntry> {
    let mut entries: BTreeMap<(String, String), (Option<Date>, Money)> = BTreeMap::new();
    for prefix in prefixes {
        let pattern = format!("{prefix}.**");
        let dot_prefix = format!("{prefix}.");
        for (id, val) in c.query(&pattern) {
            let Some(rest) = id.strip_prefix(&dot_prefix) else {
                continue;
            };
            let Some((idx, field)) = rest.split_once('.') else {
                continue;
            };
            let entry = entries
                .entry((prefix.to_string(), idx.to_string()))
                .or_insert((None, Money::ZERO));
            match field {
                "date" => entry.0 = parse_date_value(val),
                "amount" => {
                    if let Some(m) = val.as_money() {
                        entry.1 = m;
                    }
                }
                _ => {}
            }
        }
    }
    entries
        .into_iter()
        .map(|((prefix, idx), (date, amount))| DatedEntry {
            key: format!("{prefix}.{idx}"),
            date,
            amount,
        })
        .collect()
}

pub fn collect_ny_estimated_payments(c: &EvalContext) -> Money {
    collect_entries(c, &["ny.it2105_9.estimated_payment", "ny.it2105_9.pmt"])
        .into_iter()
        .map(|e| e.amount.non_negative())
        .sum()
}

pub fn has_regular_inputs(c: &EvalContext) -> bool {
    !c.query("ny.it2105_9.estimated_payment.**").is_empty()
        || !c.query("ny.it2105_9.pmt.**").is_empty()
        || !c.query("ny.it2105_9.withholding_event.**").is_empty()
        || !c.query("ny.it2105_9.wh.**").is_empty()
        || c.get_bool("ny.it2105_9.actual_withholding_dates")
        || !c.get("ny.it2105_9.prior_overpayment_applied").is_absent()
        || !c.get("ny.it2105_9.return_filed_date").is_absent()
        || !c.get("ny.it2105_9.return_balance_paid").is_absent()
        || c.get_bool("ny.it2105_9.annualized")
        || c.get_bool("ny.it2105_9.uses_annualized_method")
        || c.get_bool("ny.it2105_9.spouse_died_extension")
}

fn normalize_due_date(d: Date, p: &RegularParams) -> Date {
    if d == p.june_sunday_grace_date {
        p.due_dates[1]
    } else {
        d
    }
}

fn column_for_date(d: Date, p: &RegularParams) -> Option<usize> {
    let eff = normalize_due_date(d, p);
    if eff <= p.due_dates[0] {
        Some(0)
    } else if eff <= p.due_dates[1] {
        Some(1)
    } else if eff <= p.due_dates[2] {
        Some(2)
    } else if eff <= p.due_dates[3] {
        Some(3)
    } else {
        None
    }
}

fn is_four_equal_timely(entries: &[DatedEntry], p: &RegularParams) -> bool {
    if entries.is_empty() {
        return true;
    }
    let mut by_col = [Money::ZERO; 4];
    for e in entries {
        let Some(date) = e.date else {
            return false;
        };
        let Some(col) = column_for_date(date, p) else {
            return false;
        };
        if e.amount < Money::ZERO {
            return false;
        }
        by_col[col] += e.amount;
    }
    by_col.iter().all(|&amt| amt == by_col[0])
}

pub(crate) fn is_regular_method_active(c: &EvalContext) -> bool {
    if c.get_bool("ny.it2105_9.uses_regular_method")
        || c.get_bool("ny.it2105_9.part3")
        || c.get_bool("ny.it2105_9.actual_withholding_dates")
    {
        return true;
    }
    if c.get("ny.it2105_9.short_method_eligible").as_bool() == Some(false) {
        return true;
    }
    if c.get("ny.it2105_9.short_method_eligible").as_bool() == Some(true) {
        return false;
    }
    let p = regular_params();
    let es = collect_entries(c, &["ny.it2105_9.estimated_payment", "ny.it2105_9.pmt"]);
    if !es.is_empty() && !is_four_equal_timely(&es, p) {
        return true;
    }
    let ret_date =
        parse_date_value(c.get("ny.it2105_9.return_filed_date")).unwrap_or(p.return_due_date);
    if c.get_money("ny.it2105_9.return_balance_paid") > Money::ZERO && ret_date < p.return_due_date
    {
        return true;
    }
    false
}

pub(crate) fn part1_no_penalty(c: &EvalContext) -> bool {
    if c.get_bool("ny.it2105_9.prior_year_zero_tax")
        || c.get("ny.it2105_9.prior_year.had_tax_liability").as_bool() == Some(false)
    {
        return true;
    }
    let thresh = Params::load().it2105_9.min_tax_threshold;
    let l14 = c.get_money("ny.it2105_9.l14");
    let l15 = c.get_money("ny.it2105_9.l15");
    let ws_e = c.get_integer("ny.it2105_9.ws_l15.e");
    let ws_f = c.get_money("ny.it2105_9.ws_l15.f");
    let l17 = c.get_money("ny.it2105_9.l17");
    l15 < thresh || ws_e == 0 || l15 < ws_f || l14 >= l17
}

fn prior_overpayment(c: &EvalContext) -> Money {
    let a = c.get_money("ny.it2105_9.prior_overpayment_applied");
    if a != Money::ZERO {
        a.non_negative()
    } else {
        c.get_money("ny.prior_year_overpayment_applied")
            .non_negative()
    }
}

fn early_return_paid_in_full(c: &EvalContext, es_total: Money, prior_ovp: Money) -> bool {
    let p = regular_params();
    let Some(filed) = parse_date_value(c.get("ny.it2105_9.return_filed_date")) else {
        return false;
    };
    if filed > p.early_return_cutoff {
        return false;
    }
    let bal_paid = c
        .get_money("ny.it2105_9.return_balance_paid")
        .non_negative();
    let l12 = c.get_money("ny.it2105_9.l12");
    let l14 = c.get_money("ny.it2105_9.l14");
    l14 + es_total + prior_ovp + bal_paid >= l12
}

fn compute_l26_columns(c: &EvalContext) -> [Money; 4] {
    if part1_no_penalty(c) {
        return [Money::ZERO; 4];
    }
    let p = regular_params();
    let mut cols = [Money::ZERO; 4];

    // 1. Withholding
    if c.get_bool("ny.it2105_9.actual_withholding_dates") {
        for ev in collect_entries(c, &["ny.it2105_9.withholding_event", "ny.it2105_9.wh"]) {
            if let Some(d) = ev.date {
                if let Some(idx) = column_for_date(d, p) {
                    cols[idx] += ev.amount.non_negative();
                }
            }
        }
    } else {
        let wh_q = c
            .get_money("ny.it2105_9.l14")
            .mul_rate(p.installment_fraction)
            .round_dollars();
        for col in &mut cols {
            *col += wh_q;
        }
    }

    // 2. Prior overpayment applied
    let prior_ovp = prior_overpayment(c);
    if prior_ovp > Money::ZERO {
        let ovp_date =
            parse_date_value(c.get("ny.it2105_9.prior_overpayment_date")).unwrap_or(p.due_dates[0]);
        if let Some(idx) = column_for_date(ovp_date, p) {
            cols[idx] += prior_ovp;
        }
    }

    // 3. Dated estimated payments
    let es = collect_entries(c, &["ny.it2105_9.estimated_payment", "ny.it2105_9.pmt"]);
    let mut es_total = Money::ZERO;
    for ev in &es {
        let amt = ev.amount.non_negative();
        es_total += amt;
        if let Some(d) = ev.date {
            if let Some(idx) = column_for_date(d, p) {
                cols[idx] += amt;
            }
        }
    }

    // 4. Jan 31 early return rule
    if early_return_paid_in_full(c, es_total, prior_ovp) {
        cols[3] += c
            .get_money("ny.it2105_9.return_balance_paid")
            .non_negative();
    }

    cols.map(Money::round_dollars)
}

#[derive(Debug, Clone)]
struct PeriodResult {
    factor: Rate,
    penalty: Money,
}

fn table_payments_for_period(c: &EvalContext, period: usize) -> Vec<(Date, Money)> {
    let p = regular_params();
    let mut items: Vec<(Date, Money)> = Vec::new();
    let (win_start, win_end) = match period {
        1 => (p.due_dates[0], p.due_dates[1]),
        2 => (p.due_dates[1], p.due_dates[2]),
        3 => (p.due_dates[2], p.due_dates[3]),
        4 => (p.due_dates[3], p.return_due_date),
        _ => return items,
    };

    // Estimated payments in (win_start, win_end] (after Sunday grace normalization for 6/16 -> 6/15)
    for ev in collect_entries(c, &["ny.it2105_9.estimated_payment", "ny.it2105_9.pmt"]) {
        if let Some(d) = ev.date {
            let eff = normalize_due_date(d, p);
            if eff > win_start && eff <= win_end && ev.amount > Money::ZERO {
                items.push((eff, ev.amount));
            }
        }
    }

    // Post-4/15 prior overpayment if applicable
    let prior_ovp = prior_overpayment(c);
    if prior_ovp > Money::ZERO {
        if let Some(ovp_date) = parse_date_value(c.get("ny.it2105_9.prior_overpayment_date")) {
            let eff = normalize_due_date(ovp_date, p);
            if eff > win_start && eff <= win_end {
                items.push((eff, prior_ovp));
            }
        }
    }

    // Withholding in Tables 1-3 (Period 1..=3)
    if (1..=3).contains(&period) {
        if c.get_bool("ny.it2105_9.actual_withholding_dates") {
            for ev in collect_entries(c, &["ny.it2105_9.withholding_event", "ny.it2105_9.wh"]) {
                if let Some(d) = ev.date {
                    let eff = normalize_due_date(d, p);
                    if eff > win_start && eff <= win_end && ev.amount > Money::ZERO {
                        items.push((eff, ev.amount));
                    }
                }
            }
        } else {
            let wh_q = c
                .get_money("ny.it2105_9.l14")
                .mul_rate(p.installment_fraction)
                .round_dollars();
            if wh_q > Money::ZERO {
                items.push((win_end, wh_q));
            }
        }
    }

    // Return balance paid in Period 3 (if filed <= 1/15) or Period 4 (if filed in (1/15, 4/15+])
    let bal_paid = c
        .get_money("ny.it2105_9.return_balance_paid")
        .non_negative();
    if bal_paid > Money::ZERO {
        let filed = parse_date_value(c.get("ny.it2105_9.return_filed_date"))
            .unwrap_or(p.return_due_date)
            .min(p.return_due_date);
        if filed > win_start && filed <= win_end {
            items.push((filed, bal_paid));
        }
    }

    items.sort_by_key(|(d, _)| *d);
    items
}

fn rate_for_date(d: Date, p: &RegularParams) -> Rate {
    for rp in &p.rate_periods {
        if d >= rp.start && d <= rp.end {
            return rp.rate_pct;
        }
    }
    p.rate_periods
        .last()
        .map_or(Rate::new(95, 1000), |rp| rp.rate_pct)
}

fn factor_for_period_payment(period: usize, pay_date: Date, p: &RegularParams) -> Rate {
    match period {
        1 => {
            let d = pay_date.min(p.due_dates[1]);
            let days = days_between(p.due_dates[0], d).max(0);
            nys_truncated_factor(days, rate_for_date(d, p), p.denominator_days)
        }
        2 => {
            let d = pay_date.min(p.due_dates[2]);
            let days = days_between(p.due_dates[1], d).max(0);
            nys_truncated_factor(days, rate_for_date(d, p), p.denominator_days)
        }
        3 => {
            let d = pay_date.min(p.due_dates[3]);
            if d <= p.year_boundary_end_2025 {
                let days = days_between(p.due_dates[2], d).max(0);
                nys_truncated_factor(days, rate_for_date(d, p), p.denominator_days)
            } else {
                let f_2025 = p.period3_2025_factor;
                let days_2026 = days_between(p.year_boundary_end_2025, d).max(0);
                let f_2026 =
                    nys_truncated_factor(days_2026, rate_for_date(d, p), p.denominator_days);
                Rate::new(
                    f_2025.numerator() * f_2026.denominator()
                        + f_2026.numerator() * f_2025.denominator(),
                    f_2025.denominator() * f_2026.denominator(),
                )
            }
        }
        4 => {
            let d = pay_date.min(p.return_due_date);
            let days = days_between(p.due_dates[3], d).max(0);
            nys_truncated_factor(days, rate_for_date(d, p), p.denominator_days)
        }
        _ => Rate::ZERO,
    }
}

fn compute_period_penalty(c: &EvalContext, period: usize, underpayment: Money) -> PeriodResult {
    if underpayment <= Money::ZERO || part1_no_penalty(c) {
        return PeriodResult {
            factor: Rate::ZERO,
            penalty: Money::ZERO,
        };
    }
    let p = regular_params();
    let full_factor = match period {
        1 => p.period1_factor,
        2 => p.period2_factor,
        3 => p.period3_total_factor,
        4 => p.period4_factor,
        _ => Rate::ZERO,
    };

    let payments = table_payments_for_period(c, period);
    let mut rem = underpayment;
    let mut total_cents = Money::ZERO;
    let mut last_factor = full_factor;

    for (pay_date, pay_amt) in payments {
        if rem <= Money::ZERO {
            break;
        }
        if pay_amt <= Money::ZERO {
            continue;
        }
        let applied = rem.min(pay_amt);
        let f = factor_for_period_payment(period, pay_date, p);
        total_cents += applied.mul_rate(f);
        last_factor = f;
        rem -= applied;
    }

    if rem > Money::ZERO {
        total_cents += rem.mul_rate(full_factor);
        last_factor = full_factor;
    }

    PeriodResult {
        factor: last_factor,
        penalty: total_cents.round_dollars(),
    }
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let mut active_deps: Vec<&str> =
        Vec::with_capacity(IT2105_9_INPUT_DEPS.len() + REGULAR_INPUT_DEPS.len());
    active_deps.extend_from_slice(IT2105_9_INPUT_DEPS);
    active_deps.extend_from_slice(REGULAR_INPUT_DEPS);

    node(
        g,
        "ny.it2105_9.uses_regular_method_active",
        "Form IT-2105.9 Part 3 Regular Method active flag",
        "True when Part 3 Regular Method is elected or required",
        IT2105_9_REG_CITE,
        &active_deps,
        |c| Value::Bool(has_it2105_9_inputs(c) && is_regular_method_active(c)),
    )?;

    let cols = ["a", "b", "c", "d"];
    let l15_gate_deps = [
        "ny.it2105_9.l14",
        "ny.it2105_9.l15",
        "ny.it2105_9.ws_l15.e",
        "ny.it2105_9.ws_l15.f",
        "ny.it2105_9.l17",
        "ny.it2105_9.prior_year_zero_tax",
        "ny.it2105_9.prior_year.had_tax_liability",
    ];

    // Line 25: Required installments (1/4 of Line 17 in each column)
    for col in cols {
        let mut deps = vec!["ny.it2105_9.l17"];
        deps.extend_from_slice(&l15_gate_deps);
        money(
            g,
            &format!("ny.it2105_9.l25.{col}"),
            &format!("Form IT-2105.9 Line 25 Column {col}: Required installment"),
            "round_dollars(ny.it2105_9.l17 * 1/4)",
            IT2105_9_REG_CITE,
            &deps,
            |c| {
                if part1_no_penalty(c) {
                    return Money::ZERO;
                }
                c.get_money("ny.it2105_9.l17")
                    .mul_rate(regular_params().installment_fraction)
                    .round_dollars()
            },
        )?;
    }

    // Line 26: Estimated tax paid and tax withheld per period
    let mut l26_deps: Vec<&str> = vec!["ny.it2105_9.l12", "ny.it2105_9.l14"];
    l26_deps.extend_from_slice(&l15_gate_deps);
    l26_deps.extend_from_slice(REGULAR_INPUT_DEPS);
    for (idx, col) in cols.iter().enumerate() {
        money(
            g,
            &format!("ny.it2105_9.l26.{col}"),
            &format!("Form IT-2105.9 Line 26 Column {col}: Estimated tax paid and tax withheld"),
            "Withholding (1/4 or actual dates) + dated estimated payments in period window",
            IT2105_9_REG_CITE,
            &l26_deps,
            move |c| compute_l26_columns(c)[idx],
        )?;
    }

    // Lines 27-29: Signed carryover, net available, underpayment & overpayment across columns a..d
    for (idx, col) in cols.iter().enumerate() {
        let l27_id = format!("ny.it2105_9.l27.{col}");
        if idx == 0 {
            money(
                g,
                &l27_id,
                "Form IT-2105.9 Line 27 Column a: Prior period overpayment or underpayment",
                "$0 in Column a",
                IT2105_9_REG_CITE,
                &[],
                |_| Money::ZERO,
            )?;
        } else {
            let prev = cols[idx - 1];
            let prev_ovp = format!("ny.it2105_9.l29.{prev}.overpayment");
            let prev_und = format!("ny.it2105_9.l29.{prev}.underpayment");
            let prev_ovp_owned = prev_ovp.clone();
            let prev_und_owned = prev_und.clone();
            money(
                g,
                &l27_id,
                &format!(
                    "Form IT-2105.9 Line 27 Column {col}: Overpayment (+) or underpayment (-) from prior period"
                ),
                &format!("l29.{prev}.overpayment - l29.{prev}.underpayment"),
                IT2105_9_REG_CITE,
                &[&prev_ovp, &prev_und],
                move |c| c.get_money(&prev_ovp_owned) - c.get_money(&prev_und_owned),
            )?;
        }

        let l26_id = format!("ny.it2105_9.l26.{col}");
        let l28_id = format!("ny.it2105_9.l28.{col}");
        let l26_owned = l26_id.clone();
        let l27_owned = l27_id.clone();
        money(
            g,
            &l28_id,
            &format!("Form IT-2105.9 Line 28 Column {col}: Net available payment (signed)"),
            &format!("ny.it2105_9.l26.{col} + ny.it2105_9.l27.{col}"),
            IT2105_9_REG_CITE,
            &[&l26_id, &l27_id],
            move |c| c.get_money(&l26_owned) + c.get_money(&l27_owned),
        )?;

        let l25_id = format!("ny.it2105_9.l25.{col}");
        let l29_und_id = format!("ny.it2105_9.l29.{col}.underpayment");
        let l29_ovp_id = format!("ny.it2105_9.l29.{col}.overpayment");
        let l29_id = format!("ny.it2105_9.l29.{col}");

        let l25_owned = l25_id.clone();
        let l28_owned = l28_id.clone();
        money(
            g,
            &l29_und_id,
            &format!("Form IT-2105.9 Line 29 Column {col}: Underpayment"),
            &format!("max(0, l25.{col} - l28.{col})"),
            IT2105_9_REG_CITE,
            &[&l25_id, &l28_id],
            move |c| (c.get_money(&l25_owned) - c.get_money(&l28_owned)).non_negative(),
        )?;

        let l25_owned2 = l25_id.clone();
        let l28_owned2 = l28_id.clone();
        money(
            g,
            &l29_ovp_id,
            &format!("Form IT-2105.9 Line 29 Column {col}: Overpayment"),
            &format!("max(0, l28.{col} - l25.{col})"),
            IT2105_9_REG_CITE,
            &[&l25_id, &l28_id],
            move |c| (c.get_money(&l28_owned2) - c.get_money(&l25_owned2)).non_negative(),
        )?;

        // Form box node: positive for underpayment, negative (parenthesized) for overpayment
        let und_owned = l29_und_id.clone();
        let ovp_owned = l29_ovp_id.clone();
        money(
            g,
            &l29_id,
            &format!("Form IT-2105.9 Line 29 Column {col}: Underpayment or (overpayment)"),
            &format!("l29.{col}.underpayment - l29.{col}.overpayment"),
            IT2105_9_REG_CITE,
            &[&l29_und_id, &l29_ovp_id],
            move |c| c.get_money(&und_owned) - c.get_money(&ovp_owned),
        )?;

        // Line 30: Amount of underpayment from Line 29
        let l30_id = format!("ny.it2105_9.l30.{col}");
        let und_owned2 = l29_und_id.clone();
        money(
            g,
            &l30_id,
            &format!("Form IT-2105.9 Line 30 Column {col}: Amount of underpayment"),
            &format!("ny.it2105_9.l29.{col}.underpayment"),
            IT2105_9_REG_CITE,
            &[&l29_und_id],
            move |c| c.get_money(&und_owned2),
        )?;
    }

    // Schedule B: Lines 31-38 (Periods 1-4)
    let period_specs = [
        (1usize, "a", "ny.it2105_9.l31", "ny.it2105_9.l32"),
        (2usize, "b", "ny.it2105_9.l33", "ny.it2105_9.l34"),
        (3usize, "c", "ny.it2105_9.l35", "ny.it2105_9.l36"),
        (4usize, "d", "ny.it2105_9.l37", "ny.it2105_9.l38"),
    ];
    for (period, col, factor_id, pen_id) in period_specs {
        let l30_id = format!("ny.it2105_9.l30.{col}");
        let mut p_deps: Vec<&str> = vec![
            &l30_id,
            "ny.it2105_9.l14",
            "ny.it2105_9.uses_regular_method_active",
        ];
        p_deps.extend_from_slice(&l15_gate_deps);
        p_deps.extend_from_slice(REGULAR_INPUT_DEPS);

        let l30_owned = l30_id.clone();
        node(
            g,
            factor_id,
            &format!(
                "Form IT-2105.9 Line {} Period {period} factor",
                29 + period * 2
            ),
            "5-decimal truncated factor from NYS 9.5% rate & 365-day denominator",
            IT2105_9_REG_CITE,
            &p_deps,
            move |c| {
                if !c.get_bool("ny.it2105_9.uses_regular_method_active") {
                    return Value::Rate(Rate::ZERO);
                }
                let res = compute_period_penalty(c, period, c.get_money(&l30_owned));
                Value::Rate(res.factor)
            },
        )?;

        let l30_owned2 = l30_id.clone();
        money(
            g,
            pen_id,
            &format!(
                "Form IT-2105.9 Line {} Period {period} penalty",
                30 + period * 2
            ),
            "round_dollars(sum of slice_i * factor_i)",
            IT2105_9_REG_CITE,
            &p_deps,
            move |c| {
                if !c.get_bool("ny.it2105_9.uses_regular_method_active") {
                    return Money::ZERO;
                }
                compute_period_penalty(c, period, c.get_money(&l30_owned2)).penalty
            },
        )?;
    }

    // Line 39: Total Regular Method penalty
    money(
        g,
        "ny.it2105_9.l39",
        "Form IT-2105.9 Line 39: Total Regular Method penalty",
        "ny.it2105_9.l32 + ny.it2105_9.l34 + ny.it2105_9.l36 + ny.it2105_9.l38",
        IT2105_9_REG_CITE,
        &[
            "ny.it2105_9.uses_regular_method_active",
            "ny.it2105_9.l32",
            "ny.it2105_9.l34",
            "ny.it2105_9.l36",
            "ny.it2105_9.l38",
        ],
        |c| {
            if !c.get_bool("ny.it2105_9.uses_regular_method_active") {
                return Money::ZERO;
            }
            c.get_money("ny.it2105_9.l32")
                + c.get_money("ny.it2105_9.l34")
                + c.get_money("ny.it2105_9.l36")
                + c.get_money("ny.it2105_9.l38")
        },
    )?;

    // Unified Form IT-2105.9 penalty node (Part 3 Regular Method or Part 2 Short Method)
    let mut pen_deps = vec![
        "ny.it2105_9.uses_regular_method_active",
        "ny.it2105_9.l24",
        "ny.it2105_9.l39",
    ];
    pen_deps.extend_from_slice(&l15_gate_deps);
    money(
        g,
        "ny.it2105_9.penalty",
        "Form IT-2105.9: Total underpayment penalty (Short or Regular Method)",
        "ny.it2105_9.l39 if Regular Method active, else ny.it2105_9.l24",
        IT2105_9_REG_CITE,
        &pen_deps,
        |c| {
            if part1_no_penalty(c) {
                return Money::ZERO;
            }
            if c.get_bool("ny.it2105_9.uses_regular_method_active") {
                c.get_money("ny.it2105_9.l39")
            } else {
                c.get_money("ny.it2105_9.l24")
            }
        },
    )?;

    // Regular method diagnostics (Annualized Worksheets 1-4c, surviving spouse extension, date/sum validation)
    let mut diag_deps = vec!["ny.it2105_9.l14"];
    diag_deps.extend_from_slice(REGULAR_INPUT_DEPS);
    node(
        g,
        "ny.it2105_9.regular.diagnostics",
        "Form IT-2105.9 Regular Method scope and validation diagnostics",
        "Validates Annualized Income Installment Method boundary and payment/withholding dates",
        IT2105_9_REG_CITE,
        &diag_deps,
        |c| {
            if c.get_bool("ny.it2105_9.annualized")
                || c.get_bool("ny.it2105_9.uses_annualized_method")
            {
                c.emit_unsupported(
                    "Form IT-2105.9 Annualized Income Installment Method (Worksheets 1–4c) is not supported",
                    vec!["ny.it2105_9.l25".into(), "ny.it2105_9.l39".into()],
                    Some(IT2105_9_CITE.into()),
                );
            }
            if c.get_bool("ny.it2105_9.spouse_died_extension") {
                c.emit_unsupported(
                    "Form IT-2105.9 surviving spouse 90-day first-installment extension is not supported",
                    vec!["ny.it2105_9.l25".into()],
                    Some(IT2105_9_CITE.into()),
                );
            }

            let min_2025 = Date::new(2025, 1, 1);
            let max_2025 = Date::new(2025, 12, 31);
            let max_2026 = regular_params().return_due_date;

            for ev in collect_entries(c, &["ny.it2105_9.estimated_payment", "ny.it2105_9.pmt"]) {
                if ev.amount < Money::ZERO {
                    c.emit_error(
                        "Form IT-2105.9 estimated tax payment amount cannot be negative",
                        vec![format!("{}.amount", ev.key)],
                        Some(IT2105_9_REG_CITE.into()),
                    );
                }
                match ev.date {
                    Some(d) if d >= min_2025 && d <= max_2026 => {}
                    _ => {
                        c.emit_error(
                            "Form IT-2105.9 estimated tax payment date must be between 2025-01-01 and 2026-04-15",
                            vec![format!("{}.date", ev.key)],
                            Some(IT2105_9_REG_CITE.into()),
                        );
                    }
                }
            }

            if c.get_bool("ny.it2105_9.actual_withholding_dates") {
                let events =
                    collect_entries(c, &["ny.it2105_9.withholding_event", "ny.it2105_9.wh"]);
                let mut sum = Money::ZERO;
                for ev in &events {
                    if ev.amount < Money::ZERO {
                        c.emit_error(
                            "Form IT-2105.9 actual-date withholding amount cannot be negative",
                            vec![format!("{}.amount", ev.key)],
                            Some(IT2105_9_REG_CITE.into()),
                        );
                    }
                    match ev.date {
                        Some(d) if d >= min_2025 && d <= max_2025 => {}
                        _ => {
                            c.emit_error(
                                "Form IT-2105.9 actual-date withholding events must fall within 2025-01-01 to 2025-12-31",
                                vec![format!("{}.date", ev.key)],
                                Some(IT2105_9_REG_CITE.into()),
                            );
                        }
                    }
                    sum += ev.amount;
                }
                let l14 = c.get_money("ny.it2105_9.l14");
                if sum.round_dollars() != l14.round_dollars() {
                    c.emit_error(
                        format!(
                            "Form IT-2105.9 actual-date withholding events sum ({}) must equal Line 14 withholding ({})",
                            sum.display_us(),
                            l14.display_us()
                        ),
                        vec!["ny.it2105_9.l26.a".into()],
                        Some(IT2105_9_REG_CITE.into()),
                    );
                }
            }

            Value::Bool(true)
        },
    )?;

    Ok(())
}
