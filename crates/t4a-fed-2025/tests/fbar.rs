//! FBAR (FinCEN Report 114) determination, Schedule B Part III and the Form 8938 screen.
//! Spec: research/specs/2025/us/fbar.md. Every account here is synthetic.
use t4a_fed_2025::fbar::{EXCEPTIONS, Part, params, worksheet};
use t4a_fed_2025::register;
use t4a_graph::{Diagnostic, Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::{Money, Rate};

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
    let marital = if matches!(status, "mfj" | "mfs") {
        "married"
    } else {
        "unmarried"
    };
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum(marital.into()),
    );
    g.set_value("us.foreign.taxpayer.is_us_person", Value::Bool(true));
    if matches!(status, "mfj" | "mfs") {
        g.set_value("us.foreign.spouse.is_us_person", Value::Bool(true));
    }
    g.set_value("us.f8938.has_other_assets", Value::Bool(false));
    g
}
fn set(g: &mut Graph, n: usize, field: &str, value: Value) {
    g.set_value(format!("us.foreign_account.{n}.{field}"), value);
}
/// A synthetic bank account located in `country`.
fn account(
    g: &mut Graph,
    n: usize,
    owner: &str,
    interest: &str,
    country: (&str, &str),
    currency: &str,
    max: &str,
) {
    set(g, n, "owner", Value::Enum(owner.into()));
    set(g, n, "interest", Value::Enum(interest.into()));
    set(g, n, "country", Value::Enum(country.0.into()));
    set(g, n, "country_code", Value::Enum(country.1.into()));
    set(g, n, "account_type", Value::Enum("bank".into()));
    set(g, n, "currency", Value::Enum(currency.into()));
    set(g, n, "max_value", Value::Money(max.parse().unwrap()));
}
const KOREA: (&str, &str) = ("Korea", "KR");
const JAPAN: (&str, &str) = ("Japan", "JP");
fn eval(mut g: Graph) -> Graph {
    g.recompute_all();
    g
}
fn diagnostics(g: &Graph, severity: Severity) -> Vec<Diagnostic> {
    g.get_diagnostics()
        .into_iter()
        .filter(|x| x.severity == severity)
        .collect()
}
fn flagged(g: &Graph, severity: Severity, id: &str) -> bool {
    diagnostics(g, severity)
        .iter()
        .any(|x| x.ids.iter().any(|i| i == id))
}
fn blocking(g: &Graph) -> Vec<Diagnostic> {
    g.get_diagnostics()
        .into_iter()
        .filter(|x| matches!(x.severity, Severity::Error | Severity::Unsupported))
        .collect()
}
fn bool_of(g: &Graph, id: &str) -> Option<bool> {
    g.get_value(id).as_bool()
}
fn money_of(g: &Graph, id: &str) -> Option<Money> {
    g.get_value(id).as_money()
}

#[test]
fn threshold_is_more_than_10000_aggregate_just_under_at_and_over() {
    // FinCEN Form 114 instructions (v1.4) p.4 and pp.10-11: an FBAR is required if the
    // aggregate maximum value "exceeds $10,000"; $10,000 itself does not require one.
    // Item 15 values are rounded up to the next whole dollar before they are added.
    for (max, aggregate, required) in [
        ("9999.00", 9_999, false),
        ("9999.01", 10_000, false),
        ("10000.00", 10_000, false),
        ("10000.01", 10_001, true),
    ] {
        let mut g = graph("single");
        account(
            &mut g,
            0,
            "taxpayer",
            "financial_interest",
            KOREA,
            "USD",
            max,
        );
        let g = eval(g);
        assert_eq!(
            money_of(&g, "us.fbar.taxpayer.aggregate"),
            Some(d(aggregate)),
            "{max}"
        );
        assert_eq!(
            bool_of(&g, "us.fbar.taxpayer.required"),
            Some(required),
            "{max}"
        );
        // i1040sb (2025) p.2: Question 1 is Yes even if no FBAR is required.
        assert_eq!(bool_of(&g, "us.schb.l7a.account"), Some(true));
        assert_eq!(bool_of(&g, "us.schb.l7a.fbar"), Some(required));
        assert_eq!(
            g.get_value("us.schb.l7b").as_str(),
            required.then_some("Korea"),
            "line 7b lists countries only when an FBAR is required"
        );
        assert!(blocking(&g).is_empty(), "{max}: {:?}", blocking(&g));
    }
}

#[test]
fn every_account_of_a_required_filer_is_listed_even_under_10000() {
    // FinCEN pp.10-11: the aggregate of multiple accounts' maximum values is tested, and
    // each account is valued and reported separately (Item 15).
    let mut g = graph("single");
    account(
        &mut g,
        0,
        "taxpayer",
        "financial_interest",
        KOREA,
        "USD",
        "6000.00",
    );
    account(
        &mut g,
        1,
        "taxpayer",
        "financial_interest",
        JAPAN,
        "USD",
        "5000.00",
    );
    let g = eval(g);
    assert_eq!(money_of(&g, "us.fbar.taxpayer.aggregate"), Some(d(11_000)));
    assert_eq!(bool_of(&g, "us.fbar.taxpayer.required"), Some(true));
    // i1040sb (2025) p.3, Line 7b: list the countries.
    assert_eq!(g.get_value("us.schb.l7b").as_str(), Some("Korea, Japan"));
    assert_eq!(
        g.get_value("us.schb.l7b.countries.0").as_str(),
        Some("Korea, Japan")
    );
    let sheet = worksheet(&g);
    assert_eq!(sheet.filers.len(), 1);
    let filer = &sheet.filers[0];
    assert_eq!(filer.required, Some(true));
    let values: Vec<_> = filer
        .accounts
        .iter()
        .map(|a| a.item15_max_value_usd)
        .collect();
    assert_eq!(values, vec![Some(d(6_000)), Some(d(5_000))]);
    assert!(filer.accounts.iter().all(|a| a.part == Part::Separate));
    assert!(filer.not_prepared.is_empty());
    assert!(blocking(&g).is_empty(), "{:?}", blocking(&g));
}

#[test]
fn krw_account_uses_the_treasury_rate_for_december_31_2025_and_rounds_up() {
    // Treasury Reporting Rates of Exchange, effective 2025-12-31: Korea-Won 1,443.75 per
    // U.S. dollar. FinCEN p.10, Step 2 converts at that rate; Monetary amounts rounds up.
    // 14,437,500 won is exactly $10,000 (not more than $10,000); one won more is
    // $10,000.0007, recorded as $10,001.
    for (won, usd, required) in [("14437500", 10_000, false), ("14437501", 10_001, true)] {
        let mut g = graph("single");
        account(
            &mut g,
            0,
            "taxpayer",
            "financial_interest",
            KOREA,
            "Korea-Won",
            won,
        );
        let g = eval(g);
        assert_eq!(
            t4a_fed_2025::fbar::treasury_rate("Korea-Won"),
            Rate::decimal("1443.75").ok()
        );
        assert_eq!(
            money_of(&g, "us.fbar.account.0.max_value_usd"),
            Some(d(usd))
        );
        assert_eq!(bool_of(&g, "us.fbar.taxpayer.required"), Some(required));
        let sheet = worksheet(&g);
        let a = &sheet.filers[0].accounts[0];
        assert_eq!(a.exchange_rate.as_deref(), Some("1443.75"));
        assert_eq!(
            a.exchange_rate_source.as_deref(),
            Some("Treasury Reporting Rates of Exchange, effective December 31, 2025")
        );
        assert!(blocking(&g).is_empty(), "{:?}", blocking(&g));
    }
    // 30,000,000 won / 1,443.75 = 20,779.22... -> $20,780.
    let mut g = graph("single");
    account(
        &mut g,
        0,
        "taxpayer",
        "financial_interest",
        KOREA,
        "Korea-Won",
        "30000000",
    );
    let g = eval(g);
    assert_eq!(
        money_of(&g, "us.fbar.account.0.max_value_usd"),
        Some(d(20_780))
    );
}

#[test]
fn a_currency_without_a_treasury_rate_needs_a_verifiable_rate_and_its_source() {
    // FinCEN p.10, Step 2: if no Treasury rate is available, use another verifiable rate
    // and provide its source; otherwise the Treasury rate is used.
    let shell = |rate: Option<&str>, source: Option<&str>| {
        let mut g = graph("single");
        account(
            &mut g,
            0,
            "taxpayer",
            "financial_interest",
            KOREA,
            "Atlantis-Shell",
            "100000",
        );
        if let Some(rate) = rate {
            set(&mut g, 0, "exchange_rate", Value::Enum(rate.into()));
        }
        if let Some(source) = source {
            set(
                &mut g,
                0,
                "exchange_rate_source",
                Value::Enum(source.into()),
            );
        }
        eval(g)
    };
    let g0 = shell(None, None);
    assert!(flagged(
        &g0,
        Severity::Error,
        "us.foreign_account.0.exchange_rate"
    ));
    assert_eq!(bool_of(&g0, "us.fbar.taxpayer.required"), None);
    let g1 = shell(Some("8"), None);
    assert!(flagged(
        &g1,
        Severity::Error,
        "us.foreign_account.0.exchange_rate_source"
    ));
    let g2 = shell(Some("8"), Some("Synthetic central bank fixing"));
    assert_eq!(
        money_of(&g2, "us.fbar.account.0.max_value_usd"),
        Some(d(12_500))
    );
    assert_eq!(bool_of(&g2, "us.fbar.taxpayer.required"), Some(true));
    assert!(blocking(&g2).is_empty(), "{:?}", blocking(&g2));
    // A filer-supplied rate is refused when Treasury has one.
    let mut g = graph("single");
    account(
        &mut g,
        0,
        "taxpayer",
        "financial_interest",
        KOREA,
        "Korea-Won",
        "1000000",
    );
    set(&mut g, 0, "exchange_rate", Value::Enum("1300".into()));
    let g = eval(g);
    assert!(flagged(
        &g,
        Severity::Error,
        "us.foreign_account.0.exchange_rate"
    ));
}

#[test]
fn signature_authority_only_counts_toward_the_fbar_but_not_form_8938() {
    // FinCEN p.4: signature authority over foreign accounts counts toward the aggregate.
    // Part IV (pp.18-19) needs the owner's identity, which is not prepared: Unsupported.
    let mut g = graph("single");
    account(
        &mut g,
        0,
        "taxpayer",
        "signature_authority",
        KOREA,
        "USD",
        "80000.00",
    );
    let g = eval(g);
    assert_eq!(bool_of(&g, "us.fbar.taxpayer.required"), Some(true));
    assert_eq!(bool_of(&g, "us.schb.l7a.fbar"), Some(true));
    assert!(flagged(&g, Severity::Unsupported, "us.fbar.taxpayer.part4"));
    assert_eq!(
        worksheet(&g).filers[0].accounts[0].part,
        Part::SignatureOnly
    );
    // IRS Comparison of Form 8938 and FBAR Requirements: signature authority is not a
    // Form 8938 interest, so $80,000 here does not reach the $50,000 screen.
    assert_eq!(bool_of(&g, "us.f8938.may_be_required"), Some(false));
    assert!(!flagged(&g, Severity::Unsupported, "us.f8938"));

    // FinCEN p.7, Signature Authority item 4: an officer of a U.S.-listed entity need not
    // report its account. i1040sb (2025) p.2: ignore that exception for Question 1.
    let mut g = graph("single");
    account(
        &mut g,
        0,
        "taxpayer",
        "signature_authority",
        KOREA,
        "USD",
        "80000.00",
    );
    set(
        &mut g,
        0,
        "excepted.signature.listed_entity",
        Value::Bool(true),
    );
    let g = eval(g);
    assert_eq!(bool_of(&g, "us.fbar.taxpayer.required"), Some(false));
    assert_eq!(bool_of(&g, "us.schb.l7a.account"), Some(true));
    assert_eq!(bool_of(&g, "us.schb.l7a.fbar"), Some(false));
    assert!(blocking(&g).is_empty(), "{:?}", blocking(&g));
}

#[test]
fn joint_account_on_a_joint_return_counts_in_full_for_each_spouse() {
    // FinCEN p.17, Part III: each joint owner reports the entire value; p.6: the spouse need
    // not file separately only with Form 114a and all accounts joint with the filing spouse.
    let mut g = graph("mfj");
    account(
        &mut g,
        0,
        "joint",
        "financial_interest",
        KOREA,
        "Korea-Won",
        "30000000",
    );
    let g = eval(g);
    for person in ["taxpayer", "spouse"] {
        assert_eq!(
            money_of(&g, &format!("us.fbar.{person}.aggregate")),
            Some(d(20_780))
        );
        assert_eq!(
            bool_of(&g, &format!("us.fbar.{person}.required")),
            Some(true)
        );
        // Part III joint-owner entries are not prepared.
        assert!(flagged(
            &g,
            Severity::Unsupported,
            &format!("us.fbar.{person}.part3")
        ));
    }
    assert_eq!(bool_of(&g, "us.schb.l7a.fbar"), Some(true));
    assert_eq!(g.get_value("us.schb.l7b").as_str(), Some("Korea"));
    let sheet = worksheet(&g);
    assert_eq!(sheet.filers.len(), 2);
    for filer in &sheet.filers {
        assert!(filer.spouse_joint_exception_possible);
        assert_eq!(filer.accounts[0].part, Part::Joint);
        assert_eq!(filer.accounts[0].item24_joint_owners, Some(1));
        assert_eq!(filer.accounts[0].item15_max_value_usd, Some(d(20_780)));
    }
    // i8938 (Rev. 11-2021) p.5: on a joint return a jointly owned asset counts once; $20,780
    // is far under the $100,000 joint last-day threshold.
    assert_eq!(bool_of(&g, "us.f8938.may_be_required"), Some(false));
}

#[test]
fn a_spouse_who_is_not_a_us_person_has_no_fbar_requirement() {
    // FinCEN p.4: only a United States person must file (31 CFR 1010.350(b)).
    let mut g = graph("mfj");
    g.set_value("us.foreign.spouse.is_us_person", Value::Bool(false));
    account(
        &mut g,
        0,
        "spouse",
        "financial_interest",
        KOREA,
        "USD",
        "50000.00",
    );
    let g = eval(g);
    assert_eq!(bool_of(&g, "us.fbar.spouse.required"), Some(false));
    assert_eq!(bool_of(&g, "us.fbar.taxpayer.required"), Some(false));
    assert_eq!(bool_of(&g, "us.schb.l7a.account"), Some(true));
    assert_eq!(bool_of(&g, "us.schb.l7a.fbar"), Some(false));
    // Unanswered status is an Error, never a guess.
    let mut g = graph("single");
    g.set_value("us.foreign.taxpayer.is_us_person", Value::Absent);
    account(
        &mut g,
        0,
        "taxpayer",
        "financial_interest",
        KOREA,
        "USD",
        "50000.00",
    );
    let g = eval(g);
    assert!(flagged(
        &g,
        Severity::Error,
        "us.foreign.taxpayer.is_us_person"
    ));
    assert_eq!(bool_of(&g, "us.fbar.taxpayer.required"), None);
}

#[test]
fn an_excepted_account_is_left_out_of_the_aggregate_and_the_list() {
    // FinCEN p.7, IRA Owners and Beneficiaries; 31 CFR 1010.350(g)(4).
    let mut g = graph("single");
    account(
        &mut g,
        0,
        "taxpayer",
        "financial_interest",
        JAPAN,
        "USD",
        "50000.00",
    );
    set(&mut g, 0, "account_type", Value::Enum("securities".into()));
    set(&mut g, 0, "excepted.ira", Value::Bool(true));
    account(
        &mut g,
        1,
        "taxpayer",
        "financial_interest",
        KOREA,
        "USD",
        "3000.00",
    );
    let g = eval(g);
    assert_eq!(money_of(&g, "us.fbar.taxpayer.aggregate"), Some(d(3_000)));
    assert_eq!(bool_of(&g, "us.fbar.taxpayer.required"), Some(false));
    // i1040sb (2025) p.2: Question 1 is still Yes.
    assert_eq!(bool_of(&g, "us.schb.l7a.account"), Some(true));
    assert_eq!(bool_of(&g, "us.schb.l7a.fbar"), Some(false));
    let sheet = worksheet(&g);
    assert_eq!(sheet.filers[0].excepted.len(), 1);
    assert!(sheet.filers[0].excepted[0].citation.contains("IRA Owners"));
    // The regimes differ: i8938 (Rev. 11-2021) p.10 excludes only accounts maintained by a
    // U.S. payer, which this program does not determine, so the IRA-held account still
    // counts in the Form 8938 screen ($53,000 > $50,000).
    let blockers = blocking(&g);
    assert_eq!(blockers.len(), 1, "{blockers:?}");
    assert_eq!(blockers[0].ids, ["us.f8938"]);

    // A signature-authority exception cannot apply to a financial interest.
    let mut g = graph("single");
    account(
        &mut g,
        0,
        "taxpayer",
        "financial_interest",
        KOREA,
        "USD",
        "50000.00",
    );
    set(
        &mut g,
        0,
        "excepted.signature.bank_officer",
        Value::Bool(true),
    );
    let g = eval(g);
    assert!(flagged(
        &g,
        Severity::Error,
        "us.foreign_account.0.excepted.signature.bank_officer"
    ));
    // The contradiction leaves the decision open rather than guessing either way.
    assert_eq!(bool_of(&g, "us.fbar.taxpayer.required"), None);

    // An exception that may apply but is not identified cannot be decided.
    let mut g = graph("single");
    account(
        &mut g,
        0,
        "taxpayer",
        "financial_interest",
        KOREA,
        "USD",
        "50000.00",
    );
    set(&mut g, 0, "may_be_excepted", Value::Bool(true));
    let g = eval(g);
    assert!(flagged(
        &g,
        Severity::Unsupported,
        "us.foreign_account.0.may_be_excepted"
    ));
}

#[test]
fn foreign_accounts_without_details_block_with_a_request_for_them() {
    // i1040sb (2025) p.2, Question 1 is answered, but Question 2 cannot be decided from a
    // bare Yes: the FinCEN test needs each account's maximum value.
    let mut g = graph("single");
    g.set_value("us.foreign.has_accounts", Value::Bool(true));
    let g = eval(g);
    let errors = diagnostics(&g, Severity::Error);
    let asked = errors
        .iter()
        .find(|x| x.ids == ["us.foreign.has_accounts"])
        .expect("details-missing diagnostic");
    assert!(asked.message.contains("Enter each account's details"));
    assert_eq!(bool_of(&g, "us.schb.l7a.account"), Some(true));
    assert_eq!(bool_of(&g, "us.schb.l7a.fbar"), None);
    // The old blanket boundary is gone: the request is the only blocker for the accounts.
    assert!(!flagged(
        &g,
        Severity::Unsupported,
        "us.foreign.has_accounts"
    ));
}

#[test]
fn foreign_trust_stays_unsupported() {
    // i1040sb (2025) p.3, Line 8: Form 3520/3520-A are not produced.
    let mut g = graph("single");
    g.set_value("us.foreign.has_trust", Value::Bool(true));
    let g = eval(g);
    assert!(flagged(&g, Severity::Unsupported, "us.foreign.has_trust"));
}

#[test]
fn form_8938_screen_fires_above_the_last_day_threshold_and_not_below() {
    // i8938 (Rev. 11-2021) p.5, Example 2: unmarried, not abroad, assets never above
    // $49,000 -> Form 8938 is not required (thresholds $50,000 / $75,000, p.4).
    let mut g = graph("single");
    account(
        &mut g,
        0,
        "taxpayer",
        "financial_interest",
        KOREA,
        "USD",
        "49000.00",
    );
    let g = eval(g);
    assert_eq!(bool_of(&g, "us.f8938.may_be_required"), Some(false));
    assert!(!flagged(&g, Severity::Unsupported, "us.f8938"));
    // Above $50,000 the year-end value is unknown, so Form 8938 may be required.
    let mut g = graph("single");
    account(
        &mut g,
        0,
        "taxpayer",
        "financial_interest",
        KOREA,
        "USD",
        "50000.01",
    );
    let g = eval(g);
    assert_eq!(bool_of(&g, "us.f8938.may_be_required"), Some(true));
    let x = diagnostics(&g, Severity::Unsupported)
        .into_iter()
        .find(|x| x.ids == ["us.f8938"])
        .expect("Form 8938 diagnostic");
    assert!(x.message.contains("Form 8938"));
    // MFJ living in the U.S.: $100,000 last-day threshold, joint account counted once.
    let mut g = graph("mfj");
    account(
        &mut g,
        0,
        "joint",
        "financial_interest",
        KOREA,
        "USD",
        "60000.00",
    );
    account(
        &mut g,
        1,
        "spouse",
        "financial_interest",
        KOREA,
        "USD",
        "30000.00",
    );
    let g = eval(g);
    assert_eq!(bool_of(&g, "us.f8938.may_be_required"), Some(false));
    // Living abroad (presence abroad test): unmarried last-day threshold $200,000.
    let mut g = graph("single");
    g.set_value("us.f8938.lives_abroad", Value::Bool(true));
    account(
        &mut g,
        0,
        "taxpayer",
        "financial_interest",
        KOREA,
        "USD",
        "150000.00",
    );
    let g = eval(g);
    assert_eq!(bool_of(&g, "us.f8938.may_be_required"), Some(false));
    // Other specified foreign financial assets cannot be screened: unsupported.
    let mut g = graph("single");
    g.set_value("us.f8938.has_other_assets", Value::Bool(true));
    account(
        &mut g,
        0,
        "taxpayer",
        "financial_interest",
        KOREA,
        "USD",
        "1000.00",
    );
    let g = eval(g);
    assert!(flagged(&g, Severity::Unsupported, "us.f8938"));
    // Unanswered: an Error asking for it.
    let mut g = graph("single");
    g.set_value("us.f8938.has_other_assets", Value::Absent);
    account(
        &mut g,
        0,
        "taxpayer",
        "financial_interest",
        KOREA,
        "USD",
        "1000.00",
    );
    let g = eval(g);
    assert!(flagged(&g, Severity::Error, "us.f8938.has_other_assets"));
}

#[test]
fn foreign_account_completes_schedule_b_part_iii_and_prints_its_checkboxes() {
    // i1040sb (2025) p.1: a foreign account requires Schedule B and Part III even with no
    // interest or dividends. f1040sb (2025) p.1 prints each answer as a Yes/No pair.
    let mut g = graph("single");
    account(
        &mut g,
        0,
        "taxpayer",
        "financial_interest",
        KOREA,
        "USD",
        "20000.00",
    );
    let g = eval(g);
    assert_eq!(bool_of(&g, "us.schb.required"), Some(true));
    assert_eq!(bool_of(&g, "us.schb.part3_required"), Some(true));
    for (id, checked) in [
        ("us.schb.l7a.yes", true),
        ("us.schb.l7a.no", false),
        ("us.schb.l7a.fbar.yes", true),
        ("us.schb.l7a.fbar.no", false),
        ("us.schb.l8.yes", false),
        ("us.schb.l8.no", true),
    ] {
        assert_eq!(bool_of(&g, id), Some(checked), "{id}");
    }
    // With no Part III trigger nothing is checked.
    let g = eval(graph("single"));
    assert_eq!(bool_of(&g, "us.schb.part3_required"), Some(false));
    assert_eq!(bool_of(&g, "us.schb.l7a.no"), Some(false));
}

#[test]
fn twenty_five_or_more_accounts_list_only_the_count() {
    // FinCEN pp.14-15, Item 14a; 31 CFR 1010.350(g)(1).
    let mut g = graph("mfj");
    for n in 0..25 {
        account(
            &mut g,
            n,
            "joint",
            "financial_interest",
            KOREA,
            "USD",
            "1000.00",
        );
    }
    let g = eval(g);
    assert_eq!(bool_of(&g, "us.fbar.taxpayer.required"), Some(true));
    // Part III is not completed with 25 or more accounts, so it is not a boundary.
    assert!(!flagged(
        &g,
        Severity::Unsupported,
        "us.fbar.taxpayer.part3"
    ));
    let sheet = worksheet(&g);
    assert_eq!(sheet.filers[0].item14a_account_count, Some(25));
}

#[test]
fn account_facts_must_be_complete() {
    let mut g = graph("single");
    set(&mut g, 0, "max_value", Value::Money(d(20_000)));
    let g = eval(g);
    for field in [
        "owner",
        "interest",
        "country",
        "country_code",
        "account_type",
        "currency",
    ] {
        assert!(
            flagged(
                &g,
                Severity::Error,
                &format!("us.foreign_account.0.{field}")
            ),
            "{field}"
        );
    }
    // A joint account needs a spouse on the return.
    let mut g = graph("single");
    account(
        &mut g,
        0,
        "joint",
        "financial_interest",
        KOREA,
        "USD",
        "20000.00",
    );
    let g = eval(g);
    assert!(flagged(&g, Severity::Error, "us.foreign_account.0.owner"));
}

// ---- Second-agent verification (t1296) regressions ----

#[test]
fn rounded_item_15_values_are_added_for_the_threshold() {
    // FinCEN p.10, Monetary amounts: "record all amounts as U.S. Dollar amounts rounded up
    // to the next whole dollar", and the same section tests "the aggregate of the maximum
    // account values". $4,999.50 + $5,000.40 is $9,999.90 unrounded, but the recorded item 15
    // values are $5,000 + $5,001 = $10,001, which exceeds $10,000.
    let mut g = graph("single");
    account(
        &mut g,
        0,
        "taxpayer",
        "financial_interest",
        KOREA,
        "USD",
        "4999.50",
    );
    account(
        &mut g,
        1,
        "taxpayer",
        "financial_interest",
        JAPAN,
        "USD",
        "5000.40",
    );
    let g = eval(g);
    assert_eq!(
        money_of(&g, "us.fbar.account.0.max_value_usd"),
        Some(d(5_000))
    );
    assert_eq!(
        money_of(&g, "us.fbar.account.1.max_value_usd"),
        Some(d(5_001))
    );
    assert_eq!(money_of(&g, "us.fbar.taxpayer.aggregate"), Some(d(10_001)));
    assert_eq!(bool_of(&g, "us.fbar.taxpayer.required"), Some(true));
    assert_eq!(g.get_value("us.schb.l7b").as_str(), Some("Korea, Japan"));
}

#[test]
fn each_exception_flag_is_scoped_as_the_fincen_instructions_list_it() {
    // FinCEN pp.6-8: six account exceptions apply to any interest; the six signature
    // authority exceptions (p.7 items 1-6; 31 CFR 1010.350(f)(2)) apply only to "signature
    // authority over, but no financial interest in" an account.
    assert_eq!(EXCEPTIONS.len(), 12);
    assert_eq!(EXCEPTIONS.iter().filter(|e| e.signature_only).count(), 6);
    for e in EXCEPTIONS {
        assert!(e.citation.contains("FinCEN Form 114 instructions (v1.4) p"));
        assert!(e.citation.contains("31 CFR 1010.350("), "{}", e.field);
        for interest in ["financial_interest", "signature_authority"] {
            let mut g = graph("single");
            account(&mut g, 0, "taxpayer", interest, KOREA, "USD", "50000.00");
            set(&mut g, 0, e.field, Value::Bool(true));
            let g = eval(g);
            let id = format!("us.foreign_account.0.{}", e.field);
            if e.signature_only && interest == "financial_interest" {
                assert!(flagged(&g, Severity::Error, &id), "{}", e.field);
                assert_eq!(bool_of(&g, "us.fbar.taxpayer.required"), None);
            } else {
                assert!(!flagged(&g, Severity::Error, &id), "{}", e.field);
                assert_eq!(
                    bool_of(&g, "us.fbar.taxpayer.required"),
                    Some(false),
                    "{} {interest}",
                    e.field
                );
                // i1040sb (2025) p.2: Question 1 is Yes regardless of the exceptions.
                assert_eq!(bool_of(&g, "us.schb.l7a.account"), Some(true));
                assert_eq!(bool_of(&g, "us.schb.l7a.fbar"), Some(false));
                assert_eq!(worksheet(&g).filers[0].excepted.len(), 1);
            }
        }
    }
}

#[test]
fn signature_authority_is_entered_for_each_spouse_not_as_joint() {
    // FinCEN p.5: signature authority is "the authority of an individual"; p.7: its
    // exceptions depend on that individual's employer. A "joint" entry is an Error.
    let mut g = graph("mfj");
    account(
        &mut g,
        0,
        "joint",
        "signature_authority",
        KOREA,
        "USD",
        "50000.00",
    );
    let g = eval(g);
    assert!(flagged(&g, Severity::Error, "us.foreign_account.0.owner"));
    assert_eq!(bool_of(&g, "us.fbar.taxpayer.required"), None);

    // FinCEN p.6, condition (1): the spouse may skip a separate FBAR only if every account
    // that spouse must report is jointly owned with the filing spouse. Signature authority
    // over another account is not joint ownership, so the Form 114a option is not offered.
    let mut g = graph("mfj");
    account(
        &mut g,
        0,
        "joint",
        "financial_interest",
        KOREA,
        "Korea-Won",
        "30000000",
    );
    account(
        &mut g,
        1,
        "spouse",
        "signature_authority",
        JAPAN,
        "USD",
        "5000.00",
    );
    let g = eval(g);
    assert_eq!(bool_of(&g, "us.fbar.spouse.required"), Some(true));
    let sheet = worksheet(&g);
    let by = |p: &str| sheet.filers.iter().find(|f| f.person == p).unwrap();
    assert!(by("taxpayer").spouse_joint_exception_possible);
    assert!(!by("spouse").spouse_joint_exception_possible);
}

#[test]
fn form_8938_other_assets_are_flagged_even_without_a_foreign_account() {
    // IRS Comparison of Form 8938 and FBAR Requirements: foreign stock not held in an
    // account and foreign partnership interests are Form 8938 assets but not FBAR accounts,
    // so Form 8938 can be required with no foreign account. The screen must not skip it.
    let mut g = graph("single");
    g.set_value("us.f8938.has_other_assets", Value::Bool(true));
    let g = eval(g);
    assert_eq!(bool_of(&g, "us.f8938.may_be_required"), Some(true));
    assert!(flagged(&g, Severity::Unsupported, "us.f8938"));
    // No account and no other assets: nothing to screen and nothing asked.
    let g = eval(graph("single"));
    assert_eq!(bool_of(&g, "us.f8938.may_be_required"), Some(false));
    assert!(blocking(&g).is_empty(), "{:?}", blocking(&g));
}

#[test]
fn due_dates_are_april_15_and_october_15_2026_on_weekdays() {
    // FinCEN p.4 and p.8; P.L. 114-41 sec. 2006(b)(11). FinCEN p.8: a Saturday, Sunday or
    // legal-holiday deadline moves to the next business day, so check the weekday.
    let due = &params().fbar.due;
    assert_eq!(due.due_date, "2026-04-15");
    assert_eq!(due.extended_due_date, "2026-10-15");
    // Sakamoto's day-of-week method, 0 = Sunday.
    fn weekday(y: i32, m: usize, d: i32) -> i32 {
        const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
        let y = if m < 3 { y - 1 } else { y };
        (y + y / 4 - y / 100 + y / 400 + T[m - 1] + d) % 7
    }
    assert_eq!(weekday(2026, 4, 15), 3, "Wednesday");
    assert_eq!(weekday(2026, 10, 15), 4, "Thursday");
}
