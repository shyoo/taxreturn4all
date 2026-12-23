use std::collections::BTreeMap;
use std::path::Path;
use std::str::FromStr;

use t4a_graph::{Date, Graph, Severity, Value};
use t4a_model::{InterviewRegistry, Scenario};
use t4a_money::{Money, Rate};

fn m(s: &str) -> Money {
    Money::from_str(s).unwrap()
}

fn d(s: &str) -> Date {
    Date::from_str(s).unwrap()
}

fn eval_graph(setup: impl FnOnce(&mut Graph)) -> Graph {
    static BASE_TEMPLATE: std::sync::OnceLock<(Graph, InterviewRegistry)> =
        std::sync::OnceLock::new();
    let (mut g, reg) = BASE_TEMPLATE
        .get_or_init(|| {
            let mut g = Graph::new();
            let mut reg = InterviewRegistry::new();
            g.register_batch(|graph| t4a_fed_2026::register(graph, &mut reg))
                .expect("register 2026 rules");
            (g, reg)
        })
        .clone();
    setup(&mut g);
    g.recompute_all();
    let derived = g.derived_defs();
    let input_keys: Vec<String> = g
        .values()
        .iter()
        .filter(|(k, v)| !v.is_absent() && !derived.contains_key(*k))
        .map(|(k, _)| k.clone())
        .collect();
    let unread = reg.unread_fact_errors(&g, input_keys.iter());
    assert!(
        unread.is_empty(),
        "unexpected unread fact errors: {unread:?}"
    );
    g
}

fn eval_scenario(rel_path: &str) -> Graph {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel_path);
    let scenario = Scenario::from_file(&path)
        .unwrap_or_else(|e| panic!("failed to load {}: {e}", path.display()));
    let facts = scenario.to_graph_facts();
    let g = eval_graph(|g| {
        for (k, v) in facts {
            g.set_value(&k, v);
        }
    });
    for (k, expected) in &scenario.expected {
        let actual = g.get_value(k);
        let ok = match &actual {
            Value::Money(v) => *v == m(expected),
            Value::Bool(b) => b.to_string() == *expected,
            Value::Integer(n) => n.to_string() == *expected,
            _ => actual.to_display_string().as_deref() == Some(expected.as_str()),
        };
        assert!(
            ok,
            "scenario {} line {k} mismatch: got {actual:?}, expected {expected:?}",
            scenario.meta.id
        );
    }
    let diags = g.get_diagnostics();
    assert!(
        !diags
            .iter()
            .any(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported)),
        "scenario {} emitted unexpected error/unsupported diagnostics: {diags:?}",
        scenario.meta.id
    );
    g
}

fn base_single_facts(g: &mut Graph, wages: &str) {
    for (k, v) in BTreeMap::from([
        ("us.filing_status", Value::Enum("single".into())),
        ("us.taxpayer.dob", Value::Date(d("1990-05-10"))),
        ("us.taxpayer.ssn_valid_for_employment", Value::Bool(true)),
        ("us.eic.opt_out", Value::Bool(true)),
        ("us.w2.0.owner", Value::Enum("taxpayer".into())),
        ("us.w2.0.box1", Value::Money(m(wages))),
    ]) {
        g.set_value(k, v);
    }
}

#[test]
fn scenarios_net_ptc_401_cliff_and_hawaii_monthly_match_oracle() {
    let g1 = eval_scenario("fixtures/synthetic/2026/fed-2026-f8962-net-ptc.toml");
    assert_eq!(
        g1.get_value("us.f8962.l7").as_rate(),
        Some(Rate::decimal("0.0844").unwrap())
    );
    assert_eq!(g1.get_value("us.f8962.l26").as_money(), Some(m("898")));

    let g2 = eval_scenario("fixtures/synthetic/2026/fed-2026-f8962-401-cliff-repay.toml");
    assert_eq!(g2.get_value("us.f8962.l27").as_money(), Some(m("4800")));
    assert_eq!(g2.get_value("us.f1040.l17").as_money(), Some(m("4800")));

    let g3 = eval_scenario("fixtures/synthetic/2026/fed-2026-f8962-hawaii-monthly.toml");
    assert_eq!(
        g3.get_value("us.f8962.l7").as_rate(),
        Some(Rate::decimal("0.0467").unwrap())
    );
    assert_eq!(g3.get_value("us.f8962.l26").as_money(), Some(m("228")));
}

#[test]
fn f8962_eligibility_boundaries_mfs_under_100_dependent_void_and_alaska() {
    // 1. MFS without exception must repay 100% APTC uncapped; with exception, eligible for PTC.
    let g_mfs = eval_graph(|g| {
        for (k, v) in [
            ("us.filing_status", Value::Enum("mfs".into())),
            ("us.taxpayer.dob", Value::Date(d("1989-02-01"))),
            ("us.w2.0.owner", Value::Enum("taxpayer".into())),
            ("us.w2.0.box1", Value::Money(m("39125"))),
            ("us.1095a.0.annual.a", Value::Money(m("6000"))),
            ("us.1095a.0.annual.b", Value::Money(m("6200"))),
            ("us.1095a.0.annual.c", Value::Money(m("2400"))),
        ] {
            g.set_value(k, v);
        }
    });
    assert_eq!(g_mfs.get_value("us.f8962.eligible").as_bool(), Some(false));
    assert_eq!(
        g_mfs.get_value("us.f8962.l24").as_money(),
        Some(Money::ZERO)
    );
    assert_eq!(g_mfs.get_value("us.f8962.l27").as_money(), Some(m("2400")));
    assert_eq!(g_mfs.get_value("us.sch2.l1a").as_money(), Some(m("2400")));

    let g_mfs_exc = eval_graph(|g| {
        for (k, v) in [
            ("us.filing_status", Value::Enum("mfs".into())),
            ("us.f8962.mfs_exception", Value::Bool(true)),
            ("us.taxpayer.dob", Value::Date(d("1989-02-01"))),
            ("us.w2.0.owner", Value::Enum("taxpayer".into())),
            ("us.w2.0.box1", Value::Money(m("39125"))),
            ("us.1095a.0.annual.a", Value::Money(m("6000"))),
            ("us.1095a.0.annual.b", Value::Money(m("6200"))),
            ("us.1095a.0.annual.c", Value::Money(m("2400"))),
        ] {
            g.set_value(k, v);
        }
    });
    assert_eq!(
        g_mfs_exc.get_value("us.f8962.eligible").as_bool(),
        Some(true)
    );
    assert_eq!(
        g_mfs_exc.get_value("us.f8962.l24").as_money(),
        Some(m("2898"))
    );
    assert_eq!(
        g_mfs_exc.get_value("us.f8962.l26").as_money(),
        Some(m("498"))
    );

    // 2. < 100% FPL ineligible in TY2026 unless estimated >= 100% exception AND APTC > 0.
    let g_low = eval_graph(|g| {
        base_single_facts(g, "12000");
        g.set_value("us.1095a.0.annual.a", Value::Money(m("5000")));
        g.set_value("us.1095a.0.annual.b", Value::Money(m("5200")));
        g.set_value("us.1095a.0.annual.c", Value::Money(m("4500")));
    });
    assert_eq!(g_low.get_value("us.f8962.l5").as_integer(), Some(76));
    assert_eq!(g_low.get_value("us.f8962.eligible").as_bool(), Some(false));
    assert_eq!(g_low.get_value("us.f8962.l27").as_money(), Some(m("4500")));

    // Same <100% with exception but $0 APTC stays ineligible per Caution on IRS Instructions p. 11.
    let g_low_no_aptc = eval_graph(|g| {
        base_single_facts(g, "12000");
        g.set_value("us.f8962.estimated_100_fpl_exception", Value::Bool(true));
        g.set_value("us.1095a.0.annual.a", Value::Money(m("5000")));
        g.set_value("us.1095a.0.annual.b", Value::Money(m("5200")));
        g.set_value("us.1095a.0.annual.c", Value::Money(Money::ZERO));
    });
    assert_eq!(
        g_low_no_aptc.get_value("us.f8962.eligible").as_bool(),
        Some(false)
    );
    assert_eq!(
        g_low_no_aptc.get_value("us.f8962.l24").as_money(),
        Some(Money::ZERO)
    );

    // With exception AND APTC > 0: uses below_133 figure 0.0210 (`12000 * 0.0210 = $252`).
    let g_low_exc = eval_graph(|g| {
        base_single_facts(g, "12000");
        g.set_value("us.f8962.estimated_100_fpl_exception", Value::Bool(true));
        g.set_value("us.1095a.0.annual.a", Value::Money(m("5000")));
        g.set_value("us.1095a.0.annual.b", Value::Money(m("5200")));
        g.set_value("us.1095a.0.annual.c", Value::Money(m("4500")));
    });
    assert_eq!(
        g_low_exc.get_value("us.f8962.eligible").as_bool(),
        Some(true)
    );
    assert_eq!(
        g_low_exc.get_value("us.f8962.l8a").as_money(),
        Some(m("252"))
    );
    assert_eq!(
        g_low_exc.get_value("us.f8962.l24").as_money(),
        Some(m("4948"))
    );
    assert_eq!(
        g_low_exc.get_value("us.f8962.l26").as_money(),
        Some(m("448"))
    );

    // 3. Alaska FPL table + VOID Form 1095-A exclusion.
    let g_ak_void = eval_graph(|g| {
        base_single_facts(g, "39100");
        g.set_value("us.f8962.state", Value::Enum("AK".into()));
        g.set_value("us.1095a.0.void", Value::Bool(true));
        g.set_value("us.1095a.0.annual.a", Value::Money(m("9999")));
        g.set_value("us.1095a.0.annual.b", Value::Money(m("9999")));
        g.set_value("us.1095a.0.annual.c", Value::Money(m("5000")));
        g.set_value("us.1095a.1.annual.a", Value::Money(m("8000")));
        g.set_value("us.1095a.1.annual.b", Value::Money(m("8200")));
        g.set_value("us.1095a.1.annual.c", Value::Money(m("5000")));
    });
    assert_eq!(
        g_ak_void.get_value("us.f8962.l4").as_money(),
        Some(m("19550"))
    );
    assert_eq!(g_ak_void.get_value("us.f8962.l5").as_integer(), Some(200));
    assert_eq!(
        g_ak_void.get_value("us.f8962.l25").as_money(),
        Some(m("5000"))
    );

    // 4. Claimed-as-dependent taxpayer is ineligible.
    let g_dep = eval_graph(|g| {
        base_single_facts(g, "25000");
        g.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
        g.set_value("us.1095a.0.annual.a", Value::Money(m("6000")));
        g.set_value("us.1095a.0.annual.b", Value::Money(m("6200")));
        g.set_value("us.1095a.0.annual.c", Value::Money(m("1000")));
    });
    assert_eq!(g_dep.get_value("us.f8962.eligible").as_bool(), Some(false));
    assert_eq!(g_dep.get_value("us.f8962.l27").as_money(), Some(m("1000")));
}

#[test]
fn f8962_emits_explicit_unsupported_for_out_of_scope_features() {
    for flag in [
        "us.f8962.shared_policy_allocation",
        "us.f8962.marriage_alt_calc",
        "us.f8962.non_lawfully_present_enrollee",
        "us.f8962.employer_mec_offer",
    ] {
        let g = eval_graph(|g| {
            base_single_facts(g, "39125");
            g.set_value("us.1095a.0.annual.a", Value::Money(m("6600")));
            g.set_value("us.1095a.0.annual.b", Value::Money(m("7200")));
            g.set_value("us.1095a.0.annual.c", Value::Money(m("3000")));
            g.set_value(flag, Value::Bool(true));
        });
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported && d.ids.contains(&flag.into())),
            "expected Unsupported diagnostic targeting {flag}, got {:?}",
            g.get_diagnostics()
        );
    }

    // W-2 Box 12 code FF + active Form 8962 emits Unsupported.
    let g_ff = eval_graph(|g| {
        base_single_facts(g, "39125");
        g.set_value("us.w2.0.box12a.code", Value::Text("FF".into()));
        g.set_value("us.w2.0.box12a.amount", Value::Money(m("2500")));
        g.set_value("us.1095a.0.annual.a", Value::Money(m("6600")));
        g.set_value("us.1095a.0.annual.b", Value::Money(m("7200")));
        g.set_value("us.1095a.0.annual.c", Value::Money(m("3000")));
    });
    assert!(
        g_ff.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported && d.message.contains("QSEHRA")),
        "expected QSEHRA Unsupported diagnostic"
    );
}
