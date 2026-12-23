use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use t4a_fed_2025::register;
use t4a_graph::{Date, Graph, Severity, Value};
use t4a_import::{
    CsvImportOptions, HoldingTerm, ImportError, WarningKind, extract_carryovers_from_file,
    import_1099b_csv, parse_csv, parse_money,
};
use t4a_model::InterviewRegistry;
use t4a_money::Money;
use t4a_session::{NewReturnRequest, SaveReturnRequest, Session, SetFactRequest};

static NEXT_TMP_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_file(name: &str) -> PathBuf {
    let n = NEXT_TMP_ID.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("t4a-import-test-{}-{n}-{name}", std::process::id()))
}

fn d(dollars: i64) -> Money {
    Money::from_dollars(dollars)
}

fn setup_fed_session(states: Vec<String>) -> Session {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states,
        })
        .unwrap();
    for (id, val) in [
        ("us.filing_status", serde_json::json!("single")),
        (
            "us.taxpayer.marital_status_dec31",
            serde_json::json!("never_married"),
        ),
        ("us.taxpayer.dob", serde_json::json!("1982-05-10")),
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
fn csv_edge_cases_quotes_crlf_negative_money_and_pii_stripping() {
    let csv = concat!(
        "\u{FEFF}Taxpayer Name,Account Number,Description,Date Acquired,Date Sold,Proceeds,Cost Basis,Wash Sale Loss Disallowed,Term,Covered\r\n", // pii-ok: synthetic column headers
        "\"Doe, Synthetic\",ACCT-123456,\"Widget \"\"A\"\", Common\",01/15/2025,11/01/2025,\"$5,000.00\",\"$6,200.00\",\"$300.00\",Short,Yes\r\n",
        "\"Doe, Synthetic\",ACCT-123456,\"Legacy Bond, Series B\",Various,2025-12-01,\"$2,000.00\",N/A,,Long,No\r\n",
        "\"Doe, Synthetic\",ACCT-123456,\"Uncategorized Lot\",2020-02-01,2025-07-01,\"$1,500.00\",\"$1,000.00\",,,Yes\r\n",
    );

    let res = import_1099b_csv(
        csv,
        CsvImportOptions {
            start_index: 0,
            wash_sale_reviewed: false,
        },
    )
    .unwrap();

    assert_eq!(
        res.stripped_pii_columns,
        vec!["Taxpayer Name", "Account Number"]
    );
    assert_eq!(res.lots.len(), 3);

    // Lot 0: complete with wash sale
    assert_eq!(
        res.lots[0].description.as_deref(),
        Some("Widget \"A\", Common")
    );
    assert_eq!(res.lots[0].date_acquired, Some(Date::new(2025, 1, 15)));
    assert_eq!(res.lots[0].date_sold, Some(Date::new(2025, 11, 1)));
    assert_eq!(res.lots[0].proceeds, Some(d(5_000)));
    assert_eq!(res.lots[0].cost_basis, Some(d(6_200)));
    assert_eq!(res.lots[0].wash_sale_disallowed, Some(d(300)));
    assert_eq!(res.lots[0].term, Some(HoldingTerm::Short));
    assert_eq!(res.lots[0].covered, Some(true));
    assert!(res.lots[0].records_complete);
    assert!(!res.lots[0].wash_sale_reviewed);

    // Lot 1: missing cost basis (`N/A`) & "Various" acquired date -> box1e & box1b omitted, never $0
    assert_eq!(res.lots[1].cost_basis, None);
    assert!(!res.facts.contains_key("us.1099-b.1.box1e"));
    assert!(!res.facts.contains_key("us.1099-b.1.box1b"));
    assert_eq!(res.lots[1].covered, Some(false));
    assert_eq!(res.facts.get("us.1099-b.1.box5"), Some(&Value::Bool(true)));
    assert!(!res.facts.contains_key("us.1099-b.1.box12"));
    assert!(!res.lots[1].records_complete);
    assert!(
        res.warnings
            .iter()
            .any(|w| w.kind == WarningKind::MissingBasis && w.lot_index == Some(1))
    );

    // Lot 2: missing term even though dates are 5 years apart -> never guessed!
    assert_eq!(res.lots[2].term, None);
    assert!(!res.facts.contains_key("us.1099-b.2.box2"));
    assert!(!res.lots[2].records_complete);
    assert!(
        res.warnings
            .iter()
            .any(|w| w.kind == WarningKind::MissingTerm && w.lot_index == Some(2))
    );

    // Negative parentheses money parsing works without floats
    assert_eq!(
        parse_money("($1,234.56)").unwrap(),
        Money::from_cents(-123_456)
    );
    assert_eq!(parse_money("(42.05)").unwrap(), Money::from_cents(-4_205));

    // Zero PII values leaked
    let serialized = serde_json::to_string(&res).unwrap();
    assert!(!serialized.contains("Doe, Synthetic"));
    assert!(!serialized.contains("ACCT-123456"));

    // Also test RFC-4180 multiline quoted cell directly
    let rows = parse_csv("Col1,Col2\n\"line1\nline2\",\"a,b\"\n").unwrap();
    assert_eq!(rows[1], vec!["line1\nline2", "a,b"]);
}

#[test]
fn imported_csv_lots_evaluate_cleanly_in_fed_2025_graph() {
    let csv = concat!(
        "Description,Date Acquired,Date Sold,Proceeds,Cost Basis,Term,Covered\n",
        "Index ETF,2025-01-10,2025-08-15,\"$6,000.00\",\"$4,500.00\",Short,Yes\n",
        "Tech Stock,2021-03-01,2025-09-20,\"$10,000.00\",\"$3,000.00\",Long,Yes\n",
        "Private Share,2019-05-05,2025-10-01,\"$4,000.00\",\"$2,500.00\",Long,No\n",
    );
    let imported = import_1099b_csv(
        csv,
        CsvImportOptions {
            start_index: 0,
            wash_sale_reviewed: true,
        },
    )
    .unwrap();

    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    for (id, val) in [
        ("us.filing_status", Value::Enum("single".into())),
        (
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        ),
        ("us.taxpayer.dob", Value::Date(Date::new(1985, 4, 1))),
        ("us.taxpayer.ssn_valid_for_employment", Value::Bool(true)),
        ("us.eic.opt_out", Value::Bool(true)),
        ("us.w2.0.box1", Value::Money(d(50_000))),
    ] {
        g.set_value(id, val);
    }
    for (k, v) in imported.facts {
        g.set_value(k, v);
    }
    g.recompute_all();

    assert_eq!(g.get_value("us.schd.l1a.h"), &Value::Money(d(1_500)));
    assert_eq!(g.get_value("us.schd.l8a.h"), &Value::Money(d(7_000)));
    assert_eq!(g.get_value("us.schd.l9.h"), &Value::Money(d(1_500)));
    assert_eq!(g.get_value("us.schd.l16"), &Value::Money(d(10_000)));
    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported)),
        "unexpected diagnostics: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn encrypted_prior_year_carryover_extraction_and_next_year_round_trip() {
    let path = temp_file("prior-2025.t4a");
    let passphrase = "test-passphrase-for-carryover-2025";

    // Build a rich TY2025 return in Session with:
    // 1. Capital loss carryover (W-2 $55,000, long-term capital loss -$12,000 -> -$3,000 allowed, $9,000 LT carryover)
    // 2. Charitable carryovers: 2020 = $4,000 (partially absorbed / partially expired!),
    //    2022 = $6,000 (surviving), 2024 = $5,000 (surviving), plus current 2025 gift = $30,000
    // 3. Rental property A passive loss carryforward under MAGI > $150k
    // 4. Form 4562 depreciable assets (GDS 27.5-yr building, GDS 5-yr equipment, Amortization)
    let mut session = setup_fed_session(vec![]);
    let facts: Vec<(&str, serde_json::Value)> = vec![
        ("us.w2.0.box1", serde_json::json!("160000")),
        ("us.w2.0.box2", serde_json::json!("28000")),
        // Capital loss: $12,000 LT loss on $160k wages -> -$3,000 allowed, $9,000 LT carryover
        ("us.1099-b.0.box1d", serde_json::json!("8000")),
        ("us.1099-b.0.box1e", serde_json::json!("20000")),
        ("us.1099-b.0.box2", serde_json::json!("long")),
        ("us.1099-b.0.box12", serde_json::json!(true)),
        ("us.1099-b.0.records_complete", serde_json::json!(true)),
        ("us.1099-b.0.wash_sale_reviewed", serde_json::json!(true)),
        // SALT + Mortgage + Charity (60% of ~$157k AGI = ~$94.2k; wait let's keep AGI lower or gift larger?
        // Actually let's set gift large enough to trigger carryover from 2025, or test 2020 expiration!
        // With AGI = $157,000: 60% cash limit = $94,200. Let's make 2025 cash gift = $92,200 -> avail_cap = $2,000!
        // Then 2020 $4,000 -> $2,000 absorbed + $2,000 EXPIRED! 2022 $6,000 survives! 2024 $5,000 survives!)
        ("us.scha.taxes.real_estate", serde_json::json!("10000")),
        (
            "us.scha.charity.cash_first.0.amount",
            serde_json::json!("92200"),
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
            serde_json::json!("4000"),
        ),
        ("us.scha.charity.carryover.1.year", serde_json::json!(2022)),
        (
            "us.scha.charity.carryover.1.category",
            serde_json::json!("cash_first"),
        ),
        (
            "us.scha.charity.carryover.1.amount",
            serde_json::json!("6000"),
        ),
        ("us.scha.charity.carryover.2.year", serde_json::json!(2024)),
        (
            "us.scha.charity.carryover.2.category",
            serde_json::json!("cash_first"),
        ),
        (
            "us.scha.charity.carryover.2.amount",
            serde_json::json!("5000"),
        ),
        // Rental property A with MAGI > $150k -> $0 special allowance -> full loss carried forward!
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
        (
            "us.rental.property.0.address.street",
            serde_json::json!("100 Oak Ln"),
        ),
        ("us.rental.property.0.l3", serde_json::json!("18000")),
        ("us.rental.property.0.l12", serde_json::json!("16000")),
        ("us.rental.property.0.l16", serde_json::json!("4000")),
        // Form 4562: GDS 27.5-yr building ($275,000 in July 2025 -> $3,751 depreciation) + 197 goodwill amort
        (
            "us.f4562.sche.0.gds.l19i.basis",
            serde_json::json!("275000"),
        ),
        (
            "us.f4562.sche.0.gds.l19i.placed_in_service_month",
            serde_json::json!(7),
        ),
        (
            "us.f4562.sche.0.amort.0.description",
            serde_json::json!("Loan origination fees"),
        ),
        (
            "us.f4562.sche.0.amort.0.start_date",
            serde_json::json!("2025-05-01"),
        ),
        ("us.f4562.sche.0.amort.0.cost", serde_json::json!("9000")),
        ("us.f4562.sche.0.amort.0.months", serde_json::json!(180)),
        (
            "us.f4562.sche.0.amort.0.current_year_months",
            serde_json::json!(8),
        ),
    ];
    for (id, val) in facts {
        session
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(val),
            })
            .unwrap();
    }

    session
        .save_return(SaveReturnRequest {
            path: path.display().to_string(),
            passphrase: Some(passphrase.into()),
        })
        .unwrap();

    // Missing passphrase -> PassphraseRequired
    let missing_pw_err = extract_carryovers_from_file(&path, None).unwrap_err();
    assert_eq!(missing_pw_err, ImportError::PassphraseRequired);

    // Wrong passphrase -> Session(Crypto(DecryptionFailed))
    let wrong_pw_err = extract_carryovers_from_file(&path, Some("wrong-pw")).unwrap_err();
    assert!(matches!(wrong_pw_err, ImportError::Session(_)));

    // Correct passphrase -> full bundle extracted
    let bundle = extract_carryovers_from_file(&path, Some(passphrase)).unwrap();
    let _ = std::fs::remove_file(&path);

    assert_eq!(bundle.source_tax_year, 2025);

    // 1. Capital loss carryover: -$12,000 total, -$3,000 allowed -> $9,000 LT carryover
    let cap = bundle.capital_loss.as_ref().expect("capital loss expected");
    assert_eq!(cap.schd_l15, d(-12_000));
    assert_eq!(cap.schd_l21, d(-3_000));
    assert_eq!(cap.short_term_carryover, Money::ZERO);
    assert_eq!(cap.long_term_carryover, d(9_000));
    assert_eq!(
        bundle.facts.get("us.capital_loss.prior.schd_l21"),
        Some(&Value::Money(d(-3_000)))
    );

    // 2. Schedule A charitable carryovers: 2020 expired ($2,000), 2022 ($6,000) & 2024 ($5,000) survive!
    assert_eq!(bundle.expired_charitable_2020, d(2_000));
    assert_eq!(bundle.charitable_carryovers.len(), 2);
    assert_eq!(bundle.charitable_carryovers[0].year, 2022);
    assert_eq!(bundle.charitable_carryovers[0].amount, d(6_000));
    assert_eq!(bundle.charitable_carryovers[1].year, 2024);
    assert_eq!(bundle.charitable_carryovers[1].amount, d(5_000));
    assert_eq!(
        bundle.facts.get("us.scha.charity.carryover.0.year"),
        Some(&Value::Integer(2022))
    );
    assert_eq!(
        bundle.facts.get("us.scha.charity.carryover.0.amount"),
        Some(&Value::Money(d(6_000)))
    );
    // 2020 must never be emitted into next-year facts
    assert!(!bundle.facts.values().any(|v| v == &Value::Integer(2020)));

    // 3. Rental passive unallowed loss carryforward:
    // Rents $18,000 - expenses ($16,000 + $4,000 + $4,584 dep + $400 amort = $24,984) -> loss $6,984
    // AGI $157k > $150k -> $0 allowed -> $6,984 unallowed carryforward
    assert_eq!(bundle.rental_passive_carryovers.len(), 1);
    assert_eq!(
        bundle.rental_passive_carryovers[0].unallowed_loss_carryforward,
        d(6_984)
    );
    assert_eq!(
        bundle
            .facts
            .get("us.rental.property.0.prior_unallowed_loss"),
        Some(&Value::Money(d(6_984)))
    );

    // 4. Form 4562 depreciable asset roll-forwards
    assert_eq!(bundle.depreciable_assets.len(), 2);
    let bldg = bundle
        .depreciable_assets
        .iter()
        .find(|a| a.asset_key == "gds.l19i")
        .expect("27.5-yr building asset");
    assert_eq!(bldg.cost_basis, d(275_000));
    assert_eq!(bldg.recovery_period, "27.5 yrs");
    assert_eq!(bldg.placed_in_service_date, "2025-07");
    assert_eq!(bldg.prior_depreciation_accumulated, d(4_584));

    let amort = bundle
        .depreciable_assets
        .iter()
        .find(|a| a.asset_key == "amort.0")
        .expect("amortization asset");
    assert_eq!(amort.description, "Loan origination fees");
    assert_eq!(amort.placed_in_service_date, "2025-05-01");
    assert_eq!(amort.cost_basis, d(9_000));
    assert_eq!(amort.recovery_period, "180 months");
    assert_eq!(amort.prior_depreciation_accumulated, d(400));

    // 5. Feed extracted carryover facts into a fresh return graph to prove end-to-end compatibility!
    let mut next_g = Graph::new();
    register(&mut next_g, &mut InterviewRegistry::new()).unwrap();
    for (id, val) in [
        ("us.filing_status", Value::Enum("single".into())),
        (
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        ),
        ("us.taxpayer.dob", Value::Date(Date::new(1982, 5, 10))),
        ("us.taxpayer.ssn_valid_for_employment", Value::Bool(true)),
        ("us.eic.opt_out", Value::Bool(true)),
        ("us.w2.0.box1", Value::Money(d(100_000))),
    ] {
        next_g.set_value(id, val);
    }
    let import_facts: BTreeMap<String, Value> = bundle.facts;
    for (k, v) in import_facts {
        next_g.set_value(k, v);
    }
    next_g.recompute_all();

    assert_eq!(next_g.get_value("us.schd.l14"), &Value::Money(d(-9_000)));
    assert_eq!(
        next_g.get_value("us.scha.ws.charity_carryover.cash_first.opening_total"),
        &Value::Money(d(11_000))
    );
    assert_eq!(next_g.get_value("us.f8582.l1c"), &Value::Money(d(6_984)));
}
