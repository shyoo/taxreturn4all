use std::path::Path;
use t4a_ca_2025::California2025;
use t4a_graph::{Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::{Money, Rate};
use t4a_pdf::FieldMap;
use t4a_state::StateModule;

fn d(n: i64) -> Money {
    Money::from_dollars(n)
}

fn money(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap_or_default()
}

fn combined_fed_ca_graph(wages: i64, fed_wh: i64, ca_wh: i64, dob: &str) -> Graph {
    let mut g = Graph::new();
    t4a_fed_2025::register(&mut g, &mut InterviewRegistry::new()).unwrap();
    California2025.register_rules(&mut g).unwrap();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("never_married".into()),
    );
    g.set_value("us.taxpayer.dob", Value::Date(dob.parse().unwrap()));
    g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
    g.set_value("us.eic.opt_out", Value::Bool(true));
    g.set_value("ca.filing_status", Value::Enum("single".into()));
    g.set_value("ca.residency", Value::Text("full_year_resident".into()));
    g.set_value("ca.health_coverage.full_year", Value::Bool(true));
    g.set_value("ca.ftb3514.opt_out", Value::Bool(true));
    g.set_value("us.w2.0.box1", Value::Money(d(wages)));
    g.set_value("us.w2.0.box2", Value::Money(d(fed_wh)));
    g.set_value("us.w2.0.box15", Value::Text("CA".into()));
    g.set_value("us.w2.0.box17", Value::Money(d(ca_wh)));
    g
}

#[test]
fn scenario_cb3_ca_50pct_fed_agi_cap_noncash_and_carryover_ledger() {
    let mut g = combined_fed_ca_graph(96_000, 6_000, 6_500, "1989-07-12");

    // $4,000 U.S. Treasury bond interest: taxable federally, exempt in California.
    g.set_value("us.1099-int.0.box3", Value::Money(d(4_000)));
    g.set_value("us.scha.taxes.real_estate", Value::Money(d(3_500)));

    // Cash gift $55,000 (55% of $100,000 Federal AGI)
    g.set_value(
        "us.scha.charity.cash_first.0.amount",
        Value::Money(d(55_000)),
    );
    g.set_value(
        "us.scha.charity.cash_first.0.benefits",
        Value::Money(Money::ZERO),
    );
    g.set_value(
        "us.scha.charity.cash_first.0.is_eligible",
        Value::Bool(true),
    );
    g.set_value(
        "us.scha.charity.cash_first.0.has_acknowledgment",
        Value::Bool(true),
    );

    // Noncash Section A Row 0: Dining table & 6 chairs ($2,000 ordinary_first, <= 12 mos)
    g.set_value(
        "us.f8283.a.l1.0.donee",
        Value::Text("Bay Community Thrift".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.description",
        Value::Text("Dining table and 6 chairs, good used condition".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.date_contributed",
        Value::Date("2025-09-10".parse().unwrap()),
    );
    g.set_value(
        "us.f8283.a.l1.0.date_acquired",
        Value::Text("2025-02".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.acquisition_manner",
        Value::Enum("purchase".into()),
    );
    g.set_value("us.f8283.a.l1.0.basis", Value::Money(d(4_500)));
    g.set_value("us.f8283.a.l1.0.fmv", Value::Money(d(2_000)));
    g.set_value(
        "us.f8283.a.l1.0.fmv_method",
        Value::Enum("thrift_shop_value".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.category",
        Value::Enum("ordinary_first".into()),
    );
    g.set_value(
        "us.f8283.a.l1.0.is_clothing_or_household",
        Value::Bool(true),
    );
    g.set_value("us.f8283.a.l1.0.is_good_used_condition", Value::Bool(true));
    g.set_value("us.f8283.a.l1.0.acknowledgment", Value::Bool(true));

    // Prior-year 2023 cash_first carryover = $3,000 (same for Fed and CA)
    g.set_value("us.scha.charity.carryover.0.year", Value::Integer(2023));
    g.set_value(
        "us.scha.charity.carryover.0.category",
        Value::Enum("cash_first".into()),
    );
    g.set_value("us.scha.charity.carryover.0.amount", Value::Money(d(3_000)));
    g.set_value("ca.charity.carryover_same_as_federal", Value::Bool(true));

    g.recompute_all();

    // Federal assertions
    assert_eq!(g.get_value("us.f8283.required"), &Value::Bool(true));
    assert_eq!(money(&g, "us.f1040.l11b"), d(100_000));
    assert_eq!(money(&g, "us.scha.l11"), d(55_000));
    assert_eq!(money(&g, "us.scha.l12"), Money::ZERO);
    assert_eq!(money(&g, "us.scha.l13"), d(3_000));
    assert_eq!(money(&g, "us.scha.l14"), d(58_000));
    assert_eq!(money(&g, "us.scha.l17"), d(68_000));
    assert_eq!(
        money(&g, "us.scha.ws.charity_carryover.carryforward_2026.total"),
        d(2_000)
    );
    assert_eq!(money(&g, "us.f1040.l15"), d(32_000));
    assert_eq!(money(&g, "us.f1040.l16"), d(3_605));
    assert_eq!(money(&g, "us.f1040.l34"), d(2_395));

    // California Form 540 & Schedule CA assertions
    assert_eq!(money(&g, "ca.f540.l13"), d(100_000));
    assert_eq!(money(&g, "ca.f540.l14"), d(4_000));
    assert_eq!(money(&g, "ca.f540.l17"), d(96_000));

    assert_eq!(money(&g, "ca.schca.s2.l11.a"), d(55_000));
    assert_eq!(money(&g, "ca.schca.s2.l11.b"), d(5_000));
    assert_eq!(money(&g, "ca.schca.s2.l11.c"), Money::ZERO);

    assert_eq!(money(&g, "ca.schca.s2.l12.a"), Money::ZERO);
    assert_eq!(money(&g, "ca.schca.s2.l12.b"), Money::ZERO);
    assert_eq!(money(&g, "ca.schca.s2.l12.c"), Money::ZERO);

    assert_eq!(money(&g, "ca.schca.s2.l13.a"), d(3_000));
    assert_eq!(money(&g, "ca.schca.s2.l13.b"), d(3_000));
    assert_eq!(money(&g, "ca.schca.s2.l13.c"), Money::ZERO);

    assert_eq!(money(&g, "ca.schca.s2.l14.a"), d(58_000));
    assert_eq!(money(&g, "ca.schca.s2.l14.b"), d(8_000));
    assert_eq!(money(&g, "ca.schca.s2.l14.c"), Money::ZERO);
    assert_eq!(money(&g, "ca.schca.s2.l14"), d(50_000));

    assert_eq!(money(&g, "ca.schca.s2.l29"), d(53_500));
    assert_eq!(money(&g, "ca.schca.s2.l30"), d(53_500));
    assert_eq!(money(&g, "ca.f540.l19"), d(42_500));
    assert_eq!(money(&g, "ca.f540.l31"), d(1_085));
    assert_eq!(money(&g, "ca.f540.l32"), d(153));
    assert_eq!(money(&g, "ca.f540.l35"), d(932));
    assert_eq!(money(&g, "ca.f540.l64"), d(932));
    assert_eq!(money(&g, "ca.f540.l97"), d(5_568));

    assert_eq!(
        money(
            &g,
            "ca.schca.ws.charity_carryover.cash_first.carryforward_2026.2023"
        ),
        d(3_000)
    );
    assert_eq!(
        money(
            &g,
            "ca.schca.ws.charity_carryover.cash_first.carryforward_2026.2025"
        ),
        d(5_000)
    );
    assert_eq!(
        money(
            &g,
            "ca.schca.ws.charity_carryover.ordinary_first.carryforward_2026.2025"
        ),
        d(2_000)
    );
    assert_eq!(
        money(&g, "ca.schca.ws.charity_carryover.carryforward_2026.total"),
        d(10_000)
    );

    assert!(
        !g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                || (diag.severity == Severity::Unsupported
                    && diag.ids.as_slice() != ["ca.f540.l18"])
        }),
        "unexpected diagnostics: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn prior_year_ca_50pct_cap_creates_line13_col_c_addition_and_2020_expiration() {
    let mut g = combined_fed_ca_graph(100_000, 12_000, 5_000, "1985-03-10");
    g.set_value("us.scha.taxes.real_estate", Value::Money(d(5_000)));
    g.set_value(
        "us.scha.charity.cash_first.0.amount",
        Value::Money(d(20_000)),
    );
    g.set_value(
        "us.scha.charity.cash_first.0.benefits",
        Value::Money(Money::ZERO),
    );
    g.set_value(
        "us.scha.charity.cash_first.0.is_eligible",
        Value::Bool(true),
    );
    g.set_value(
        "us.scha.charity.cash_first.0.has_acknowledgment",
        Value::Bool(true),
    );
    // Federal carryover is $0 (already absorbed under 60% in TY2024), while CA has $5,000 from TY2024 + $40,000 from TY2020.
    g.set_value("ca.charity.carryover.0.year", Value::Integer(2024));
    g.set_value(
        "ca.charity.carryover.0.category",
        Value::Enum("cash_first".into()),
    );
    g.set_value("ca.charity.carryover.0.amount", Value::Money(d(5_000)));

    g.recompute_all();

    assert_eq!(money(&g, "us.scha.l11"), d(20_000));
    assert_eq!(money(&g, "us.scha.l13"), Money::ZERO);
    assert_eq!(money(&g, "us.scha.l14"), d(20_000));

    assert_eq!(money(&g, "ca.schca.s2.l11.a"), d(20_000));
    assert_eq!(money(&g, "ca.schca.s2.l11.b"), Money::ZERO);
    assert_eq!(money(&g, "ca.schca.s2.l11.c"), Money::ZERO);
    assert_eq!(money(&g, "ca.schca.s2.l13.a"), Money::ZERO);
    assert_eq!(money(&g, "ca.schca.s2.l13.b"), Money::ZERO);
    assert_eq!(money(&g, "ca.schca.s2.l13.c"), d(5_000));
    assert_eq!(money(&g, "ca.schca.s2.l14.a"), d(20_000));
    assert_eq!(money(&g, "ca.schca.s2.l14.b"), Money::ZERO);
    assert_eq!(money(&g, "ca.schca.s2.l14.c"), d(5_000));
    assert_eq!(money(&g, "ca.schca.s2.l14"), d(25_000));
    assert_eq!(
        money(&g, "ca.schca.ws.charity_carryover.carryforward_2026.total"),
        Money::ZERO
    );

    // Add a $35,000 TY2020 CA carryover: $30,000 capacity remains -> $30,000 absorbed from 2020, $5,000 of 2020 expires, $5,000 of 2024 carries forward!
    g.set_value("ca.charity.carryover.1.year", Value::Integer(2020));
    g.set_value(
        "ca.charity.carryover.1.category",
        Value::Enum("cash_first".into()),
    );
    g.set_value("ca.charity.carryover.1.amount", Value::Money(d(35_000)));
    g.recompute_all();

    assert_eq!(
        money(&g, "ca.schca.ws.charity_carryover.cash_first.2020.absorbed"),
        d(30_000)
    );
    assert_eq!(
        money(&g, "ca.schca.ws.charity_carryover.2020.expired"),
        d(5_000)
    );
    assert_eq!(money(&g, "ca.schca.s2.l13.c"), d(30_000));
    assert_eq!(money(&g, "ca.schca.s2.l14"), d(50_000));
    assert_eq!(
        money(&g, "ca.schca.ws.charity_carryover.carryforward_2026.total"),
        d(5_000)
    );
}

#[test]
fn form_540nr_proration_with_schedule_ca_charity_adjustment() {
    let mut g = Graph::new();
    t4a_fed_2025::register(&mut g, &mut InterviewRegistry::new()).unwrap();
    California2025.register_rules(&mut g).unwrap();

    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("never_married".into()),
    );
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1986-04-01".parse().unwrap()),
    );
    g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
    g.set_value("us.eic.opt_out", Value::Bool(true));

    g.set_value("ca.residency.status", Value::Text("nonresident".into()));
    g.set_value("ca.f540nr.domicile_state", Value::Text("NV".into()));
    g.set_value(
        "ca.f540nr.nonresident_full_year_state",
        Value::Text("NV".into()),
    );
    g.set_value("ca.f540nr.days_in_ca", Value::Integer(100));
    g.set_value("ca.f540nr.owned_ca_property", Value::Bool(false));
    g.set_value("ca.health_coverage.full_year", Value::Bool(true));
    g.set_value("ca.ftb3514.opt_out", Value::Bool(true));

    // $100,000 wages ($50,000 CA-source), $4,000 real estate tax, $55,000 cash charity.
    g.set_value("us.w2.0.box1", Value::Money(d(100_000)));
    g.set_value("us.w2.0.box2", Value::Money(d(8_000)));
    g.set_value("us.w2.0.box15", Value::Text("CA".into()));
    g.set_value("us.w2.0.box16", Value::Money(d(50_000)));
    g.set_value("us.w2.0.box17", Value::Money(d(2_500)));
    g.set_value("us.scha.taxes.real_estate", Value::Money(d(4_000)));
    g.set_value(
        "us.scha.charity.cash_first.0.amount",
        Value::Money(d(55_000)),
    );
    g.set_value(
        "us.scha.charity.cash_first.0.benefits",
        Value::Money(Money::ZERO),
    );
    g.set_value(
        "us.scha.charity.cash_first.0.is_eligible",
        Value::Bool(true),
    );
    g.set_value(
        "us.scha.charity.cash_first.0.has_acknowledgment",
        Value::Bool(true),
    );

    g.recompute_all();

    assert_eq!(money(&g, "us.scha.l14"), d(55_000));
    assert_eq!(money(&g, "ca.schcanr.s2.l11.a"), d(55_000));
    assert_eq!(money(&g, "ca.schcanr.s2.l11.b"), d(5_000));
    assert_eq!(money(&g, "ca.schcanr.s2.l14.a"), d(55_000));
    assert_eq!(money(&g, "ca.schcanr.s2.l14.b"), d(5_000));
    assert_eq!(money(&g, "ca.schcanr.s2.l14"), d(50_000));
    assert_eq!(money(&g, "ca.schcanr.s2.l17.a"), d(61_500)); // 2500 + 4000 + 55000
    assert_eq!(money(&g, "ca.schcanr.s2.l17.b"), d(7_500)); // 2500 SALT + 5000 charity
    assert_eq!(money(&g, "ca.schcanr.s2.l18"), d(54_000)); // 4000 + 50000
    assert_eq!(money(&g, "ca.schcanr.s2.l30"), d(54_000));
    assert_eq!(
        g.get_value("ca.schcanr.l3"),
        &Value::Rate(Rate::new(5000, 10_000))
    );
    assert_eq!(money(&g, "ca.schcanr.l4"), d(27_000));
    assert!(
        !g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Error
                || (diag.severity == Severity::Unsupported
                    && diag.ids.as_slice() != ["ca.f540.l18"])
        }),
        "unexpected diagnostics: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn ca_charity_boundaries_qcc_unconfirmed_carryover_and_field_maps() {
    // 1. CB4-C QCC emits Unsupported on ca.schca.s2.l12.b
    let mut qcc = combined_fed_ca_graph(100_000, 10_000, 5_000, "1985-03-10");
    qcc.set_value("us.f8283.b.l2.property_type", Value::Enum("b".into()));
    qcc.set_value("us.f8283.b.l3.0.appraised_fmv", Value::Money(d(45_000)));
    qcc.recompute_all();
    assert!(qcc.get_diagnostics().iter().any(|diag| {
        diag.severity == Severity::Unsupported && diag.ids.contains(&"ca.schca.s2.l12.b".into())
    }));

    // 2. Unconfirmed opening CA carryover when federal carryover > 0 emits Unsupported
    let mut unconf = combined_fed_ca_graph(100_000, 10_000, 5_000, "1985-03-10");
    unconf.set_value(
        "us.scha.charity.cash_first.0.amount",
        Value::Money(d(10_000)),
    );
    unconf.set_value(
        "us.scha.charity.cash_first.0.is_eligible",
        Value::Bool(true),
    );
    unconf.set_value(
        "us.scha.charity.cash_first.0.has_acknowledgment",
        Value::Bool(true),
    );
    unconf.set_value("us.scha.charity.carryover.0.year", Value::Integer(2023));
    unconf.set_value(
        "us.scha.charity.carryover.0.category",
        Value::Enum("cash_first".into()),
    );
    unconf.set_value("us.scha.charity.carryover.0.amount", Value::Money(d(2_000)));
    unconf.recompute_all();
    assert!(unconf.get_diagnostics().iter().any(|diag| {
        diag.severity == Severity::Unsupported
            && diag
                .ids
                .contains(&"ca.charity.carryover_same_as_federal".into())
    }));

    // 3. Special CA charity boundaries
    for id in [
        "ca.charity.college_access_credit_amount",
        "ca.charity.athletic_seating_rights",
        "ca.charity.rt_c_17275_4_disallowance",
        "ca.charity.pre2002_foundation_stock_diff",
        "ca.charity.qcc_carryover_expired_amount",
    ] {
        let mut g = combined_fed_ca_graph(100_000, 10_000, 5_000, "1985-03-10");
        g.set_value(id, Value::Money(d(500)));
        g.recompute_all();
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Unsupported && diag.ids.contains(&id.into())),
            "expected Unsupported for {id}"
        );
    }

    // 4. Validate schca.fields.toml against forms/official/2025/schca.pdf and check Side 6 Lines 11-14
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let schca_str = std::fs::read_to_string(root.join("forms/2025/schca.fields.toml")).unwrap();
    let schca_map = FieldMap::parse(&schca_str).unwrap();
    let schca_doc = lopdf::Document::load(root.join(&schca_map.pdf)).unwrap();
    schca_map.validate(&schca_doc).unwrap();
    for line in ["l11", "l12", "l13", "l14"] {
        for col in ["a", "b", "c"] {
            let expected = format!("ca.schca.s2.{line}.{col}");
            assert!(
                schca_map.fields.iter().any(|f| f.id == expected),
                "missing {expected} in schca.fields.toml"
            );
        }
    }

    // 5. Validate schcanr.fields.toml mapping (including 4075 -> ca.schcanr.s2.l14.a)
    let schcanr_str = std::fs::read_to_string(root.join("forms/2025/schcanr.fields.toml")).unwrap();
    let schcanr_map = FieldMap::parse(&schcanr_str).unwrap();
    assert!(
        schcanr_map
            .fields
            .iter()
            .any(|f| f.id == "ca.schcanr.s2.l14.a" && f.field == "540NR CA - 4075")
    );
    assert!(
        !schcanr_map
            .fields
            .iter()
            .any(|f| f.id == "ca.schcanr.s2.l14")
    );

    // 6. Validate f8283.fields.toml and schcanr.fields.toml against cached official blanks if present
    let f8283_str = std::fs::read_to_string(root.join("forms/2025/f8283.fields.toml")).unwrap();
    let f8283_map = FieldMap::parse(&f8283_str).unwrap();
    for (map, cache_name) in [
        (&f8283_map, "irs.f8283.2025.pdf"),
        (&schcanr_map, "ftb.blank.schcanr.2025.pdf"),
    ] {
        let local_cache = root.join("research/cache").join(cache_name);
        let env_cache = std::env::var_os("T4A_RESEARCH_CACHE")
            .map(std::path::PathBuf::from)
            .map(|dir| dir.join(cache_name));
        let pdf_path = if local_cache.exists() {
            Some(local_cache)
        } else {
            env_cache.filter(|p| p.exists())
        };
        if let Some(p) = pdf_path {
            let doc = lopdf::Document::load(p).unwrap();
            map.validate(&doc).unwrap();
        }
    }
}
