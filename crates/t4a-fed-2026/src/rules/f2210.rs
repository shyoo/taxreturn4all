//! Form 2210 — Underpayment of Estimated Tax by Individuals (TY2026).
//!
//! Covers Part I (Lines 1–9 safe harbors), Part II (Boxes A–E), Part III Section A (Lines 10–18),
//! and Part III Section B Regular Method Penalty Worksheet (Lines 1a–14 -> Line 19 -> Form 1040 Line 38)
//! using verified TY2026–2027 `IRC § 6621` quarterly rates (`6% / 7% / 7% / 8%`).

use std::collections::BTreeMap;

use super::{money, node, status, unsupported};
use crate::{F2210Params, Phase3Params};
use t4a_graph::{Date, EvalContext, Graph, GraphError, Value};
use t4a_money::{Money, Rate};

const CITE: &str = "irs.dft.f2210.2026, pp. 1-4; irs.i2210.2025, pp. 1-8; irs.f1040es.2026, pp. 4-5; irs.p505.2026, p. 25; irs.irb-26-08.2026; irs.irb-26-22.2026; irs.rr-26-15.2026; irs.rr-26-25.2026";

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

fn column_for_date(d: Date, p: &F2210Params) -> Option<usize> {
    if d <= p.due_dates[0] {
        Some(0)
    } else if d <= p.due_dates[1] {
        Some(1)
    } else if d <= p.due_dates[2] {
        Some(2)
    } else if d <= p.due_dates[3] {
        Some(3)
    } else {
        None
    }
}

fn exception1_applies(c: &EvalContext) -> bool {
    c.get_bool("us.prior.no_tax_liability_2025")
        && c.get("us.prior.citizen_resident_all_2025")
            .as_bool()
            .unwrap_or(true)
        && c.get("us.prior.return_filed_12_months")
            .as_bool()
            .unwrap_or(true)
}

fn part1_no_penalty(c: &EvalContext) -> bool {
    let p = &Phase3Params::load().f2210;
    let l4 = c.get_money("us.f2210.l4");
    let l6 = c.get_money("us.f2210.l6");
    let l7 = c.get_money("us.f2210.l7");
    let l9 = c.get_money("us.f2210.l9");
    l4 < p.min_balance_due || l7 < p.min_balance_due || exception1_applies(c) || l6 >= l9
}

fn early_return_paid_in_full(c: &EvalContext, es_total: Money, prior_ovp: Money) -> bool {
    let p = &Phase3Params::load().f2210;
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
    let p = &Phase3Params::load().f2210;
    let mut cols = [Money::ZERO; 4];

    let wh_q = c
        .get_money("us.f2210.l6")
        .mul_rate_dollars(p.installment_fraction());
    for col in &mut cols {
        *col += wh_q;
    }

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

    let es = collect_estimated_payments(c);
    let mut es_total = Money::ZERO;
    for ev in &es {
        let amt = ev.amount.non_negative();
        es_total += amt;
        if let Some(d) = ev.date
            && let Some(idx) = column_for_date(d, p)
        {
            cols[idx] += amt;
        }
    }

    if early_return_paid_in_full(c, es_total, prior_ovp) {
        cols[3] += c.get_money("us.f2210.return_balance_paid").non_negative();
    }

    cols.map(Money::round_dollars)
}

#[derive(Debug, Clone, Default)]
struct SectionBResult {
    days: [[i64; 4]; 4],
    cents: [[Money; 4]; 4],
}

fn compute_section_b(c: &EvalContext) -> SectionBResult {
    let mut out = SectionBResult::default();
    if part1_no_penalty(c) {
        return out;
    }

    let p = &Phase3Params::load().f2210;
    let mut rem = [
        c.get_money("us.f2210.ws.b.l1a.a"),
        c.get_money("us.f2210.ws.b.l1a.b"),
        c.get_money("us.f2210.ws.b.l1a.c"),
        c.get_money("us.f2210.ws.b.l1a.d"),
    ];
    if rem.iter().all(|&m| m <= Money::ZERO) {
        return out;
    }

    let mut pool: Vec<(Date, Money)> = Vec::new();
    let d0 = p.due_dates[0];

    for ev in collect_estimated_payments(c) {
        if let Some(d) = ev.date
            && d > d0
            && ev.amount > Money::ZERO
        {
            pool.push((d, ev.amount));
        }
    }

    let prior_ovp = c
        .get_money("us.f2210.prior_overpayment_applied")
        .non_negative();
    if prior_ovp > Money::ZERO
        && let Some(ovp_date) = parse_date_value(c.get("us.f2210.prior_overpayment_date"))
        && ovp_date > d0
    {
        pool.push((ovp_date, prior_ovp));
    }

    let wh_q = c
        .get_money("us.f2210.l6")
        .mul_rate_dollars(p.installment_fraction());
    if wh_q > Money::ZERO {
        pool.push((p.due_dates[1], wh_q));
        pool.push((p.due_dates[2], wh_q));
        pool.push((p.due_dates[3], wh_q));
    }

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
            }
        }
    }

    out
}

/// Registers TY2026 Form 2210 Part I, Part II, Part III Section A, and Section B Regular Method.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        (
            "us.prior.tax_2025",
            "Prior-year (2025) total tax for Form 2210 safe harbor",
        ),
        (
            "us.prior.agi_2025",
            "Prior-year (2025) AGI for 110% threshold",
        ),
        (
            "us.prior.no_tax_liability_2025",
            "Had no 2025 tax liability (Exception 1)",
        ),
        (
            "us.prior.citizen_resident_all_2025",
            "U.S. citizen or resident alien all of 2025",
        ),
        (
            "us.prior.return_filed_12_months",
            "2025 return covered a full 12-month tax year",
        ),
        (
            "us.farm_fish_two_thirds",
            "Qualifies for 66 2/3% farmer/fisher Form 2210-F method",
        ),
        (
            "us.f2210.sec1062a_election",
            "IRC § 1062(a) election (75% adjustment)",
        ),
        (
            "us.sch3.l12",
            "Schedule 3 line 12 credit for federal tax on fuels (Form 4136)",
        ),
        (
            "us.sch3.l13b",
            "Schedule 3 line 13b elective payment / other refundable credits",
        ),
        ("us.f2210.boxA", "Form 2210 Part II Box A (full waiver)"),
        (
            "us.f2210.request_full_waiver",
            "Request full Form 2210 penalty waiver",
        ),
        ("us.f2210.boxB", "Form 2210 Part II Box B (partial waiver)"),
        (
            "us.f2210.boxC",
            "Form 2210 Part II Box C (Schedule AI annualized income)",
        ),
        (
            "us.f2210.uneven_income",
            "Form 2210 uneven income / Schedule AI",
        ),
        (
            "us.f2210.boxD",
            "Form 2210 Part II Box D (actual withholding dates)",
        ),
        (
            "us.f2210.actual_withholding_dates",
            "Use actual withholding dates on Form 2210",
        ),
        (
            "us.f2210.boxE",
            "Form 2210 Part II Box E (joint/separate status mismatch 2025 vs 2026)",
        ),
        (
            "us.f2210.disaster_relief",
            "Form 2210 disaster relief postponement",
        ),
        (
            "us.f2210.compute_regular_penalty",
            "Compute Form 2210 Part III Regular Method penalty on return",
        ),
        (
            "us.f2210.uses_regular_method",
            "Uses Form 2210 Part III Regular Method",
        ),
        (
            "us.f2210.entered_penalty",
            "Entered Form 2210 penalty override",
        ),
        (
            "us.f2210.prior_overpayment_date",
            "Effective date of prior-year overpayment applied",
        ),
        (
            "us.f2210.return_filed_date",
            "Date 2026 return filed / paid",
        ),
        (
            "us.f2210.return_balance_paid",
            "Balance paid with 2026 return by Feb 1, 2027",
        ),
        (
            "us.estimated_payment.*.date",
            "Quarterly estimated tax payment date",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    money(
        g,
        "us.f2210.l1",
        "Form 2210 Line 1: 2026 tax after credits",
        "Form 1040 line 22",
        CITE,
        &["us.f1040.l22"],
        |c| c.get_money("us.f1040.l22"),
    )?;

    money(
        g,
        "us.f2210.schh_included",
        "Form 2210 Schedule H tax included after household exception",
        "Schedule 2 line 17a unless $0 withholding and tax without Schedule H < $1,000 (or Exception 1)",
        CITE,
        &[
            "us.f2210.l1",
            "us.f2210.l3",
            "us.f1040.l25d",
            "us.sch2.l4",
            "us.sch2.l5",
            "us.sch2.l6",
            "us.sch2.l7",
            "us.sch2.l8",
            "us.sch2.l9",
            "us.sch2.l10",
            "us.sch2.l11",
            "us.sch2.l13c",
            "us.sch2.l17a",
            "us.sch2.l17b",
            "us.prior.no_tax_liability_2025",
            "us.prior.citizen_resident_all_2025",
            "us.prior.return_filed_12_months",
        ],
        |c| {
            let schh = c.get_money("us.sch2.l17a");
            if schh <= Money::ZERO {
                return Money::ZERO;
            }
            let other_l2 = c.get_money("us.sch2.l4")
                + c.get_money("us.sch2.l5")
                + c.get_money("us.sch2.l6")
                + c.get_money("us.sch2.l7")
                + c.get_money("us.sch2.l8")
                + c.get_money("us.sch2.l9")
                + c.get_money("us.sch2.l10")
                + c.get_money("us.sch2.l11")
                + c.get_money("us.sch2.l13c")
                + c.get_money("us.sch2.l17b");
            let l4_without_schh =
                (c.get_money("us.f2210.l1") + other_l2 + c.get_money("us.f2210.l3")).non_negative();
            let p = &Phase3Params::load().f2210;
            let no_wh = c.get_money("us.f1040.l25d") == Money::ZERO;
            let not_required_without_schh =
                l4_without_schh < p.min_balance_due || exception1_applies(c);
            if no_wh && not_required_without_schh {
                Money::ZERO
            } else {
                schh
            }
        },
    )?;

    money(
        g,
        "us.f2210.l2",
        "Form 2210 Line 2: Other taxes",
        "Schedule 2 lines 4, 5, 6, 7..11, 13c, 17a (after household exception), 17b",
        CITE,
        &[
            "us.sch2.l4",
            "us.sch2.l5",
            "us.sch2.l6",
            "us.sch2.l7",
            "us.sch2.l8",
            "us.sch2.l9",
            "us.sch2.l10",
            "us.sch2.l11",
            "us.sch2.l13c",
            "us.f2210.schh_included",
            "us.sch2.l17b",
        ],
        |c| {
            c.get_money("us.sch2.l4")
                + c.get_money("us.sch2.l5")
                + c.get_money("us.sch2.l6")
                + c.get_money("us.sch2.l7")
                + c.get_money("us.sch2.l8")
                + c.get_money("us.sch2.l9")
                + c.get_money("us.sch2.l10")
                + c.get_money("us.sch2.l11")
                + c.get_money("us.sch2.l13c")
                + c.get_money("us.f2210.schh_included")
                + c.get_money("us.sch2.l17b")
        },
    )?;

    money(
        g,
        "us.f2210.l3",
        "Form 2210 Line 3: Refundable credits (negative)",
        "-(f1040.l27a + l28 + l29 + l30 + sch3.l9 + l12 + l13b)",
        CITE,
        &[
            "us.f1040.l27a",
            "us.f1040.l28",
            "us.f1040.l29",
            "us.f1040.l30",
            "us.sch3.l9",
            "us.sch3.l12",
            "us.sch3.l13b",
            "us.f2210.sec1062a_election",
        ],
        |c| {
            for unsup in ["us.sch3.l12", "us.sch3.l13b", "us.f2210.sec1062a_election"] {
                if !c.get_money(unsup).is_zero() {
                    unsupported(c, unsup, CITE);
                }
            }
            -(c.get_money("us.f1040.l27a")
                + c.get_money("us.f1040.l28")
                + c.get_money("us.f1040.l29")
                + c.get_money("us.f1040.l30")
                + c.get_money("us.sch3.l9")
                + c.get_money("us.sch3.l12")
                + c.get_money("us.sch3.l13b"))
            .non_negative()
        },
    )?;

    money(
        g,
        "us.f2210.l4",
        "Form 2210 Line 4: Current year tax",
        "max(0, Line 1 + Line 2 + Line 3)",
        CITE,
        &["us.f2210.l1", "us.f2210.l2", "us.f2210.l3"],
        |c| {
            (c.get_money("us.f2210.l1") + c.get_money("us.f2210.l2") + c.get_money("us.f2210.l3"))
                .non_negative()
        },
    )?;

    money(
        g,
        "us.f2210.l5",
        "Form 2210 Line 5: 90% of 2026 tax",
        "round(0.90 * Line 4) (66 2/3% Form 2210-F Unsupported)",
        CITE,
        &["us.f2210.l4", "us.farm_fish_two_thirds"],
        |c| {
            if c.get_bool("us.farm_fish_two_thirds") {
                unsupported(c, "us.farm_fish_two_thirds", CITE);
                return Money::ZERO;
            }
            c.get_money("us.f2210.l4")
                .mul_rate_dollars(Phase3Params::load().f2210.current_year_pct)
        },
    )?;

    money(
        g,
        "us.f2210.l6",
        "Form 2210 Line 6: Withholding taxes",
        "Form 1040 line 25d + Schedule 3 line 11",
        CITE,
        &["us.f1040.l25d", "us.sch3.l11"],
        |c| c.get_money("us.f1040.l25d") + c.get_money("us.sch3.l11"),
    )?;

    money(
        g,
        "us.f2210.l7",
        "Form 2210 Line 7: Net tax after withholding",
        "max(0, Line 4 - Line 6)",
        CITE,
        &["us.f2210.l4", "us.f2210.l6"],
        |c| (c.get_money("us.f2210.l4") - c.get_money("us.f2210.l6")).non_negative(),
    )?;

    money(
        g,
        "us.f2210.l8",
        "Form 2210 Line 8: Prior-year (2025) safe harbor",
        "2025 tax * 100% (110% if 2025 AGI > $150,000 / $75,000 MFS); 0 if not full 12-month return",
        CITE,
        &[
            "us.filing_status",
            "us.prior.tax_2025",
            "us.prior.agi_2025",
            "us.prior.return_filed_12_months",
        ],
        |c| {
            if c.get("us.prior.tax_2025").is_absent()
                || c.get("us.prior.return_filed_12_months").as_bool() == Some(false)
            {
                return Money::ZERO;
            }
            let tax_2025 = c.get_money("us.prior.tax_2025").non_negative();
            let agi_2025 = c.get_money("us.prior.agi_2025");
            let p = &Phase3Params::load().f2210;
            let rate = if agi_2025 > p.high_agi_threshold(status(c)) {
                p.prior_year_pct_high_agi
            } else {
                p.prior_year_pct
            };
            tax_2025.mul_rate_dollars(rate)
        },
    )?;

    money(
        g,
        "us.f2210.l9",
        "Form 2210 Line 9: Required annual payment",
        "Line 5 if Line 8 blank, else min(Line 5, Line 8)",
        CITE,
        &[
            "us.f2210.l5",
            "us.f2210.l8",
            "us.prior.tax_2025",
            "us.prior.return_filed_12_months",
        ],
        |c| {
            let l5 = c.get_money("us.f2210.l5");
            if c.get("us.prior.tax_2025").is_absent()
                || c.get("us.prior.return_filed_12_months").as_bool() == Some(false)
            {
                l5
            } else {
                l5.min(c.get_money("us.f2210.l8"))
            }
        },
    )?;

    // Part II checkboxes
    node(
        g,
        "us.f2210.l0.box_a",
        "Form 2210 Part II Box A (Full waiver)",
        "us.f2210.boxA || us.f2210.request_full_waiver",
        CITE,
        &["us.f2210.boxA", "us.f2210.request_full_waiver"],
        |c| Value::Bool(c.get_bool("us.f2210.boxA") || c.get_bool("us.f2210.request_full_waiver")),
    )?;
    node(
        g,
        "us.f2210.l0.box_b",
        "Form 2210 Part II Box B (Partial waiver)",
        "us.f2210.boxB",
        CITE,
        &["us.f2210.boxB"],
        |c| Value::Bool(c.get_bool("us.f2210.boxB")),
    )?;
    node(
        g,
        "us.f2210.l0.box_c",
        "Form 2210 Part II Box C (Schedule AI)",
        "us.f2210.boxC || us.f2210.uneven_income || us.f2210.annualized_income",
        CITE,
        &[
            "us.f2210.boxC",
            "us.f2210.uneven_income",
            "us.f2210.annualized_income",
        ],
        |c| {
            Value::Bool(
                c.get_bool("us.f2210.boxC")
                    || c.get_bool("us.f2210.uneven_income")
                    || c.get_bool("us.f2210.annualized_income"),
            )
        },
    )?;
    node(
        g,
        "us.f2210.l0.box_d",
        "Form 2210 Part II Box D (Actual withholding dates)",
        "us.f2210.boxD || us.f2210.actual_withholding_dates",
        CITE,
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
        "Form 2210 Part II Box E (Joint/separate status mismatch)",
        "us.f2210.boxE",
        CITE,
        &["us.f2210.boxE"],
        |c| Value::Bool(c.get_bool("us.f2210.boxE")),
    )?;

    node(
        g,
        "us.f2210.reasons_check",
        "Form 2210 Part II & payment date checks",
        "Boxes A-D, disaster relief, and payment dates 2026-01-01..=2027-04-15",
        CITE,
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
            "us.prior.no_tax_liability_2025",
            "us.prior.citizen_resident_all_2025",
            "us.prior.return_filed_12_months",
        ],
        |c| {
            if c.get_bool("us.f2210.boxA") || c.get_bool("us.f2210.request_full_waiver") {
                unsupported(c, "us.f2210.boxA", CITE);
            }
            if c.get_bool("us.f2210.boxB") {
                unsupported(c, "us.f2210.boxB", CITE);
            }
            if c.get_bool("us.f2210.boxD") || c.get_bool("us.f2210.actual_withholding_dates") {
                unsupported(c, "us.f2210.boxD", CITE);
            }
            if c.get_bool("us.f2210.disaster_relief") {
                unsupported(c, "us.f2210.disaster_relief", CITE);
            }

            let p = &Phase3Params::load().f2210;
            let es = collect_estimated_payments(c);
            for ev in &es {
                if ev.amount < Money::ZERO {
                    c.emit_error(
                        "Form 2210 estimated tax payment amount cannot be negative",
                        vec![format!("{}.amount", ev.key)],
                        Some(CITE.into()),
                    );
                }
                match ev.date {
                    Some(d) if d >= p.earliest_payment_date && d <= p.return_due_date => {}
                    _ => {
                        c.emit_error(
                            "Form 2210 estimated tax payment date must be between 2026-01-01 and 2027-04-15",
                            vec![format!("{}.date", ev.key)],
                            Some(CITE.into()),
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
                    Some(CITE.into()),
                );
            }

            Value::Bool(true)
        },
    )?;

    // Part III Section A (Lines 10–18 across Columns a–d)
    let cols = ["a", "b", "c", "d"];
    let part1_gate_deps = [
        "us.f2210.l4",
        "us.f2210.l6",
        "us.f2210.l7",
        "us.f2210.l9",
        "us.prior.no_tax_liability_2025",
        "us.prior.citizen_resident_all_2025",
        "us.prior.return_filed_12_months",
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
        let sch_ai_l27 = format!("us.f2210.sch_ai.l27.{col}");
        let mut l10_deps = part1_gate_deps.to_vec();
        l10_deps.push("us.f2210.l0.box_c");
        l10_deps.push(&sch_ai_l27);
        let sch_ai_c = sch_ai_l27.clone();
        money(
            g,
            &format!("us.f2210.l10.{col}"),
            &format!("Form 2210 Line 10 Col ({col}): Required installment"),
            "Schedule AI line 27 when Box C elected, else round(0.25 * Line 9)",
            CITE,
            &l10_deps,
            move |c| {
                if part1_no_penalty(c) {
                    return Money::ZERO;
                }
                if c.get_bool("us.f2210.l0.box_c") {
                    return c.get_money(&sch_ai_c);
                }
                c.get_money("us.f2210.l9")
                    .mul_rate_dollars(Phase3Params::load().f2210.installment_fraction())
            },
        )?;
        money(
            g,
            &format!("us.f2210.l11.{col}"),
            &format!("Form 2210 Line 11 Col ({col}): Estimated tax paid and withheld"),
            "1/4 of Line 6 withholding + dated estimated payments",
            CITE,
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
            for z in [&l12_id, &l13_id, &l14_id, &l16_id] {
                money(g, z, z, "$0", CITE, &[], |_| Money::ZERO)?;
            }
            let l11_c = l11_id.clone();
            money(
                g,
                &l15_id,
                "Form 2210 Line 15 Col (a)",
                "us.f2210.l11.a",
                CITE,
                &[&l11_id],
                move |c| c.get_money(&l11_c),
            )?;
        } else {
            let prev = cols[idx - 1];
            let prev_l18 = format!("us.f2210.l18.{prev}");
            let prev_l16 = format!("us.f2210.l16.{prev}");
            let prev_l17 = format!("us.f2210.l17.{prev}");

            let p18 = prev_l18.clone();
            money(
                g,
                &l12_id,
                &format!("Form 2210 Line 12 Col ({col})"),
                &prev_l18,
                CITE,
                &[&prev_l18],
                move |c| c.get_money(&p18),
            )?;
            let (l11_c, l12_c) = (l11_id.clone(), l12_id.clone());
            money(
                g,
                &l13_id,
                &format!("Form 2210 Line 13 Col ({col})"),
                "Line 11 + Line 12",
                CITE,
                &[&l11_id, &l12_id],
                move |c| c.get_money(&l11_c) + c.get_money(&l12_c),
            )?;
            let (p16, p17) = (prev_l16.clone(), prev_l17.clone());
            money(
                g,
                &l14_id,
                &format!("Form 2210 Line 14 Col ({col})"),
                "Prior col Lines 16 + 17",
                CITE,
                &[&prev_l16, &prev_l17],
                move |c| c.get_money(&p16) + c.get_money(&p17),
            )?;
            let (l13_c, l14_c) = (l13_id.clone(), l14_id.clone());
            money(
                g,
                &l15_id,
                &format!("Form 2210 Line 15 Col ({col})"),
                "max(0, Line 13 - Line 14)",
                CITE,
                &[&l13_id, &l14_id],
                move |c| (c.get_money(&l13_c) - c.get_money(&l14_c)).non_negative(),
            )?;
            let (l13_c2, l14_c2, l15_c2) = (l13_id.clone(), l14_id.clone(), l15_id.clone());
            money(
                g,
                &l16_id,
                &format!("Form 2210 Line 16 Col ({col})"),
                "Unabsorbed prior shortfall",
                CITE,
                &[&l13_id, &l14_id, &l15_id],
                move |c| {
                    if c.get_money(&l15_c2) == Money::ZERO {
                        (c.get_money(&l14_c2) - c.get_money(&l13_c2)).non_negative()
                    } else {
                        Money::ZERO
                    }
                },
            )?;
        }

        let mut l17_deps: Vec<&str> = vec![&l10_id, &l15_id];
        l17_deps.extend_from_slice(&part1_gate_deps);
        let (l10_c, l15_c) = (l10_id.clone(), l15_id.clone());
        money(
            g,
            &l17_id,
            &format!("Form 2210 Line 17 Col ({col}): Underpayment"),
            "max(0, Line 10 - Line 15)",
            CITE,
            &l17_deps,
            move |c| {
                if part1_no_penalty(c) {
                    Money::ZERO
                } else {
                    (c.get_money(&l10_c) - c.get_money(&l15_c)).non_negative()
                }
            },
        )?;
        let (l10_c2, l15_c2) = (l10_id.clone(), l15_id.clone());
        money(
            g,
            &l18_id,
            &format!("Form 2210 Line 18 Col ({col}): Overpayment"),
            "max(0, Line 15 - Line 10)",
            CITE,
            &l17_deps,
            move |c| {
                if part1_no_penalty(c) {
                    Money::ZERO
                } else {
                    (c.get_money(&l15_c2) - c.get_money(&l10_c2)).non_negative()
                }
            },
        )?;
    }

    // Part III Section B Penalty Worksheet (Lines 1a–14 -> Line 19)
    for col in cols {
        let l17_id = format!("us.f2210.l17.{col}");
        let l17_c = l17_id.clone();
        money(
            g,
            &format!("us.f2210.ws.b.l1a.{col}"),
            &format!("Form 2210 Section B Line 1a Col ({col})"),
            &l17_id,
            CITE,
            &[&l17_id],
            move |c| c.get_money(&l17_c),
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
                &format!("Form 2210 Section B {days_line} Col ({col}) days"),
                "Days unpaid in rate period",
                CITE,
                &ws_deps,
                move |c| Value::Integer(compute_section_b(c).days[rp_idx][col_idx]),
            )?;
            // Preserve exact cents on Section B worksheet lines before Line 19 rounding.
            node(
                g,
                &pen_id,
                &format!("Form 2210 Section B {pen_line} Col ({col}) penalty (cents)"),
                "Exact cents for slice * days * rate / 365",
                CITE,
                &ws_deps,
                move |c| Value::Money(compute_section_b(c).cents[rp_idx][col_idx]),
            )?;
        }
    }

    let l14_dep_refs: Vec<&str> = l14_deps.iter().map(String::as_str).collect();
    let l14_owned = l14_deps.clone();
    node(
        g,
        "us.f2210.ws.b.l14",
        "Form 2210 Section B Line 14: Total penalty (cents)",
        "Sum of Lines 4, 7, 10, and 13 across columns (a)-(d)",
        CITE,
        &l14_dep_refs,
        move |c| Value::Money(l14_owned.iter().map(|id| c.get_money(id)).sum()),
    )?;

    money(
        g,
        "us.f2210.l19",
        "Form 2210 Line 19: Penalty",
        "Whole dollars rounded from Section B Worksheet Line 14",
        CITE,
        &["us.f2210.ws.b.l14"],
        |c| c.get_money("us.f2210.ws.b.l14").round_dollars(),
    )?;

    money(
        g,
        "us.f2210.penalty",
        "Estimated tax underpayment penalty (-> Form 1040 line 38)",
        "Form 2210 Line 19 when Regular Method enabled; 0 with Info shortfalls when IRS-billed",
        CITE,
        &[
            "us.f2210.l4",
            "us.f2210.l6",
            "us.f2210.l7",
            "us.f2210.l9",
            "us.f2210.l17.a",
            "us.f2210.l17.b",
            "us.f2210.l17.c",
            "us.f2210.l17.d",
            "us.f2210.l19",
            "us.f2210.entered_penalty",
            "us.f2210.compute_regular_penalty",
            "us.f2210.uses_regular_method",
            "us.prior.no_tax_liability_2025",
            "us.prior.citizen_resident_all_2025",
            "us.prior.return_filed_12_months",
            "us.f2210.reasons_check",
            "us.f2210.boxA",
            "us.f2210.request_full_waiver",
            "us.f2210.boxB",
            "us.f2210.boxD",
            "us.f2210.actual_withholding_dates",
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
            let has_unsup_box = c.get_bool("us.f2210.boxA")
                || c.get_bool("us.f2210.request_full_waiver")
                || c.get_bool("us.f2210.boxB")
                || c.get_bool("us.f2210.boxD")
                || c.get_bool("us.f2210.actual_withholding_dates");
            if (c.get_bool("us.f2210.compute_regular_penalty")
                || c.get_bool("us.f2210.uses_regular_method"))
                && !has_unsup_box
            {
                return c.get_money("us.f2210.l19");
            }
            if !has_unsup_box && c.get_money("us.f2210.l9") > c.get_money("us.f2210.l6") {
                c.emit_info(
                    format!(
                        "Form 2210 safe harbor not met (Section A shortfalls a/b/c/d: {}, {}, {}, {}); Form 1040 line 38 left $0 pending Regular Method election (us.f2210.compute_regular_penalty = true)",
                        c.get_money("us.f2210.l17.a"),
                        c.get_money("us.f2210.l17.b"),
                        c.get_money("us.f2210.l17.c"),
                        c.get_money("us.f2210.l17.d"),
                    ),
                    vec!["us.f2210.penalty".into()],
                    Some(CITE.into()),
                );
            }
            Money::ZERO
        },
    )?;

    Ok(())
}
