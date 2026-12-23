//! TY2026 FBAR (FinCEN Report 114), Schedule B Part III, and Form 8938 screen tests.
//! Spec: `research/specs/2026/us/fbar.md`. All accounts are synthetic.

use t4a_fed_2026::fbar::{Part, params, worksheet};
use t4a_fed_2026::register;
use t4a_graph::{Diagnostic, Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

fn d(n: i64) -> Money {
    Money::from_dollars(n)
}

fn graph(status: &str) -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    g.set_value("us.filing_status", Value::Enum(status.into()));
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1980-01-01".parse().unwrap()),
    );
    g.set_value("us.eic.opt_out", Value::Bool(true));
    g.set_value("us.foreign.taxpayer.is_us_person", Value::Bool(true));
    if matches!(status, "mfj" | "mfs") {
        g.set_value("us.foreign.spouse.is_us_person", Value::Bool(true));
    }
    g.set_value("us.f8938.has_other_assets", Value::Bool(false));
    g
}

fn account(
    g: &mut Graph,
    n: usize,
    owner: &str,
    interest: &str,
    country: (&str, &str),
    currency: &str,
    max: &str,
) {
    let set = |g: &mut Graph, field: &str, v: Value| {
        g.set_value(format!("us.foreign_account.{n}.{field}"), v);
    };
    set(g, "owner", Value::Enum(owner.into()));
    set(g, "interest", Value::Enum(interest.into()));
    set(g, "country", Value::Enum(country.0.into()));
    set(g, "country_code", Value::Enum(country.1.into()));
    set(g, "account_type", Value::Enum("bank".into()));
    set(g, "currency", Value::Enum(currency.into()));
    set(g, "max_value", Value::Money(max.parse().unwrap()));
}

fn blocking(g: &Graph) -> Vec<Diagnostic> {
    g.get_diagnostics()
        .into_iter()
        .filter(|x| matches!(x.severity, Severity::Error | Severity::Unsupported))
        .collect()
}

#[test]
fn usd_threshold_and_schedule_b_l7a_l7b_and_worksheet() {
    for (max, aggregate, required) in [
        ("9999.00", 9_999, false),
        ("10000.00", 10_000, false),
        ("10000.01", 10_001, true),
    ] {
        let mut g = graph("single");
        account(
            &mut g,
            0,
            "taxpayer",
            "financial_interest",
            ("Canada", "CA"),
            "USD",
            max,
        );
        g.recompute_all();

        assert_eq!(
            g.get_value("us.fbar.taxpayer.aggregate").as_money(),
            Some(d(aggregate))
        );
        assert_eq!(
            g.get_value("us.fbar.taxpayer.required").as_bool(),
            Some(required)
        );
        assert_eq!(g.get_value("us.schb.l7a.account").as_bool(), Some(true));
        assert_eq!(g.get_value("us.schb.l7a.fbar").as_bool(), Some(required));
        assert_eq!(
            g.get_value("us.schb.l7b").as_str(),
            required.then_some("Canada")
        );
        assert_eq!(g.get_value("us.schb.required").as_bool(), Some(true));
        assert!(blocking(&g).is_empty(), "{max}: {:?}", blocking(&g));

        let sheet = worksheet(&g);
        assert_eq!(sheet.calendar_year, 2026);
        assert_eq!(sheet.due_date, "2027-04-15");
        assert_eq!(sheet.extended_due_date, "2027-10-15");
        assert_eq!(sheet.filers.len(), 1);
        assert_eq!(sheet.filers[0].required, Some(required));
        assert_eq!(sheet.filers[0].accounts[0].part, Part::Separate);
    }
    assert_eq!(params().fbar.calendar_year, 2026);
}

#[test]
fn joint_spouses_and_signature_exception_and_form8938_screen() {
    let mut g = graph("mfj");
    account(
        &mut g,
        0,
        "joint",
        "financial_interest",
        ("United Kingdom", "GB"),
        "USD",
        "60000.00",
    );
    account(
        &mut g,
        1,
        "taxpayer",
        "signature_authority",
        ("Japan", "JP"),
        "USD",
        "50000.00",
    );
    g.set_value(
        "us.foreign_account.1.excepted.signature.listed_entity",
        Value::Bool(true),
    );
    g.recompute_all();

    // Exception removes the signature account from aggregate/Part IV; both spouses exceed $10k on joint.
    assert_eq!(
        g.get_value("us.fbar.taxpayer.aggregate").as_money(),
        Some(d(60_000))
    );
    assert_eq!(
        g.get_value("us.fbar.spouse.aggregate").as_money(),
        Some(d(60_000))
    );
    assert_eq!(
        g.get_value("us.fbar.taxpayer.required").as_bool(),
        Some(true)
    );
    assert_eq!(g.get_value("us.fbar.spouse.required").as_bool(), Some(true));
    assert_eq!(g.get_value("us.schb.l7b").as_str(), Some("United Kingdom"));
    // $60k is below the $100k MFJ U.S. Form 8938 threshold.
    assert_eq!(
        g.get_value("us.f8938.may_be_required").as_bool(),
        Some(false)
    );
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Unsupported
                && diag.ids == vec!["us.fbar.taxpayer.part3".to_string()])
    );

    // Over $100k MFJ threshold triggers Form 8938 screen Unsupported.
    g.set_value("us.foreign_account.0.max_value", Value::Money(d(120_000)));
    g.recompute_all();
    assert_eq!(
        g.get_value("us.f8938.may_be_required").as_bool(),
        Some(true)
    );
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Unsupported
                && diag.ids == vec!["us.f8938".to_string()])
    );
}

#[test]
fn non_usd_currency_emits_explicit_unsupported_pending_year_end_treasury_rates() {
    let mut g = graph("single");
    account(
        &mut g,
        0,
        "taxpayer",
        "financial_interest",
        ("Korea", "KR"),
        "Korea-Won",
        "30000000",
    );
    g.recompute_all();
    assert_eq!(g.get_value("us.fbar.taxpayer.required").as_bool(), None);
    assert!(g.get_diagnostics().iter().any(|diag| {
        diag.severity == Severity::Unsupported
            && diag
                .ids
                .contains(&"us.foreign_account.0.currency".to_string())
    }));
}
