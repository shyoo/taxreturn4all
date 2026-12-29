//! Form 2210 — Underpayment of Estimated Tax by Individuals (TY2026).
//!
//! Covers Part I (Lines 1–9 safe harbors), Part II (Boxes A–E), Part III Section A (Lines 10–18),
//! and Part III Section B Regular Method Penalty Worksheet (Lines 1a–14 -> Line 19 -> Form 1040 Line 38)
//! using verified TY2026–2027 `IRC § 6621` quarterly rates (`6% / 7% / 7% / 8%`).

use std::collections::BTreeMap;

use super::{money, node, status, unsupported};
use crate::{F2210Params, Phase3Params};
use t4a_graph::{Date, EvalContext, Graph, GraphError, Value};
use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::penalties_and_intake::{
    F2210EarlyReturnInput, F2210L11Input, F2210PaymentEvent, F2210PriorYearInput,
    F2210RatePeriodKernel, F2210SchHInput, compute_f2210_early_return_paid_in_full,
    compute_f2210_l3_refundable_credits, compute_f2210_l4_current_year_tax,
    compute_f2210_l5_current_year_pct, compute_f2210_l7_net_tax_after_wh,
    compute_f2210_l8_prior_year_safe_harbor, compute_f2210_l9_required_annual_payment,
    compute_f2210_l10_regular_installment, compute_f2210_l11_columns,
    compute_f2210_l15_available_payment, compute_f2210_l16_unabsorbed_shortfall,
    compute_f2210_l17_underpayment, compute_f2210_l18_overpayment, compute_f2210_l19_penalty,
    compute_f2210_part1_no_penalty, compute_f2210_schh_included, compute_f2210_section_b,
    days_from_civil, f2210_payment_date_in_range, sum_document_cents,
};

const CITE: &str = "irs.dft.f2210.2026, pp. 1-4; irs.i2210.2025, pp. 1-8; irs.f1040es.2026, pp. 4-5; irs.p505.2026, p. 25; irs.irb-26-08.2026; irs.irb-26-22.2026; irs.rr-26-15.2026; irs.rr-26-25.2026";

fn to_exact(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

fn date_day(d: Date) -> i64 {
    days_from_civil(d.year, u32::from(d.month), u32::from(d.day))
}

fn due_days(p: &F2210Params) -> [i64; 4] {
    [
        date_day(p.due_dates[0]),
        date_day(p.due_dates[1]),
        date_day(p.due_dates[2]),
        date_day(p.due_dates[3]),
    ]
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
    compute_f2210_part1_no_penalty(
        c.get_money("us.f2210.l4").cents(),
        c.get_money("us.f2210.l6").cents(),
        c.get_money("us.f2210.l7").cents(),
        c.get_money("us.f2210.l9").cents(),
        p.min_balance_due.cents(),
        exception1_applies(c),
    )
}

fn early_return_paid_in_full(c: &EvalContext, es_total: Money, prior_ovp: Money) -> bool {
    let p = &Phase3Params::load().f2210;
    let filed = parse_date_value(c.get("us.f2210.return_filed_date"));
    compute_f2210_early_return_paid_in_full(F2210EarlyReturnInput {
        has_filed_date: filed.is_some(),
        filed_day: filed.map_or(0, date_day),
        early_return_cutoff_day: date_day(p.early_return_cutoff),
        l4_cents: c.get_money("us.f2210.l4").cents(),
        l6_cents: c.get_money("us.f2210.l6").cents(),
        es_total_cents: es_total.cents(),
        prior_ovp_cents: prior_ovp.cents(),
        bal_paid_cents: c.get_money("us.f2210.return_balance_paid").cents(),
    })
}

fn compute_l11_columns(c: &EvalContext) -> [Money; 4] {
    let p = &Phase3Params::load().f2210;
    let prior_ovp = c
        .get_money("us.f2210.prior_overpayment_applied")
        .non_negative();
    let ovp_date =
        parse_date_value(c.get("us.f2210.prior_overpayment_date")).unwrap_or(p.due_dates[0]);

    let es = collect_estimated_payments(c);
    let mut es_total = Money::ZERO;
    let mut dated_events: Vec<F2210PaymentEvent> = Vec::with_capacity(es.len());
    for ev in &es {
        let amt = ev.amount.non_negative();
        es_total += amt;
        if let Some(d) = ev.date {
            dated_events.push(F2210PaymentEvent {
                day: date_day(d),
                amount_cents: amt.cents(),
            });
        }
    }

    let early_bal = if early_return_paid_in_full(c, es_total, prior_ovp) {
        c.get_money("us.f2210.return_balance_paid")
            .non_negative()
            .cents()
    } else {
        0
    };

    let cols = compute_f2210_l11_columns(
        F2210L11Input {
            l6_cents: c.get_money("us.f2210.l6").cents(),
            installment_fraction: to_exact(p.installment_fraction()),
            due_days: due_days(p),
            prior_ovp_cents: prior_ovp.cents(),
            prior_ovp_day: date_day(ovp_date),
            early_return_bal_paid_cents: early_bal,
        },
        &dated_events,
    );
    cols.map(Money::from_cents)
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
    let rem = [
        c.get_money("us.f2210.ws.b.l1a.a").cents(),
        c.get_money("us.f2210.ws.b.l1a.b").cents(),
        c.get_money("us.f2210.ws.b.l1a.c").cents(),
        c.get_money("us.f2210.ws.b.l1a.d").cents(),
    ];
    if rem.iter().all(|&m| m <= 0) {
        return out;
    }

    let mut pool: Vec<F2210PaymentEvent> = Vec::new();
    let d0 = p.due_dates[0];

    for ev in collect_estimated_payments(c) {
        if let Some(d) = ev.date
            && d > d0
            && ev.amount > Money::ZERO
        {
            pool.push(F2210PaymentEvent {
                day: date_day(d),
                amount_cents: ev.amount.cents(),
            });
        }
    }

    let prior_ovp = c
        .get_money("us.f2210.prior_overpayment_applied")
        .non_negative();
    if prior_ovp > Money::ZERO
        && let Some(ovp_date) = parse_date_value(c.get("us.f2210.prior_overpayment_date"))
        && ovp_date > d0
    {
        pool.push(F2210PaymentEvent {
            day: date_day(ovp_date),
            amount_cents: prior_ovp.cents(),
        });
    }

    let wh_q = c
        .get_money("us.f2210.l6")
        .mul_rate_dollars(p.installment_fraction());
    if wh_q > Money::ZERO {
        pool.push(F2210PaymentEvent {
            day: date_day(p.due_dates[1]),
            amount_cents: wh_q.cents(),
        });
        pool.push(F2210PaymentEvent {
            day: date_day(p.due_dates[2]),
            amount_cents: wh_q.cents(),
        });
        pool.push(F2210PaymentEvent {
            day: date_day(p.due_dates[3]),
            amount_cents: wh_q.cents(),
        });
    }

    let bal_paid = c.get_money("us.f2210.return_balance_paid").non_negative();
    if bal_paid > Money::ZERO {
        let filed = parse_date_value(c.get("us.f2210.return_filed_date"))
            .unwrap_or(p.return_due_date)
            .min(p.return_due_date);
        if filed > d0 {
            pool.push(F2210PaymentEvent {
                day: date_day(filed),
                amount_cents: bal_paid.cents(),
            });
        }
    }

    pool.sort_by_key(|ev| ev.day);

    let rps: Vec<F2210RatePeriodKernel> = p
        .rate_periods
        .iter()
        .map(|rp| F2210RatePeriodKernel {
            start_day: date_day(rp.start),
            end_day: date_day(rp.end),
            rate_pct: to_exact(rp.rate_pct),
            full_days: rp.full_days,
        })
        .collect();

    let res = compute_f2210_section_b(
        rem,
        due_days(p),
        date_day(p.return_due_date),
        p.denominator_days,
        &pool,
        &rps,
    );
    out.days = res.days;
    for r in 0..4 {
        for col in 0..4 {
            out.cents[r][col] = Money::from_cents(res.cents[r][col]);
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
            let other_l2 = sum_document_cents(&[
                c.get_money("us.sch2.l4").cents(),
                c.get_money("us.sch2.l5").cents(),
                c.get_money("us.sch2.l6").cents(),
                c.get_money("us.sch2.l7").cents(),
                c.get_money("us.sch2.l8").cents(),
                c.get_money("us.sch2.l9").cents(),
                c.get_money("us.sch2.l10").cents(),
                c.get_money("us.sch2.l11").cents(),
                c.get_money("us.sch2.l13c").cents(),
                c.get_money("us.sch2.l17b").cents(),
            ]);
            let p = &Phase3Params::load().f2210;
            Money::from_cents(compute_f2210_schh_included(F2210SchHInput {
                schh_cents: c.get_money("us.sch2.l17a").cents(),
                l1_cents: c.get_money("us.f2210.l1").cents(),
                other_l2_cents: other_l2,
                l3_cents: c.get_money("us.f2210.l3").cents(),
                withholding_l25d_cents: c.get_money("us.f1040.l25d").cents(),
                min_balance_due_cents: p.min_balance_due.cents(),
                exception1: exception1_applies(c),
            }))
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
            Money::from_cents(sum_document_cents(&[
                c.get_money("us.sch2.l4").cents(),
                c.get_money("us.sch2.l5").cents(),
                c.get_money("us.sch2.l6").cents(),
                c.get_money("us.sch2.l7").cents(),
                c.get_money("us.sch2.l8").cents(),
                c.get_money("us.sch2.l9").cents(),
                c.get_money("us.sch2.l10").cents(),
                c.get_money("us.sch2.l11").cents(),
                c.get_money("us.sch2.l13c").cents(),
                c.get_money("us.f2210.schh_included").cents(),
                c.get_money("us.sch2.l17b").cents(),
            ]))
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
            Money::from_cents(compute_f2210_l3_refundable_credits(&[
                c.get_money("us.f1040.l27a").cents(),
                c.get_money("us.f1040.l28").cents(),
                c.get_money("us.f1040.l29").cents(),
                c.get_money("us.f1040.l30").cents(),
                c.get_money("us.sch3.l9").cents(),
                c.get_money("us.sch3.l12").cents(),
                c.get_money("us.sch3.l13b").cents(),
            ]))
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
            Money::from_cents(compute_f2210_l4_current_year_tax(
                c.get_money("us.f2210.l1").cents(),
                c.get_money("us.f2210.l2").cents(),
                c.get_money("us.f2210.l3").cents(),
            ))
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
            Money::from_cents(compute_f2210_l5_current_year_pct(
                c.get_money("us.f2210.l4").cents(),
                to_exact(Phase3Params::load().f2210.current_year_pct),
            ))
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
        |c| {
            Money::from_cents(compute_f2210_l7_net_tax_after_wh(
                c.get_money("us.f2210.l4").cents(),
                c.get_money("us.f2210.l6").cents(),
            ))
        },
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
            let p = &Phase3Params::load().f2210;
            Money::from_cents(compute_f2210_l8_prior_year_safe_harbor(
                F2210PriorYearInput {
                    prior_tax_present: !c.get("us.prior.tax_2025").is_absent(),
                    return_filed_12_months: c.get("us.prior.return_filed_12_months").as_bool()
                        != Some(false),
                    prior_tax_cents: c.get_money("us.prior.tax_2025").cents(),
                    prior_agi_cents: c.get_money("us.prior.agi_2025").cents(),
                    high_agi_threshold_cents: p.high_agi_threshold(status(c)).cents(),
                    prior_year_pct: to_exact(p.prior_year_pct),
                    prior_year_pct_high_agi: to_exact(p.prior_year_pct_high_agi),
                },
            ))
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
            Money::from_cents(compute_f2210_l9_required_annual_payment(
                c.get_money("us.f2210.l5").cents(),
                c.get_money("us.f2210.l8").cents(),
                !c.get("us.prior.tax_2025").is_absent(),
                c.get("us.prior.return_filed_12_months").as_bool() != Some(false),
            ))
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
                    Some(d)
                        if f2210_payment_date_in_range(
                            date_day(d),
                            date_day(p.earliest_payment_date),
                            date_day(p.return_due_date),
                        ) => {}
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
                Money::from_cents(compute_f2210_l10_regular_installment(
                    c.get_money("us.f2210.l9").cents(),
                    to_exact(Phase3Params::load().f2210.installment_fraction()),
                ))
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
                move |c| {
                    Money::from_cents(compute_f2210_l15_available_payment(
                        c.get_money(&l13_c).cents(),
                        c.get_money(&l14_c).cents(),
                    ))
                },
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
                    Money::from_cents(compute_f2210_l16_unabsorbed_shortfall(
                        c.get_money(&l13_c2).cents(),
                        c.get_money(&l14_c2).cents(),
                        c.get_money(&l15_c2).cents(),
                    ))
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
                Money::from_cents(compute_f2210_l17_underpayment(
                    c.get_money(&l10_c).cents(),
                    c.get_money(&l15_c).cents(),
                    part1_no_penalty(c),
                ))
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
                Money::from_cents(compute_f2210_l18_overpayment(
                    c.get_money(&l10_c2).cents(),
                    c.get_money(&l15_c2).cents(),
                    part1_no_penalty(c),
                ))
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
        move |c| {
            let vals: Vec<i64> = l14_owned.iter().map(|id| c.get_money(id).cents()).collect();
            Value::Money(Money::from_cents(sum_document_cents(&vals)))
        },
    )?;

    money(
        g,
        "us.f2210.l19",
        "Form 2210 Line 19: Penalty",
        "Whole dollars rounded from Section B Worksheet Line 14",
        CITE,
        &["us.f2210.ws.b.l14"],
        |c| {
            Money::from_cents(compute_f2210_l19_penalty(
                c.get_money("us.f2210.ws.b.l14").cents(),
            ))
        },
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
