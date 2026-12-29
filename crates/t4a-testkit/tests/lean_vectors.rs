//! Golden cross-check verifying that Rust money, rounding, bracket, FIFO carryover,
//! Form 8959 Part V, QDCGT Worksheet, Social Security benefits, Capital Loss Carryover,
//! EITC, and OSTC implementations match the Lean 4 verified executable model
//! (`formal/lean/T4A/Vectors.lean`) bit-for-bit.

use std::collections::BTreeMap;

use serde::Deserialize;
use t4a_fed_2026::tax_computation::qdcgt_worksheet;
use t4a_graph::{Date, Graph, Value};
use t4a_model::{FilingStatus, InterviewRegistry};
use t4a_money::{Money, Rate};
use t4a_money_core::normalize_rate;
use t4a_session::{AddDocumentRequest, AmendInputs, NewReturnRequest, Session, SetFactRequest};
use t4a_states_common::{
    Bracket, OstcRatioConfig, apply_fifo_carryover, eval_brackets, eval_proportional_ostc,
};
use t4a_tax_kernel::capital::compute_capital_loss_carryover;
use t4a_tax_kernel::carryover::apply_fifo_carryover_slices;
use t4a_tax_kernel::f8959::{W2MedicareRow, compute_f8959_part5_withholding};
use t4a_tax_kernel::ostc::eval_proportional_ostc as kernel_eval_proportional_ostc;
use t4a_tax_kernel::ss_benefits::{SsBenefitsParams, compute_ss_benefits_taxable};

const LEAN_VECTORS_JSON: &str = include_str!("lean_vectors.json");

#[derive(Debug, Deserialize)]
struct LeanVectors {
    div_round_half_away: Vec<DivRoundCase>,
    round_dollars: Vec<RoundDollarsCase>,
    eval_brackets: Vec<BracketCase>,
    apply_fifo: Vec<FifoCase>,
    f8959_part5: Vec<F8959Part5Case>,
    f8959_part5_multi: Vec<F8959Part5MultiCase>,
    qdcgt: Vec<QdcgtCase>,
    ss_benefits: Vec<SsBenefitsCase>,
    capital_carryover: Vec<CapitalCarryoverCase>,
    eitc: Vec<EitcCase>,
    ostc: Vec<OstcCase>,
    f1040_balance: Vec<F1040BalanceCase>,
    sch_se: Vec<SchSeCase>,
    f8960_niit: Vec<F8960NiitCase>,
    f1040x: Vec<F1040xCase>,
    f8995_qbi: Vec<F8995QbiCase>,
    f6251_amt: Vec<F6251AmtCase>,
    f8889_hsa: Vec<F8889HsaCase>,
    f8606_pro_rata: Vec<F8606ProRataCase>,
    f8880_savers: Vec<F8880SaversCase>,
    scha_salt: Vec<SchaSaltCase>,
    scha_medical: Vec<SchaMedicalCase>,
    sche_rental_allowance: Vec<ScheRentalAllowanceCase>,
}

#[derive(Debug, Deserialize)]
struct DivRoundCase {
    n: i64,
    d: i64,
    result: i64,
}

#[derive(Debug, Deserialize)]
struct RoundDollarsCase {
    cents: i64,
    result: i64,
}

#[derive(Debug, Deserialize)]
struct LeanBracket {
    over: i64,
    rate_num: i128,
    rate_den: i128,
}

#[derive(Debug, Deserialize)]
struct BracketCase {
    table: String,
    brackets: Vec<LeanBracket>,
    taxable: i64,
    tax: i64,
}

#[derive(Debug, Deserialize)]
struct FifoCase {
    buckets: Vec<i64>,
    cap: i64,
    used: Vec<i64>,
    remaining: Vec<i64>,
}

#[derive(Debug, Deserialize)]
struct F8959Part5Case {
    box5: i64,
    box6: i64,
    withholding: i64,
}

#[derive(Debug, Deserialize)]
struct W2Pair {
    box5: i64,
    box6: i64,
}

#[derive(Debug, Deserialize)]
struct F8959Part5MultiCase {
    w2s: Vec<W2Pair>,
    withholding: i64,
}

#[derive(Debug, Deserialize)]
struct QdcgtCase {
    status: String,
    taxable: i64,
    qual_div: i64,
    net_cap_gain: i64,
    l9: i64,
    l17: i64,
    l20: i64,
    l25: i64,
}

#[derive(Debug, Deserialize)]
struct SsBenefitsCase {
    status: String,
    mfs_together: bool,
    ss: i64,
    other_income: i64,
    tax_exempt: i64,
    adjustments: i64,
    taxable: i64,
}

#[derive(Debug, Deserialize)]
struct CapitalCarryoverCase {
    prior_ti: i64,
    prior_l7: i64,
    prior_l15: i64,
    prior_l16: i64,
    prior_l21: i64,
    st_carryover: i64,
    lt_carryover: i64,
}

#[derive(Debug, Deserialize)]
struct EitcCase {
    status: String,
    children: usize,
    earned: i64,
    agi: i64,
    credit: i64,
}

#[derive(Debug, Deserialize)]
struct OstcCase {
    other_qual: i64,
    home_base: i64,
    home_tax: i64,
    other_paid: i64,
    decimal_places: u32,
    scale: i64,
    home_limit: i64,
    credit: i64,
}

#[derive(Debug, Deserialize)]
struct F1040BalanceCase {
    wages: i64,
    withholding: i64,
    child_count: usize,
    savers_contrib: i64,
    se_profit: i64,
    requested_apply: i64,
    l18: i64,
    l21: i64,
    l22: i64,
    l23: i64,
    l24: i64,
    l33: i64,
    l34: i64,
    l35a: i64,
    l36: i64,
    l37: i64,
}

#[derive(Debug, Deserialize)]
struct SchSeCase {
    net_profit: i64,
    w2_ss_wages: i64,
    l4a: i64,
    l10: i64,
    l11: i64,
    l12: i64,
    l13: i64,
}

#[derive(Debug, Deserialize)]
struct F8960NiitCase {
    status: String,
    wages: i64,
    nii: i64,
    magi: i64,
    niit: i64,
}

#[derive(Debug, Deserialize)]
struct F1040xCase {
    orig_wages: i64,
    orig_withholding: i64,
    amend_wages: i64,
    amend_charity: i64,
    tax_paid_orig: i64,
    apply_est: i64,
    agi_a: i64,
    agi_b: i64,
    agi_c: i64,
    total_tax_c: i64,
    l19: i64,
    owed: i64,
    overpayment: i64,
    refund: i64,
    applied_est: i64,
}

#[derive(Debug, Deserialize)]
struct F8995QbiCase {
    total_qbi: i64,
    reit_ptp: i64,
    taxable_before_qbi: i64,
    qual_div: i64,
    is_active: bool,
    l5: i64,
    l9: i64,
    l14: i64,
    l15: i64,
}

#[derive(Debug, Deserialize)]
struct F6251AmtCase {
    status: String,
    wages: i64,
    iso_spread: i64,
    amti_raw: i64,
    l5: i64,
    l6: i64,
    l7: i64,
}

#[derive(Debug, Deserialize)]
struct F8889HsaCase {
    custom_split: bool,
    alloc_tp: i64,
    personal_tp: i64,
    employer_tp: i64,
    timely_tp: i64,
    personal_sp: i64,
    employer_sp: i64,
    timely_sp: i64,
    limit_tp: i64,
    limit_sp: i64,
    ded_tp: i64,
    ded_sp: i64,
    excess_tp: i64,
    excess_sp: i64,
}

#[derive(Debug, Deserialize)]
struct F8606ProRataCase {
    basis: i64,
    year_end_value: i64,
    distribution: i64,
    conversion: i64,
    scale: i64,
    ratio_scaled: i64,
    nontaxable: i64,
    taxable: i64,
}

#[derive(Debug, Deserialize)]
struct F8880SaversCase {
    status: String,
    wages: i64,
    contrib_tp: i64,
    contrib_sp: i64,
    distributions_tp: i64,
    tax_limit: i64,
    rate_pct: i64,
    tentative: i64,
    credit: i64,
}

#[derive(Debug, Deserialize)]
struct SchaSaltCase {
    status: String,
    magi: i64,
    salt_paid: i64,
    l9: i64,
    cap: i64,
    allowed: i64,
}

#[derive(Debug, Deserialize)]
struct SchaMedicalCase {
    agi: i64,
    expenses: i64,
    floor: i64,
    deduction: i64,
}

#[derive(Debug, Deserialize)]
struct ScheRentalAllowanceCase {
    status: String,
    mfs_apart: bool,
    magi: i64,
    net_loss: i64,
    cap: i64,
    allowance: i64,
}

fn parse_status(s: &str) -> FilingStatus {
    match s {
        "single" => FilingStatus::Single,
        "mfj" => FilingStatus::Mfj,
        "mfs" => FilingStatus::Mfs,
        "hoh" => FilingStatus::Hoh,
        "qss" => FilingStatus::Qss,
        other => panic!("unknown filing status in lean_vectors.json: {other}"),
    }
}

fn money_node(g: &Graph, id: &str) -> i64 {
    g.get_value(id).as_money().unwrap_or(Money::ZERO).cents()
}

#[test]
fn lean_golden_vectors_match_rust_bit_for_bit() {
    let vectors: LeanVectors =
        serde_json::from_str(LEAN_VECTORS_JSON).expect("valid lean_vectors.json");

    assert!(!vectors.div_round_half_away.is_empty());
    for case in &vectors.div_round_half_away {
        // Exercise `div_round_half_away` through public `Money::mul_rate` + `Rate::new(1, d)`.
        // Since gcd(1, |d|) == 1, no denominator reduction occurs; only sign normalization.
        let actual = Money::from_cents(case.n)
            .mul_rate(Rate::new(1, i128::from(case.d)))
            .cents();
        assert_eq!(
            actual, case.result,
            "div_round_half_away({}, {}) mismatch",
            case.n, case.d
        );
    }

    assert!(!vectors.round_dollars.is_empty());
    for case in &vectors.round_dollars {
        let actual = Money::from_cents(case.cents).round_dollars().cents();
        assert_eq!(
            actual, case.result,
            "round_dollars({}) mismatch",
            case.cents
        );
    }

    assert!(!vectors.eval_brackets.is_empty());
    for case in &vectors.eval_brackets {
        let brackets: Vec<Bracket> = case
            .brackets
            .iter()
            .map(|b| Bracket {
                over: Money::from_cents(b.over),
                rate: Rate::new(b.rate_num, b.rate_den),
            })
            .collect();
        let actual = eval_brackets(Money::from_cents(case.taxable), &brackets).cents();
        assert_eq!(
            actual, case.tax,
            "eval_brackets(table={}, taxable={}) mismatch",
            case.table, case.taxable
        );
    }

    assert!(!vectors.apply_fifo.is_empty());
    for case in &vectors.apply_fifo {
        let buckets: Vec<Money> = case
            .buckets
            .iter()
            .copied()
            .map(Money::from_cents)
            .collect();
        let (used, remaining) = apply_fifo_carryover(&buckets, Money::from_cents(case.cap));
        let used_cents: Vec<i64> = used.into_iter().map(Money::cents).collect();
        let remaining_cents: Vec<i64> = remaining.into_iter().map(Money::cents).collect();
        assert_eq!(
            used_cents, case.used,
            "apply_fifo used mismatch for buckets={:?}, cap={}",
            case.buckets, case.cap
        );
        assert_eq!(
            remaining_cents, case.remaining,
            "apply_fifo remaining mismatch for buckets={:?}, cap={}",
            case.buckets, case.cap
        );

        let mut k_used = vec![0i64; case.buckets.len()];
        let mut k_rem = vec![0i64; case.buckets.len()];
        apply_fifo_carryover_slices(&case.buckets, case.cap, &mut k_used, &mut k_rem);
        assert_eq!(
            k_used, case.used,
            "kernel apply_fifo used mismatch for buckets={:?}, cap={}",
            case.buckets, case.cap
        );
        assert_eq!(
            k_rem, case.remaining,
            "kernel apply_fifo remaining mismatch for buckets={:?}, cap={}",
            case.buckets, case.cap
        );
    }

    let reg_med_rate = normalize_rate(145, 10_000);
    let mut template = Graph::new();
    let mut interview = InterviewRegistry::new();
    t4a_fed_2026::register(&mut template, &mut interview).expect("register t4a_fed_2026");

    assert!(!vectors.f8959_part5.is_empty());
    for case in &vectors.f8959_part5 {
        let kernel_row = [W2MedicareRow {
            box5_wages_cents: case.box5,
            box6_withheld_cents: case.box6,
        }];
        assert_eq!(
            compute_f8959_part5_withholding(&kernel_row, reg_med_rate),
            case.withholding,
            "kernel f8959_part5 mismatch for box5={}, box6={}",
            case.box5,
            case.box6
        );

        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text("single".into()));
        g.set_input_deferred("us.w2.0.box5", Value::Money(Money::from_cents(case.box5)));
        g.set_input_deferred("us.w2.0.box6", Value::Money(Money::from_cents(case.box6)));
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.documents.medicare_wages"),
            case.box5,
            "f8959_part5 medicare_wages mismatch for box5={}",
            case.box5
        );
        assert_eq!(
            money_node(&g, "us.documents.medicare_tax_withheld"),
            case.box6,
            "f8959_part5 medicare_tax_withheld mismatch for box6={}",
            case.box6
        );
        assert_eq!(
            money_node(&g, "us.f8959.l24"),
            case.withholding,
            "f8959_part5 mismatch for box5={}, box6={}",
            case.box5,
            case.box6
        );
    }

    assert!(!vectors.f8959_part5_multi.is_empty());
    for (case_idx, case) in vectors.f8959_part5_multi.iter().enumerate() {
        let rows: Vec<W2MedicareRow> = case
            .w2s
            .iter()
            .map(|w| W2MedicareRow {
                box5_wages_cents: w.box5,
                box6_withheld_cents: w.box6,
            })
            .collect();
        assert_eq!(
            compute_f8959_part5_withholding(&rows, reg_med_rate),
            case.withholding,
            "kernel f8959_part5_multi case {case_idx} mismatch"
        );

        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text("single".into()));
        for (i, w) in case.w2s.iter().enumerate() {
            if w.box5 > 0 {
                g.set_input_deferred(
                    format!("us.w2.{i}.box5"),
                    Value::Money(Money::from_cents(w.box5)),
                );
            }
            g.set_input_deferred(
                format!("us.w2.{i}.box6"),
                Value::Money(Money::from_cents(w.box6)),
            );
        }
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f8959.l24"),
            case.withholding,
            "graph f8959_part5_multi case {case_idx} mismatch"
        );
    }

    assert!(!vectors.qdcgt.is_empty());
    for case in &vectors.qdcgt {
        let ws = qdcgt_worksheet(
            parse_status(&case.status),
            Money::from_cents(case.taxable),
            Money::from_cents(case.qual_div),
            Money::from_cents(case.net_cap_gain),
        );
        assert_eq!(
            ws.l9.cents(),
            case.l9,
            "qdcgt l9 mismatch for status={}, taxable={}",
            case.status,
            case.taxable
        );
        assert_eq!(
            ws.l17.cents(),
            case.l17,
            "qdcgt l17 mismatch for status={}, taxable={}",
            case.status,
            case.taxable
        );
        assert_eq!(
            ws.l20.cents(),
            case.l20,
            "qdcgt l20 mismatch for status={}, taxable={}",
            case.status,
            case.taxable
        );
        assert_eq!(
            ws.l25.cents(),
            case.l25,
            "qdcgt l25 mismatch for status={}, taxable={}",
            case.status,
            case.taxable
        );
    }

    assert!(!vectors.ss_benefits.is_empty());
    for case in &vectors.ss_benefits {
        let (base_cents, adjusted_base_cents) = if case.mfs_together {
            (0, 0)
        } else if case.status == "mfj" {
            (3_200_000, 4_400_000)
        } else {
            (2_500_000, 3_400_000)
        };
        let kernel_ss = compute_ss_benefits_taxable(
            case.ss,
            case.other_income,
            case.tax_exempt,
            case.adjustments,
            SsBenefitsParams {
                base_cents,
                adjusted_base_cents,
                tier1_rate: normalize_rate(50, 100),
                tier2_rate: normalize_rate(85, 100),
                max_taxable_rate: normalize_rate(85, 100),
                mfs_lived_together: case.mfs_together,
            },
        );
        assert_eq!(
            kernel_ss, case.taxable,
            "kernel ss_benefits mismatch for status={}, mfs_together={}, ss={}, other={}",
            case.status, case.mfs_together, case.ss, case.other_income
        );

        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text(case.status.clone()));
        if case.status == "mfs" && !case.mfs_together {
            g.set_input_deferred("us.spouse.lived_apart_all_year", Value::Bool(true));
        }
        g.set_input_deferred(
            "us.ssa1099.benefits",
            Value::Money(Money::from_cents(case.ss)),
        );
        g.set_input_deferred(
            "us.w2.0.box1",
            Value::Money(Money::from_cents(case.other_income)),
        );
        g.set_input_deferred(
            "us.1099-int.0.box8",
            Value::Money(Money::from_cents(case.tax_exempt)),
        );
        g.set_input_deferred(
            "us.1099-int.0.box2",
            Value::Money(Money::from_cents(case.adjustments)),
        );
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f1040.ws.ssbenefits.l18"),
            case.taxable,
            "ss_benefits mismatch for status={}, mfs_together={}, ss={}, other={}",
            case.status,
            case.mfs_together,
            case.ss,
            case.other_income
        );
    }

    assert!(!vectors.capital_carryover.is_empty());
    for case in &vectors.capital_carryover {
        let k_co = compute_capital_loss_carryover(
            case.prior_ti,
            case.prior_l7,
            case.prior_l15,
            case.prior_l16,
            case.prior_l21,
        );
        assert_eq!(
            k_co.st_carryover_cents, case.st_carryover,
            "kernel capital_carryover ST mismatch for ti={}, l7={}, l15={}, l16={}, l21={}",
            case.prior_ti, case.prior_l7, case.prior_l15, case.prior_l16, case.prior_l21
        );
        assert_eq!(
            k_co.lt_carryover_cents, case.lt_carryover,
            "kernel capital_carryover LT mismatch for ti={}, l7={}, l15={}, l16={}, l21={}",
            case.prior_ti, case.prior_l7, case.prior_l15, case.prior_l16, case.prior_l21
        );

        let mut g = template.clone();
        g.set_input_deferred(
            "us.capital_loss.prior.taxable_income",
            Value::Money(Money::from_cents(case.prior_ti)),
        );
        g.set_input_deferred(
            "us.capital_loss.prior.schd_l7",
            Value::Money(Money::from_cents(case.prior_l7)),
        );
        g.set_input_deferred(
            "us.capital_loss.prior.schd_l15",
            Value::Money(Money::from_cents(case.prior_l15)),
        );
        g.set_input_deferred(
            "us.capital_loss.prior.schd_l16",
            Value::Money(Money::from_cents(case.prior_l16)),
        );
        g.set_input_deferred(
            "us.capital_loss.prior.schd_l21",
            Value::Money(Money::from_cents(case.prior_l21)),
        );
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.schd.ws.carryover.l8"),
            case.st_carryover,
            "capital_carryover ST mismatch for ti={}, l7={}, l15={}, l16={}, l21={}",
            case.prior_ti,
            case.prior_l7,
            case.prior_l15,
            case.prior_l16,
            case.prior_l21
        );
        assert_eq!(
            money_node(&g, "us.schd.ws.carryover.l13"),
            case.lt_carryover,
            "capital_carryover LT mismatch for ti={}, l7={}, l15={}, l16={}, l21={}",
            case.prior_ti,
            case.prior_l7,
            case.prior_l15,
            case.prior_l16,
            case.prior_l21
        );
    }

    assert!(!vectors.eitc.is_empty());
    for case in &vectors.eitc {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text(case.status.clone()));
        g.set_input_deferred("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        if case.status == "mfj" {
            g.set_input_deferred("us.spouse.ssn_valid_for_employment", Value::Bool(true));
        }
        g.set_input_deferred("us.main_home_in_us_over_half_year", Value::Bool(true));
        g.set_input_deferred("us.taxpayer.dob", Value::Date(Date::new(1985, 6, 15)));
        for idx in 0..case.children {
            g.set_input_deferred(
                format!("us.person.{idx}.dob"),
                Value::Date(Date::new(2020, 1, 1)),
            );
            g.set_input_deferred(
                format!("us.person.{idx}.relationship"),
                Value::Text("son".into()),
            );
            g.set_input_deferred(
                format!("us.person.{idx}.lived_with_taxpayer_more_than_half_year"),
                Value::Bool(true),
            );
            g.set_input_deferred(
                format!("us.person.{idx}.ssn_valid_for_employment"),
                Value::Bool(true),
            );
        }
        g.set_input_deferred("us.w2.0.box1", Value::Money(Money::from_cents(case.earned)));
        if case.agi > case.earned {
            g.set_input_deferred(
                "us.1099-int.0.box1",
                Value::Money(Money::from_cents(case.agi - case.earned)),
            );
        }
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.eic.credit"),
            case.credit,
            "eitc mismatch for status={}, children={}, earned={}, agi={}",
            case.status,
            case.children,
            case.earned,
            case.agi
        );
    }

    assert!(!vectors.ostc.is_empty());
    for case in &vectors.ostc {
        assert_eq!(10i64.pow(case.decimal_places), case.scale);
        let res = eval_proportional_ostc(
            Money::from_cents(case.other_qual),
            Money::from_cents(case.home_base),
            Money::from_cents(case.home_tax),
            Money::from_cents(case.other_paid),
            OstcRatioConfig {
                decimal_places: case.decimal_places,
                round_credit_to_dollars: true,
            },
        );
        assert_eq!(
            res.home_tax_limit.cents(),
            case.home_limit,
            "ostc home_limit mismatch for other_qual={}, home_base={}, dp={}",
            case.other_qual,
            case.home_base,
            case.decimal_places
        );
        assert_eq!(
            res.credit.cents(),
            case.credit,
            "ostc credit mismatch for other_qual={}, home_base={}, other_paid={}, dp={}",
            case.other_qual,
            case.home_base,
            case.other_paid,
            case.decimal_places
        );

        let k_res = kernel_eval_proportional_ostc(
            case.other_qual,
            case.home_base,
            case.home_tax,
            case.other_paid,
            case.decimal_places,
            true,
        );
        assert_eq!(
            k_res.home_tax_limit_cents, case.home_limit,
            "kernel ostc home_limit mismatch for other_qual={}, home_base={}, dp={}",
            case.other_qual, case.home_base, case.decimal_places
        );
        assert_eq!(
            k_res.credit_cents, case.credit,
            "kernel ostc credit mismatch for other_qual={}, home_base={}, other_paid={}, dp={}",
            case.other_qual, case.home_base, case.other_paid, case.decimal_places
        );
    }

    // ---- Wave 2C spec-first IRS-rule golden vectors ----

    assert!(!vectors.f1040_balance.is_empty());
    for (idx, case) in vectors.f1040_balance.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text("single".into()));
        g.set_input_deferred("us.taxpayer.dob", Value::Date(Date::new(1985, 6, 15)));
        g.set_input_deferred("us.eic.opt_out", Value::Bool(true));
        g.set_input_deferred("us.w2.0.box1", Value::Money(Money::from_cents(case.wages)));
        g.set_input_deferred(
            "us.w2.0.box2",
            Value::Money(Money::from_cents(case.withholding)),
        );
        for c_idx in 0..case.child_count {
            g.set_input_deferred(
                format!("us.person.{c_idx}.dob"),
                Value::Date(Date::new(2020, 1, 1)),
            );
            g.set_input_deferred(
                format!("us.person.{c_idx}.relationship"),
                Value::Text("son".into()),
            );
            g.set_input_deferred(
                format!("us.person.{c_idx}.lived_with_taxpayer_more_than_half_year"),
                Value::Bool(true),
            );
            g.set_input_deferred(
                format!("us.person.{c_idx}.ssn_valid_for_employment"),
                Value::Bool(true),
            );
        }
        if case.savers_contrib > 0 {
            g.set_input_deferred(
                "us.f8880.l1.a",
                Value::Money(Money::from_cents(case.savers_contrib)),
            );
        }
        if case.se_profit > 0 {
            g.set_input_deferred("us.schc.0.owner", Value::Text("taxpayer".into()));
            g.set_input_deferred(
                "us.schc.0.l31_override",
                Value::Money(Money::from_cents(case.se_profit)),
            );
            g.set_input_deferred("us.schc.0.is_qbi_eligible", Value::Bool(false));
        }
        g.set_input_deferred(
            "us.refund.apply_to_estimated_tax",
            Value::Money(Money::from_cents(case.requested_apply)),
        );
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f1040.l18"),
            case.l18,
            "f1040_balance[{idx}] l18 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f1040.l21"),
            case.l21,
            "f1040_balance[{idx}] l21 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f1040.l22"),
            case.l22,
            "f1040_balance[{idx}] l22 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f1040.l23"),
            case.l23,
            "f1040_balance[{idx}] l23 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f1040.l24"),
            case.l24,
            "f1040_balance[{idx}] l24 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f1040.l33"),
            case.l33,
            "f1040_balance[{idx}] l33 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f1040.l34"),
            case.l34,
            "f1040_balance[{idx}] l34 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f1040.l35a"),
            case.l35a,
            "f1040_balance[{idx}] l35a mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f1040.l36"),
            case.l36,
            "f1040_balance[{idx}] l36 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f1040.l37"),
            case.l37,
            "f1040_balance[{idx}] l37 mismatch"
        );
    }

    assert!(!vectors.sch_se.is_empty());
    for (idx, case) in vectors.sch_se.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text("single".into()));
        g.set_input_deferred("us.schc.0.owner", Value::Text("taxpayer".into()));
        g.set_input_deferred(
            "us.schc.0.l31_override",
            Value::Money(Money::from_cents(case.net_profit)),
        );
        if case.w2_ss_wages > 0 {
            g.set_input_deferred("us.w2.0.owner", Value::Text("taxpayer".into()));
            g.set_input_deferred(
                "us.w2.0.box3",
                Value::Money(Money::from_cents(case.w2_ss_wages)),
            );
        }
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.schse.taxpayer.l4a"),
            case.l4a,
            "sch_se[{idx}] l4a mismatch"
        );
        assert_eq!(
            money_node(&g, "us.schse.taxpayer.l10"),
            case.l10,
            "sch_se[{idx}] l10 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.schse.taxpayer.l11"),
            case.l11,
            "sch_se[{idx}] l11 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.schse.l12"),
            case.l12,
            "sch_se[{idx}] l12 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.schse.l13"),
            case.l13,
            "sch_se[{idx}] l13 mismatch"
        );
    }

    assert!(!vectors.f8960_niit.is_empty());
    for (idx, case) in vectors.f8960_niit.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text(case.status.clone()));
        g.set_input_deferred("us.w2.0.box1", Value::Money(Money::from_cents(case.wages)));
        g.set_input_deferred(
            "us.1099-int.0.box1",
            Value::Money(Money::from_cents(case.nii)),
        );
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f1040.l11b"),
            case.magi,
            "f8960_niit[{idx}] magi mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8960.l12"),
            case.nii,
            "f8960_niit[{idx}] nii mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8960.l17"),
            case.niit,
            "f8960_niit[{idx}] niit mismatch"
        );
    }

    assert!(!vectors.f1040x.is_empty());
    for (idx, case) in vectors.f1040x.iter().enumerate() {
        let build_2026_session = |wages_cents: i64, withheld_cents: i64, charity_cents: i64| {
            let mut s = Session::new();
            s.new_return(NewReturnRequest {
                tax_year: 2026,
                states: vec![],
            })
            .expect("new TY2026 return");
            for (id, value) in [
                ("us.filing_status", serde_json::json!("single")),
                (
                    "us.taxpayer.marital_status_dec31",
                    serde_json::json!("never_married"),
                ),
                (
                    "us.taxpayer.dob",
                    serde_json::json!({ "date": "1985-06-15" }),
                ),
                ("us.eic.opt_out", serde_json::json!(true)),
            ] {
                s.set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(value),
                })
                .expect("set base fact");
            }
            let fmt_money = |cents: i64| format!("{}.{:02}", cents / 100, (cents % 100).abs());
            s.add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), fmt_money(wages_cents)),
                    ("2".into(), fmt_money(withheld_cents)),
                ]),
            })
            .expect("add W-2");
            if charity_cents > 0 {
                s.set_fact(SetFactRequest {
                    id: "us.charity.non_itemizer_cash".into(),
                    value: Some(serde_json::json!(fmt_money(charity_cents))),
                })
                .expect("set charity");
            }
            s
        };

        let orig = build_2026_session(case.orig_wages, case.orig_withholding, 0);
        let amended =
            build_2026_session(case.amend_wages, case.orig_withholding, case.amend_charity);
        let view = amended
            .compute_amendment(
                &orig,
                &AmendInputs {
                    tax_paid_with_original: Money::from_cents(case.tax_paid_orig),
                    apply_to_next_year_est: Money::from_cents(case.apply_est),
                    explanation: "Lean 4 golden vector parity check.".into(),
                    ..Default::default()
                },
            )
            .expect("compute_amendment");
        let find_line = |line: &str| {
            view.lines
                .iter()
                .find(|l| l.line == line)
                .unwrap_or_else(|| panic!("missing 1040-X line {line}"))
        };
        let l1 = find_line("1");
        assert_eq!(
            l1.col_a.expect("line 1 col_a").cents(),
            case.agi_a,
            "f1040x[{idx}] l1.col_a mismatch"
        );
        assert_eq!(
            l1.col_b.expect("line 1 col_b").cents(),
            case.agi_b,
            "f1040x[{idx}] l1.col_b mismatch"
        );
        assert_eq!(
            l1.col_c.cents(),
            case.agi_c,
            "f1040x[{idx}] l1.col_c mismatch"
        );
        assert_eq!(
            find_line("11c").col_c.cents(),
            case.total_tax_c,
            "f1040x[{idx}] l11c mismatch"
        );
        assert_eq!(
            find_line("19").col_c.cents(),
            case.l19,
            "f1040x[{idx}] l19 mismatch"
        );
        assert_eq!(
            view.amount_you_owe.cents(),
            case.owed,
            "f1040x[{idx}] owed mismatch"
        );
        assert_eq!(
            view.overpayment.cents(),
            case.overpayment,
            "f1040x[{idx}] overpayment mismatch"
        );
        assert_eq!(
            view.refund.cents(),
            case.refund,
            "f1040x[{idx}] refund mismatch"
        );
        assert_eq!(
            view.applied_to_estimated_tax.cents(),
            case.applied_est,
            "f1040x[{idx}] applied_est mismatch"
        );
    }

    assert!(!vectors.f8995_qbi.is_empty());
    for (idx, case) in vectors.f8995_qbi.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text("single".into()));
        g.set_input_deferred("us.itemizes_deductions", Value::Bool(false));
        let single_std_ded = 1_610_000_i64;
        let wages = (case.taxable_before_qbi + single_std_ded - case.qual_div).max(0);
        if wages > 0 {
            g.set_input_deferred("us.w2.0.box1", Value::Money(Money::from_cents(wages)));
        }
        if case.qual_div > 0 {
            g.set_input_deferred(
                "us.1099-div.0.box1a",
                Value::Money(Money::from_cents(case.qual_div)),
            );
            g.set_input_deferred(
                "us.1099-div.0.box1b",
                Value::Money(Money::from_cents(case.qual_div)),
            );
        }
        g.set_input_deferred(
            "us.f8995.l1.0.c_input",
            Value::Money(Money::from_cents(case.total_qbi)),
        );
        g.set_input_deferred("us.f8995.l1.0.is_active", Value::Bool(case.is_active));
        if case.reit_ptp != 0 {
            g.set_input_deferred(
                "us.qbi.reit_ptp",
                Value::Money(Money::from_cents(case.reit_ptp)),
            );
        }
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f8995.l11"),
            case.taxable_before_qbi,
            "f8995_qbi[{idx}] l11 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8995.l12"),
            case.qual_div,
            "f8995_qbi[{idx}] l12 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8995.l5"),
            case.l5,
            "f8995_qbi[{idx}] l5 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8995.l9"),
            case.l9,
            "f8995_qbi[{idx}] l9 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8995.l14"),
            case.l14,
            "f8995_qbi[{idx}] l14 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8995.l15"),
            case.l15,
            "f8995_qbi[{idx}] l15 mismatch"
        );
    }

    assert!(!vectors.f6251_amt.is_empty());
    for (idx, case) in vectors.f6251_amt.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text(case.status.clone()));
        g.set_input_deferred("us.w2.0.box1", Value::Money(Money::from_cents(case.wages)));
        if case.iso_spread != 0 {
            g.set_input_deferred(
                "us.amt.iso_spread",
                Value::Money(Money::from_cents(case.iso_spread)),
            );
        }
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f6251.l4_raw"),
            case.amti_raw,
            "f6251_amt[{idx}] l4_raw mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f6251.l5"),
            case.l5,
            "f6251_amt[{idx}] l5 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f6251.l6"),
            case.l6,
            "f6251_amt[{idx}] l6 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f6251.l7"),
            case.l7,
            "f6251_amt[{idx}] l7 mismatch"
        );
    }

    assert!(!vectors.f8889_hsa.is_empty());
    for (idx, case) in vectors.f8889_hsa.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text("mfj".into()));
        g.set_input_deferred("us.hsa.taxpayer.coverage", Value::Text("family".into()));
        g.set_input_deferred("us.hsa.taxpayer.months_eligible", Value::Integer(12));
        g.set_input_deferred(
            "us.hsa.taxpayer.is_eligibility_confirmed",
            Value::Bool(true),
        );
        g.set_input_deferred("us.hsa.spouse.coverage", Value::Text("family".into()));
        g.set_input_deferred("us.hsa.spouse.months_eligible", Value::Integer(12));
        g.set_input_deferred("us.hsa.spouse.is_eligibility_confirmed", Value::Bool(true));
        g.set_input_deferred(
            "us.hsa.taxpayer.contributions",
            Value::Money(Money::from_cents(case.personal_tp)),
        );
        g.set_input_deferred(
            "us.hsa.taxpayer.employer_contributions",
            Value::Money(Money::from_cents(case.employer_tp)),
        );
        g.set_input_deferred(
            "us.hsa.taxpayer.timely_withdrawn_excess",
            Value::Money(Money::from_cents(case.timely_tp)),
        );
        g.set_input_deferred(
            "us.hsa.spouse.contributions",
            Value::Money(Money::from_cents(case.personal_sp)),
        );
        g.set_input_deferred(
            "us.hsa.spouse.employer_contributions",
            Value::Money(Money::from_cents(case.employer_sp)),
        );
        g.set_input_deferred(
            "us.hsa.spouse.timely_withdrawn_excess",
            Value::Money(Money::from_cents(case.timely_sp)),
        );
        if case.custom_split {
            let alloc_sp = 875_000 - case.alloc_tp;
            g.set_input_deferred(
                "us.hsa.taxpayer.family_allocation",
                Value::Money(Money::from_cents(case.alloc_tp)),
            );
            g.set_input_deferred(
                "us.hsa.taxpayer.is_family_allocation_confirmed",
                Value::Bool(true),
            );
            g.set_input_deferred(
                "us.hsa.spouse.family_allocation",
                Value::Money(Money::from_cents(alloc_sp)),
            );
            g.set_input_deferred(
                "us.hsa.spouse.is_family_allocation_confirmed",
                Value::Bool(true),
            );
        }
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f8889.taxpayer.l6"),
            case.limit_tp,
            "f8889_hsa[{idx}] limit_tp mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8889.spouse.l6"),
            case.limit_sp,
            "f8889_hsa[{idx}] limit_sp mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8889.taxpayer.l13"),
            case.ded_tp,
            "f8889_hsa[{idx}] ded_tp mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8889.spouse.l13"),
            case.ded_sp,
            "f8889_hsa[{idx}] ded_sp mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8889.taxpayer.excess_contributions"),
            case.excess_tp,
            "f8889_hsa[{idx}] excess_tp mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8889.spouse.excess_contributions"),
            case.excess_sp,
            "f8889_hsa[{idx}] excess_sp mismatch"
        );
    }

    let mut template_2025 = Graph::new();
    let mut interview_2025 = InterviewRegistry::new();
    t4a_fed_2025::register(&mut template_2025, &mut interview_2025).expect("register t4a_fed_2025");

    assert!(!vectors.f8606_pro_rata.is_empty());
    for (idx, case) in vectors.f8606_pro_rata.iter().enumerate() {
        assert_eq!(case.scale, 1_000_000);
        let mut g = template_2025.clone();
        g.set_input_deferred("us.filing_status", Value::Text("single".into()));
        g.set_input_deferred("us.taxpayer.dob", Value::Date(Date::new(1960, 1, 1)));
        g.set_input_deferred("us.eic.opt_out", Value::Bool(true));
        g.set_input_deferred(
            "us.ira.taxpayer.prior_basis",
            Value::Money(Money::from_cents(case.basis)),
        );
        g.set_input_deferred(
            "us.ira.taxpayer.year_end_value",
            Value::Money(Money::from_cents(case.year_end_value)),
        );
        g.set_input_deferred(
            "us.ira.taxpayer.additional_distributions",
            Value::Money(Money::from_cents(case.distribution)),
        );
        g.set_input_deferred(
            "us.ira.taxpayer.additional_conversions",
            Value::Money(Money::from_cents(case.conversion)),
        );
        g.recompute_all();
        assert_eq!(
            g.get_value("us.f8606.taxpayer.l10").as_rate(),
            Some(Rate::new(
                i128::from(case.ratio_scaled),
                i128::from(case.scale)
            )),
            "f8606_pro_rata[{idx}] ratio mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8606.taxpayer.l12"),
            case.nontaxable,
            "f8606_pro_rata[{idx}] nontaxable (l12) mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8606.taxpayer.l15a"),
            case.taxable,
            "f8606_pro_rata[{idx}] taxable (l15a) mismatch"
        );
    }

    assert!(!vectors.f8880_savers.is_empty());
    for (idx, case) in vectors.f8880_savers.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text(case.status.clone()));
        g.set_input_deferred("us.taxpayer.dob", Value::Date(Date::new(1985, 6, 15)));
        if case.status == "mfj" {
            g.set_input_deferred("us.spouse.dob", Value::Date(Date::new(1985, 6, 15)));
        }
        g.set_input_deferred("us.w2.0.box1", Value::Money(Money::from_cents(case.wages)));
        g.set_input_deferred(
            "us.f8880.l1.a",
            Value::Money(Money::from_cents(case.contrib_tp)),
        );
        if case.contrib_sp > 0 {
            g.set_input_deferred(
                "us.f8880.l1.b",
                Value::Money(Money::from_cents(case.contrib_sp)),
            );
        }
        if case.distributions_tp > 0 {
            g.set_input_deferred(
                "us.taxpayer.saver_distributions",
                Value::Money(Money::from_cents(case.distributions_tp)),
            );
        }
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f8880.l11"),
            case.tax_limit,
            "f8880_savers[{idx}] l11 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8880.l10"),
            case.tentative,
            "f8880_savers[{idx}] l10 (rate={}) mismatch",
            case.rate_pct
        );
        assert_eq!(
            money_node(&g, "us.f8880.l12"),
            case.credit,
            "f8880_savers[{idx}] l12 mismatch"
        );
    }

    assert!(!vectors.scha_salt.is_empty());
    for (idx, case) in vectors.scha_salt.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text(case.status.clone()));
        g.set_input_deferred("us.w2.0.box1", Value::Money(Money::from_cents(case.magi)));
        g.set_input_deferred(
            "us.scha.salt_state_income_tax",
            Value::Money(Money::from_cents(case.salt_paid)),
        );
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.scha.ws.salt.l9"),
            case.l9,
            "scha_salt[{idx}] l9 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.scha.l5e"),
            case.allowed,
            "scha_salt[{idx}] allowed (l5e, cap={}) mismatch",
            case.cap
        );
    }

    assert!(!vectors.scha_medical.is_empty());
    for (idx, case) in vectors.scha_medical.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text("single".into()));
        g.set_input_deferred("us.w2.0.box1", Value::Money(Money::from_cents(case.agi)));
        g.set_input_deferred(
            "us.scha.medical_expenses",
            Value::Money(Money::from_cents(case.expenses)),
        );
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.scha.l3"),
            case.floor,
            "scha_medical[{idx}] floor (l3) mismatch"
        );
        assert_eq!(
            money_node(&g, "us.scha.l4"),
            case.deduction,
            "scha_medical[{idx}] deduction (l4) mismatch"
        );
    }

    assert!(!vectors.sche_rental_allowance.is_empty());
    for (idx, case) in vectors.sche_rental_allowance.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text(case.status.clone()));
        if case.status == "mfs" {
            g.set_input_deferred("us.mfs_lived_apart_all_year", Value::Bool(case.mfs_apart));
        }
        g.set_input_deferred(
            "us.f1040.agi_before_passive_loss",
            Value::Money(Money::from_cents(case.magi)),
        );
        g.set_input_deferred("us.rental.property.0.property_type", Value::Integer(1));
        g.set_input_deferred(
            "us.rental.property.0.active_participation",
            Value::Bool(true),
        );
        g.set_input_deferred(
            "us.rental.property.0.l19_user",
            Value::Money(Money::from_cents(case.net_loss)),
        );
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f8582.l8"),
            case.cap,
            "sche_rental_allowance[{idx}] cap (l8) mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8582.l9"),
            case.allowance,
            "sche_rental_allowance[{idx}] allowance (l9) mismatch"
        );
    }
}
