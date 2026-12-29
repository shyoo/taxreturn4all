//! Golden cross-check verifying that Rust money, rounding, bracket, FIFO carryover,
//! Form 8959 Part V, QDCGT Worksheet, Social Security benefits, Capital Loss Carryover,
//! EITC, and OSTC implementations match the Lean 4 verified executable model
//! (`formal/lean/T4A/Vectors.lean`) bit-for-bit.

use serde::Deserialize;
use t4a_fed_2026::tax_computation::qdcgt_worksheet;
use t4a_graph::{Date, Graph, Value};
use t4a_model::{FilingStatus, InterviewRegistry};
use t4a_money::{Money, Rate};
use t4a_states_common::{
    Bracket, OstcRatioConfig, apply_fifo_carryover, eval_brackets, eval_proportional_ostc,
};

const LEAN_VECTORS_JSON: &str = include_str!("lean_vectors.json");

#[derive(Debug, Deserialize)]
struct LeanVectors {
    div_round_half_away: Vec<DivRoundCase>,
    round_dollars: Vec<RoundDollarsCase>,
    eval_brackets: Vec<BracketCase>,
    apply_fifo: Vec<FifoCase>,
    f8959_part5: Vec<F8959Part5Case>,
    qdcgt: Vec<QdcgtCase>,
    ss_benefits: Vec<SsBenefitsCase>,
    capital_carryover: Vec<CapitalCarryoverCase>,
    eitc: Vec<EitcCase>,
    ostc: Vec<OstcCase>,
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
    }

    let mut template = Graph::new();
    let mut interview = InterviewRegistry::new();
    t4a_fed_2026::register(&mut template, &mut interview).expect("register t4a_fed_2026");

    assert!(!vectors.f8959_part5.is_empty());
    for case in &vectors.f8959_part5 {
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
    }
}
