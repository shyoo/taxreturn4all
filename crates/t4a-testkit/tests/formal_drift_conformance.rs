//! Executable drift-conformance suites tying formal proofs (Z3 & TLA+) directly to compiled
//! TY2025 and TY2026 Rust engines and live [`t4a_session::Session`] execution.

use std::collections::BTreeMap;

use serde::Deserialize;
use t4a_graph::{Severity, Value};
use t4a_model::FilingStatus;
use t4a_money::{Money, Rate};
use t4a_session::{
    AddDocumentRequest, AddGroupInstanceRequest, NewReturnRequest, RemoveDocumentRequest,
    RemoveGroupInstanceRequest, Session, SessionError, SetFactRequest,
};
use t4a_states_common::{Bracket, eval_brackets};

const BRACKET_VECTORS_JSON: &str = include_str!("../../../formal/z3/bracket_vectors.json");

#[derive(Debug, Deserialize)]
struct BracketVectorsFile {
    entries: Vec<VectorEntry>,
}

#[derive(Debug, Deserialize)]
struct VectorEntry {
    file: String,
    section: String,
    kind: String,
    rate_unit: String,
    status: String,
    brackets: Vec<VectorBracket>,
    cases: Vec<VectorCase>,
}

#[derive(Debug, Deserialize)]
struct VectorBracket {
    over: String,
    rate: String,
    #[serde(default)]
    base: Option<String>,
}

#[derive(Debug, Deserialize)]
struct VectorCase {
    taxable_dollars: i64,
    exact_cents: i64,
    rounded_dollars: i64,
}

fn parse_status(s: &str) -> FilingStatus {
    match s {
        "single" => FilingStatus::Single,
        "mfj" => FilingStatus::Mfj,
        "mfs" => FilingStatus::Mfs,
        "hoh" => FilingStatus::Hoh,
        "qss" => FilingStatus::Qss,
        other => panic!("unexpected status {other:?}"),
    }
}

macro_rules! map_status {
    ($crate_id:ident, $st:expr) => {
        match $st {
            FilingStatus::Single => $crate_id::FilingStatus::Single,
            FilingStatus::Mfj => $crate_id::FilingStatus::Mfj,
            FilingStatus::Mfs => $crate_id::FilingStatus::Mfs,
            FilingStatus::Hoh => $crate_id::FilingStatus::Hoh,
            FilingStatus::Qss => $crate_id::FilingStatus::Qss,
        }
    };
}

fn d(dollars: i64) -> Money {
    Money::from_dollars(dollars)
}

fn assert_within_cents(actual: Money, expected_cents: i64, max_diff_cents: i64, ctx: &str) {
    let diff = (actual.cents() - expected_cents).abs();
    assert!(
        diff <= max_diff_cents,
        "drift in {ctx}: actual={} ({}c), expected={}c (max diff {}c)",
        actual,
        actual.cents(),
        expected_cents,
        max_diff_cents
    );
}

#[test]
fn z3_bracket_vectors_match_rust_evaluators_without_drift() {
    let parsed: BracketVectorsFile =
        serde_json::from_str(BRACKET_VECTORS_JSON).expect("valid bracket_vectors.json");
    assert!(
        parsed.entries.len() >= 40,
        "expected >= 40 Z3 vector tables, got {}",
        parsed.entries.len()
    );

    let fed25 = t4a_fed_2025::Params::load();
    let fed26 = t4a_fed_2026::Params::load();
    let ca25 = t4a_ca_2025::Params::load();
    let ca26 = t4a_ca_2026::Params::load();
    let ny25 = t4a_ny_2025::Params::load();
    let ny26 = t4a_ny_2026::Params::load();

    for entry in &parsed.entries {
        assert!(!entry.cases.is_empty());

        // Check pure `t4a_states_common::eval_brackets` against Z3 on every non-base progressive & flat schedule.
        if !entry.brackets.iter().any(|b| b.base.is_some()) && entry.kind != "oh_schedule" {
            let common_brackets: Vec<Bracket> = entry
                .brackets
                .iter()
                .map(|b| Bracket {
                    over: d(b.over.parse().unwrap()),
                    rate: if entry.rate_unit == "decimal" {
                        Rate::decimal(&b.rate).unwrap()
                    } else {
                        Rate::percent(&b.rate).unwrap()
                    },
                })
                .collect();
            for c in &entry.cases {
                let actual = eval_brackets(d(c.taxable_dollars), &common_brackets);
                assert_within_cents(
                    actual,
                    c.exact_cents,
                    2,
                    &format!(
                        "{} [{}] {}.{} y={}",
                        entry.file, entry.section, entry.kind, entry.status, c.taxable_dollars
                    ),
                );
                let rem_cents = c.exact_cents.rem_euclid(100);
                let boundary_half = (48..=52).contains(&rem_cents);
                if boundary_half {
                    assert!(
                        (actual.round_dollars() - d(c.rounded_dollars)).abs()
                            <= Money::from_dollars(1),
                        "rounded dollar drift beyond half-cent straddle in {} {}.{} y={}",
                        entry.file,
                        entry.kind,
                        entry.status,
                        c.taxable_dollars
                    );
                } else {
                    assert_eq!(
                        actual.round_dollars(),
                        d(c.rounded_dollars),
                        "rounded dollar drift in {} {}.{} y={}",
                        entry.file,
                        entry.kind,
                        entry.status,
                        c.taxable_dollars
                    );
                }
            }
        }

        // Cross-check compiled year crate functions directly.
        match entry.file.as_str() {
            "crates/t4a-fed-2025/params.toml" => {
                let st = parse_status(&entry.status);
                let fed_st = map_status!(t4a_fed_2025, st);
                let brackets = fed25.tax_brackets.get(fed_st);
                for c in &entry.cases {
                    let actual = t4a_fed_2025::bracket_tax(brackets, d(c.taxable_dollars));
                    assert_within_cents(
                        actual,
                        c.exact_cents,
                        2,
                        &format!("fed25 {st:?} y={}", c.taxable_dollars),
                    );
                }
            }
            "crates/t4a-fed-2026/params.toml" => {
                let st = parse_status(&entry.status);
                let brackets = fed26.tax_brackets.get(st);
                assert_eq!(brackets.len(), entry.brackets.len());
                let std_ded = fed26.standard_deduction.basic(st);
                let fs_code = match st {
                    FilingStatus::Single => "single",
                    FilingStatus::Mfj => "mfj",
                    FilingStatus::Mfs => "mfs",
                    FilingStatus::Hoh => "hoh",
                    FilingStatus::Qss => "qss",
                };
                let marital = if matches!(st, FilingStatus::Mfj | FilingStatus::Mfs) {
                    "married"
                } else {
                    "unmarried"
                };
                let mut session = Session::new();
                session
                    .new_return(NewReturnRequest {
                        tax_year: 2026,
                        states: vec![],
                    })
                    .unwrap();
                for (id, val) in [
                    ("us.filing_status", serde_json::json!(fs_code)),
                    (
                        "us.taxpayer.marital_status_dec31",
                        serde_json::json!(marital),
                    ),
                    (
                        "us.taxpayer.dob",
                        serde_json::json!({ "date": "1985-06-15" }),
                    ),
                    ("us.eic.opt_out", serde_json::json!(true)),
                ] {
                    session
                        .set_fact(SetFactRequest {
                            id: id.into(),
                            value: Some(val),
                        })
                        .unwrap();
                }
                let mut doc_id: Option<String> = None;
                for c in &entry.cases {
                    let ti = d(c.taxable_dollars);
                    // Exercise live TY2026 Federal Session rate schedule for interior points >= $100,000
                    // (where 2026 Tax Table [$0..$100k] midpoint rounding does not apply).
                    if c.taxable_dollars == 0 || c.taxable_dollars >= 100_000 {
                        let wages = ti + std_ded;
                        if wages.is_zero() {
                            if let Some(id) = doc_id.take() {
                                session
                                    .remove_document(RemoveDocumentRequest { doc_id: id })
                                    .unwrap();
                            }
                        } else if let Some(ref id) = doc_id {
                            session
                                .update_document(
                                    id,
                                    BTreeMap::from([("1".into(), wages.to_string())]),
                                )
                                .unwrap();
                        } else {
                            session
                                .add_document(AddDocumentRequest {
                                    kind: "w2".into(),
                                    owner: "taxpayer".into(),
                                    boxes: BTreeMap::from([("1".into(), wages.to_string())]),
                                })
                                .unwrap();
                            doc_id = Some(session.get_documents().last().unwrap().id.clone());
                        }
                        assert_eq!(
                            session.graph().get_value("us.f1040.l15").as_money(),
                            Some(ti),
                            "unexpected taxable income setup in fed26 live check ({st:?})"
                        );
                        let live_tax = session
                            .graph()
                            .get_value("us.f1040.l16")
                            .as_money()
                            .unwrap();
                        assert_eq!(
                            live_tax,
                            d(c.rounded_dollars),
                            "live Session fed26 drift on {st:?} y={}",
                            c.taxable_dollars
                        );
                    }
                }
            }
            "crates/t4a-ca-2025/params.toml" => {
                let st = parse_status(&entry.status);
                let ca_st = map_status!(t4a_ca_2025, st);
                let brackets = ca25.tax_brackets.get(ca_st);
                for c in &entry.cases {
                    let raw = t4a_ca_2025::bracket_tax(brackets, d(c.taxable_dollars));
                    assert_within_cents(
                        raw,
                        c.exact_cents,
                        2,
                        &format!("ca25 bracket y={}", c.taxable_dollars),
                    );
                    if c.taxable_dollars == 0
                        || (d(c.taxable_dollars) > ca25.tax_table.use_table_below
                            && c.taxable_dollars <= 1_000_000)
                    {
                        assert_eq!(
                            t4a_ca_2025::california_tax(ca_st, d(c.taxable_dollars)),
                            d(c.rounded_dollars),
                            "ca25 california_tax drift {st:?} y={}",
                            c.taxable_dollars
                        );
                    }
                }
            }
            "crates/t4a-ca-2026/params.toml" => {
                let st = parse_status(&entry.status);
                let ca_st = map_status!(t4a_ca_2026, st);
                let brackets = ca26.tax_brackets.get(ca_st);
                for c in &entry.cases {
                    let raw = t4a_ca_2026::bracket_tax(brackets, d(c.taxable_dollars));
                    assert_within_cents(
                        raw,
                        c.exact_cents,
                        2,
                        &format!("ca26 bracket y={}", c.taxable_dollars),
                    );
                    if c.taxable_dollars <= 1_000_000 {
                        assert_eq!(
                            t4a_ca_2026::california_tax(ca_st, d(c.taxable_dollars)),
                            d(c.rounded_dollars),
                            "ca26 california_tax drift {st:?} y={}",
                            c.taxable_dollars
                        );
                    }
                }
            }
            "crates/t4a-ny-2025/params.toml" => {
                let st = parse_status(&entry.status);
                let ny_st = map_status!(t4a_ny_2025, st);
                let brackets = ny25.tax_brackets.get(ny_st);
                for c in &entry.cases {
                    let bt = t4a_ny_2025::bracket_tax(brackets, d(c.taxable_dollars));
                    assert_within_cents(
                        bt,
                        c.exact_cents,
                        2,
                        &format!("ny25 bracket_tax {st:?} y={}", c.taxable_dollars),
                    );
                    if c.taxable_dollars == 0
                        || (d(c.taxable_dollars) >= ny25.tax_table.taxable_income_limit
                            && d(c.taxable_dollars) <= ny25.tax_table.ny_agi_threshold)
                    {
                        assert_eq!(
                            t4a_ny_2025::nys_tax(ny_st, d(c.taxable_dollars), d(c.taxable_dollars)),
                            d(c.rounded_dollars),
                            "ny25 nys_tax drift {st:?} y={}",
                            c.taxable_dollars
                        );
                    }
                }
            }
            "crates/t4a-ny-2026/params.toml" => {
                let st = parse_status(&entry.status);
                let ny_st = map_status!(t4a_ny_2026, st);
                let brackets = ny26.tax_brackets.get(ny_st);
                for c in &entry.cases {
                    let bt = t4a_ny_2026::bracket_tax(brackets, d(c.taxable_dollars));
                    assert_within_cents(
                        bt,
                        c.exact_cents,
                        2,
                        &format!("ny26 bracket_tax {st:?} y={}", c.taxable_dollars),
                    );
                    if d(c.taxable_dollars) <= ny26.tax_table.ny_agi_threshold {
                        assert_eq!(
                            t4a_ny_2026::nys_tax(ny_st, d(c.taxable_dollars), d(c.taxable_dollars)),
                            d(c.rounded_dollars),
                            "ny26 nys_tax drift {st:?} y={}",
                            c.taxable_dollars
                        );
                    }
                }
            }
            _ => {}
        }
    }
}

#[test]
fn z3_structural_invariants_hold_on_live_ty2025_and_ty2026_engines() {
    // 1. Live TY2026 FIFO charitable carryover conservation & oldest-year-first ordering
    {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2026,
                states: vec![],
            })
            .unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            (
                "us.taxpayer.dob",
                serde_json::json!({ "date": "1980-03-01" }),
            ),
            ("us.eic.opt_out", serde_json::json!(true)),
            ("us.itemizes_deductions", serde_json::json!(true)),
            (
                "us.scha.charity.carryover.0.amount",
                serde_json::json!("15000.00"),
            ),
            ("us.scha.charity.carryover.0.year", serde_json::json!(2021)),
            (
                "us.scha.charity.carryover.0.category",
                serde_json::json!("cash_first"),
            ),
            (
                "us.scha.charity.carryover.1.amount",
                serde_json::json!("25000.00"),
            ),
            ("us.scha.charity.carryover.1.year", serde_json::json!(2023)),
            (
                "us.scha.charity.carryover.1.category",
                serde_json::json!("cash_first"),
            ),
            (
                "us.scha.charity.carryover.2.amount",
                serde_json::json!("20000.00"),
            ),
            ("us.scha.charity.carryover.2.year", serde_json::json!(2025)),
            (
                "us.scha.charity.carryover.2.category",
                serde_json::json!("cash_first"),
            ),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
        }
        // $50,000 AGI => 60% cash_first limit = $30,000 => consumes $15k (2021) + $15k (of $25k 2023), leaves $10k (2023) + $20k (2025)
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([("1".into(), "50000.00".into())]),
            })
            .unwrap();

        let g = session.graph();
        let years = [2021, 2022, 2023, 2024, 2025];
        let opening: Vec<Money> = years
            .iter()
            .map(|y| {
                g.get_value(&format!(
                    "us.scha.ws.charity_carryover.cash_first.{y}.opening"
                ))
                .as_money()
                .unwrap()
            })
            .collect();
        let absorbed: Vec<Money> = years
            .iter()
            .map(|y| {
                g.get_value(&format!(
                    "us.scha.ws.charity_carryover.cash_first.{y}.absorbed"
                ))
                .as_money()
                .unwrap()
            })
            .collect();
        let remaining: Vec<Money> = years
            .iter()
            .map(|y| {
                g.get_value(&format!(
                    "us.scha.ws.charity_carryover.cash_first.{y}.remaining"
                ))
                .as_money()
                .unwrap()
            })
            .collect();
        let avail_cap = g
            .get_value("us.scha.ws.charity_carryover.cash_first.avail_cap")
            .as_money()
            .unwrap();

        let sum_open: Money = opening.iter().copied().sum();
        let sum_abs: Money = absorbed.iter().copied().sum();
        let sum_rem: Money = remaining.iter().copied().sum();
        assert_eq!(sum_abs + sum_rem, sum_open, "FIFO conservation failed");
        assert_eq!(
            sum_abs,
            sum_open.min(avail_cap),
            "FIFO exact saturation failed"
        );
        for i in 0..years.len() {
            assert!(!absorbed[i].is_negative() && !remaining[i].is_negative());
            if remaining[i] > Money::ZERO {
                for (j, abs_j) in absorbed.iter().enumerate().skip(i + 1) {
                    assert_eq!(
                        *abs_j,
                        Money::ZERO,
                        "FIFO ordering violated between idx {i} and {j}"
                    );
                }
            }
        }
        assert_eq!(
            g.get_value("us.scha.ws.charity_carryover.cash_first.2021.expired")
                .as_money(),
            Some(remaining[0])
        );
        for (idx, y) in [2022, 2023, 2024, 2025].iter().enumerate() {
            assert_eq!(
                g.get_value(&format!(
                    "us.scha.ws.charity_carryover.cash_first.carryforward_2027.{y}"
                ))
                .as_money(),
                Some(remaining[idx + 1])
            );
        }
    }

    // 2 & 3. Nonrefundable credit cap + Federal withholding linearity across TY2025 and TY2026
    for tax_year in [2025, 2026] {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year,
                states: vec![],
            })
            .unwrap();
        session
            .add_group_instance(AddGroupInstanceRequest {
                group: "us.person".into(),
            })
            .unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            (
                "us.taxpayer.dob",
                serde_json::json!({ "date": "1986-04-12" }),
            ),
            (
                "us.taxpayer.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
            ("us.eic.opt_out", serde_json::json!(true)),
            (
                "us.person.0.dob",
                serde_json::json!({ "date": "2018-09-01" }),
            ),
            ("us.person.0.relationship", serde_json::json!("son")),
            (
                "us.person.0.months_lived_with_taxpayer",
                serde_json::json!(12),
            ),
            (
                "us.person.0.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
        }
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "45000.00".into()),
                    ("2".into(), "1000.00".into()),
                ]),
            })
            .unwrap();

        let l18 = session
            .graph()
            .get_value("us.f1040.l18")
            .as_money()
            .unwrap();
        let l21 = session
            .graph()
            .get_value("us.f1040.l21")
            .as_money()
            .unwrap();
        let l22 = session
            .graph()
            .get_value("us.f1040.l22")
            .as_money()
            .unwrap();
        assert!(
            l21 <= l18 && l22 >= Money::ZERO,
            "credit cap violated in TY{tax_year}"
        );
        assert_eq!(l22, (l18 - l21).non_negative());

        let refund_before = session
            .graph()
            .get_value("us.f1040.l35a")
            .as_money()
            .unwrap();
        let owed_before = session
            .graph()
            .get_value("us.f1040.l37")
            .as_money()
            .unwrap();
        assert!(
            refund_before.is_zero() || owed_before.is_zero(),
            "refund and owed both non-zero in TY{tax_year}"
        );
    }

    // Re-test withholding linearity cleanly with update_document / remove+add across TY2025 & TY2026
    for tax_year in [2025, 2026] {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year,
                states: vec![],
            })
            .unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            (
                "us.taxpayer.dob",
                serde_json::json!({ "date": "1986-04-12" }),
            ),
            ("us.eic.opt_out", serde_json::json!(true)),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
        }
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "60000.00".into()),
                    ("2".into(), "1000.00".into()),
                ]),
            })
            .unwrap();
        let r0 = session
            .graph()
            .get_value("us.f1040.l35a")
            .as_money()
            .unwrap();
        let o0 = session
            .graph()
            .get_value("us.f1040.l37")
            .as_money()
            .unwrap();
        assert!(r0.is_zero() || o0.is_zero());

        session
            .remove_document(RemoveDocumentRequest {
                doc_id: "doc-0".into(),
            })
            .unwrap();
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "60000.00".into()),
                    ("2".into(), "7500.00".into()),
                ]),
            })
            .unwrap();
        let r1 = session
            .graph()
            .get_value("us.f1040.l35a")
            .as_money()
            .unwrap();
        let o1 = session
            .graph()
            .get_value("us.f1040.l37")
            .as_money()
            .unwrap();
        assert!(r1.is_zero() || o1.is_zero());
        assert_eq!(
            (r1 - o1) - (r0 - o0),
            d(6_500),
            "withholding linearity violated in TY{tax_year}"
        );
    }

    // 4. Multi-state W-2 Box 15 isolation on live TY2025 (ca + ny) and TY2026 (ca + ny + il + vt)
    for (tax_year, states) in [
        (2025u32, vec!["ca".to_string(), "ny".to_string()]),
        (
            2026u32,
            vec![
                "ca".to_string(),
                "ny".to_string(),
                "il".to_string(),
                "vt".to_string(),
            ],
        ),
    ] {
        let mut s = Session::new();
        s.new_return(NewReturnRequest { tax_year, states }).unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            (
                "us.taxpayer.dob",
                serde_json::json!({ "date": "1986-04-12" }),
            ),
            ("us.eic.opt_out", serde_json::json!(true)),
            ("ca.residency", serde_json::json!("full_year_resident")),
            ("ca.health_coverage.full_year", serde_json::json!(true)),
            ("ny.residency", serde_json::json!("full_year_resident")),
            ("ny.deduction_choice", serde_json::json!("standard")),
            ("ny.sales_use_tax", serde_json::json!("0")),
            ("ny.nyc.full_year_resident", serde_json::json!(false)),
            ("ny.yonkers.full_year_resident", serde_json::json!(false)),
        ] {
            if s.interview_registry().is_known_fact(s.graph(), id) {
                s.set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
            }
        }
        s.add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "75000.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "75000.00".into()),
                ("17".into(), "2100.00".into()),
            ]),
        })
        .unwrap();
        let ca_wh_before = s.graph().get_value("ca.f540.l71").as_money().unwrap();
        // Adding a NY W-2 must NOT perturb CA withholding `ca.f540.l71`!
        s.add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "40000.00".into()),
                ("15".into(), "NY".into()),
                ("16".into(), "40000.00".into()),
                ("17".into(), "1900.00".into()),
            ]),
        })
        .unwrap();
        assert_eq!(
            s.graph().get_value("ca.f540.l71").as_money(),
            Some(ca_wh_before),
            "W-2 Box 15 state isolation violated in TY{tax_year}"
        );
    }
}

#[derive(Clone, Copy)]
struct TraceRng(u64);

impl TraceRng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

#[test]
fn tla_session_safety_and_factgraph_invariants_hold_across_traces() {
    let run_trace = |tax_year: u32, states: Vec<String>| {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest { tax_year, states })
            .unwrap();
        let mut rng = TraceRng(0x5441_5834 ^ u64::from(tax_year));

        for step in 0..65usize {
            let op = rng.next() % 6;
            match op {
                0 => {
                    // Valid global facts
                    let choices = [
                        ("us.filing_status", serde_json::json!("single")),
                        (
                            "us.taxpayer.marital_status_dec31",
                            serde_json::json!("never_married"),
                        ),
                        (
                            "us.taxpayer.dob",
                            serde_json::json!({ "date": "1988-05-14" }),
                        ),
                        (
                            "us.taxpayer.ssn_valid_for_employment",
                            serde_json::json!(true),
                        ),
                        ("us.eic.opt_out", serde_json::json!(true)),
                    ];
                    let (id, val) = &choices[step % choices.len()];
                    session
                        .set_fact(SetFactRequest {
                            id: (*id).into(),
                            value: Some(val.clone()),
                        })
                        .unwrap();
                }
                1 => {
                    // Try writing a derived line and unknown fact -> must fail cleanly without mutating values
                    let before_summary = session.get_summary().unwrap();
                    let err_derived = session.set_fact(SetFactRequest {
                        id: "us.f1040.l11a".into(),
                        value: Some(serde_json::json!("100.00")),
                    });
                    assert!(matches!(err_derived, Err(SessionError::Graph(_))));
                    let err_unknown = session.set_fact(SetFactRequest {
                        id: "us.nonexistent_drift_probe".into(),
                        value: Some(serde_json::json!("100.00")),
                    });
                    assert!(matches!(err_unknown, Err(SessionError::UnknownFact(_))));
                    assert_eq!(session.get_summary().unwrap(), before_summary);
                }
                2 => {
                    // Add / mutate documents up to 3
                    if session.get_documents().len() < 3 {
                        let amt = 10_000 + (rng.next() % 50_000);
                        let wh = 500 + (rng.next() % 5_000);
                        session
                            .add_document(AddDocumentRequest {
                                kind: "w2".into(),
                                owner: "taxpayer".into(),
                                boxes: BTreeMap::from([
                                    ("1".into(), format!("{amt}.00")),
                                    ("2".into(), format!("{wh}.00")),
                                ]),
                            })
                            .unwrap();
                    } else if let Some(first) = session.get_documents().first().cloned() {
                        session
                            .remove_document(RemoveDocumentRequest { doc_id: first.id })
                            .unwrap();
                    }
                }
                3 => {
                    // Repeatable group lifecycle (TLA+ AddGroup / RemoveGroup / NoActiveOrphanFacts)
                    let counts = session.group_counts();
                    let current = counts.get("us.schc").copied().unwrap_or(0);
                    if current == 0 {
                        // Setting instance-owned fact before add must fail with RepeatGroup
                        let err = session.set_fact(SetFactRequest {
                            id: "us.schc.0.gross_receipts".into(),
                            value: Some(serde_json::json!("5000.00")),
                        });
                        assert!(matches!(err, Err(SessionError::RepeatGroup(_))));
                        session
                            .add_group_instance(AddGroupInstanceRequest {
                                group: "us.schc".into(),
                            })
                            .unwrap();
                    } else if current < 2 {
                        session
                            .set_fact(SetFactRequest {
                                id: format!("us.schc.{}.gross_receipts", current - 1),
                                value: Some(serde_json::json!(format!("{}.00", 1000 * (step + 1)))),
                            })
                            .unwrap();
                        session
                            .add_group_instance(AddGroupInstanceRequest {
                                group: "us.schc".into(),
                            })
                            .unwrap();
                    } else {
                        session
                            .remove_group_instance(RemoveGroupInstanceRequest {
                                group: "us.schc".into(),
                                index: 0,
                            })
                            .unwrap();
                    }
                }
                4 => {
                    // TLA+ SaveSnapshot / OpenSnapshot preserves state, summary, and diagnostics bit-for-bit
                    let saved = session.save_return_bytes(Some("trace-pw")).unwrap();
                    let mut reopened = Session::new();
                    reopened
                        .open_return_bytes(&saved, Some("trace-pw"))
                        .unwrap();
                    assert_eq!(
                        reopened.get_summary().unwrap(),
                        session.get_summary().unwrap()
                    );
                    assert_eq!(
                        reopened.get_diagnostics().unwrap(),
                        session.get_diagnostics().unwrap()
                    );
                }
                _ => {
                    // TLA+ ExportGateInvariant: any Error/Unsupported (or TY2026) blocks export_pdf_bytes
                    let diags = session.get_diagnostics().unwrap();
                    let has_blocker = diags
                        .iter()
                        .any(|d| matches!(d.severity, Severity::Error | Severity::Unsupported));
                    if has_blocker || tax_year == 2026 {
                        assert!(
                            session.export_pdf_bytes().is_err(),
                            "export must be blocked when blocker={has_blocker} tax_year={tax_year}"
                        );
                    }
                }
            }

            // Incremental vs cold graph parity check at every step (FactGraph.tla IncrementalEqualsCold)
            let saved_plain = session
                .save_return_bytes_with_protection(t4a_session::SaveProtection::PlaintextJson)
                .unwrap();
            let mut cold = Session::new();
            cold.open_return_bytes(&saved_plain, None).unwrap();
            assert_eq!(
                session.get_summary().unwrap(),
                cold.get_summary().unwrap(),
                "incremental vs cold summary drift at step {step} TY{tax_year}"
            );
            assert_eq!(
                session.graph().get_value("us.f1040.l15"),
                cold.graph().get_value("us.f1040.l15"),
                "incremental vs cold l15 drift at step {step} TY{tax_year}"
            );
            assert_eq!(
                session.get_diagnostics().unwrap(),
                cold.get_diagnostics().unwrap(),
                "incremental vs cold diagnostics drift at step {step} TY{tax_year}"
            );
        }

        // Verify RemoveAll clears repeat group facts with zero orphan leakage
        let remaining = session.group_counts().get("us.schc").copied().unwrap_or(0);
        for _ in 0..remaining {
            session
                .remove_group_instance(RemoveGroupInstanceRequest {
                    group: "us.schc".into(),
                    index: 0,
                })
                .unwrap();
        }
        assert_eq!(
            session.group_counts().get("us.schc").copied().unwrap_or(0),
            0
        );
        assert_eq!(
            session.graph().get_value("us.schc.0.gross_receipts"),
            &Value::Absent
        );
    };

    std::thread::scope(|scope| {
        let h1 = scope.spawn(|| run_trace(2025, vec!["ca".to_string()]));
        let h2 = scope.spawn(|| run_trace(2026, vec!["ny".to_string()]));
        h1.join().unwrap();
        h2.join().unwrap();
    });
}
