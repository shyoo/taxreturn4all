use std::collections::BTreeMap;

use t4a_graph::Severity;
use t4a_money::Money;
use t4a_session::{AddDocumentRequest, AmendInputs, NewReturnRequest, Session, SetFactRequest};

fn d(dollars: i64) -> Money {
    Money::from_dollars(dollars)
}

fn base_single_2025(wages: i64, withheld: i64) -> Session {
    let mut s = Session::new();
    s.new_return(NewReturnRequest {
        tax_year: 2025,
        states: vec!["ca".into()],
    })
    .unwrap();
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
        ("id.taxpayer.name.first", serde_json::json!("Jordan")),
        ("id.taxpayer.name.last", serde_json::json!("Taylor")),
        (
            "id.taxpayer.ssn",
            serde_json::json!("900-00-0001"), // pii-ok: synthetic test SSN
        ),
        ("id.address.street", serde_json::json!("100 Main St")),
        ("id.address.city", serde_json::json!("Sacramento")),
        ("id.address.state", serde_json::json!("CA")),
        ("id.address.zip", serde_json::json!("95814")),
        ("ca.residency", serde_json::json!("full_year_resident")),
        ("ca.health_coverage.full_year", serde_json::json!(true)),
    ] {
        s.set_fact(SetFactRequest {
            id: id.into(),
            value: Some(value),
        })
        .unwrap();
    }
    s.add_document(AddDocumentRequest {
        kind: "w2".into(),
        owner: "taxpayer".into(),
        boxes: BTreeMap::from([
            ("1".into(), format!("{wages}.00")),
            ("2".into(), format!("{withheld}.00")),
        ]),
    })
    .unwrap();
    s
}

fn find_line<'a>(view: &'a t4a_session::AmendReturnView, line: &str) -> &'a t4a_session::AmendLine {
    view.lines
        .iter()
        .find(|l| l.line == line)
        .unwrap_or_else(|| panic!("missing 1040-X line {line}"))
}

#[test]
fn worked_example_1_ira_deduction_refund_and_official_pdf_roundtrip() {
    let orig = base_single_2025(75_000, 8_000);
    let mut amended = base_single_2025(75_000, 8_000);
    amended
        .set_fact(SetFactRequest {
            id: "us.ira_contributions.taxpayer".into(),
            value: Some(serde_json::json!("7000.00")),
        })
        .unwrap();

    let inputs = AmendInputs {
        explanation: "Added $7,000 Traditional IRA contribution omitted from original Form 1040."
            .into(),
        ..Default::default()
    };

    let view = amended.compute_amendment(&orig, &inputs).unwrap();
    assert_eq!(view.tax_year, 2025);
    assert!(view.export_ready, "{:?}", view.export_blocked_reason);
    assert_eq!(view.tax_method, "Table.");

    let l1 = find_line(&view, "1");
    assert_eq!(l1.col_a, Some(d(75_000)));
    assert_eq!(l1.col_b, Some(d(-7_000)));
    assert_eq!(l1.col_c, d(68_000));

    let l5 = find_line(&view, "5");
    assert_eq!(l5.col_a, Some(d(59_250)));
    assert_eq!(l5.col_b, Some(d(-7_000)));
    assert_eq!(l5.col_c, d(52_250));

    let l6 = find_line(&view, "6");
    assert_eq!(l6.col_a, Some(d(7_955)));
    assert_eq!(l6.col_b, Some(d(-1_540)));
    assert_eq!(l6.col_c, d(6_415));

    let l11 = find_line(&view, "11");
    assert_eq!(l11.col_c, d(6_415));

    assert_eq!(find_line(&view, "12").col_c, d(8_000));
    assert_eq!(find_line(&view, "17").col_c, d(8_000));
    assert_eq!(find_line(&view, "18").col_c, d(45));
    assert_eq!(find_line(&view, "19").col_c, d(7_955));
    assert_eq!(view.amount_you_owe, d(0));
    assert_eq!(view.overpayment, d(1_540));
    assert_eq!(view.refund, d(1_540));
    assert_eq!(view.applied_to_estimated_tax, d(0));
    assert!(
        view.mailing_address
            .iter()
            .any(|l| l.contains("Ogden, UT 84201-0052"))
    );

    // Export official filled + flattened Form 1040-X PDF and inspect rendered text.
    let (pdf_bytes, resp) = amended.export_amendment_pdf_bytes(&orig, &inputs).unwrap();
    assert_eq!(resp.forms, vec!["f1040x"]);
    assert_eq!(resp.pages, 3); // 1 cover page + 2 official Form 1040-X pages

    let doc = lopdf::Document::load_mem(&pdf_bytes).unwrap();
    assert!(!doc.catalog().unwrap().has(b"AcroForm"));
    let p1_cover = doc.extract_text(&[1]).unwrap();
    let p2_text = doc.extract_text(&[2]).unwrap();
    let p3_text = doc.extract_text(&[3]).unwrap();
    assert!(p1_cover.contains("Ogden, UT 84201-0052"), "{p1_cover}");
    assert!(p2_text.contains("75000") && p2_text.contains("(7000)") && p2_text.contains("68000"));
    assert!(p2_text.contains("1540"));
    assert!(p3_text.contains("Traditional IRA contribution"));
}

#[test]
fn worked_example_2_omitted_income_and_negative_line_19_owe_tax() {
    // 2a: Omitted $10,000 1099-NEC income on $50,000 W-2 with $6,000 withheld
    let orig = base_single_2025(50_000, 6_000);
    let mut amended_nec = base_single_2025(50_000, 6_000);
    amended_nec
        .add_document(AddDocumentRequest {
            kind: "1099-nec".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("1".into(), "10000.00".into())]),
        })
        .unwrap();
    for (id, value) in [
        ("us.1099-nec.0.schc", serde_json::json!(true)),
        ("us.schc.0.gross_receipts", serde_json::json!("10000.00")),
    ] {
        let _ = amended_nec.add_group_instance(t4a_session::AddGroupInstanceRequest {
            group: "us.schc".into(),
        });
        amended_nec
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(value),
            })
            .unwrap();
    }

    let view_2a = amended_nec
        .compute_amendment(
            &orig,
            &AmendInputs {
                explanation: "Reported omitted $10,000 Form 1099-NEC consulting income.".into(),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(find_line(&view_2a, "18").col_c, d(2_125));
    assert_eq!(find_line(&view_2a, "19").col_c, d(3_875));
    let total_tax_c = find_line(&view_2a, "11").col_c;
    assert!(total_tax_c > d(3_875));
    assert_eq!(view_2a.amount_you_owe, total_tax_c - d(3_875));
    assert_eq!(view_2a.overpayment, Money::ZERO);

    // 2b: Explicit negative Line 19 (irs.i1040x.2025 p. 10) when corrected withholding is $1,500
    // after receiving original $2,125 refund: Line 19 = $1,500 - $2,125 = ($625); Line 20 = $3,875 + $625 = $4,500.
    let amended_wh = base_single_2025(50_000, 1_500);
    let view_2b = amended_wh
        .compute_amendment(
            &orig,
            &AmendInputs {
                explanation: "Corrected W-2 withholding from $6,000 to $1,500.".into(),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(find_line(&view_2b, "17").col_c, d(1_500));
    assert_eq!(find_line(&view_2b, "18").col_c, d(2_125));
    assert_eq!(find_line(&view_2b, "19").col_c, d(-625));
    assert_eq!(find_line(&view_2b, "11").col_c, d(3_875));
    assert_eq!(view_2b.amount_you_owe, d(4_500));
    assert_eq!(view_2b.overpayment, d(0));

    let (pdf_bytes, _) = amended_wh
        .export_amendment_pdf_bytes(
            &orig,
            &AmendInputs {
                explanation: "Corrected W-2 withholding from $6,000 to $1,500.".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let doc = lopdf::Document::load_mem(&pdf_bytes).unwrap();
    let p2_text = doc.extract_text(&[2]).unwrap();
    assert!(p2_text.contains("(625)"), "{p2_text}");
    assert!(p2_text.contains("4500"), "{p2_text}");
}

#[test]
fn worked_example_3_refund_est_split_and_overflow_and_ty2026_gate() {
    let orig = base_single_2025(75_000, 8_000);
    let mut amended = base_single_2025(75_000, 8_000);
    amended
        .set_fact(SetFactRequest {
            id: "us.ira_contributions.taxpayer".into(),
            value: Some(serde_json::json!("7000.00")),
        })
        .unwrap();

    let split_inputs = AmendInputs {
        apply_to_next_year_est: d(500),
        explanation: "Applied $500 of refund to 2026 estimated tax.".into(),
        ..Default::default()
    };
    let split = amended.compute_amendment(&orig, &split_inputs).unwrap();
    assert!(split.export_ready);
    assert_eq!(split.overpayment, d(1_540));
    assert_eq!(split.refund, d(1_040));
    assert_eq!(split.applied_to_estimated_tax, d(500));

    let overflow_inputs = AmendInputs {
        apply_to_next_year_est: d(2_000),
        explanation: "Invalid over-allocation.".into(),
        ..Default::default()
    };
    let overflow = amended.compute_amendment(&orig, &overflow_inputs).unwrap();
    assert!(!overflow.export_ready);
    assert!(
        overflow
            .diagnostics
            .iter()
            .any(|diag| diag.severity == Severity::Error)
    );
    assert!(
        amended
            .export_amendment_pdf_bytes(&orig, &overflow_inputs)
            .is_err()
    );

    // TY2026 computation works (incl. Line 2b non-itemizer charity), while PDF export is refused.
    let mut o26 = Session::new();
    o26.new_return(NewReturnRequest {
        tax_year: 2026,
        states: vec![],
    })
    .unwrap();
    let mut a26 = Session::new();
    a26.new_return(NewReturnRequest {
        tax_year: 2026,
        states: vec![],
    })
    .unwrap();
    for s in [&mut o26, &mut a26] {
        for (id, value) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("unmarried"),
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
            .unwrap();
        }
        s.add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "60000.00".into()),
                ("2".into(), "7000.00".into()),
            ]),
        })
        .unwrap();
    }
    a26.set_fact(SetFactRequest {
        id: "us.charity.non_itemizer_cash".into(),
        value: Some(serde_json::json!("1000.00")),
    })
    .unwrap();
    let inputs26 = AmendInputs {
        explanation: "Added $1,000 non-itemizer cash charity deduction for 2026.".into(),
        ..Default::default()
    };
    let view26 = a26.compute_amendment(&o26, &inputs26).unwrap();
    assert_eq!(view26.tax_year, 2026);
    assert_eq!(find_line(&view26, "2b").col_a, Some(d(0)));
    assert_eq!(find_line(&view26, "2b").col_c, d(1_000));
    assert!(!view26.export_ready);
    assert!(a26.export_amendment_pdf_bytes(&o26, &inputs26).is_err());
}
