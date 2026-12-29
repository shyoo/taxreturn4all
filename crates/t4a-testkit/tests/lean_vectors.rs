//! Golden cross-check verifying that Rust money, rounding, bracket, FIFO carryover,
//! Form 8959 Part V, QDCGT Worksheet, Social Security benefits, Capital Loss Carryover,
//! EITC, OSTC, and Wave 2C/2D federal rule modules match both the Lean 4 spec-first
//! executable model (`formal/lean/T4A/Vectors.lean`) and the pure `#![no_std]`
//! `t4a-tax-kernel` crate bit-for-bit.

use std::collections::BTreeMap;

use serde::Deserialize;
use t4a_fed_2026::tax_computation::qdcgt_worksheet;
use t4a_fed_2026::{Phase2Params, Phase3Params, Phase6Params, Phase7Params};
use t4a_graph::{Date, Graph, Value};
use t4a_model::{FilingStatus, InterviewRegistry};
use t4a_money::{Money, Rate};
use t4a_money_core::{ExactRate, normalize_rate};
use t4a_session::{AddDocumentRequest, AmendInputs, NewReturnRequest, Session, SetFactRequest};
use t4a_states_common::{
    Bracket, OstcRatioConfig, apply_fifo_carryover, eval_brackets, eval_proportional_ostc,
};
use t4a_tax_kernel::business_assets::{compute_f461_excess_business_loss, compute_f461_threshold};
use t4a_tax_kernel::capital::compute_capital_loss_carryover;
use t4a_tax_kernel::carryover::apply_fifo_carryover_slices;
use t4a_tax_kernel::core_forms::{
    SeTaxParams, compute_amendment_line, compute_amendment_settlement,
    compute_f1040_nonrefundable_credit_cap, compute_f1040_settlement, compute_f8960_niit,
    compute_schse_deductible_half, compute_schse_person,
};
use t4a_tax_kernel::credits_retirement::{
    AmtBracketParams, F8995Params, SaversTierKernel, compute_amt_exemption,
    compute_amt_ordinary_tax, compute_f8606_pro_rata, compute_f8880_credit,
    compute_f8880_person_contributions, compute_f8995_simplified, compute_hsa_contribution_summary,
    compute_hsa_line6_allocated_limit,
};
use t4a_tax_kernel::f8959::{W2MedicareRow, compute_f8959_part5_withholding};
use t4a_tax_kernel::family_education::{
    F2441RateRow, F8863AotcStudentParams, compute_f2441_allowable_expenses,
    compute_f2441_credit_after_limit, compute_f2441_earned_income_limit,
    compute_f2441_expense_limit, compute_f2441_rate, compute_f2441_tentative_credit,
    compute_f8615_part1, compute_f8863_allowable_aotc, compute_f8863_llc_capped_expenses,
    compute_f8863_llc_tentative, compute_f8863_magi_headroom, compute_f8863_nonrefundable_aotc,
    compute_f8863_phaseout_ratio, compute_f8863_refundable_aotc, compute_f8863_student,
};
use t4a_tax_kernel::international_credits::{
    F2555Input, F2555ParamsKernel, compute_f1116_credit_l24, compute_f1116_income_ratio,
    compute_f1116_limitation_l21, compute_f2555, compute_f8839_child_credit_split,
    compute_f8839_child_l5_expenses, compute_f8839_excess_magi, compute_f8839_phaseout_rate,
};
use t4a_tax_kernel::ostc::eval_proportional_ostc as kernel_eval_proportional_ostc;
use t4a_tax_kernel::penalties_and_intake::{
    F2210PriorYearInput, compute_f2210_l5_current_year_pct, compute_f2210_l7_net_tax_after_wh,
    compute_f2210_l8_prior_year_safe_harbor, compute_f2210_l9_required_annual_payment,
    compute_f2210_part1_no_penalty,
};
use t4a_tax_kernel::schedules_ace::{
    RentalSpecialAllowanceParams, SaltParamsKernel, SimplifiedHomeParamsKernel,
    compute_scha_medical_deduction, compute_scha_medical_floor, compute_scha_salt_worksheet,
    compute_schc_home_office_income_limit, compute_schc_simplified_home_office,
    compute_sche_special_allowance,
};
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
    f1116_ftc: Vec<F1116FtcCase>,
    f2555_feie: Vec<F2555FeieCase>,
    f8839_adoption: Vec<F8839AdoptionCase>,
    f461_ebl: Vec<F461EblCase>,
    f8829_home_office_simplified: Vec<F8829SimplifiedCase>,
    f2441_dependent_care: Vec<F2441DependentCareCase>,
    f8863_education: Vec<F8863EducationCase>,
    f8615_kiddie: Vec<F8615KiddieCase>,
    f2210_safe_harbor: Vec<F2210SafeHarborCase>,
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

#[derive(Debug, Deserialize)]
struct F1116FtcCase {
    wages: i64,
    foreign_ti: i64,
    foreign_tax: i64,
    worldwide_ti: i64,
    us_tax: i64,
    ratio_scaled: i64,
    limit: i64,
    credit: i64,
}

#[derive(Debug, Deserialize)]
struct F2555FeieCase {
    fei: i64,
    emp_provided: i64,
    housing_exp: i64,
    days: i64,
    l29b: i64,
    l30: i64,
    l32: i64,
    l33: i64,
    l36: i64,
    l40: i64,
    l42: i64,
    l43: i64,
}

#[derive(Debug, Deserialize)]
struct F8839AdoptionCase {
    magi: i64,
    expenses: i64,
    prior_claimed: i64,
    l6: i64,
    l10: i64,
    l11a: i64,
    l11b: i64,
    l14: i64,
}

#[derive(Debug, Deserialize)]
struct F461EblCase {
    status: String,
    net_biz_income: i64,
    l15: i64,
    l16: i64,
    ebl: i64,
    allowed_loss: i64,
}

#[derive(Debug, Deserialize)]
struct F8829SimplifiedCase {
    gross_receipts: i64,
    total_expenses: i64,
    sqft: i64,
    tentative_profit: i64,
    capped_sqft: i64,
    tentative_ded: i64,
    allowed_ded: i64,
}

#[derive(Debug, Deserialize)]
struct F2441DependentCareCase {
    status: String,
    qp_count: i64,
    expenses: i64,
    tp_earned: i64,
    sp_earned: i64,
    agi: i64,
    l3: i64,
    l6: i64,
    rate_pct: i64,
    l9a: i64,
    l10: i64,
    l11: i64,
}

#[derive(Debug, Deserialize)]
struct F8863EducationCase {
    status: String,
    credit_choice: String,
    magi: i64,
    qee: i64,
    under24_restricted: bool,
    l1: i64,
    l7: i64,
    l8: i64,
    l9: i64,
    l12: i64,
    l18: i64,
    l19: i64,
}

#[derive(Debug, Deserialize)]
struct F8615KiddieCase {
    earned: i64,
    unearned: i64,
    parent_status: String,
    parent_ti: i64,
    sibling_l5: i64,
    child_ti: i64,
    l5: i64,
    final_tax: i64,
    required: bool,
}

#[derive(Debug, Deserialize)]
struct F2210SafeHarborCase {
    status: String,
    wages: i64,
    withholding: i64,
    has_prior_12mo: bool,
    prior_tax: i64,
    prior_agi: i64,
    prior_zero_tax: bool,
    l4: i64,
    l5: i64,
    l6: i64,
    l7: i64,
    l8: i64,
    l9: i64,
    exempt: bool,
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

        let k_cap = compute_f1040_nonrefundable_credit_cap(case.l18, case.l21);
        assert_eq!(
            k_cap.tax_after_credits_cents, case.l22,
            "kernel f1040_balance[{idx}] l22 mismatch"
        );
        let k_settle = compute_f1040_settlement(case.l24, 0, case.l33, case.requested_apply);
        assert_eq!(
            k_settle.overpaid_cents, case.l34,
            "kernel f1040_balance[{idx}] l34 mismatch"
        );
        assert_eq!(
            k_settle.applied_to_estimated_tax_cents, case.l36,
            "kernel f1040_balance[{idx}] l36 mismatch"
        );
        assert_eq!(
            k_settle.refund_cents, case.l35a,
            "kernel f1040_balance[{idx}] l35a mismatch"
        );
        assert_eq!(
            k_settle.amount_owed_cents, case.l37,
            "kernel f1040_balance[{idx}] l37 mismatch"
        );
    }

    assert!(!vectors.sch_se.is_empty());
    let se_params = SeTaxParams {
        net_earnings_factor: normalize_rate(9235, 10_000),
        min_net_earnings_cents: 40_000,
        ss_wage_base_cents: 18_450_000,
        ss_rate: normalize_rate(124, 1_000),
        medicare_rate: normalize_rate(29, 1_000),
        deductible_fraction: normalize_rate(1, 2),
    };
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

        let k_se = compute_schse_person(case.net_profit, case.w2_ss_wages, se_params);
        let k_l13 =
            compute_schse_deductible_half(k_se.total_se_tax_l12_cents, normalize_rate(1, 2));
        assert_eq!(
            k_se.net_earnings_l4a_cents, case.l4a,
            "kernel sch_se[{idx}] l4a mismatch"
        );
        assert_eq!(
            k_se.ss_tax_l10_cents, case.l10,
            "kernel sch_se[{idx}] l10 mismatch"
        );
        assert_eq!(
            k_se.medicare_tax_l11_cents, case.l11,
            "kernel sch_se[{idx}] l11 mismatch"
        );
        assert_eq!(
            k_se.total_se_tax_l12_cents, case.l12,
            "kernel sch_se[{idx}] l12 mismatch"
        );
        assert_eq!(k_l13, case.l13, "kernel sch_se[{idx}] l13 mismatch");
    }

    assert!(!vectors.f8960_niit.is_empty());
    let niit_rate = normalize_rate(38, 1_000);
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

        let thr = match case.status.as_str() {
            "mfj" => 25_000_000,
            "mfs" => 12_500_000,
            _ => 20_000_000,
        };
        assert_eq!(
            compute_f8960_niit(case.nii, case.magi, thr, niit_rate),
            case.niit,
            "kernel f8960_niit[{idx}] niit mismatch"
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

        let k_col_b = compute_amendment_line(case.agi_a, case.agi_c);
        assert_eq!(k_col_b, case.agi_b, "kernel f1040x[{idx}] agi_b mismatch");
        let orig_tax = money_node(orig.graph(), "us.f1040.l24");
        let prior_overpay = (case.orig_withholding - orig_tax).max(0);
        let k_amend = compute_amendment_settlement(
            case.total_tax_c,
            case.orig_withholding + case.tax_paid_orig,
            prior_overpay,
            case.apply_est,
        );
        assert_eq!(
            k_amend.line19_available_cents, case.l19,
            "kernel f1040x[{idx}] l19 mismatch"
        );
        assert_eq!(
            k_amend.amount_you_owe_cents, case.owed,
            "kernel f1040x[{idx}] owed mismatch"
        );
        assert_eq!(
            k_amend.overpayment_cents, case.overpayment,
            "kernel f1040x[{idx}] overpayment mismatch"
        );
        assert_eq!(
            k_amend.refund_cents, case.refund,
            "kernel f1040x[{idx}] refund mismatch"
        );
        assert_eq!(
            k_amend.applied_to_estimated_tax_cents, case.applied_est,
            "kernel f1040x[{idx}] applied_est mismatch"
        );
    }

    assert!(!vectors.f8995_qbi.is_empty());
    let f8995_params = F8995Params {
        qbi_rate: normalize_rate(20, 100),
        active_qbi_min_threshold_cents: 100_000,
        active_qbi_min_deduction_cents: 40_000,
    };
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

        let active_qbi = if case.is_active { case.total_qbi } else { 0 };
        let k_qbi = compute_f8995_simplified(
            &[case.total_qbi],
            0,
            case.reit_ptp,
            0,
            case.taxable_before_qbi,
            case.qual_div,
            active_qbi,
            f8995_params,
        );
        assert_eq!(
            k_qbi.l5_cents, case.l5,
            "kernel f8995_qbi[{idx}] l5 mismatch"
        );
        assert_eq!(
            k_qbi.l9_cents, case.l9,
            "kernel f8995_qbi[{idx}] l9 mismatch"
        );
        assert_eq!(
            k_qbi.l14_cents, case.l14,
            "kernel f8995_qbi[{idx}] l14 mismatch"
        );
        assert_eq!(
            k_qbi.l15_cents, case.l15,
            "kernel f8995_qbi[{idx}] l15 mismatch"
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

        let (base_ex, start, bp, off) = match case.status.as_str() {
            "mfj" => (14_020_000, 100_000_000, 24_450_000, 489_000),
            "mfs" => (7_010_000, 50_000_000, 12_225_000, 244_500),
            _ => (9_010_000, 50_000_000, 24_450_000, 489_000),
        };
        let k_l5 = compute_amt_exemption(case.amti_raw, base_ex, start, normalize_rate(50, 100));
        let k_l7 = compute_amt_ordinary_tax(
            case.l6,
            AmtBracketParams {
                breakpoint_cents: bp,
                breakpoint_offset_cents: off,
                rate_26: normalize_rate(26, 100),
                rate_28: normalize_rate(28, 100),
            },
        );
        assert_eq!(k_l5, case.l5, "kernel f6251_amt[{idx}] l5 mismatch");
        assert_eq!(k_l7, case.l7, "kernel f6251_amt[{idx}] l7 mismatch");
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

        let pool = 875_000_i64;
        let alloc_sp = pool - case.alloc_tp;
        let k_lim_tp = compute_hsa_line6_allocated_limit(
            pool,
            pool,
            true,
            case.custom_split,
            case.alloc_tp,
            case.custom_split,
            true,
            true,
        );
        let k_lim_sp = compute_hsa_line6_allocated_limit(
            pool,
            pool,
            true,
            case.custom_split,
            alloc_sp,
            case.custom_split,
            true,
            true,
        );
        assert_eq!(
            k_lim_tp, case.limit_tp,
            "kernel f8889_hsa[{idx}] limit_tp mismatch"
        );
        assert_eq!(
            k_lim_sp, case.limit_sp,
            "kernel f8889_hsa[{idx}] limit_sp mismatch"
        );
        let k_tp = compute_hsa_contribution_summary(
            k_lim_tp,
            case.personal_tp,
            case.employer_tp,
            case.timely_tp,
        );
        let k_sp = compute_hsa_contribution_summary(
            k_lim_sp,
            case.personal_sp,
            case.employer_sp,
            case.timely_sp,
        );
        assert_eq!(
            k_tp.l13_deduction_cents, case.ded_tp,
            "kernel f8889_hsa[{idx}] ded_tp mismatch"
        );
        assert_eq!(
            k_sp.l13_deduction_cents, case.ded_sp,
            "kernel f8889_hsa[{idx}] ded_sp mismatch"
        );
        assert_eq!(
            k_tp.excess_contributions_cents, case.excess_tp,
            "kernel f8889_hsa[{idx}] excess_tp mismatch"
        );
        assert_eq!(
            k_sp.excess_contributions_cents, case.excess_sp,
            "kernel f8889_hsa[{idx}] excess_sp mismatch"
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

        let k_pr = compute_f8606_pro_rata(
            0,
            case.basis,
            0,
            case.year_end_value,
            case.distribution,
            case.conversion,
        );
        assert_eq!(
            k_pr.l12_nontaxable_distribution_cents + k_pr.l15a_taxable_distribution_cents,
            case.distribution,
            "kernel f8606_pro_rata[{idx}] distribution conservation mismatch"
        );
        assert_eq!(
            k_pr.l13_total_nontaxable_cents + k_pr.l14_remaining_basis_cents,
            k_pr.l3_total_basis_cents,
            "kernel f8606_pro_rata[{idx}] basis conservation mismatch"
        );
        // credits_retirement rounds Form 8606 Line 10 to 3 decimal places per IRS instructions,
        // while the legacy TY2025 golden vector uses 6 decimal places.
        if case.ratio_scaled % 1_000 == 0 {
            assert_eq!(
                k_pr.l12_nontaxable_distribution_cents, case.nontaxable,
                "kernel f8606_pro_rata[{idx}] nontaxable mismatch"
            );
            assert_eq!(
                k_pr.l15a_taxable_distribution_cents, case.taxable,
                "kernel f8606_pro_rata[{idx}] taxable mismatch"
            );
        }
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

        let tiers = match case.status.as_str() {
            "mfj" => [
                SaversTierKernel {
                    max_agi_cents: 4_850_000,
                    rate: normalize_rate(50, 100),
                },
                SaversTierKernel {
                    max_agi_cents: 5_250_000,
                    rate: normalize_rate(20, 100),
                },
                SaversTierKernel {
                    max_agi_cents: 8_050_000,
                    rate: normalize_rate(10, 100),
                },
            ],
            "hoh" => [
                SaversTierKernel {
                    max_agi_cents: 3_637_500,
                    rate: normalize_rate(50, 100),
                },
                SaversTierKernel {
                    max_agi_cents: 3_937_500,
                    rate: normalize_rate(20, 100),
                },
                SaversTierKernel {
                    max_agi_cents: 6_037_500,
                    rate: normalize_rate(10, 100),
                },
            ],
            _ => [
                SaversTierKernel {
                    max_agi_cents: 2_425_000,
                    rate: normalize_rate(50, 100),
                },
                SaversTierKernel {
                    max_agi_cents: 2_625_000,
                    rate: normalize_rate(20, 100),
                },
                SaversTierKernel {
                    max_agi_cents: 4_025_000,
                    rate: normalize_rate(10, 100),
                },
            ],
        };
        let q_tp = compute_f8880_person_contributions(
            true,
            case.contrib_tp,
            0,
            case.distributions_tp,
            200_000,
        );
        let q_sp = if case.status == "mfj" {
            compute_f8880_person_contributions(true, case.contrib_sp, 0, 0, 200_000)
        } else {
            0
        };
        let k_savers = compute_f8880_credit(q_tp, q_sp, case.wages, case.tax_limit, 0, &tiers);
        assert_eq!(
            k_savers.l10_tentative_cents, case.tentative,
            "kernel f8880_savers[{idx}] tentative mismatch"
        );
        assert_eq!(
            k_savers.l11_tax_limit_cents, case.tax_limit,
            "kernel f8880_savers[{idx}] tax_limit mismatch"
        );
        assert_eq!(
            k_savers.l12_credit_cents, case.credit,
            "kernel f8880_savers[{idx}] credit mismatch"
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

        let is_mfs = case.status == "mfs";
        let k_salt = compute_scha_salt_worksheet(
            case.salt_paid,
            case.magi,
            SaltParamsKernel {
                cap_cents: 4_040_000,
                floor_cents: 1_000_000,
                phase_down_rate: normalize_rate(30, 100),
                threshold_cents: if is_mfs { 25_250_000 } else { 50_500_000 },
                mfs_divisor: 2,
                is_mfs,
            },
        );
        assert_eq!(
            k_salt.floored_cap_cents, case.l9,
            "kernel scha_salt[{idx}] l9 mismatch"
        );
        assert_eq!(
            k_salt.effective_cap_cents, case.cap,
            "kernel scha_salt[{idx}] cap mismatch"
        );
        assert_eq!(
            k_salt.allowed_salt_cents, case.allowed,
            "kernel scha_salt[{idx}] allowed mismatch"
        );
    }

    assert!(!vectors.scha_medical.is_empty());
    let med_floor_rate = normalize_rate(75, 1_000);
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

        assert_eq!(
            compute_scha_medical_floor(case.agi, med_floor_rate),
            case.floor,
            "kernel scha_medical[{idx}] floor mismatch"
        );
        assert_eq!(
            compute_scha_medical_deduction(case.expenses, case.agi, med_floor_rate),
            case.deduction,
            "kernel scha_medical[{idx}] deduction mismatch"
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

        let (max_allowance_cents, phaseout_ceiling_cents) =
            if case.status == "mfs" && case.mfs_apart {
                (1_250_000, 7_500_000)
            } else if case.status == "mfs" {
                (0, 0)
            } else {
                (2_500_000, 15_000_000)
            };
        let k_rent = compute_sche_special_allowance(
            case.net_loss,
            case.magi,
            RentalSpecialAllowanceParams {
                max_allowance_cents,
                phaseout_ceiling_cents,
                phaseout_rate: normalize_rate(50, 100),
            },
        );
        assert_eq!(
            k_rent.phased_cap_cents, case.cap,
            "kernel sche_rental_allowance[{idx}] cap mismatch"
        );
        assert_eq!(
            k_rent.special_allowance_cents, case.allowance,
            "kernel sche_rental_allowance[{idx}] allowance mismatch"
        );
    }

    // ---- Wave 2D spec-first IRS-rule golden vectors ----

    assert!(!vectors.f1116_ftc.is_empty());
    for (idx, case) in vectors.f1116_ftc.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text("single".into()));
        g.set_input_deferred("us.eic.opt_out", Value::Bool(true));
        g.set_input_deferred("us.f1116.elect_full_form", Value::Bool(true));
        g.set_input_deferred("us.w2.0.box1", Value::Money(Money::from_cents(case.wages)));
        g.set_input_deferred("us.f1116.passive.l3a_override", Value::Money(Money::ZERO));
        g.set_input_deferred("us.f1116.passive.l3b_override", Value::Money(Money::ZERO));
        g.set_input_deferred(
            "us.f1116.passive.gross_foreign_income",
            Value::Money(Money::from_cents(case.foreign_ti)),
        );
        g.set_input_deferred(
            "us.f1116.passive.tax_paid",
            Value::Money(Money::from_cents(case.foreign_tax)),
        );
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f1116.l18"),
            case.worldwide_ti,
            "f1116_ftc[{idx}] l18 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f1116.l20"),
            case.us_tax,
            "f1116_ftc[{idx}] l20 mismatch"
        );
        assert_eq!(
            g.get_value("us.f1116.passive.l19").as_rate(),
            Some(Rate::new(i128::from(case.ratio_scaled), 10_000)),
            "f1116_ftc[{idx}] l19 ratio mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f1116.passive.l21"),
            case.limit,
            "f1116_ftc[{idx}] l21 limit mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f1116.passive.l24"),
            case.credit,
            "f1116_ftc[{idx}] l24 credit mismatch"
        );

        let f1116_places = Phase3Params::load().f1116.ratio_places;
        let k_ratio = compute_f1116_income_ratio(case.foreign_ti, case.worldwide_ti, f1116_places);
        assert_eq!(
            Rate::new(k_ratio.num, k_ratio.den),
            Rate::new(i128::from(case.ratio_scaled), 10_000),
            "kernel f1116_ftc[{idx}] ratio mismatch"
        );
        let k_limit = compute_f1116_limitation_l21(case.us_tax, k_ratio);
        assert_eq!(
            k_limit, case.limit,
            "kernel f1116_ftc[{idx}] limit mismatch"
        );
        assert_eq!(
            compute_f1116_credit_l24(case.foreign_tax, k_limit),
            case.credit,
            "kernel f1116_ftc[{idx}] credit mismatch"
        );
    }

    assert!(!vectors.f2555_feie.is_empty());
    let f2555_p = &Phase7Params::load().f2555;
    let f2555_kp = F2555ParamsKernel {
        max_exclusion_cents: f2555_p.max_exclusion.cents(),
        tax_year_days: f2555_p.tax_year_days,
        housing_base_daily_cents: f2555_p.housing_base_daily.cents(),
        housing_base_annual_cents: f2555_p.housing_base_annual.cents(),
        housing_limit_daily_cents: f2555_p.housing_limit_daily.cents(),
        housing_limit_annual_cents: f2555_p.housing_limit_annual.cents(),
    };
    for (idx, case) in vectors.f2555_feie.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text("single".into()));
        g.set_input_deferred("us.f2555.elected", Value::Bool(true));
        g.set_input_deferred("us.f2555.qualifies_test", Value::Bool(true));
        g.set_input_deferred("us.f2555.l19", Value::Money(Money::from_cents(case.fei)));
        g.set_input_deferred("us.f2555.qualifying_days", Value::Integer(case.days));
        if case.emp_provided != case.fei {
            g.set_input_deferred(
                "us.f2555.l34",
                Value::Money(Money::from_cents(case.emp_provided)),
            );
        }
        if case.housing_exp > 0 {
            g.set_input_deferred("us.f2555.claiming_housing", Value::Bool(true));
            g.set_input_deferred(
                "us.f2555.l28",
                Value::Money(Money::from_cents(case.housing_exp)),
            );
        }
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f2555.l29b"),
            case.l29b,
            "f2555_feie[{idx}] l29b mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2555.l30"),
            case.l30,
            "f2555_feie[{idx}] l30 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2555.l32"),
            case.l32,
            "f2555_feie[{idx}] l32 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2555.l33"),
            case.l33,
            "f2555_feie[{idx}] l33 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2555.l36"),
            case.l36,
            "f2555_feie[{idx}] l36 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2555.l40"),
            case.l40,
            "f2555_feie[{idx}] l40 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2555.l42"),
            case.l42,
            "f2555_feie[{idx}] l42 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2555.l43"),
            case.l43,
            "f2555_feie[{idx}] l43 mismatch"
        );

        let k_f2555 = compute_f2555(
            F2555Input {
                elected: true,
                qualifies_test: true,
                qualifying_days_opt: Some(case.days),
                l19_cents: case.fei,
                l20a_cents: 0,
                l20b_cents: 0,
                l21a_cents: 0,
                l21b_cents: 0,
                l21c_cents: 0,
                l21d_cents: 0,
                l22g_cents: 0,
                l23_cents: 0,
                l25_cents: 0,
                claiming_housing: case.housing_exp > 0,
                l28_cents: case.housing_exp,
                l29b_override_cents: None,
                l34_override_cents: if case.emp_provided != case.fei {
                    Some(case.emp_provided)
                } else {
                    None
                },
                l44_cents: 0,
                l49_prior_carryover_cents: 0,
            },
            f2555_kp,
        );
        assert_eq!(
            k_f2555.l29b_cents, case.l29b,
            "kernel f2555_feie[{idx}] l29b"
        );
        assert_eq!(k_f2555.l30_cents, case.l30, "kernel f2555_feie[{idx}] l30");
        assert_eq!(k_f2555.l32_cents, case.l32, "kernel f2555_feie[{idx}] l32");
        assert_eq!(k_f2555.l33_cents, case.l33, "kernel f2555_feie[{idx}] l33");
        assert_eq!(k_f2555.l36_cents, case.l36, "kernel f2555_feie[{idx}] l36");
        assert_eq!(k_f2555.l40_cents, case.l40, "kernel f2555_feie[{idx}] l40");
        assert_eq!(k_f2555.l42_cents, case.l42, "kernel f2555_feie[{idx}] l42");
        assert_eq!(k_f2555.l43_cents, case.l43, "kernel f2555_feie[{idx}] l43");
    }

    assert!(!vectors.f8839_adoption.is_empty());
    let f8839_p = &Phase6Params::load().f8839;
    for (idx, case) in vectors.f8839_adoption.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text("single".into()));
        g.set_input_deferred("us.w2.0.box1", Value::Money(Money::from_cents(case.magi)));
        g.set_input_deferred(
            "us.f8839.child.0.qualified_expenses",
            Value::Money(Money::from_cents(case.expenses)),
        );
        if case.prior_claimed > 0 {
            g.set_input_deferred(
                "us.f8839.child.0.l3",
                Value::Money(Money::from_cents(case.prior_claimed)),
            );
        }
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f8839.child.0.l6"),
            case.l6,
            "f8839_adoption[{idx}] l6 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8839.child.0.l10"),
            case.l10,
            "f8839_adoption[{idx}] l10 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8839.child.0.l11a"),
            case.l11a,
            "f8839_adoption[{idx}] l11a mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8839.child.0.l11b"),
            case.l11b,
            "f8839_adoption[{idx}] l11b mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8839.l14"),
            case.l14,
            "f8839_adoption[{idx}] l14 mismatch"
        );

        let k_l4 = (f8839_p.max_credit_per_child.cents() - case.prior_claimed).max(0);
        let k_l5 = compute_f8839_child_l5_expenses(
            f8839_p.max_credit_per_child.cents(),
            case.prior_claimed,
            false,
            false,
            false,
            false,
            Some(case.expenses),
            0,
            0,
            0,
        );
        let k_l6 = k_l4.min(k_l5);
        let k_excess = compute_f8839_excess_magi(case.magi, f8839_p.magi_phaseout_start.cents());
        let k_rate = compute_f8839_phaseout_rate(k_excess, f8839_p.magi_phaseout_span.cents());
        let k_split = compute_f8839_child_credit_split(
            k_l6,
            k_rate,
            f8839_p.refundable_cap_per_child.cents(),
        );
        assert_eq!(k_l6, case.l6, "kernel f8839_adoption[{idx}] l6");
        assert_eq!(
            k_split.l10_reduction_cents, case.l10,
            "kernel f8839_adoption[{idx}] l10"
        );
        assert_eq!(
            k_split.l11a_after_phaseout_cents, case.l11a,
            "kernel f8839_adoption[{idx}] l11a"
        );
        assert_eq!(
            k_split.l11b_refundable_cents, case.l11b,
            "kernel f8839_adoption[{idx}] l11b"
        );
        assert_eq!(
            (k_split.l11a_after_phaseout_cents - k_split.l11b_refundable_cents).max(0),
            case.l14,
            "kernel f8839_adoption[{idx}] l14"
        );
    }

    assert!(!vectors.f461_ebl.is_empty());
    let f461_p = &Phase6Params::load().f461;
    for (idx, case) in vectors.f461_ebl.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text(case.status.clone()));
        g.set_input_deferred("us.schc.0.owner", Value::Text("taxpayer".into()));
        g.set_input_deferred(
            "us.schc.0.l31_override",
            Value::Money(Money::from_cents(case.net_biz_income)),
        );
        g.set_input_deferred("us.schc.0.is_qbi_eligible", Value::Bool(false));
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f461.l15"),
            case.l15,
            "f461_ebl[{idx}] l15 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f461.l16"),
            case.l16,
            "f461_ebl[{idx}] l16 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f461.excess_business_loss"),
            case.ebl,
            "f461_ebl[{idx}] ebl mismatch"
        );
        let k_l15 = compute_f461_threshold(
            case.status == "mfj",
            f461_p.ebl_threshold_mfj.cents(),
            f461_p.ebl_threshold_other.cents(),
        );
        let k_l16 = case.net_biz_income + k_l15;
        let k_ebl = compute_f461_excess_business_loss(k_l16);
        assert_eq!(k_l15, case.l15, "kernel f461_ebl[{idx}] l15");
        assert_eq!(k_l16, case.l16, "kernel f461_ebl[{idx}] l16");
        assert_eq!(k_ebl, case.ebl, "kernel f461_ebl[{idx}] ebl");
        if case.net_biz_income < 0 {
            assert_eq!(
                case.allowed_loss + k_ebl,
                -case.net_biz_income,
                "f461_ebl[{idx}] loss conservation mismatch"
            );
        }
    }

    assert!(!vectors.f8829_home_office_simplified.is_empty());
    let home_params = SimplifiedHomeParamsKernel {
        rate_per_sqft_cents: 500,
        max_sqft: 300,
        months_per_year: 12,
    };
    for (idx, case) in vectors.f8829_home_office_simplified.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text("single".into()));
        g.set_input_deferred("us.schc.0.owner", Value::Text("taxpayer".into()));
        g.set_input_deferred(
            "us.schc.0.gross_receipts",
            Value::Money(Money::from_cents(case.gross_receipts)),
        );
        g.set_input_deferred(
            "us.schc.0.total_expenses",
            Value::Money(Money::from_cents(case.total_expenses)),
        );
        g.set_input_deferred("us.schc.0.home.method", Value::Text("simplified".into()));
        g.set_input_deferred("us.schc.0.home.area_sqft", Value::Integer(case.sqft));
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.schc.0.l29"),
            case.tentative_profit,
            "f8829_home_office_simplified[{idx}] l29 mismatch"
        );
        assert_eq!(
            g.get_value("us.schc.0.l30.b").as_integer(),
            Some(case.capped_sqft),
            "f8829_home_office_simplified[{idx}] l30.b sqft mismatch"
        );
        assert_eq!(
            money_node(&g, "us.schc.0.ws.sm.l4"),
            case.tentative_ded,
            "f8829_home_office_simplified[{idx}] ws.sm.l4 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.schc.0.ws.sm.l5"),
            case.allowed_ded,
            "f8829_home_office_simplified[{idx}] ws.sm.l5 mismatch"
        );

        let k_home = compute_schc_simplified_home_office(
            case.tentative_profit,
            case.sqft,
            &[],
            0,
            normalize_rate(1, 1),
            home_params,
        );
        assert_eq!(
            k_home.l2_floor, case.capped_sqft,
            "kernel f8829_home_office_simplified[{idx}] l2_floor mismatch"
        );
        assert_eq!(
            k_home.l4_cents, case.tentative_ded,
            "kernel f8829_home_office_simplified[{idx}] l4 mismatch"
        );
        assert_eq!(
            k_home.l5_cents, case.allowed_ded,
            "kernel f8829_home_office_simplified[{idx}] l5 mismatch"
        );
        assert_eq!(
            compute_schc_home_office_income_limit(case.tentative_profit, case.tentative_ded),
            case.allowed_ded,
            "kernel f8829_home_office_simplified[{idx}] income limit mismatch"
        );
    }

    assert!(!vectors.f2441_dependent_care.is_empty());
    let f2441_p = &Phase2Params::load().dependent_care;
    let f2441_tier1: Vec<F2441RateRow> = f2441_p
        .tier1_table
        .iter()
        .map(|r| F2441RateRow {
            has_agi_cap: r.agi_up_to.is_some(),
            agi_up_to_cents: r.agi_up_to.map_or(0, Money::cents),
            rate: ExactRate {
                num: r.rate.numerator(),
                den: r.rate.denominator(),
            },
        })
        .collect();
    let f2441_mfj_t2: Vec<F2441RateRow> = f2441_p
        .mfj_tier2_table
        .iter()
        .map(|r| F2441RateRow {
            has_agi_cap: r.agi_up_to.is_some(),
            agi_up_to_cents: r.agi_up_to.map_or(0, Money::cents),
            rate: ExactRate {
                num: r.rate.numerator(),
                den: r.rate.denominator(),
            },
        })
        .collect();
    let f2441_other_t2: Vec<F2441RateRow> = f2441_p
        .other_tier2_table
        .iter()
        .map(|r| F2441RateRow {
            has_agi_cap: r.agi_up_to.is_some(),
            agi_up_to_cents: r.agi_up_to.map_or(0, Money::cents),
            rate: ExactRate {
                num: r.rate.numerator(),
                den: r.rate.denominator(),
            },
        })
        .collect();
    for (idx, case) in vectors.f2441_dependent_care.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text(case.status.clone()));
        g.set_input_deferred("us.eic.opt_out", Value::Bool(true));
        g.set_input_deferred(
            "us.dcare.qualifying_persons_count",
            Value::Integer(case.qp_count),
        );
        g.set_input_deferred(
            "us.dcare.expenses_paid_2026",
            Value::Money(Money::from_cents(case.expenses)),
        );
        g.set_input_deferred("us.w2.0.owner", Value::Text("taxpayer".into()));
        g.set_input_deferred(
            "us.w2.0.box1",
            Value::Money(Money::from_cents(case.tp_earned)),
        );
        let mut earned_total = case.tp_earned;
        if case.status == "mfj" {
            g.set_input_deferred("us.w2.1.owner", Value::Text("spouse".into()));
            g.set_input_deferred(
                "us.w2.1.box1",
                Value::Money(Money::from_cents(case.sp_earned)),
            );
            earned_total += case.sp_earned;
        }
        if case.agi > earned_total {
            g.set_input_deferred(
                "us.1099-int.0.box1",
                Value::Money(Money::from_cents(case.agi - earned_total)),
            );
        }
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f2441.l3"),
            case.l3,
            "f2441_dependent_care[{idx}] l3 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2441.l6"),
            case.l6,
            "f2441_dependent_care[{idx}] l6 mismatch"
        );
        assert_eq!(
            g.get_value("us.f2441.l8").as_rate(),
            Some(Rate::new(i128::from(case.rate_pct), 100)),
            "f2441_dependent_care[{idx}] l8 rate mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2441.l9a"),
            case.l9a,
            "f2441_dependent_care[{idx}] l9a mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2441.l10"),
            case.l10,
            "f2441_dependent_care[{idx}] l10 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2441.l11"),
            case.l11,
            "f2441_dependent_care[{idx}] l11 mismatch"
        );

        let k_l27 = compute_f2441_expense_limit(
            case.qp_count,
            f2441_p.expense_limit_one.cents(),
            f2441_p.expense_limit_two_or_more.cents(),
        );
        let k_l3 = compute_f2441_allowable_expenses(0, 0, 0, k_l27, case.expenses);
        let k_l6 = compute_f2441_earned_income_limit(
            case.status == "mfs",
            k_l3,
            case.tp_earned,
            if case.status == "mfj" {
                case.sp_earned
            } else {
                case.tp_earned
            },
        );
        let k_l8 = compute_f2441_rate(
            case.agi,
            case.status == "mfj",
            &f2441_tier1,
            &f2441_mfj_t2,
            &f2441_other_t2,
        );
        let k_l9a = compute_f2441_tentative_credit(k_l6, k_l8);
        let k_l11 = compute_f2441_credit_after_limit(k_l9a, case.l10);
        assert_eq!(k_l3, case.l3, "kernel f2441_dependent_care[{idx}] l3");
        assert_eq!(k_l6, case.l6, "kernel f2441_dependent_care[{idx}] l6");
        assert_eq!(
            Rate::new(k_l8.num, k_l8.den),
            Rate::new(i128::from(case.rate_pct), 100),
            "kernel f2441_dependent_care[{idx}] l8"
        );
        assert_eq!(k_l9a, case.l9a, "kernel f2441_dependent_care[{idx}] l9a");
        assert_eq!(k_l11, case.l11, "kernel f2441_dependent_care[{idx}] l11");
    }

    assert!(!vectors.f8863_education.is_empty());
    let f8863_p = &Phase2Params::load().education_credits;
    for (idx, case) in vectors.f8863_education.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text(case.status.clone()));
        g.set_input_deferred("us.eic.opt_out", Value::Bool(true));
        g.set_input_deferred("us.w2.0.box1", Value::Money(Money::from_cents(case.magi)));
        if case.under24_restricted {
            g.set_input_deferred("us.taxpayer.dob", Value::Date(Date::new(2005, 6, 15)));
            g.set_input_deferred("us.taxpayer.is_full_time_student", Value::Bool(true));
            g.set_input_deferred(
                "us.taxpayer.earned_income_under_half_support",
                Value::Bool(true),
            );
            g.set_input_deferred("us.taxpayer.parent_alive", Value::Bool(true));
        } else {
            g.set_input_deferred("us.taxpayer.dob", Value::Date(Date::new(1990, 6, 15)));
        }
        g.set_input_deferred("us.edu.filer_not_claimed_confirmed", Value::Bool(true));
        g.set_input_deferred("us.edu.residency_confirmed", Value::Bool(true));
        g.set_input_deferred("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        if case.status == "mfj" {
            g.set_input_deferred("us.spouse.ssn_valid_for_employment", Value::Bool(true));
        }
        g.set_input_deferred(
            "us.edu.student.0.qee_paid_2026",
            Value::Money(Money::from_cents(case.qee)),
        );
        g.set_input_deferred(
            "us.edu.student.0.credit_choice",
            Value::Text(case.credit_choice.clone()),
        );
        g.set_input_deferred("us.edu.student.0.aotc_prior_years", Value::Integer(0));
        g.set_input_deferred("us.edu.student.0.half_time_degree", Value::Bool(true));
        g.set_input_deferred(
            "us.edu.student.0.completed_4_years_before_2026",
            Value::Bool(false),
        );
        g.set_input_deferred("us.edu.student.0.felony_drug", Value::Bool(false));
        g.set_input_deferred(
            "us.edu.student.0.eligible_person_confirmed",
            Value::Bool(true),
        );
        g.set_input_deferred(
            "us.edu.student.0.tin_by_due_date_confirmed",
            Value::Bool(true),
        );
        g.set_input_deferred(
            "us.edu.student.0.institution_eligible_confirmed",
            Value::Bool(true),
        );
        g.set_input_deferred(
            "us.edu.student.0.form_1098t_requirement_confirmed",
            Value::Bool(true),
        );
        g.set_input_deferred("us.edu.student.0.aotc_ein_confirmed", Value::Bool(true));
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f8863.l1"),
            case.l1,
            "f8863_education[{idx}] l1 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8863.l7"),
            case.l7,
            "f8863_education[{idx}] l7 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8863.l8"),
            case.l8,
            "f8863_education[{idx}] l8 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8863.l9"),
            case.l9,
            "f8863_education[{idx}] l9 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8863.l12"),
            case.l12,
            "f8863_education[{idx}] l12 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8863.l18"),
            case.l18,
            "f8863_education[{idx}] l18 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8863.l19"),
            case.l19,
            "f8863_education[{idx}] l19 mismatch"
        );

        let fs = parse_status(&case.status);
        let (ceiling, range) = f8863_p
            .limits_for(fs)
            .map_or((0, 0), |(c, r)| (c.cents(), r.cents()));
        let headroom = compute_f8863_magi_headroom(ceiling, case.magi);
        let ratio = compute_f8863_phaseout_ratio(headroom, range);
        if case.credit_choice == "aotc" {
            let st = compute_f8863_student(
                case.qee,
                true,
                false,
                F8863AotcStudentParams {
                    max_expenses_cents: f8863_p.aotc_max_expenses.cents(),
                    full_rate_expenses_cents: f8863_p.aotc_full_rate_expenses.cents(),
                    second_tier_rate: ExactRate {
                        num: f8863_p.aotc_second_tier_rate.numerator(),
                        den: f8863_p.aotc_second_tier_rate.denominator(),
                    },
                },
            );
            let k_l7 = compute_f8863_allowable_aotc(st.l30_cents, ratio);
            let k_l8 = compute_f8863_refundable_aotc(
                k_l7,
                true,
                case.under24_restricted,
                ExactRate {
                    num: f8863_p.aotc_refundable_rate.numerator(),
                    den: f8863_p.aotc_refundable_rate.denominator(),
                },
            );
            let k_l9 = compute_f8863_nonrefundable_aotc(k_l7, k_l8);
            assert_eq!(st.l30_cents, case.l1, "kernel f8863_education[{idx}] l1");
            assert_eq!(k_l7, case.l7, "kernel f8863_education[{idx}] l7");
            assert_eq!(k_l8, case.l8, "kernel f8863_education[{idx}] l8");
            assert_eq!(k_l9, case.l9, "kernel f8863_education[{idx}] l9");
        } else {
            let k_l11 =
                compute_f8863_llc_capped_expenses(case.qee, f8863_p.llc_max_expenses.cents());
            let k_l12 = compute_f8863_llc_tentative(
                k_l11,
                ExactRate {
                    num: f8863_p.llc_rate.numerator(),
                    den: f8863_p.llc_rate.denominator(),
                },
            );
            assert_eq!(k_l12, case.l12, "kernel f8863_education[{idx}] l12");
        }
    }

    assert!(!vectors.f8615_kiddie.is_empty());
    let f8615_p = &Phase7Params::load().f8615;
    for (idx, case) in vectors.f8615_kiddie.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text("single".into()));
        g.set_input_deferred("us.taxpayer.dob", Value::Date(Date::new(2012, 6, 15)));
        g.set_input_deferred("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
        if case.earned > 0 {
            g.set_input_deferred("us.w2.0.box1", Value::Money(Money::from_cents(case.earned)));
        }
        g.set_input_deferred(
            "us.1099-int.0.box1",
            Value::Money(Money::from_cents(case.unearned)),
        );
        g.set_input_deferred(
            "us.f8615.parent_taxable_income",
            Value::Money(Money::from_cents(case.parent_ti)),
        );
        g.set_input_deferred(
            "us.f8615.parent_filing_status",
            Value::Text(case.parent_status.clone()),
        );
        if case.sibling_l5 > 0 {
            g.set_input_deferred(
                "us.f8615.sibling_line5_total",
                Value::Money(Money::from_cents(case.sibling_l5)),
            );
        }
        g.recompute_all();
        assert_eq!(
            g.get_value("us.f8615.required").as_bool(),
            Some(case.required),
            "f8615_kiddie[{idx}] required mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f1040.l15"),
            case.child_ti,
            "f8615_kiddie[{idx}] child_ti mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f8615.l5"),
            case.l5,
            "f8615_kiddie[{idx}] l5 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f1040.l16"),
            case.final_tax,
            "f8615_kiddie[{idx}] f1040.l16 mismatch"
        );
        if case.required {
            assert_eq!(
                money_node(&g, "us.f8615.l18"),
                case.final_tax,
                "f8615_kiddie[{idx}] f8615.l18 mismatch"
            );
            let k_p1 = compute_f8615_part1(
                case.unearned,
                false,
                0,
                case.child_ti,
                f8615_p.unearned_threshold.cents(),
                f8615_p.dep_min_std_deduction.cents(),
            );
            assert_eq!(k_p1.l5_cents, case.l5, "kernel f8615_kiddie[{idx}] l5");
        }
    }

    assert!(!vectors.f2210_safe_harbor.is_empty());
    let f2210_p = &Phase3Params::load().f2210;
    for (idx, case) in vectors.f2210_safe_harbor.iter().enumerate() {
        let mut g = template.clone();
        g.set_input_deferred("us.filing_status", Value::Text(case.status.clone()));
        g.set_input_deferred("us.eic.opt_out", Value::Bool(true));
        g.set_input_deferred("us.f2210.compute_regular_penalty", Value::Bool(true));
        g.set_input_deferred("us.w2.0.box1", Value::Money(Money::from_cents(case.wages)));
        g.set_input_deferred(
            "us.w2.0.box2",
            Value::Money(Money::from_cents(case.withholding)),
        );
        g.set_input_deferred(
            "us.prior.return_filed_12_months",
            Value::Bool(case.has_prior_12mo),
        );
        if case.has_prior_12mo {
            g.set_input_deferred(
                "us.prior.tax_2025",
                Value::Money(Money::from_cents(case.prior_tax)),
            );
            g.set_input_deferred(
                "us.prior.agi_2025",
                Value::Money(Money::from_cents(case.prior_agi)),
            );
        }
        g.set_input_deferred(
            "us.prior.no_tax_liability_2025",
            Value::Bool(case.prior_zero_tax),
        );
        g.recompute_all();
        assert_eq!(
            money_node(&g, "us.f2210.l4"),
            case.l4,
            "f2210_safe_harbor[{idx}] l4 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2210.l5"),
            case.l5,
            "f2210_safe_harbor[{idx}] l5 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2210.l6"),
            case.l6,
            "f2210_safe_harbor[{idx}] l6 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2210.l7"),
            case.l7,
            "f2210_safe_harbor[{idx}] l7 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2210.l8"),
            case.l8,
            "f2210_safe_harbor[{idx}] l8 mismatch"
        );
        assert_eq!(
            money_node(&g, "us.f2210.l9"),
            case.l9,
            "f2210_safe_harbor[{idx}] l9 mismatch"
        );
        let l17_sum = money_node(&g, "us.f2210.l17.a")
            + money_node(&g, "us.f2210.l17.b")
            + money_node(&g, "us.f2210.l17.c")
            + money_node(&g, "us.f2210.l17.d");
        let l19 = money_node(&g, "us.f2210.l19");
        assert_eq!(
            l17_sum == 0 && l19 == 0,
            case.exempt,
            "f2210_safe_harbor[{idx}] exempt mismatch (l17_sum={l17_sum}, l19={l19})"
        );

        let fs = parse_status(&case.status);
        let k_l5 = compute_f2210_l5_current_year_pct(
            case.l4,
            ExactRate {
                num: f2210_p.current_year_pct.numerator(),
                den: f2210_p.current_year_pct.denominator(),
            },
        );
        let k_l7 = compute_f2210_l7_net_tax_after_wh(case.l4, case.l6);
        let k_l8 = compute_f2210_l8_prior_year_safe_harbor(F2210PriorYearInput {
            prior_tax_present: case.has_prior_12mo,
            return_filed_12_months: case.has_prior_12mo,
            prior_tax_cents: case.prior_tax,
            prior_agi_cents: case.prior_agi,
            high_agi_threshold_cents: f2210_p.high_agi_threshold(fs).cents(),
            prior_year_pct: ExactRate {
                num: f2210_p.prior_year_pct.numerator(),
                den: f2210_p.prior_year_pct.denominator(),
            },
            prior_year_pct_high_agi: ExactRate {
                num: f2210_p.prior_year_pct_high_agi.numerator(),
                den: f2210_p.prior_year_pct_high_agi.denominator(),
            },
        });
        let k_l9 = compute_f2210_l9_required_annual_payment(
            k_l5,
            k_l8,
            case.has_prior_12mo,
            case.has_prior_12mo,
        );
        let k_exempt = compute_f2210_part1_no_penalty(
            case.l4,
            case.l6,
            k_l7,
            k_l9,
            f2210_p.min_balance_due.cents(),
            case.prior_zero_tax,
        );
        assert_eq!(k_l5, case.l5, "kernel f2210_safe_harbor[{idx}] l5");
        assert_eq!(k_l7, case.l7, "kernel f2210_safe_harbor[{idx}] l7");
        assert_eq!(k_l8, case.l8, "kernel f2210_safe_harbor[{idx}] l8");
        assert_eq!(k_l9, case.l9, "kernel f2210_safe_harbor[{idx}] l9");
        assert_eq!(
            k_exempt, case.exempt,
            "kernel f2210_safe_harbor[{idx}] exempt"
        );
    }
}
