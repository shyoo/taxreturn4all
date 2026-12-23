use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use t4a_graph::Value;
use t4a_import::{CarryoverBundle, CsvImportResult};
use t4a_model::Scenario;
use t4a_money::Money;
use t4a_session::{NewReturnRequest, SaveReturnRequest, Session, SetFactRequest};

static NEXT_TMP: AtomicUsize = AtomicUsize::new(0);

fn tmp_path(name: &str) -> PathBuf {
    let n = NEXT_TMP.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("t4a-cli-import-{}-{n}-{name}", std::process::id()))
}

fn value_to_session_json(v: &Value) -> serde_json::Value {
    match v {
        Value::Bool(b) => serde_json::json!(b),
        Value::Integer(i) => serde_json::json!(i),
        Value::Money(m) => serde_json::json!(m.to_string()),
        Value::Rate(r) => serde_json::json!(r.to_string()),
        Value::Date(d) => serde_json::json!(d.to_string()),
        Value::Enum(s) | Value::Text(s) => serde_json::json!(s),
        Value::Absent => serde_json::Value::Null,
    }
}

fn base_session() -> Session {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
    for (id, val) in [
        ("us.filing_status", serde_json::json!("single")),
        (
            "us.taxpayer.marital_status_dec31",
            serde_json::json!("never_married"),
        ),
        ("us.taxpayer.dob", serde_json::json!("1984-07-04")),
        (
            "us.taxpayer.ssn_valid_for_employment",
            serde_json::json!(true),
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
}

#[test]
fn cli_import_csv_json_and_toml_and_feed_into_session() {
    let bin = env!("CARGO_BIN_EXE_t4a");
    let csv_path = tmp_path("brokerage.csv");
    let json_out = tmp_path("imported.json");
    let toml_out = tmp_path("imported.toml");

    let csv_body = concat!(
        "Account Number,Description,Date Acquired,Date Sold,Proceeds,Cost Basis,Term,Covered\n",
        "SYNTH-ACCT-01,\"Total Market ETF\",2025-02-01,2025-09-15,\"$4,000.00\",\"$3,200.00\",Short,Yes\n",
        "SYNTH-ACCT-01,\"Growth Fund\",2020-04-10,2025-10-20,\"$9,500.00\",\"$5,500.00\",Long,Yes\n",
    );
    std::fs::write(&csv_path, csv_body).unwrap();

    // 1. Run `t4a import-csv` -> JSON with `--start-index 2 --wash-sale-reviewed`
    let output = Command::new(bin)
        .args([
            "import-csv",
            &csv_path.display().to_string(),
            "--out",
            &json_out.display().to_string(),
            "--start-index",
            "2",
            "--wash-sale-reviewed",
        ])
        .output()
        .expect("run t4a import-csv json");
    assert!(
        output.status.success(),
        "import-csv json failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json_text = std::fs::read_to_string(&json_out).unwrap();
    assert!(!json_text.contains("SYNTH-ACCT-01"));
    let parsed: CsvImportResult = serde_json::from_str(&json_text).unwrap();
    assert_eq!(parsed.lots.len(), 2);
    assert_eq!(parsed.lots[0].index, 2);
    assert_eq!(parsed.lots[1].index, 3);
    assert_eq!(parsed.stripped_pii_columns, vec!["Account Number"]);
    assert!(parsed.facts.contains_key("us.1099-b.2.box1d"));
    assert!(parsed.facts.contains_key("us.1099-b.3.box1e"));

    // Feed imported CSV facts into Session and verify Schedule D / Form 1040 computation!
    let mut session = base_session();
    session
        .set_fact(SetFactRequest {
            id: "us.w2.0.box1".into(),
            value: Some(serde_json::json!("70000")),
        })
        .unwrap();
    for (fact_id, val) in &parsed.facts {
        session
            .set_fact(SetFactRequest {
                id: fact_id.clone(),
                value: Some(value_to_session_json(val)),
            })
            .unwrap();
    }

    assert_eq!(
        session.graph().get_value("us.schd.l1a.h"),
        &Value::Money(Money::from_dollars(800))
    );
    assert_eq!(
        session.graph().get_value("us.schd.l8a.h"),
        &Value::Money(Money::from_dollars(4_000))
    );
    assert_eq!(
        session.graph().get_value("us.schd.l16"),
        &Value::Money(Money::from_dollars(4_800))
    );
    assert_eq!(
        session.graph().get_value("us.f1040.l7a"),
        &Value::Money(Money::from_dollars(4_800))
    );
    let diags = session.get_diagnostics().unwrap();
    assert!(
        !diags.iter().any(|d| matches!(
            d.severity,
            t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
        )),
        "unexpected session diagnostics: {diags:?}"
    );

    // 2. Also test `--out <file.toml>` with a missing-basis row
    let csv_missing_basis = concat!(
        "Description,Date Sold,Proceeds,Cost Basis,Term,Covered\n",
        "Unknown Basis Shares,2025-11-05,\"$1,500.00\",,Long,No\n",
    );
    std::fs::write(&csv_path, csv_missing_basis).unwrap();
    let toml_cmd = Command::new(bin)
        .args([
            "import-csv",
            &csv_path.display().to_string(),
            "--out",
            &toml_out.display().to_string(),
        ])
        .output()
        .expect("run t4a import-csv toml");
    assert!(
        toml_cmd.status.success(),
        "import-csv toml failed: {}",
        String::from_utf8_lossy(&toml_cmd.stderr)
    );
    assert!(
        String::from_utf8_lossy(&toml_cmd.stderr).contains("MissingBasis"),
        "expected MissingBasis warning on stderr"
    );

    let scenario = Scenario::from_file(&toml_out).unwrap();
    let toml_facts = scenario.to_graph_facts();
    assert!(!toml_facts.contains_key("us.1099-b.0.box1e"));
    assert_eq!(
        toml_facts.get("us.1099-b.0.records_complete"),
        Some(&Value::Bool(false))
    );

    let _ = std::fs::remove_file(&csv_path);
    let _ = std::fs::remove_file(&json_out);
    let _ = std::fs::remove_file(&toml_out);
}

#[test]
fn cli_import_prior_encrypted_round_trip_into_session() {
    let bin = env!("CARGO_BIN_EXE_t4a");
    let t4a_path = tmp_path("prior.t4a");
    let out_json = tmp_path("carryovers.json");
    let pw = "cli-import-prior-pw";

    let mut prior = base_session();
    for (id, val) in [
        ("us.w2.0.box1", serde_json::json!("160000")),
        ("us.1099-b.0.box1d", serde_json::json!("2000")),
        ("us.1099-b.0.box1e", serde_json::json!("10000")),
        ("us.1099-b.0.box2", serde_json::json!("short")),
        ("us.1099-b.0.box12", serde_json::json!(true)),
        ("us.1099-b.0.records_complete", serde_json::json!(true)),
        ("us.1099-b.0.wash_sale_reviewed", serde_json::json!(true)),
        ("us.scha.taxes.real_estate", serde_json::json!("10000")),
        (
            "us.scha.charity.cash_first.0.amount",
            serde_json::json!("93000"),
        ),
        (
            "us.scha.charity.cash_first.0.benefits",
            serde_json::json!("0"),
        ),
        (
            "us.scha.charity.cash_first.0.is_eligible",
            serde_json::json!(true),
        ),
        (
            "us.scha.charity.cash_first.0.has_acknowledgment",
            serde_json::json!(true),
        ),
        ("us.scha.charity.carryover.0.year", serde_json::json!(2020)),
        (
            "us.scha.charity.carryover.0.category",
            serde_json::json!("cash_first"),
        ),
        (
            "us.scha.charity.carryover.0.amount",
            serde_json::json!("3000"),
        ),
        ("us.scha.charity.carryover.1.year", serde_json::json!(2023)),
        (
            "us.scha.charity.carryover.1.category",
            serde_json::json!("cash_first"),
        ),
        (
            "us.scha.charity.carryover.1.amount",
            serde_json::json!("4500"),
        ),
        ("us.rental.property.0.property_type", serde_json::json!(1)),
        (
            "us.rental.property.0.fair_rental_days",
            serde_json::json!(365),
        ),
        (
            "us.rental.property.0.personal_use_days",
            serde_json::json!(0),
        ),
        (
            "us.rental.property.0.active_participation",
            serde_json::json!(true),
        ),
        ("us.rental.property.0.l3", serde_json::json!("12000")),
        ("us.rental.property.0.l12", serde_json::json!("15000")),
        (
            "us.f4562.sche.0.gds.l19i.basis",
            serde_json::json!("275000"),
        ),
        (
            "us.f4562.sche.0.gds.l19i.placed_in_service_month",
            serde_json::json!(1),
        ),
    ] {
        prior
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(val),
            })
            .unwrap();
    }
    prior
        .save_return(SaveReturnRequest {
            path: t4a_path.display().to_string(),
            passphrase: Some(pw.into()),
        })
        .unwrap();

    // Without passphrase -> fails cleanly
    let no_pw = Command::new(bin)
        .args([
            "import-prior",
            &t4a_path.display().to_string(),
            "--out",
            &out_json.display().to_string(),
        ])
        .output()
        .unwrap();
    assert!(!no_pw.status.success());

    // With passphrase -> succeeds
    let ok = Command::new(bin)
        .args([
            "import-prior",
            &t4a_path.display().to_string(),
            "--out",
            &out_json.display().to_string(),
            "--passphrase",
            pw,
        ])
        .output()
        .unwrap();
    assert!(
        ok.status.success(),
        "import-prior failed: {}",
        String::from_utf8_lossy(&ok.stderr)
    );

    let bundle: CarryoverBundle =
        serde_json::from_str(&std::fs::read_to_string(&out_json).unwrap()).unwrap();
    assert_eq!(bundle.source_tax_year, 2025);
    assert_eq!(
        bundle.capital_loss.as_ref().unwrap().short_term_carryover,
        Money::from_dollars(5_000)
    );
    assert_eq!(bundle.charitable_carryovers.len(), 1);
    assert_eq!(bundle.charitable_carryovers[0].year, 2023);
    assert_eq!(
        bundle.charitable_carryovers[0].amount,
        Money::from_dollars(4_500)
    );
    assert_eq!(bundle.rental_passive_carryovers.len(), 1);
    assert_eq!(bundle.depreciable_assets.len(), 1);

    // Feed extracted carryover facts into a fresh Session
    let mut next_session = base_session();
    next_session
        .set_fact(SetFactRequest {
            id: "us.w2.0.box1".into(),
            value: Some(serde_json::json!("90000")),
        })
        .unwrap();
    for (fact_id, val) in &bundle.facts {
        next_session
            .set_fact(SetFactRequest {
                id: fact_id.clone(),
                value: Some(value_to_session_json(val)),
            })
            .unwrap();
    }
    assert_eq!(
        next_session.graph().get_value("us.schd.l6"),
        &Value::Money(Money::from_dollars(-5_000))
    );
    assert_eq!(
        next_session
            .graph()
            .get_value("us.scha.ws.charity_carryover.cash_first.opening_total"),
        &Value::Money(Money::from_dollars(4_500))
    );
    assert_eq!(
        next_session.graph().get_value("us.f8582.l1c"),
        &Value::Money(bundle.rental_passive_carryovers[0].unallowed_loss_carryforward)
    );

    let _ = std::fs::remove_file(&t4a_path);
    let _ = std::fs::remove_file(&out_json);
}

fn build_cli_synthetic_prior_pdf() -> Vec<u8> {
    let streams = [
        concat!(
            "BT /F1 8 Tf ",
            "1 0 0 1 36 760 Tm (Form 1040 Individual Income Tax Return) Tj ",
            "1 0 0 1 36 740 Tm (OMB No. 1545-0074 2024) Tj ",
            "1 0 0 1 430 10 Tm (Form 1040 \\(2024\\)) Tj ",
            "1 0 0 1 510 116 Tm (100000) Tj ",
            "1 0 0 1 510 80 Tm (14600) Tj ",
            "1 0 0 1 510 68 Tm (85400) Tj ",
            "ET",
        ),
        concat!(
            "BT /F1 8 Tf ",
            "1 0 0 1 36 760 Tm (Form 1040 \\(2024\\) Page 2 Amount from line 11 Total Tax) Tj ",
            "1 0 0 1 430 10 Tm (Form 1040 \\(2024\\)) Tj ",
            "1 0 0 1 510 650 Tm (12000) Tj ",
            "ET",
        ),
        concat!(
            "BT /F1 8 Tf ",
            "1 0 0 1 36 760 Tm (Schedule D \\(Form 1040\\) Capital Gains and Losses) Tj ",
            "1 0 0 1 36 740 Tm (OMB No. 1545-0074 2024) Tj ",
            "1 0 0 1 430 10 Tm (Schedule D \\(Form 1040\\) 2024) Tj ",
            "1 0 0 1 510 363 Tm (-5000) Tj ",
            "1 0 0 1 510 63 Tm (-7000) Tj ",
            "ET",
        ),
        concat!(
            "BT /F1 8 Tf ",
            "1 0 0 1 36 760 Tm (Schedule D \\(Form 1040\\) 2024 Page 2 Part III Combine lines 7 and 15) Tj ",
            "1 0 0 1 430 10 Tm (Schedule D \\(Form 1040\\) 2024) Tj ",
            "1 0 0 1 496 699 Tm (-12000) Tj ",
            "1 0 0 1 496 363 Tm (3000) Tj ",
            "ET",
        ),
    ];

    // Object IDs: 1 = Catalog, 2 = Pages, 3 = Font, 4..7 = Pages, 8..11 = Content streams
    let mut objects: Vec<Vec<u8>> = vec![
        b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec(),
        b"2 0 obj\n<< /Type /Pages /Kids [4 0 R 5 0 R 6 0 R 7 0 R] /Count 4 >>\nendobj\n".to_vec(),
        b"3 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_vec(),
    ];
    for i in 0..4 {
        let page_obj = i + 4;
        let stream_obj = i + 8;
        objects.push(
            format!(
                "{page_obj} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {stream_obj} 0 R >>\nendobj\n"
            )
            .into_bytes(),
        );
    }
    for (i, body) in streams.iter().enumerate() {
        let stream_obj = i + 8;
        objects.push(
            format!(
                "{stream_obj} 0 obj\n<< /Length {} >>\nstream\n{body}\nendstream\nendobj\n",
                body.len()
            )
            .into_bytes(),
        );
    }

    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for obj in &objects {
        offsets.push(pdf.len());
        pdf.extend_from_slice(obj);
    }
    let xref_offset = pdf.len();
    let count = objects.len() + 1;
    pdf.extend_from_slice(format!("xref\n0 {count}\n0000000000 65535 f \n").as_bytes());
    for off in offsets {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n")
            .as_bytes(),
    );
    pdf
}

#[test]
fn cli_import_prior_flattened_pdf_round_trip_into_session() {
    let bin = env!("CARGO_BIN_EXE_t4a");
    let pdf_path = tmp_path("prior-2024.pdf");
    let out_json = tmp_path("pdf-carryovers.json");
    std::fs::write(&pdf_path, build_cli_synthetic_prior_pdf()).unwrap();

    let output = Command::new(bin)
        .args([
            "import-prior",
            &pdf_path.display().to_string(),
            "--out",
            &out_json.display().to_string(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "import-prior pdf failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let bundle: CarryoverBundle =
        serde_json::from_str(&std::fs::read_to_string(&out_json).unwrap()).unwrap();
    assert_eq!(bundle.source_tax_year, 2024);
    let cap = bundle.capital_loss.as_ref().unwrap();
    assert_eq!(cap.short_term_carryover, Money::from_dollars(2_000));
    assert_eq!(cap.long_term_carryover, Money::from_dollars(7_000));

    let mut next_session = base_session();
    next_session
        .set_fact(SetFactRequest {
            id: "us.w2.0.box1".into(),
            value: Some(serde_json::json!("90000")),
        })
        .unwrap();
    for (fact_id, val) in &bundle.facts {
        next_session
            .set_fact(SetFactRequest {
                id: fact_id.clone(),
                value: Some(value_to_session_json(val)),
            })
            .unwrap();
    }
    assert_eq!(
        next_session.graph().get_value("us.schd.l6"),
        &Value::Money(Money::from_dollars(-2_000))
    );
    assert_eq!(
        next_session.graph().get_value("us.schd.l14"),
        &Value::Money(Money::from_dollars(-7_000))
    );

    let _ = std::fs::remove_file(&pdf_path);
    let _ = std::fs::remove_file(&out_json);
}
