//! Form 2210: Underpayment of Estimated Tax by Individuals — TY2025
//!
//! Covers Part I (Lines 1-9), Part II (Boxes A-E), Part III Section A (Lines 10-18),
//! and Part III Section B Penalty Worksheet (Lines 1a-14 -> Line 19 -> Form 1040 Line 38).
//! Specification: `research/specs/2025/us/f2210-regular.md`

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Deserializer};
use t4a_graph::Date;

use super::*;

const C: &str = "Form 2210 (2025) pp.1-2; i2210 (2025) pp.1-8; i1040gi (2025) p.65";
const REGULAR_PARAMS_TOML: &str = include_str!("../../f2210-regular-params.toml");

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
    #[expect(dead_code)]
    pub period: usize,
    pub start: Date,
    pub end: Date,
    #[serde(deserialize_with = "percent")]
    pub rate_pct: Rate,
    pub full_days: [i64; 4],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegularParams {
    #[expect(dead_code)]
    pub source: String,
    #[expect(dead_code)]
    pub note: String,
    #[serde(deserialize_with = "decimal_or_fraction")]
    pub installment_fraction: Rate,
    pub due_dates: [Date; 4],
    pub june_sunday_grace_date: Date,
    pub return_due_date: Date,
    pub early_return_cutoff: Date,
    pub denominator_days: i64,
    pub rate_periods: Vec<RatePeriod>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegularParamsFile {
    regular: RegularParams,
}

pub fn regular_params() -> &'static RegularParams {
    static PARAMS: OnceLock<RegularParamsFile> = OnceLock::new();
    &PARAMS
        .get_or_init(|| {
            toml::from_str(REGULAR_PARAMS_TOML).expect("valid f2210-regular-params.toml")
        })
        .regular
}

/// Exact integer days since 1970-01-01 (Howard Hinnant's civil-from-days formula, zero floats).
fn days_from_civil(d: Date) -> i64 {
    let y = i64::from(d.year) - i64::from(d.month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(d.month);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(d.day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn days_between(start: Date, end: Date) -> i64 {
    days_from_civil(end) - days_from_civil(start)
}

fn parse_date_value(v: &Value) -> Option<Date> {
    match v {
        Value::Date(d) => Some(*d),
        Value::Text(s) | Value::Enum(s) => s.parse::<Date>().ok(),
        _ => None,
    }
}

#[derive(Debug, Clone)]
struct EstimatedPayment {
    key: String,
    date: Option<Date>,
    amount: Money,
}

fn collect_estimated_payments(c: &EvalContext) -> Vec<EstimatedPayment> {
    let mut entries: BTreeMap<String, (Option<Date>, Money)> = BTreeMap::new();
    for (id, val) in c.query("us.estimated_payment.**") {
        let Some(rest) = id.strip_prefix("us.estimated_payment.") else {
            continue;
        };
        let Some((idx, field)) = rest.split_once('.') else {
            continue;
        };
        let entry = entries
            .entry(idx.to_string())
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
    entries
        .into_iter()
        .map(|(idx, (date, amount))| EstimatedPayment {
            key: format!("us.estimated_payment.{idx}"),
            date,
            amount,
        })
        .collect()
}

pub(super) fn collect_fed_estimated_payments(c: &EvalContext) -> Money {
    let es: Money = collect_estimated_payments(c)
        .into_iter()
        .map(|e| e.amount.non_negative())
        .sum();
    let ovp = c
        .get_money("us.f2210.prior_overpayment_applied")
        .non_negative();
    es + ovp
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

fn part1_no_penalty(c: &EvalContext) -> bool {
    let p = &Params::load().estimated_tax;
    let l4 = c.get_money("us.f2210.l4");
    let l6 = c.get_money("us.f2210.l6");
    let l7 = c.get_money("us.f2210.l7");
    let l9 = c.get_money("us.f2210.l9");
    l4 < p.min_balance_due
        || l7 < p.min_balance_due
        || c.get_bool("us.prior.no_tax_liability_2024")
        || l6 >= l9
}

fn early_return_paid_in_full(c: &EvalContext, es_total: Money, prior_ovp: Money) -> bool {
    let p = regular_params();
    let Some(filed) = parse_date_value(c.get("us.f2210.return_filed_date")) else {
        return false;
    };
    if filed > p.early_return_cutoff {
        return false;
    }
    let bal_paid = c.get_money("us.f2210.return_balance_paid").non_negative();
    let l4 = c.get_money("us.f2210.l4");
    let l6 = c.get_money("us.f2210.l6");
    l6 + es_total + prior_ovp + bal_paid >= l4
}

fn compute_l11_columns(c: &EvalContext) -> [Money; 4] {
    let p = regular_params();
    let mut cols = [Money::ZERO; 4];

    // Equal-quarter withholding (1/4 of Line 6 per column; Box D is Unsupported)
    let wh_q = c
        .get_money("us.f2210.l6")
        .mul_rate(p.installment_fraction)
        .round_dollars();
    for col in &mut cols {
        *col += wh_q;
    }

    // Prior overpayment applied
    let prior_ovp = c
        .get_money("us.f2210.prior_overpayment_applied")
        .non_negative();
    if prior_ovp > Money::ZERO {
        let ovp_date =
            parse_date_value(c.get("us.f2210.prior_overpayment_date")).unwrap_or(p.due_dates[0]);
        if let Some(idx) = column_for_date(ovp_date, p) {
            cols[idx] += prior_ovp;
        }
    }

    // Dated estimated payments
    let es = collect_estimated_payments(c);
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

    // Early return & full payment by January 31, 2026
    if early_return_paid_in_full(c, es_total, prior_ovp) {
        cols[3] += c.get_money("us.f2210.return_balance_paid").non_negative();
    }

    cols.map(Money::round_dollars)
}

#[derive(Debug, Clone, Default)]
struct SectionBResult {
    days: [[i64; 4]; 4],
    cents: [[Money; 4]; 4],
    total_cents: Money,
}

fn compute_section_b(c: &EvalContext) -> SectionBResult {
    let mut out = SectionBResult::default();
    if part1_no_penalty(c) {
        return out;
    }

    let p = regular_params();
    let mut rem = [
        c.get_money("us.f2210.ws.b.l1a.a"),
        c.get_money("us.f2210.ws.b.l1a.b"),
        c.get_money("us.f2210.ws.b.l1a.c"),
        c.get_money("us.f2210.ws.b.l1a.d"),
    ];
    if rem.iter().all(|&m| m <= Money::ZERO) {
        return out;
    }

    // Collect post-4/15/25 payments chronologically
    let mut pool: Vec<(Date, Money)> = Vec::new();
    let d0 = p.due_dates[0];

    for ev in collect_estimated_payments(c) {
        if let Some(d) = ev.date {
            let eff = normalize_due_date(d, p);
            if eff > d0 && ev.amount > Money::ZERO {
                pool.push((eff, ev.amount));
            }
        }
    }

    let prior_ovp = c
        .get_money("us.f2210.prior_overpayment_applied")
        .non_negative();
    if prior_ovp > Money::ZERO {
        if let Some(ovp_date) = parse_date_value(c.get("us.f2210.prior_overpayment_date")) {
            let eff = normalize_due_date(ovp_date, p);
            if eff > d0 {
                pool.push((eff, prior_ovp));
            }
        }
    }

    // Equal-quarter Q2-Q4 withholding per IRC § 6654(g)(1) & i2210 Table 1 (prevents double-counting)
    let wh_q = c
        .get_money("us.f2210.l6")
        .mul_rate(p.installment_fraction)
        .round_dollars();
    if wh_q > Money::ZERO {
        pool.push((p.due_dates[1], wh_q));
        pool.push((p.due_dates[2], wh_q));
        pool.push((p.due_dates[3], wh_q));
    }

    // Balance due paid with return
    let bal_paid = c.get_money("us.f2210.return_balance_paid").non_negative();
    if bal_paid > Money::ZERO {
        let filed = parse_date_value(c.get("us.f2210.return_filed_date"))
            .unwrap_or(p.return_due_date)
            .min(p.return_due_date);
        if filed > d0 {
            pool.push((filed, bal_paid));
        }
    }

    pool.sort_by_key(|(d, _)| *d);

    #[derive(Debug, Clone, Copy)]
    struct Slice {
        col: usize,
        amount: Money,
        start: Date,
        end: Date,
    }
    let mut slices: Vec<Slice> = Vec::new();

    for (t, mut amt) in pool {
        if amt <= Money::ZERO {
            continue;
        }
        let k = if t <= p.due_dates[1] {
            1
        } else if t <= p.due_dates[2] {
            2
        } else if t <= p.due_dates[3] {
            3
        } else {
            4
        };
        let end_date = t.min(p.return_due_date);
        for (col, rem_col) in rem.iter_mut().enumerate().take(k) {
            if *rem_col > Money::ZERO && amt > Money::ZERO {
                let take = (*rem_col).min(amt);
                slices.push(Slice {
                    col,
                    amount: take,
                    start: p.due_dates[col],
                    end: end_date,
                });
                *rem_col -= take;
                amt -= take;
            }
        }
        // Any remaining amt at col == k is discarded from Line 1b pool because Section A l11[k] already credited it.
    }

    for (col, unpaid) in rem.into_iter().enumerate() {
        if unpaid > Money::ZERO {
            slices.push(Slice {
                col,
                amount: unpaid,
                start: p.due_dates[col],
                end: p.return_due_date,
            });
        }
    }

    // Apply each slice across Rate Periods 1-4
    for slice in slices {
        for (rp_idx, rp) in p.rate_periods.iter().enumerate() {
            if rp.full_days[slice.col] == 0 {
                continue;
            }
            let eff_start = slice.start.max(rp.start);
            let eff_end = slice.end.min(rp.end);
            if eff_end > eff_start {
                let days = days_between(eff_start, eff_end);
                let rate = Rate::new(
                    i128::from(days) * rp.rate_pct.numerator(),
                    i128::from(p.denominator_days) * rp.rate_pct.denominator(),
                );
                let pen = slice.amount.mul_rate(rate);
                out.cents[rp_idx][slice.col] += pen;
                out.days[rp_idx][slice.col] = out.days[rp_idx][slice.col].max(days);
                out.total_cents += pen;
            }
        }
    }

    out
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    // Line 1: 2025 tax after credits (Form 1040 line 22)
    money(
        g,
        "us.f2210.l1",
        "2025 tax after credits",
        "Form 1040 line 22",
        C,
        &["us.f1040.l22"],
        |c| c.get_money("us.f1040.l22"),
    )?;

    // Line 2: Other taxes (Schedule 2 lines 4, 8-12, 14-17z, 19)
    money(
        g,
        "us.f2210.l2",
        "Other taxes",
        "Schedule 2 other taxes",
        C,
        &[
            "us.sch2.l4",
            "us.sch2.l8",
            "us.sch2.l9",
            "us.sch2.l11",
            "us.sch2.l12",
        ],
        |c| {
            c.get_money("us.sch2.l4")
                + c.get_money("us.sch2.l8")
                + c.get_money("us.sch2.l9")
                + c.get_money("us.sch2.l11")
                + c.get_money("us.sch2.l12")
        },
    )?;

    // Line 3: Refundable credits
    money(
        g,
        "us.f2210.l3",
        "Refundable credits",
        "Form 1040 lines 27a, 28, 29, Form 8863 line 8",
        C,
        &[
            "us.f1040.l27a",
            "us.f1040.l28",
            "us.f1040.l29",
            "us.f8863.l8",
        ],
        |c| {
            c.get_money("us.f1040.l27a")
                + c.get_money("us.f1040.l28")
                + c.get_money("us.f1040.l29")
                + c.get_money("us.f8863.l8")
        },
    )?;

    // Line 4: Current year tax (line 1 + line 2 - line 3)
    money(
        g,
        "us.f2210.l4",
        "Current year tax",
        "max(0, Line 1 + Line 2 - Line 3)",
        C,
        &["us.f2210.l1", "us.f2210.l2", "us.f2210.l3"],
        |c| {
            let l1 = c.get_money("us.f2210.l1");
            let l2 = c.get_money("us.f2210.l2");
            let l3 = c.get_money("us.f2210.l3");
            (l1 + l2 - l3).non_negative()
        },
    )?;

    // Line 5: Line 4 * 90% (or 66 2/3% for farm/fish)
    money(
        g,
        "us.f2210.l5",
        "Current year tax percentage",
        "Line 4 * 90% (66 2/3% farm/fish)",
        C,
        &["us.f2210.l4", "us.farm_fish_two_thirds"],
        |c| {
            let l4 = c.get_money("us.f2210.l4");
            let p = &Params::load().estimated_tax;
            let rate = if c.get_bool("us.farm_fish_two_thirds") {
                p.current_year_fraction_farm_fish
            } else {
                p.current_year_pct
            };
            l4.mul_rate(rate)
        },
    )?;

    // Line 6: Withholding taxes (Form 1040 line 25d + Schedule 3 line 11)
    money(
        g,
        "us.f2210.l6",
        "Withholding taxes",
        "Form 1040 line 25d + Schedule 3 line 11",
        C,
        &["us.f1040.l25d", "us.sch3.l11"],
        |c| c.get_money("us.f1040.l25d") + c.get_money("us.sch3.l11"),
    )?;

    // Line 7: Line 4 minus line 6
    money(
        g,
        "us.f2210.l7",
        "Tax balance due",
        "max(0, Line 4 - Line 6)",
        C,
        &["us.f2210.l4", "us.f2210.l6"],
        |c| (c.get_money("us.f2210.l4") - c.get_money("us.f2210.l6")).non_negative(),
    )?;

    // Line 8: Maximum required annual payment based on prior year's tax
    money(
        g,
        "us.f2210.l8",
        "Prior year safe harbor amount",
        "2024 tax * 100% (110% if 2024 AGI > threshold)",
        C,
        &[
            "us.filing_status",
            "us.prior.tax_2024",
            "us.prior.agi_2024",
            "us.prior.return_filed_12_months",
        ],
        |c| {
            if c.get("us.prior.tax_2024").is_absent() {
                return Money::ZERO;
            }
            let tax_2024 = c.get_money("us.prior.tax_2024");
            let agi_2024 = c.get_money("us.prior.agi_2024");
            let p = &Params::load().estimated_tax;
            let threshold = *p.high_agi_threshold.get(status(c));
            let rate = if agi_2024 > threshold {
                p.prior_year_pct_high_agi // 110%
            } else {
                p.prior_year_pct // 100%
            };
            tax_2024.mul_rate(rate)
        },
    )?;

    // Line 9: Required annual payment (smaller of line 5 or line 8)
    money(
        g,
        "us.f2210.l9",
        "Required annual payment",
        "Smaller of line 5 or line 8",
        C,
        &["us.f2210.l5", "us.f2210.l8"],
        |c| {
            let l5 = c.get_money("us.f2210.l5");
            let l8 = c.get_money("us.f2210.l8");
            if !l8.is_zero() { l5.min(l8) } else { l5 }
        },
    )?;

    // Page 1 Flowchart & Part II Checkboxes (for AcroForm mapping)
    node(
        g,
        "us.f2210.l9.more_no",
        "Form 2210 Flowchart: Line 9 is not more than Line 6 (No)",
        "us.f2210.l9 <= us.f2210.l6",
        C,
        &["us.f2210.l6", "us.f2210.l9"],
        |c| Value::Bool(c.get_money("us.f2210.l9") <= c.get_money("us.f2210.l6")),
    )?;
    node(
        g,
        "us.f2210.l9.more_yes",
        "Form 2210 Flowchart: Line 9 is more than Line 6 (Yes)",
        "us.f2210.l9 > us.f2210.l6",
        C,
        &["us.f2210.l6", "us.f2210.l9"],
        |c| Value::Bool(c.get_money("us.f2210.l9") > c.get_money("us.f2210.l6")),
    )?;
    node(
        g,
        "us.f2210.l0.box_a",
        "Form 2210 Part II Box A (Full waiver)",
        "us.f2210.boxA || us.f2210.request_full_waiver",
        C,
        &["us.f2210.boxA", "us.f2210.request_full_waiver"],
        |c| Value::Bool(c.get_bool("us.f2210.boxA") || c.get_bool("us.f2210.request_full_waiver")),
    )?;
    node(
        g,
        "us.f2210.l0.box_b",
        "Form 2210 Part II Box B (Partial waiver)",
        "us.f2210.boxB",
        C,
        &["us.f2210.boxB"],
        |c| Value::Bool(c.get_bool("us.f2210.boxB")),
    )?;
    node(
        g,
        "us.f2210.l0.box_c",
        "Form 2210 Part II Box C (Annualized income installment method)",
        "us.f2210.boxC || us.f2210.uneven_income",
        C,
        &["us.f2210.boxC", "us.f2210.uneven_income"],
        |c| Value::Bool(c.get_bool("us.f2210.boxC") || c.get_bool("us.f2210.uneven_income")),
    )?;
    node(
        g,
        "us.f2210.l0.box_d",
        "Form 2210 Part II Box D (Actual withholding dates)",
        "us.f2210.boxD || us.f2210.actual_withholding_dates",
        C,
        &["us.f2210.boxD", "us.f2210.actual_withholding_dates"],
        |c| {
            Value::Bool(
                c.get_bool("us.f2210.boxD") || c.get_bool("us.f2210.actual_withholding_dates"),
            )
        },
    )?;
    node(
        g,
        "us.f2210.l0.box_e",
        "Form 2210 Part II Box E (Prior year full 12-month joint/separate check)",
        "us.f2210.boxE",
        C,
        &["us.f2210.boxE"],
        |c| Value::Bool(c.get_bool("us.f2210.boxE")),
    )?;

    // Part II & Regular Method scope / validation checks
    node(
        g,
        "us.f2210.reasons_check",
        "Form 2210 reasons for filing and date validation check",
        "Boxes A, B, C, D and disaster relief require unsupported calculation methods",
        C,
        &[
            "us.f2210.boxA",
            "us.f2210.request_full_waiver",
            "us.f2210.boxB",
            "us.f2210.boxC",
            "us.f2210.boxD",
            "us.f2210.uneven_income",
            "us.f2210.actual_withholding_dates",
            "us.f2210.disaster_relief",
            "us.f2210.compute_regular_penalty",
            "us.f2210.uses_regular_method",
            "us.estimated_payment.**",
            "us.estimated_payments_made",
            "us.f2210.prior_overpayment_applied",
            "us.f2210.l4",
            "us.f2210.l6",
            "us.f2210.l7",
            "us.f2210.l9",
            "us.prior.no_tax_liability_2024",
        ],
        |c| {
            if c.get_bool("us.f2210.boxA") || c.get_bool("us.f2210.request_full_waiver") {
                unsupported(c, "unsupported.f2210.full_waiver", C);
            }
            if c.get_bool("us.f2210.boxB") {
                unsupported(c, "unsupported.f2210.partial_waiver", C);
            }
            if c.get_bool("us.f2210.boxC") || c.get_bool("us.f2210.uneven_income") {
                unsupported(c, "unsupported.f2210.annualized", C);
            }
            if c.get_bool("us.f2210.boxD") || c.get_bool("us.f2210.actual_withholding_dates") {
                unsupported(c, "unsupported.f2210.actual_withholding", C);
            }
            if c.get_bool("us.f2210.disaster_relief") {
                unsupported(c, "unsupported.f2210.disaster_relief", C);
            }

            let min_2025 = Date::new(2025, 1, 1);
            let max_2026 = regular_params().return_due_date;
            let es = collect_estimated_payments(c);
            for ev in &es {
                if ev.amount < Money::ZERO {
                    c.emit_error(
                        "Form 2210 estimated tax payment amount cannot be negative",
                        vec![format!("{}.amount", ev.key)],
                        Some(C.into()),
                    );
                }
                match ev.date {
                    Some(d) if d >= min_2025 && d <= max_2026 => {}
                    _ => {
                        c.emit_error(
                            "Form 2210 estimated tax payment date must be between 2025-01-01 and 2026-04-15",
                            vec![format!("{}.date", ev.key)],
                            Some(C.into()),
                        );
                    }
                }
            }

            if (c.get_bool("us.f2210.compute_regular_penalty")
                || c.get_bool("us.f2210.uses_regular_method"))
                && !part1_no_penalty(c)
                && es.is_empty()
                && c.get_money("us.estimated_payments_made") > Money::ZERO
                && c.get_money("us.f2210.prior_overpayment_applied") == Money::ZERO
            {
                c.emit_error(
                    "Enter dated estimated tax payments (us.estimated_payment.<i>.{date,amount}) to compute Form 2210 Regular Method penalty",
                    vec!["us.estimated_payments_made".into()],
                    Some(C.into()),
                );
            }

            Value::Bool(true)
        },
    )?;

    // Part III, Section A: Figure Your Underpayment (Lines 10-18 across Columns a-d)
    let cols = ["a", "b", "c", "d"];
    let part1_gate_deps = [
        "us.f2210.l4",
        "us.f2210.l6",
        "us.f2210.l7",
        "us.f2210.l9",
        "us.prior.no_tax_liability_2024",
    ];
    let payment_deps = [
        "us.f2210.l4",
        "us.f2210.l6",
        "us.f2210.prior_overpayment_applied",
        "us.f2210.prior_overpayment_date",
        "us.estimated_payment.**",
        "us.f2210.return_filed_date",
        "us.f2210.return_balance_paid",
    ];

    for (idx, col) in cols.iter().enumerate() {
        money(
            g,
            &format!("us.f2210.l10.{col}"),
            &format!("Form 2210 Line 10 Column ({col}): Required installment"),
            "round_dollars(us.f2210.l9 * 1/4)",
            C,
            &part1_gate_deps,
            |c| {
                if part1_no_penalty(c) {
                    return Money::ZERO;
                }
                c.get_money("us.f2210.l9")
                    .mul_rate(regular_params().installment_fraction)
                    .round_dollars()
            },
        )?;

        money(
            g,
            &format!("us.f2210.l11.{col}"),
            &format!("Form 2210 Line 11 Column ({col}): Estimated tax paid and tax withheld"),
            "1/4 of Line 6 withholding + dated estimated payments in period window",
            C,
            &payment_deps,
            move |c| compute_l11_columns(c)[idx],
        )?;
    }

    for (idx, col) in cols.iter().enumerate() {
        let l10_id = format!("us.f2210.l10.{col}");
        let l11_id = format!("us.f2210.l11.{col}");
        let l12_id = format!("us.f2210.l12.{col}");
        let l13_id = format!("us.f2210.l13.{col}");
        let l14_id = format!("us.f2210.l14.{col}");
        let l15_id = format!("us.f2210.l15.{col}");
        let l16_id = format!("us.f2210.l16.{col}");
        let l17_id = format!("us.f2210.l17.{col}");
        let l18_id = format!("us.f2210.l18.{col}");

        if idx == 0 {
            money(
                g,
                &l12_id,
                "Form 2210 Line 12 Column (a): Overpayment from prior period",
                "$0",
                C,
                &[],
                |_| Money::ZERO,
            )?;
            money(
                g,
                &l13_id,
                "Form 2210 Line 13 Column (a)",
                "$0",
                C,
                &[],
                |_| Money::ZERO,
            )?;
            money(
                g,
                &l14_id,
                "Form 2210 Line 14 Column (a)",
                "$0",
                C,
                &[],
                |_| Money::ZERO,
            )?;
            let l11_owned = l11_id.clone();
            money(
                g,
                &l15_id,
                "Form 2210 Line 15 Column (a): Net available payment",
                "us.f2210.l11.a",
                C,
                &[&l11_id],
                move |c| c.get_money(&l11_owned),
            )?;
            money(
                g,
                &l16_id,
                "Form 2210 Line 16 Column (a)",
                "$0",
                C,
                &[],
                |_| Money::ZERO,
            )?;
        } else {
            let prev = cols[idx - 1];
            let prev_l18 = format!("us.f2210.l18.{prev}");
            let prev_l16 = format!("us.f2210.l16.{prev}");
            let prev_l17 = format!("us.f2210.l17.{prev}");

            let prev_l18_owned = prev_l18.clone();
            money(
                g,
                &l12_id,
                &format!("Form 2210 Line 12 Column ({col}): Previous column overpayment"),
                &prev_l18,
                C,
                &[&prev_l18],
                move |c| c.get_money(&prev_l18_owned),
            )?;

            let l11_owned = l11_id.clone();
            let l12_owned = l12_id.clone();
            money(
                g,
                &l13_id,
                &format!("Form 2210 Line 13 Column ({col}): Add lines 11 and 12"),
                &format!("l11.{col} + l12.{col}"),
                C,
                &[&l11_id, &l12_id],
                move |c| c.get_money(&l11_owned) + c.get_money(&l12_owned),
            )?;

            let prev_l16_owned = prev_l16.clone();
            let prev_l17_owned = prev_l17.clone();
            money(
                g,
                &l14_id,
                &format!("Form 2210 Line 14 Column ({col}): Prior column lines 16 + 17"),
                &format!("l16.{prev} + l17.{prev}"),
                C,
                &[&prev_l16, &prev_l17],
                move |c| c.get_money(&prev_l16_owned) + c.get_money(&prev_l17_owned),
            )?;

            let l13_owned = l13_id.clone();
            let l14_owned = l14_id.clone();
            money(
                g,
                &l15_id,
                &format!("Form 2210 Line 15 Column ({col}): Net available payment"),
                &format!("max(0, l13.{col} - l14.{col})"),
                C,
                &[&l13_id, &l14_id],
                move |c| (c.get_money(&l13_owned) - c.get_money(&l14_owned)).non_negative(),
            )?;

            let l13_owned2 = l13_id.clone();
            let l14_owned2 = l14_id.clone();
            let l15_owned2 = l15_id.clone();
            money(
                g,
                &l16_id,
                &format!("Form 2210 Line 16 Column ({col}): Unabsorbed prior shortfall"),
                &format!("if l15.{col} == 0 then l14.{col} - l13.{col} else 0"),
                C,
                &[&l13_id, &l14_id, &l15_id],
                move |c| {
                    if c.get_money(&l15_owned2) == Money::ZERO {
                        (c.get_money(&l14_owned2) - c.get_money(&l13_owned2)).non_negative()
                    } else {
                        Money::ZERO
                    }
                },
            )?;
        }

        let mut l17_deps: Vec<&str> = vec![&l10_id, &l15_id];
        l17_deps.extend_from_slice(&part1_gate_deps);
        let l10_owned = l10_id.clone();
        let l15_owned = l15_id.clone();
        money(
            g,
            &l17_id,
            &format!("Form 2210 Line 17 Column ({col}): Underpayment"),
            &format!("max(0, l10.{col} - l15.{col})"),
            C,
            &l17_deps,
            move |c| {
                if part1_no_penalty(c) {
                    return Money::ZERO;
                }
                (c.get_money(&l10_owned) - c.get_money(&l15_owned)).non_negative()
            },
        )?;

        let l10_owned2 = l10_id.clone();
        let l15_owned2 = l15_id.clone();
        money(
            g,
            &l18_id,
            &format!("Form 2210 Line 18 Column ({col}): Overpayment"),
            &format!("max(0, l15.{col} - l10.{col})"),
            C,
            &l17_deps,
            move |c| {
                if part1_no_penalty(c) {
                    return Money::ZERO;
                }
                (c.get_money(&l15_owned2) - c.get_money(&l10_owned2)).non_negative()
            },
        )?;
    }

    // Part III, Section B: Penalty Worksheet (Lines 1a-14 -> Line 19)
    for col in cols {
        let l17_id = format!("us.f2210.l17.{col}");
        let l17_owned = l17_id.clone();
        money(
            g,
            &format!("us.f2210.ws.b.l1a.{col}"),
            &format!("Form 2210 Section B Worksheet Line 1a Column ({col}): Underpayment"),
            &l17_id,
            C,
            &[&l17_id],
            move |c| c.get_money(&l17_owned),
        )?;
    }

    let mut ws_deps: Vec<&str> = vec![
        "us.f2210.ws.b.l1a.a",
        "us.f2210.ws.b.l1a.b",
        "us.f2210.ws.b.l1a.c",
        "us.f2210.ws.b.l1a.d",
    ];
    ws_deps.extend_from_slice(&part1_gate_deps);
    ws_deps.extend_from_slice(&payment_deps);

    let rp_specs: [(usize, &str, &str, &[usize]); 4] = [
        (0, "l3", "l4", &[0, 1]),
        (1, "l6", "l7", &[0, 1, 2]),
        (2, "l9", "l10", &[0, 1, 2]),
        (3, "l12", "l13", &[0, 1, 2, 3]),
    ];
    let mut l14_deps: Vec<String> = Vec::new();
    for (rp_idx, days_line, pen_line, active_cols) in rp_specs {
        for &col_idx in active_cols {
            let col = cols[col_idx];
            let days_id = format!("us.f2210.ws.b.{days_line}.{col}");
            let pen_id = format!("us.f2210.ws.b.{pen_line}.{col}");
            l14_deps.push(pen_id.clone());

            node(
                g,
                &days_id,
                &format!(
                    "Form 2210 Section B Worksheet Line {days_line} Col ({col}): Rate period {} days",
                    rp_idx + 1
                ),
                "Days unpaid in rate period",
                C,
                &ws_deps,
                move |c| Value::Integer(compute_section_b(c).days[rp_idx][col_idx]),
            )?;

            // Use `node` (not `money`) to preserve exact cent precision on worksheet lines
            node(
                g,
                &pen_id,
                &format!(
                    "Form 2210 Section B Worksheet Line {pen_line} Col ({col}): Rate period {} penalty (cents)",
                    rp_idx + 1
                ),
                "sum(slice * Rate::new(days * 7, 36500))",
                C,
                &ws_deps,
                move |c| Value::Money(compute_section_b(c).cents[rp_idx][col_idx]),
            )?;
        }
    }

    let l14_dep_refs: Vec<&str> = l14_deps.iter().map(String::as_str).collect();
    let l14_owned = l14_deps.clone();
    // Use `node` (not `money`) so Line 14 keeps exact cents before Line 19 whole-dollar rounding
    node(
        g,
        "us.f2210.ws.b.l14",
        "Form 2210 Section B Worksheet Line 14: Total penalty (cents)",
        "Sum of Lines 4, 7, 10, and 13 across columns (a)-(d)",
        C,
        &l14_dep_refs,
        move |c| Value::Money(l14_owned.iter().map(|id| c.get_money(id)).sum()),
    )?;

    // Line 19: Penalty (whole dollars rounded from Worksheet Line 14)
    money(
        g,
        "us.f2210.l19",
        "Form 2210 Line 19: Penalty",
        "round_dollars(us.f2210.ws.b.l14)",
        C,
        &["us.f2210.ws.b.l14"],
        |c| c.get_money("us.f2210.ws.b.l14").round_dollars(),
    )?;

    // Penalty node (feeds Form 1040 line 38)
    money(
        g,
        "us.f2210.penalty",
        "Estimated tax penalty",
        "Form 2210 Line 19 when Regular Method enabled (0 in phase 1 default unless entered)",
        C,
        &[
            "us.f2210.l4",
            "us.f2210.l6",
            "us.f2210.l7",
            "us.f2210.l9",
            "us.f2210.l19",
            "us.f2210.entered_penalty",
            "us.f2210.compute_regular_penalty",
            "us.f2210.uses_regular_method",
            "us.prior.no_tax_liability_2024",
            "us.f2210.reasons_check",
        ],
        |c| {
            let _ = c.get("us.f2210.reasons_check");
            let direct = c.get_money("us.f2210.entered_penalty");
            if !direct.is_zero() {
                return direct;
            }

            if part1_no_penalty(c) {
                return Money::ZERO;
            }

            if c.get_bool("us.f2210.compute_regular_penalty")
                || c.get_bool("us.f2210.uses_regular_method")
            {
                return c.get_money("us.f2210.l19");
            }

            // Phase 1 default: leave line 38 blank and let IRS bill the penalty
            // per i1040gi (2025) p.65 ("The IRS Will Figure the Penalty for You").
            Money::ZERO
        },
    )?;

    Ok(())
}
